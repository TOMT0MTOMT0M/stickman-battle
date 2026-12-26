//! Le Duel au sabre sous GGRS (spec 003, critère 40 ; spec 005, critère 20, avec les règles
//! finales). Le coût d'un rollback du Sabre (critère 41) est mesuré par le même test que celui du
//! bac à sable : `rollback_cost.rs`.
//!
//! - **Test de synchronisation** : une `SyncTestSession` (`common/sync.rs`) joue le Sabre sur
//!   3 600 pas d'entrées tirées, avec un `check_distance` de 2 et de 7 et un délai d'entrée de 0
//!   et de 2 images. Comme pour le bac à sable (`sync_test.rs`) : aucune erreur, chargements,
//!   rejeux et sommes sauvegardées comptés (le test ne passe pas à vide), entrées reçues au
//!   premier passage égales aux entrées données décalées du délai, et sommes du premier passage
//!   égales à celles d'une partie jouée d'une traite avec ces entrées, pas par pas, jusqu'à l'état
//!   final. Cette partie est donc celle que la session a jouée : ses vues, relues pas à pas,
//!   montrent des attaques, des parades, des dashs et des touches. Spec 005 : la même session
//!   joue aussi le match entier ci-dessous (délai de 2 images, celui sous lequel ses entrées ont
//!   été tirées), jusqu'à la fin du match.
//! - **Match entier en pair à pair** : deux `DuelSession` reliées par le transport en mémoire
//!   (retard de 3 tours, 10 % de perte une fois synchronisées, comme `duel_session.rs`) jouent un
//!   match de Sabre jusqu'à `Over`, avec la conduite de `common/duel.rs` et les réglages de
//!   l'ADR 0010. Critère 31 : chaque bout a rechargé et rejoué (rollbacks comptés), et au moins
//!   une somme de premier passage diffère de la somme confirmée du même pas. Critère 32 : chaque
//!   pas confirmé des deux bouts a les entrées et la somme de la partie jouée d'une traite.
//!   Critère 34 : pas de `take_confirmed` sans trou ni double à chaque appel, égaux d'un bout à
//!   l'autre et à la partie jouée d'une traite ; enregistrés jusqu'au même pas, deux fichiers
//!   égaux qui se rejouent à l'identique ; le premier passage enregistré, lui, diverge. Les deux
//!   bouts finissent en `Over` avec le classement de la partie jouée d'une traite.
//!
//! Spec 005, critère 20 : les vues de la partie confirmée (celle jouée d'une traite, égale pas à
//! pas aux pas confirmés) montrent les règles finales du Sabre : des parades réussies et autant
//! d'étourdis, des touches suivies d'invincibilité, des coups actifs qui atteignent la boîte d'un
//! invincible sans le toucher, des chocs, des manches gagnées et la fin du match. Et des rollbacks
//! qui traversent une touche et son invincibilité, prouvés par le journal de chaque partie sous
//! session (`Logged`) et non supposés : une sonde (`sabre_probe`) lit, après chaque passage, si un
//! joueur vient d'être touché et si un joueur est invincible ; `StepLog::rollbacks` en tire chaque
//! rollback, sa plage de pas rejoués et ce que la sonde y a lu. Un rollback « traverse une touche
//! et son invincibilité » si, dans ses pas rejoués, un pas a une touche et un pas suivant a un
//! joueur invincible. Le test exige de tels rollbacks, dont la touche est aussi une touche de la
//! partie confirmée au même pas : dans chaque réglage du test de synchronisation, et sur
//! l'ensemble des deux bouts du match en pair à pair (le bout qui reçoit le plus tard n'y rejoue
//! guère qu'un pas à la fois). Au match, il exige aussi un rejeu qui a fait apparaître ou
//! disparaître une touche du premier passage. Les deux tests du match entier exigent aussi un
//! rollback qui rejoue le pas d'une parade réussie de la partie confirmée et y revoit cette
//! parade ; au test de synchronisation, qui rejoue chaque pas, cela dit seulement que le match a
//! une parade. La fenêtre de parade (14 pas, `SIM_VERSION` 11) dépasse la fenêtre de prédiction
//! (8) : au match en pair à pair, au moins un rollback part donc d'un état où la fenêtre d'une
//! parade réussie est déjà ouverte, et rejoue la suite jusqu'au coup paré ; et un rejeu y a fait
//! apparaître ou disparaître une parade du premier passage. Enfin, ce que la sonde a lu au
//! dernier passage de chaque pas vérifié est ce qu'elle lit dans la partie confirmée, et le
//! journal compte les mêmes rollbacks et pas rejoués que la session.
//!
//! Entrées du match : un match va au premier à 3 manches de 3 touches, ce que des entrées tirées
//! sans regarder la partie n'atteignent pas en un temps raisonnable. Elles sont donc tirées en
//! lisant une partie jouée d'une traite (poursuite de l'adversaire, attaque à portée, parade
//! contre une attaque en préparation), comme la partie longue de
//! `crates/sb_sim/tests/sabre.rs`, puis données telles quelles aux deux sessions : chaque bout ne
//! fait que les lire dans l'ordre, sans regarder son jeu. La partie lue reçoit les entrées comme
//! sous GGRS, décalées de 2 images : c'est aussi la vérité des critères 32 et 34.

