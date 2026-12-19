//! Le Duel au sabre sous GGRS (spec 003, critère 40). Le coût d'un rollback du Sabre (critère 41)
//! est mesuré par le même test que celui du bac à sable : `rollback_cost.rs`.
//!
//! - **Test de synchronisation** : une `SyncTestSession` (`common/sync.rs`) joue le Sabre sur
//!   3 600 pas d'entrées tirées, avec un `check_distance` de 2 et de 7 et un délai d'entrée de 0
//!   et de 2 images. Comme pour le bac à sable (`sync_test.rs`) : aucune erreur, chargements,
//!   rejeux et sommes sauvegardées comptés (le test ne passe pas à vide), entrées reçues au
//!   premier passage égales aux entrées données décalées du délai, et sommes du premier passage
//!   égales à celles d'une partie jouée d'une traite avec ces entrées, pas par pas, jusqu'à l'état
//!   final. Cette partie est donc celle que la session a jouée : ses vues, relues pas à pas,
//!   montrent des attaques, des parades, des dashs et des touches.
//! - **Match entier en pair à pair** : deux `DuelSession` reliées par le transport en mémoire
//!   (retard de 3 tours, 10 % de perte une fois synchronisées, comme `duel_session.rs`) jouent un
//!   match de Sabre jusqu'à `Over`, avec la conduite de `common/duel.rs` et les réglages de
//!   l'ADR 0010. Critère 31 : chaque bout a rechargé et rejoué (rollbacks comptés), et au moins
//!   une somme de premier passage diffère de la somme confirmée du même pas. Critère 32 : chaque
//!   pas confirmé des deux bouts a les entrées et la somme de la partie jouée d'une traite.
//!   Critère 34 : pas de `take_confirmed` sans trou ni double à chaque appel, égaux d'un bout à
//!   l'autre et à la partie jouée d'une traite ; enregistrés jusqu'au même pas, deux fichiers
//!   égaux qui se rejouent à l'identique ; le premier passage enregistré, lui, diverge. Les vues
//!   de la partie confirmée montrent des attaques, des dashs, des touches, des blocs, des parades
//!   réussies, des manches gagnées et la fin du match ; les deux bouts finissent en `Over` avec
//!   le classement de la partie jouée d'une traite.
//!
//! Entrées du match : un match va au premier à 3 manches de 3 touches, ce que des entrées tirées
//! sans regarder la partie n'atteignent pas en un temps raisonnable. Elles sont donc tirées en
//! lisant une partie jouée d'une traite (poursuite de l'adversaire, attaque à portée, parade ou
//! garde contre une attaque en préparation), comme la partie longue de
//! `crates/sb_sim/tests/sabre.rs`, puis données telles quelles aux deux sessions : chaque bout ne
//! fait que les lire dans l'ordre, sans regarder son jeu. La partie lue reçoit les entrées comme
//! sous GGRS, décalées de 2 images : c'est aussi la vérité des critères 32 et 34.

mod common;

use std::time::{Duration, Instant};

use common::duel::{Behaviour, Duel};
use common::sync::{SyncSettings, assert_not_idle, delayed, run_sync_test, straight_sums};
use common::{DRAWN_SEED, DRAWN_STEPS, Draw, draw_input, drawn_inputs};
use sb_net::transport::memory::LinkSettings;
use sb_net::{INPUT_DELAY, MAX_PREDICTION};
use sb_replay::GameSetup;
use sb_sim::{
    Button, FighterAction, FighterView, Guard, Horizontal, MatchPhase, MiniGame, Pose, Sabre,
    StepInput, Vertical,
};

const GAME_SEED: u64 = 0x5eed_0040;

const PLAYERS: usize = Sabre::PLAYERS;

const CHECK_DISTANCES: [usize; 2] = [2, 7];

const INPUT_DELAYS: [usize; 2] = [0, 2];

/// Seed of the inputs of the match, which read the game.
const MATCH_DRAW_SEED: u64 = 2040;

/// Most steps drawn for the match: it must be over before.
const MATCH_MAX_STEPS: usize = 6000;

/// Steps checked after the end of the match, in the `Over` phase.
const AFTER_OVER: usize = 60;