mod common;

use std::any::Any;
use std::time::{Duration, Instant};

use common::duel::{Behaviour, Duel, Flags, Logged, StepLog};
use common::sync::{SyncSettings, assert_not_idle, delayed, run_sync_test, straight_sums};
use common::{DRAWN_SEED, DRAWN_STEPS, Draw, draw_input, drawn_inputs};
use sb_net::transport::memory::LinkSettings;
use sb_net::{INPUT_DELAY, MAX_PREDICTION};
use sb_replay::GameSetup;
use sb_sim::{
    Button, Facing, FighterAction, FighterView, Horizontal, MatchPhase, MiniGame, PlayerView, Pose,
    Sabre, StepInput,
};

const GAME_SEED: u64 = 0x5eed_0040;

const PLAYERS: usize = Sabre::PLAYERS;

const CHECK_DISTANCES: [usize; 2] = [2, 7];

const INPUT_DELAYS: [usize; 2] = [0, 2];

/// Seed of the inputs of the match, which read the game. 3202 since the parry window of 14 steps
/// (`SIM_VERSION` 11): with 2057, only 3 rollbacks crossed a successful parry between two
/// sessions, and none changed one.
const MATCH_DRAW_SEED: u64 = 3202;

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
/// when out of reach; an attack within reach; a reaction to an attack in preparation (a parry).
const CHASE_ODDS: u32 = 4;
const ATTACK_ODDS: u32 = 5;
const REACT_ODDS: u32 = 6;

/// Gap between the fighters under which the inputs of the match attack, in pixels: within the
/// 110 px of the hit zone, from the middle of the body.
const REACH_PX: i32 = 100;

/// Units per pixel (ADR 0002).
const UNITS_PER_PIXEL: i32 = 256;

/// Width of the hit zone from the middle of the body (spec 003 criterion 15, 110 px: a value
/// of `sb_sim`, private, repeated here to see a hit reach a body in the views).
const HIT_REACH_PX: i32 = 110;

/// Overlap, in pixels on each axis, under which `reaches` does not count a hit: the zone is
/// rebuilt from the views, so only a clear overlap counts.
const REACH_MARGIN_PX: i32 = 4;

/// Flags of `sabre_probe`, read in the game right after a step.
/// A fighter was touched at this step (`hit_at`).
const TOUCH: Flags = 1;
/// A fighter is invincible (`invincible_left` > 0).
const INVINCIBLE: Flags = 2;
/// The fighters clashed at this step (`clashed_at`).
const CLASH: Flags = 4;
/// Slot 0 parried at this step (`parried_at`); the next bit is slot 1.
const PARRIED_0: Flags = 1 << 4;
/// Either of them.
const PARRIED: Flags = PARRIED_0 | PARRIED_0 << 1;
/// The parry window of slot 0 is open after this step; the next bit is slot 1.
const PARRYING_0: Flags = 1 << 6;

/// What the probe reads in `game`, right after its last step.
fn flags(game: &Sabre) -> Flags {
    let t = game.step();
    let mut flags = 0;
    for slot in 0..PLAYERS {
        let f = game.fighter_view(slot);
        if f.hit_at == t {
            flags |= TOUCH;
        }
        if f.invincible_left > 0 {
            flags |= INVINCIBLE;
        }
        if f.parried_at == t {
            flags |= PARRIED_0 << slot;
        }
        if f.action == FighterAction::Parry {
            flags |= PARRYING_0 << slot;
        }
        if f.clashed_at == t {
            flags |= CLASH;
        }
    }
    flags
}

/// The probe of the logs (`StepLog::probe`): `flags` of the sabre under the session.
fn sabre_probe(game: &dyn Any) -> Flags {
    flags(
        game.downcast_ref::<Sabre>()
            .expect("the game under the session is the sabre"),
    )
}

/// A new sabre wrapped in `Logged`, its log probed by `sabre_probe`.
fn logged_sabre() -> Logged<Sabre> {
    let (game, log) = Logged::new(Sabre::new(PLAYERS, GAME_SEED));
    log.borrow_mut().probe = Some(sabre_probe);
    game
}

/// The active hit of `attacker` reaches the body of `defender`, rebuilt from their views with
/// a margin of `REACH_MARGIN_PX`: zone of `HIT_REACH_PX` from the middle of the attacker
/// towards its facing, over the upper half of its standing box (spec 005 criterion 4); the box
/// of the defender, of its current size.
fn reaches(attacker: &PlayerView, defender: &PlayerView) -> bool {
    let margin = REACH_MARGIN_PX * UNITS_PER_PIXEL;
    let (x, y) = (attacker.pos.x, attacker.pos.y);
    let reach = HIT_REACH_PX * UNITS_PER_PIXEL;
    let (zx0, zx1) = match attacker.facing {
        Facing::Right => (x, x + reach),
        Facing::Left => (x - reach, x),
    };
    let height = sb_sim::BODY_HEIGHT;
    let (zy0, zy1) = (y - height, y - height / 2);
    let size = defender.body_size;
    let (bx0, bx1) = (defender.pos.x - size.x / 2, defender.pos.x + size.x / 2);
    let (by0, by1) = (defender.pos.y - size.y, defender.pos.y);
    zx0 + margin < bx1 && bx0 + margin < zx1 && zy0 + margin < by1 && by0 + margin < zy1
}

/// What the views of a sabre game show, read step by step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Seen {
    /// Attacks started: `Preparation` entered from another action.
    attacks: u32,
    /// Parries pressed: `Parry` entered.
    parries: u32,
    /// Successful parries (`parried_at`).
    parried: u32,
    /// Attackers stunned: `Stunned` entered (spec 005 criterion 8).
    stuns: u32,
    /// Dashes started (`Pose::Dash` since this step).
    dashes: u32,
    /// Touches received (`hit_at`).
    touches: u32,
    /// Invincibilities given after a touch: `invincible_left` from 0 to more (spec 005
    /// criterion 16).
    invincibilities: u32,
    /// Fighting steps where a fighter is invincible: `invincible_left` not 0 at their start, and
    /// no attack launched at this step (`launches_attack`, spec 009 criterion 3).
    invincible_steps: u32,
    /// Fighting steps where the active hit of one reaches the body of the other, invincible
    /// (`reaches`): the hit does nothing, checked when counted.
    hits_on_invincible: u32,
    /// Clashes, counted once per fighter (`clashed_at`).
    clashes: u32,
    /// Rounds won, from `rounds_won`.
    rounds: u32,
    /// Step at which the phase became `Over`.
    over_at: Option<u32>,
}

/// The fighter launches an attack at step `t` (spec 009 criterion 3, answer 90): it enters
/// `Preparation` at `t`, or it presses Action at `t`, from a state an attack may start from, and
/// is touched at `t` (the touch cancels the attack that just started, so the views only show the
/// touch). Its invincibility ends at `t`: a hit may touch it at this very step.
fn launches_attack(before: &FighterView, after: &FighterView, input: &StepInput, t: u32) -> bool {
    (after.action == FighterAction::Preparation && after.action_since == t)
        || (input.action.pressed
            && after.hit_at == t
            && matches!(
                before.action,
                FighterAction::Neutral
                    | FighterAction::Recovery
                    | FighterAction::ParryMissed
                    | FighterAction::Stunned
            ))
}