/// Seed of the losses of the memory link.
const LINK_SEED: u64 = 0x0003_0009;

/// Real time after which the match is declared stuck.
const DEADLINE: Duration = Duration::from_secs(120);

/// Most tours allowed for the handshake (`duel_session.rs`).
const SYNC_TOURS: usize = 200;

/// Odds, one in so many steps, of the inputs of the match: a turn towards the other fighter
/// when out of reach; an attack within reach; a reaction to an attack in preparation (a parry
/// or a guard at its level, each with these odds).
const CHASE_ODDS: u32 = 4;
const ATTACK_ODDS: u32 = 5;
const REACT_ODDS: u32 = 6;

/// Gap between the fighters under which the inputs of the match attack, in pixels: within the
/// 110 px of the hit zone, from the middle of the body.
const REACH_PX: i32 = 100;

/// Units per pixel (ADR 0002).
const UNITS_PER_PIXEL: i32 = 256;

/// What the views of a sabre game show, read step by step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Seen {
    /// Attacks started: `Preparation` entered from another action (a feint stays in it).
    attacks: u32,
    /// Parries pressed: `Parry` entered.
    parries: u32,
    /// Successful parries (`parried_at`).
    parried: u32,
    /// Dashes started (`Pose::Dash` since this step).
    dashes: u32,
    /// Touches received (`hit_at`).
    touches: u32,
    /// Blocks made (`blocked_at`).
    blocks: u32,
    /// Clashes, counted once per fighter (`clashed_at`).
    clashes: u32,
    /// Rounds won, from `rounds_won`.
    rounds: u32,
    /// Step at which the phase became `Over`.
    over_at: Option<u32>,
}

/// Plays a new sabre game straight through with `received`, the inputs as the game receives
/// them, and reads its views after each step.
fn seen(received: &[Vec<StepInput>]) -> Seen {
    let mut game = Sabre::new(PLAYERS, GAME_SEED);
    let mut seen = Seen::default();
    for inputs in received {
        let before: Vec<FighterView> = (0..PLAYERS).map(|s| game.fighter_view(s)).collect();
        game.advance(inputs);
        let t = game.step();
        for (slot, before) in before.iter().enumerate() {
            let after = game.fighter_view(slot);
            let body = game.player_view(slot);
            let entered = |action| after.action == action && before.action != action;
            seen.attacks += u32::from(entered(FighterAction::Preparation));
            seen.parries += u32::from(entered(FighterAction::Parry));
            seen.parried += u32::from(after.parried_at == t);
            seen.dashes += u32::from(body.pose == Pose::Dash && body.pose_since == t);
            seen.touches += u32::from(after.hit_at == t);
            seen.blocks += u32::from(after.blocked_at == t);
            seen.clashes += u32::from(after.clashed_at == t);
            seen.rounds += u32::from(after.rounds_won - before.rounds_won);
        }
        if game.match_view().phase == MatchPhase::Over && seen.over_at.is_none() {
            seen.over_at = Some(t);
        }
    }
    seen
}

// Critère 40, test de synchronisation : les 4 réglages passent sur 3 600 pas d'entrées tirées,
// sans passer à vide, et la partie jouée traverse les règles du Sabre.
#[test]
fn sync_test_passes_on_the_sabre() {
    let inputs = drawn_inputs(DRAWN_SEED, PLAYERS, DRAWN_STEPS);
    for check_distance in CHECK_DISTANCES {
        for input_delay in INPUT_DELAYS {
            let settings = SyncSettings {
                players: PLAYERS,
                check_distance,
                input_delay,
            };
            let context = format!("Sabre, {settings:?}");
            let mut game = Sabre::new(PLAYERS, GAME_SEED);
            let run = run_sync_test(&mut game, settings, &inputs)
                .unwrap_or_else(|failure| panic!("{context}: {failure:?}"));
            assert_eq!(game.step() as usize, DRAWN_STEPS, "{context}");
            assert_not_idle(&run, settings, DRAWN_STEPS, &context);

            let received = delayed(&inputs, input_delay);
            assert!(run.inputs == received, "{context}: inputs received");
            let mut reference = Sabre::new(PLAYERS, GAME_SEED);
            let reference_sums = straight_sums(&mut reference, &received);
            let first_wrong = run
                .sums
                .iter()
                .zip(&reference_sums)
                .position(|(a, b)| a != b);
            assert_eq!(first_wrong, None, "{context}: first step with another sum");
            assert_eq!(run.sums.len(), DRAWN_STEPS, "{context}");
            assert_eq!(game, reference, "{context}");

            // Même partie, pas par pas : ses vues sont celles du jeu sous la session.
            let seen = seen(&received);
            println!("{context}: {seen:?}");
            assert!(seen.attacks > 0, "{context}: no attack, {seen:?}");
            assert!(seen.parries > 0, "{context}: no parry, {seen:?}");
            assert!(seen.dashes > 0, "{context}: no dash, {seen:?}");
            assert!(seen.touches > 0, "{context}: no touch, {seen:?}");
        }
    }
}