/// Plays a new sabre game straight through with `received`, the inputs as the game receives
/// them, and reads its views after each step. Also returns `flags` after each step.
fn seen(received: &[Vec<StepInput>]) -> (Seen, Vec<Flags>) {
    let mut game = Sabre::new(PLAYERS, GAME_SEED);
    let mut seen = Seen::default();
    let mut all_flags = Vec::with_capacity(received.len());
    for inputs in received {
        let before: Vec<FighterView> = (0..PLAYERS).map(|s| game.fighter_view(s)).collect();
        game.advance(inputs);
        let t = game.step();
        let fighting = game.match_view().phase == MatchPhase::Fighting;
        for (slot, before) in before.iter().enumerate() {
            let after = game.fighter_view(slot);
            let body = game.player_view(slot);
            let entered = |action| after.action == action && before.action != action;
            seen.attacks += u32::from(entered(FighterAction::Preparation));
            seen.parries += u32::from(entered(FighterAction::Parry));
            seen.parried += u32::from(after.parried_at == t);
            seen.stuns += u32::from(entered(FighterAction::Stunned));
            seen.dashes += u32::from(body.pose == Pose::Dash && body.pose_since == t);
            seen.touches += u32::from(after.hit_at == t);
            seen.invincibilities +=
                u32::from(before.invincible_left == 0 && after.invincible_left > 0);
            seen.clashes += u32::from(after.clashed_at == t);
            seen.rounds += u32::from(after.rounds_won - before.rounds_won);
            // Invincible at this fighting step: `invincible_left` was not 0 at its start, and no
            // attack launched at this step, which ends the invincibility (spec 009 criterion 3).
            if fighting
                && before.invincible_left > 0
                && !launches_attack(before, &after, &inputs[slot], t)
            {
                seen.invincible_steps += 1;
                let other = 1 - slot;
                if game.fighter_view(other).action == FighterAction::Active
                    && reaches(&game.player_view(other), &body)
                {
                    seen.hits_on_invincible += 1;
                    assert_ne!(
                        after.hit_at, t,
                        "step {t}: an invincible fighter was touched"
                    );
                }
            }
        }
        if game.match_view().phase == MatchPhase::Over && seen.over_at.is_none() {
            seen.over_at = Some(t);
        }
        all_flags.push(flags(&game));
    }
    (seen, all_flags)
}

/// The rollbacks of a log, against the flags of the confirmed game (`truth[i]` after step
/// `i + 1`, from `seen`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Crossed {
    /// Rollbacks, and the steps they replayed.
    rollbacks: usize,
    replayed: usize,
    /// Rollbacks whose replayed steps hold a step with a touch, then a later step with an
    /// invincible fighter: they cross a touch and its invincibility.
    through_touch: usize,
    /// Of those, the ones whose touch is a touch of the confirmed game at the same step.
    through_confirmed_touch: usize,
    /// Replayed steps with an invincible fighter, over every rollback.
    replayed_invincible: usize,
    /// Replayed steps whose touch flag differs from the one of the first pass of the same step:
    /// the rollback made a touch appear or disappear.
    touches_changed: usize,
    /// Rollbacks that replayed the step of a successful parry of the confirmed game and saw it
    /// there: they cross a successful parry.
    through_confirmed_parry: usize,
    /// Of those, the ones that loaded a state where the window of this parry was already open.
    inside_parry_window: usize,
    /// Replayed steps whose parry flag differs from the one of the first pass of the same step.
    parries_changed: usize,
}

/// Reads the rollbacks of `log` (`StepLog::rollbacks`), against `truth`.
fn crossed(log: &StepLog, truth: &[Flags]) -> Crossed {
    let mut first = vec![None; log.last.len()];
    for pass in &log.passes {
        first[pass.step as usize - 1].get_or_insert(pass.flags);
    }
    let mut crossed = Crossed::default();
    for rollback in log.rollbacks() {
        crossed.rollbacks += 1;
        crossed.replayed += rollback.flags.len();
        let mut touch = None;
        let mut through = false;
        let mut through_parry = false;
        for (offset, &flags) in rollback.flags.iter().enumerate() {
            let step = rollback.from as usize + offset;
            let changed = flags ^ first[step - 1].unwrap_or_default();
            let confirmed = truth.get(step - 1).copied().unwrap_or_default();
            crossed.replayed_invincible += usize::from(flags & INVINCIBLE != 0);
            crossed.touches_changed += usize::from(changed & TOUCH != 0);
            crossed.parries_changed += usize::from(changed & PARRIED != 0);
            through_parry |= flags & confirmed & PARRIED != 0;
            if let Some(touched) = touch
                && flags & INVINCIBLE != 0
                && !through
            {
                through = true;
                crossed.through_touch += 1;
                crossed.through_confirmed_touch += usize::from(
                    truth
                        .get(touched - 1)
                        .is_some_and(|truth| truth & TOUCH != 0),
                );
            }
            if flags & TOUCH != 0 && touch.is_none() {
                touch = Some(step);
            }
        }
        crossed.through_confirmed_parry += usize::from(through_parry);
        crossed.inside_parry_window += usize::from(
            (0..PLAYERS)
                .any(|slot| rollback.resumes_window(truth, PARRYING_0 << slot, PARRIED_0 << slot)),
        );
    }
    crossed
}

/// The probe flags at the last pass of the first `truth.len()` steps of `log` are those of the
/// confirmed game.
fn assert_last_flags(log: &StepLog, truth: &[Flags], context: &str) {
    let last = log.last_flags();
    let first_wrong = last.iter().zip(truth).position(|(a, b)| a != b);
    assert!(last.len() >= truth.len(), "{context}");
    assert_eq!(first_wrong, None, "{context}: flags at the last pass");
}

/// Runs a sync test session over a logged sabre with `inputs`, checks it as the drawn test does,
/// and returns what the played game shows and what its rollbacks crossed.
fn sync_sabre(inputs: &[Vec<StepInput>], settings: SyncSettings, context: &str) -> (Seen, Crossed) {
    let steps = inputs.len();
    let mut game = logged_sabre();
    let run = run_sync_test(&mut game, settings, inputs)
        .unwrap_or_else(|failure| panic!("{context}: {failure:?}"));
    assert_eq!(game.step() as usize, steps, "{context}");
    assert_not_idle(&run, settings, steps, context);

    let received = delayed(inputs, settings.input_delay);
    assert!(run.inputs == received, "{context}: inputs received");
    let mut reference = Sabre::new(PLAYERS, GAME_SEED);
    let reference_sums = straight_sums(&mut reference, &received);
    let first_wrong = run
        .sums
        .iter()
        .zip(&reference_sums)
        .position(|(a, b)| a != b);
    assert_eq!(first_wrong, None, "{context}: first step with another sum");
    assert_eq!(run.sums.len(), steps, "{context}");
    assert_eq!(game.game, reference, "{context}");

    // Même partie, pas par pas : ses vues sont celles du jeu sous la session.
    let (seen, truth) = seen(&received);
    let log = game.log();
    assert_last_flags(&log, &truth, context);
    let crossed = crossed(&log, &truth);
    // Un chargement par appel passé `check_distance`, `check_distance` pas rejoués chacun.
    assert_eq!(
        crossed.rollbacks, run.loads,
        "{context}: rollbacks in the log"
    );
    assert_eq!(
        crossed.replayed, run.resimulated,
        "{context}: replayed steps in the log"
    );
    println!("{context}: {seen:?}; {crossed:?}");
    (seen, crossed)
}

// Critère 40, test de synchronisation : les 4 réglages passent sur 3 600 pas d'entrées tirées,
// sans passer à vide, et la partie jouée traverse les règles du Sabre. Spec 005, critère 20 :
// des rollbacks y traversent une touche et son invincibilité.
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
            let (seen, crossed) = sync_sabre(&inputs, settings, &context);
            assert!(seen.attacks > 0, "{context}: no attack, {seen:?}");
            assert!(seen.parries > 0, "{context}: no parry, {seen:?}");
            assert!(seen.dashes > 0, "{context}: no dash, {seen:?}");
            assert!(seen.touches > 0, "{context}: no touch, {seen:?}");
            assert!(seen.invincibilities > 0, "{context}: {seen:?}");
            assert!(
                crossed.through_confirmed_touch > 0,
                "{context}: {crossed:?}"
            );
        }
    }
}