/// The inputs of the next step, drawn while reading `game`: the moves of `draw_input`, then a
/// chase out of reach, attacks within reach, and reactions to an attack in preparation.
fn fencer_inputs(draw: &mut Draw, last: &mut [StepInput; 2], game: &Sabre) -> Vec<StepInput> {
    for (slot, last) in last.iter_mut().enumerate() {
        let mut input = draw_input(draw, *last);
        let me = game.player_view(slot).pos.x;
        let other = game.player_view(1 - slot).pos.x;
        let toward = if other > me {
            Horizontal::Right
        } else {
            Horizontal::Left
        };
        if (other - me).abs() > REACH_PX * UNITS_PER_PIXEL {
            if draw.below(CHASE_ODDS) == 0 {
                input.direction.horizontal = toward;
            }
        } else {
            if draw.below(2) == 0 {
                input.direction.horizontal = Horizontal::None;
            }
            input.action.pressed |= draw.below(ATTACK_ODDS) == 0;
        }
        let other = game.fighter_view(1 - slot);
        if other.action == FighterAction::Preparation {
            match draw.below(REACT_ODDS) {
                // A parry on its own button (spec 005), facing the attacker: a parry from behind
                // never parries.
                0 => {
                    input.direction.horizontal = toward;
                    input.action.pressed = false;
                    input.parry = Button {
                        pressed: true,
                        held: true,
                    };
                }
                1 => {
                    input.direction.vertical = match other.attack_level {
                        Guard::High => Vertical::None,
                        Guard::Low => Vertical::Down,
                    };
                }
                _ => {}
            }
        }
        *last = input;
    }
    last.to_vec()
}

/// The inputs of the match, `inputs[i][slot]` as `drawn_inputs` gives them, drawn while
/// reading a game played straight through that receives them `INPUT_DELAY` frames later, as
/// under GGRS.
fn match_inputs() -> Vec<Vec<StepInput>> {
    let mut draw = Draw(MATCH_DRAW_SEED);
    let mut last = [StepInput::default(); PLAYERS];
    let mut game = Sabre::new(PLAYERS, GAME_SEED);
    let mut inputs: Vec<Vec<StepInput>> = Vec::with_capacity(MATCH_MAX_STEPS);
    for index in 0..MATCH_MAX_STEPS {
        inputs.push(fencer_inputs(&mut draw, &mut last, &game));
        let received = index.checked_sub(INPUT_DELAY).map_or_else(
            || vec![StepInput::default(); PLAYERS],
            |i| inputs[i].clone(),
        );
        game.advance(&received);
    }
    inputs
}

// Critère 40, match entier : deux `DuelSession` en mémoire, retard de 3 tours et 10 % de perte,
// jouent un match de Sabre jusqu'à `Over`, avec les vérifications des critères 31, 32 et 34.
#[test]
fn a_sabre_match_is_played_to_the_end_between_two_sessions() {
    let context = "Sabre, delay 3 tours, loss 10 %";
    let started = Instant::now();
    let mut inputs = match_inputs();

    // La partie jouée d'une traite : où le match finit, et donc combien de pas vérifier.
    let full = seen(&delayed(&inputs, INPUT_DELAY));
    let over_at = full
        .over_at
        .unwrap_or_else(|| panic!("the match is not over after {MATCH_MAX_STEPS} steps"))
        as usize;
    let checked = over_at + AFTER_OVER;
    let target = checked + MAX_PREDICTION;
    // Une entrée par image : un bout a au plus une image d'avance sur ses pas.
    inputs.truncate(target + 1);
    let expected = delayed(&inputs, INPUT_DELAY);
    let sums = straight_sums(&mut Sabre::new(PLAYERS, GAME_SEED), &expected);
    let seen = seen(&expected[..checked]);
    assert_eq!(seen.over_at, Some(over_at as u32));

    let settings = LinkSettings {
        delay_tours: 3,
        ..LinkSettings::default()
    };
    let game = Sabre::new(PLAYERS, GAME_SEED);
    let mut duel = Duel::new(game, inputs, settings, LINK_SEED);
    let sync_tours = duel.synchronize(SYNC_TOURS);
    let sent_at_sync = duel.link.stats().sent;
    let loss_percent = 10;
    duel.link.set_settings(LinkSettings {
        loss_percent,
        ..settings
    });
    duel.play_until(target as u32, DEADLINE, |_| [Behaviour::Play; 2]);

    // Critères 32 et 34.
    duel.assert_confirmed_steps(&expected[..checked], &sums[..checked], context);
    duel.assert_confirmed_replays(
        GameSetup::Sabre,
        GAME_SEED,
        (&expected, &sums),
        checked,
        true,
        context,
    );

    // Critère 31 : de vraies prédictions fausses, des deux côtés.
    let divergent = [0, 1].map(|slot| duel.divergent_steps(slot, &sums[..checked]));
    let stats = duel.link.stats();
    eprintln!(
        "{context}: synchronized in {sync_tours} tours, {} tours in all, {:?}; match over at \
         step {over_at}, {checked} steps checked; side 0 {:?}, {} divergent steps; side 1 {:?}, \
         {} divergent steps; link {stats:?}; {seen:?}",
        duel.link.tour(),
        started.elapsed(),
        duel.sides[0].stats,
        divergent[0],
        duel.sides[1].stats,
        divergent[1],
    );
    for (slot, side) in duel.sides.iter().enumerate() {
        assert!(
            side.stats.rollbacks > 0,
            "{context}: side {slot} never rolled back"
        );
        assert!(side.stats.replayed >= side.stats.rollbacks);
        assert!(
            divergent[slot] > 0,
            "{context}: side {slot} never had a wrong first pass, the test proves nothing"
        );
    }
    let sent = stats.sent - sent_at_sync;
    assert!(
        stats.lost * 100 >= sent * u64::from(loss_percent) / 2
            && stats.lost * 100 <= sent * u64::from(loss_percent) * 2,
        "{context}: {} lost out of {sent} sent in game",
        stats.lost
    );

    // Le match confirmé traverse les règles du Sabre et va jusqu'au bout.
    assert!(seen.attacks > 0, "{context}: {seen:?}");
    assert!(seen.dashes > 0, "{context}: {seen:?}");
    assert!(seen.touches >= 3, "{context}: {seen:?}");
    assert!(seen.blocks > 0, "{context}: {seen:?}");
    assert!(seen.parried > 0, "{context}: {seen:?}");
    assert!(seen.rounds >= 3, "{context}: {seen:?}");
    for (slot, side) in duel.sides.iter().enumerate() {
        let game = &side.session.game().game;
        assert_eq!(
            game.match_view().phase,
            MatchPhase::Over,
            "{context}: side {slot}"
        );
        assert_eq!(
            game.ranking(),
            full_ranking(&expected),
            "{context}: side {slot}"
        );
    }
}

/// The ranking at the end of a game played straight through with `received`.
fn full_ranking(received: &[Vec<StepInput>]) -> Vec<u8> {
    let mut game = Sabre::new(PLAYERS, GAME_SEED);
    for inputs in received {
        game.advance(inputs);
    }
    let ranking = game.ranking();
    assert!(ranking == [1, 2] || ranking == [2, 1], "{ranking:?}");
    ranking
}