// Spec 005, critère 20 : la session de test de synchronisation joue le match entier, jusqu'à la
// fin du match, et traverse toutes les règles finales du Sabre, rollbacks compris.
#[test]
fn sync_test_passes_on_a_whole_sabre_match() {
    let (inputs, over_at) = whole_match();
    let inputs = &inputs[..over_at + AFTER_OVER];
    for check_distance in CHECK_DISTANCES {
        let settings = SyncSettings {
            players: PLAYERS,
            check_distance,
            input_delay: INPUT_DELAY,
        };
        let context = format!("Sabre match, {settings:?}");
        let (seen, crossed) = sync_sabre(inputs, settings, &context);
        assert_final_rules(&seen, &context);
        assert_eq!(seen.over_at, Some(over_at as u32), "{context}");
        assert!(
            crossed.through_confirmed_touch > 0,
            "{context}: {crossed:?}"
        );
        assert!(
            crossed.through_confirmed_parry > 0,
            "{context}: no rollback crossed a successful parry, {crossed:?}"
        );
    }
}

/// The confirmed game went through the final rules of the sabre (spec 005), to the end of the
/// match.
fn assert_final_rules(seen: &Seen, context: &str) {
    assert!(seen.attacks > 0, "{context}: {seen:?}");
    assert!(seen.dashes > 0, "{context}: {seen:?}");
    assert!(seen.touches >= 3, "{context}: {seen:?}");
    assert!(seen.parried > 0, "{context}: no successful parry, {seen:?}");
    assert_eq!(seen.stuns, seen.parried, "{context}: one stun per parry");
    assert!(seen.invincibilities > 0, "{context}: {seen:?}");
    assert!(seen.invincible_steps > 0, "{context}: {seen:?}");
    assert!(
        seen.hits_on_invincible > 0,
        "{context}: no hit on an invincible fighter, {seen:?}"
    );
    assert!(seen.clashes > 0, "{context}: no clash, {seen:?}");
    assert!(seen.rounds >= 3, "{context}: {seen:?}");
    assert!(seen.over_at.is_some(), "{context}: {seen:?}");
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
        // A parry on its own button (spec 005), facing the attacker: a parry from behind never
        // parries. Since spec 005, there is no guard to set.
        if other.action == FighterAction::Preparation && draw.below(REACT_ODDS) == 0 {
            input.direction.horizontal = toward;
            input.action.pressed = false;
            input.parry = Button {
                pressed: true,
                held: true,
            };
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

/// The inputs of the match (`match_inputs`), and the step at which the match is over in the
/// game played straight through with them, received `INPUT_DELAY` frames later.
fn whole_match() -> (Vec<Vec<StepInput>>, usize) {
    let inputs = match_inputs();
    let (full, _) = seen(&delayed(&inputs, INPUT_DELAY));
    let over_at = full
        .over_at
        .unwrap_or_else(|| panic!("the match is not over after {MATCH_MAX_STEPS} steps"))
        as usize;
    (inputs, over_at)
}

// Critère 40, match entier : deux `DuelSession` en mémoire, retard de 3 tours et 10 % de perte,
// jouent un match de Sabre jusqu'à `Over`, avec les vérifications des critères 31, 32 et 34.
// Spec 005, critère 20 : le match confirmé traverse les règles finales, et au moins un des deux
// bouts a des rollbacks qui traversent une touche et son invincibilité, et une parade réussie.
#[test]
fn a_sabre_match_is_played_to_the_end_between_two_sessions() {
    let context = "Sabre, delay 3 tours, loss 10 %";
    let started = Instant::now();
    // La partie jouée d'une traite : où le match finit, et donc combien de pas vérifier.
    let (mut inputs, over_at) = whole_match();
    let checked = over_at + AFTER_OVER;
    let target = checked + MAX_PREDICTION;
    // Une entrée par image : un bout a au plus une image d'avance sur ses pas.
    inputs.truncate(target + 1);
    let expected = delayed(&inputs, INPUT_DELAY);
    let sums = straight_sums(&mut Sabre::new(PLAYERS, GAME_SEED), &expected);
    let (seen, truth) = seen(&expected[..checked]);
    assert_eq!(seen.over_at, Some(over_at as u32));

    let settings = LinkSettings {
        delay_tours: 3,
        ..LinkSettings::default()
    };
    let game = Sabre::new(PLAYERS, GAME_SEED);
    let mut duel = Duel::new(game, inputs, settings, LINK_SEED);
    for side in &duel.sides {
        side.log.borrow_mut().probe = Some(sabre_probe);
    }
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
        GameSetup::Sabre {
            arena: sb_sim::SabreArenaId::Flat,
        },
        GAME_SEED,
        (&expected, &sums),
        checked,
        true,
        context,
    );

    // Critère 31 : de vraies prédictions fausses, des deux côtés.
    let divergent = [0, 1].map(|slot| duel.divergent_steps(slot, &sums[..checked]));
    // Spec 005, critère 20 : ce que les rollbacks de chaque bout ont traversé, lu dans son
    // journal, contre la partie confirmée.
    let crossed = [0, 1].map(|slot| {
        let log = duel.sides[slot].log.borrow();
        assert_last_flags(&log, &truth, &format!("{context}, side {slot}"));
        crossed(&log, &truth)
    });
    let stats = duel.link.stats();
    eprintln!(
        "{context}: synchronized in {sync_tours} tours, {} tours in all, {:?}; match over at \
         step {over_at}, {checked} steps checked; side 0 {:?}, {} divergent steps, {:?}; side 1 \
         {:?}, {} divergent steps, {:?}; link {stats:?}; {seen:?}",
        duel.link.tour(),
        started.elapsed(),
        duel.sides[0].stats,
        divergent[0],
        crossed[0],
        duel.sides[1].stats,
        divergent[1],
        crossed[1],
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
        // Le journal compte les mêmes rollbacks que les `Advance` du bout.
        assert_eq!(crossed[slot].rollbacks, side.stats.rollbacks, "side {slot}");
        assert_eq!(crossed[slot].replayed, side.stats.replayed, "side {slot}");
    }
    // Spec 005, critère 20 : au moins un rollback traverse une touche de la partie confirmée et
    // son invincibilité. Exigé sur l'ensemble des deux bouts : la longueur des rejeux de chaque
    // bout dépend des pertes, et le bout qui reçoit le plus tard rejoue des plages d'un pas.
    assert!(
        crossed[0].through_confirmed_touch + crossed[1].through_confirmed_touch > 0,
        "{context}: no rollback crossed a touch and its invincibility, {crossed:?}"
    );
    // De même pour une parade réussie de la partie confirmée, sur l'ensemble des deux bouts.
    assert!(
        crossed[0].through_confirmed_parry + crossed[1].through_confirmed_parry > 0,
        "{context}: no rollback crossed a successful parry, {crossed:?}"
    );
    // Et au moins un part d'un état où la fenêtre de cette parade est déjà ouverte.
    assert!(
        crossed[0].inside_parry_window + crossed[1].inside_parry_window > 0,
        "{context}: no rollback started inside the window of a successful parry, {crossed:?}"
    );
    // Cas limite de la spec 005 : un rollback qui fait disparaître (ou apparaître) une touche du
    // premier passage. Ce que la sonde lit au dernier passage est la partie confirmée
    // (`assert_last_flags`) : l'invincibilité a suivi la touche corrigée.
    assert!(
        crossed[0].touches_changed + crossed[1].touches_changed > 0,
        "{context}: no rollback changed a touch, {crossed:?}"
    );
    // De même pour une parade.
    assert!(
        crossed[0].parries_changed + crossed[1].parries_changed > 0,
        "{context}: no rollback changed a parry, {crossed:?}"
    );
    let sent = stats.sent - sent_at_sync;
    assert!(
        stats.lost * 100 >= sent * u64::from(loss_percent) / 2
            && stats.lost * 100 <= sent * u64::from(loss_percent) * 2,
        "{context}: {} lost out of {sent} sent in game",
        stats.lost
    );

    // Le match confirmé traverse les règles finales du Sabre et va jusqu'au bout.
    assert_final_rules(&seen, context);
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
