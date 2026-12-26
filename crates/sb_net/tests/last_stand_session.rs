//! Last Stand sous GGRS avec les règles finales (spec 006, tâche 21 ; critère 23, partie Last
//! Stand ; critère 25 tel qu'il vaut dans le prototype).
//!
//! **Manche entière en pair à pair**, à 3, 5 et 8 joueurs, sur le maillage en mémoire, avec les
//! réglages de l'ADR 0010 (2 images de délai, 8 de prédiction) et le réseau de
//! `group_session.rs` : retard de 2 tours, gigue de 2, perte de 5 %, et un lien lent (8 tours) du
//! dernier emplacement vers l'emplacement 0, qui remplit la fenêtre de prédiction. La manche vient
//! du pilote de `crates/sb_sim/tests/last_stand/round.rs`, qui lit une partie jouée d'une traite
//! recevant les entrées 2 images plus tard, comme sous GGRS ; elle va jusqu'à la mort subite et à
//! la fin.
//!
//! Vérifié sur chaque bout : de vraies prédictions fausses et de vrais rollbacks ; les pas
//! confirmés, entrées et sommes, sont ceux de la partie jouée d'une traite, identiques entre les
//! N bouts, sans trou ni double ; aucun appui perdu ni doublé ; N replays égaux octet pour octet,
//! qui se rejouent (`Group::assert_confirmed`). Après la fin de la manche, seul le pas avance : au
//! dernier pas, les N parties en cours sont donc égales entre elles et à la partie jouée d'une
//! traite, état entier compris, et pas seulement leurs pas confirmés.
//!
//! **Ce que les rollbacks traversent est compté, pas supposé.** Une sonde lit dans le jeu, après
//! chaque passage de chaque pas, les événements de ce pas, joueur par joueur (`Event`). Un
//! rollback « traverse » un événement s'il a chargé un état d'avant le pas de cet événement, l'a
//! rejoué, et y a revu l'événement de la manche confirmée pour le même joueur. Le test l'exige
//! pour chaque événement : les trois coups, charge, coup chargé, parade, parade ratée, projection,
//! accroche, rétrécissement, élimination, mort subite et fin de manche. Il compte aussi les
//! événements que le premier passage avait faux (manqués ou inventés), et l'exige pour les coups,
//! la charge, la parade, la projection : la correction change vraiment ce qui s'est passé. La
//! fenêtre de parade (14 pas) dépasse la fenêtre de prédiction (8) : il exige aussi un rollback
//! parti d'un état où la fenêtre d'une parade réussie est déjà ouverte, et qui rejoue la suite
//! jusqu'au coup paré. Ces comptes sont pris sur l'ensemble des bouts, et à 3 et 5 joueurs sur
//! plusieurs maillages aux pertes différentes, car la longueur des rejeux de chaque bout dépend
//! des pertes tirées.
//!
//! **Test de synchronisation** : la même manche sous une `SyncTestSession`, sans réseau, à 2, 3, 5
//! et 8 joueurs.
//!
//! **Déconnexion** (comportement du prototype, critère 25) : un joueur coupé en pleine manche, ou
//! déjà éliminé, finit la session de tout le groupe, sans erreur, et tous nomment ce joueur. Les
//! pas confirmés d'avant restent ceux de la partie jouée d'une traite. Liens lents et à pertes
//! (`CUT_LINK`) ; des rollbacks traversent la coupure (compté chez ceux qui restent). Les délais
//! de déconnexion suivent une horloge à la main, comme `group_disconnect.rs`.

mod common;

use std::time::{Duration, Instant};

use common::group::{FRAME, GROUP_IDS, Group};
use common::last_stand::round::{Event, count, named};
use common::last_stand::{Crossed, Round, crossed, last_stand_probe, whole_round};
use common::sync::{SyncSettings, assert_not_idle, run_sync_test, straight_sums};
use sb_net::transport::memory::LinkSettings;
use sb_net::{INPUT_DELAY, MAX_PREDICTION, SessionClock, SessionSettings, SessionStatus};
use sb_replay::GameSetup;
use sb_sim::{LastStand, MiniGame, StepInput};

const GAME_SEED: u64 = 0x5eed_0621;

/// Seed of the losses and jitter of the mesh.
const MESH_SEED: u64 = 0x0006_0021;

/// Steps checked after the end of the round, where only the step goes on.
const AFTER_OVER: usize = 60;

/// Real time after which a game is declared stuck.
const DEADLINE: Duration = Duration::from_secs(300);

/// Most tours allowed for the handshake (`group_session.rs`).
const SYNC_TOURS: usize = 400;

/// Every link once synchronized, but the slow one.
const LINK: LinkSettings = LinkSettings {
    delay_tours: 2,
    jitter_tours: 2,
    loss_percent: 5,
};

/// The link from the last slot to slot 0.
const SLOW_LINK: LinkSettings = LinkSettings {
    delay_tours: 8,
    jitter_tours: 2,
    loss_percent: 5,
};

/// Every link of the games where a player is cut off: slow enough for an input to arrive 3 to 7
/// steps after the step it is for, so that the corrections of the steps just before the cut come
/// after it.
const CUT_LINK: LinkSettings = LinkSettings {
    delay_tours: 5,
    jitter_tours: 2,
    loss_percent: 5,
};

/// Seed of the pilot for each number of players. With the parry window of 14 steps (`SIM_VERSION`
/// 11), the round of 2 players (seed 40) had no charge, no charged strike and no ledge grab any
/// more, those of 3 (119) and 8 players (8) no ledge grab: chosen again among the first 600, for
/// rounds with several of every event the inputs decide. That of 5 players (8) still had them all,
/// but too few rollbacks through its sudden death (4 in debug, over 3 meshes) to rely on.
fn draw_seed(players: usize) -> u64 {
    match players {
        2 => 574,
        3 => 16,
        5 => 9,
        8 => 101,
        _ => panic!("no round chosen for {players} players"),
    }
}

/// The round of `players` players, with the inputs of `after_over` steps after its end. It goes
/// through every event.
fn round_of(players: usize, after_over: usize) -> Round {
    let round = whole_round(players, GAME_SEED, draw_seed(players), after_over);
    let counts = count(&round.events);
    println!(
        "Last Stand, {players} players, round over at step {}: {}",
        round.over_at,
        named(&counts)
    );
    for (event, count) in Event::ALL.iter().zip(counts) {
        assert!(count > 0, "{players} players: no {event:?} in the round");
    }
    round
}

/// What the rollbacks of every side of a game went through, added up.
#[derive(Default)]
struct Totals {
    through: [u32; Event::ALL.len()],
    corrected: [u32; Event::ALL.len()],
    inside_parry_window: u32,
    full_windows: usize,
}

/// Plays the round of `players` players on N sessions, to the end, once on each of `meshes` meshes
/// (other losses, same round), and checks criterion 23 on each. The counts of what the rollbacks
/// went through are taken over every mesh: with 3 players, two of whom are left at the end, a
/// single step such as the last one is replayed by a handful of rollbacks only, and the real
/// clock of GGRS (its periodic messages take part in the draw of the losses) moves that count
/// from one run to the next.
fn play_rounds(players: usize, meshes: u64) {
    let context = format!("Last Stand, {players} players");
    // Une entrée par image : un bout a au plus une image d'avance sur ses pas.
    let round = round_of(players, AFTER_OVER + MAX_PREDICTION + 1);
    let mut totals = Totals::default();
    for mesh in 0..meshes {
        play_round(&round, players, MESH_SEED + mesh, &mut totals);
    }
    println!(
        "{context}: {} calls with a full window\n\
         {context}: rollbacks through each event: {}\n\
         {context}: events the first pass had wrong: {}\n\
         {context}: rollbacks from inside the window of a parry: {}",
        totals.full_windows,
        named(&totals.through),
        named(&totals.corrected),
        totals.inside_parry_window,
    );
    assert!(
        totals.full_windows > 0,
        "{context}: no prediction window was full"
    );
    assert!(
        totals.inside_parry_window > 0,
        "{context}: no rollback started inside the window of a successful parry"
    );
    for (index, event) in Event::ALL.iter().enumerate() {
        assert!(
            totals.through[index] > 0,
            "{context}: no rollback went through {event:?}"
        );
        let corrects = matches!(
            event,
            Event::StrikeNormal
                | Event::StrikeUp
                | Event::StrikeDown
                | Event::Charge
                | Event::ChargedStrike
                | Event::Parry
                | Event::Knockback
        );
        if corrects {
            assert!(
                totals.corrected[index] > 0,
                "{context}: no rollback corrected {event:?}"
            );
        }
    }
}

/// One game of `play_rounds`, whose counts are added to `totals`.
fn play_round(round: &Round, players: usize, mesh_seed: u64, totals: &mut Totals) {
    let context = format!("Last Stand, {players} players, mesh {mesh_seed:#x}");
    let started = Instant::now();
    let checked = round.over_at as usize + AFTER_OVER;
    let target = checked + MAX_PREDICTION;
    assert_eq!(round.inputs.len(), target + 1);

    let quiet = |link: LinkSettings| LinkSettings {
        loss_percent: 0,
        ..link
    };
    let mut group = Group::new(
        LastStand::new(players, GAME_SEED),
        players,
        round.inputs.clone(),
        quiet(LINK),
        mesh_seed,
    );
    for side in &group.sides {
        side.log.borrow_mut().probe = Some(last_stand_probe);
    }
    let (first, last) = (GROUP_IDS[0], GROUP_IDS[players - 1]);
    let slow = |group: &Group<LastStand>, link| {
        group
            .mesh
            .set_link_settings(last, first, Some(link))
            .unwrap();
    };
    slow(&group, quiet(SLOW_LINK));
    let sync_tours = group.synchronize(SYNC_TOURS);
    group.mesh.set_defaults(LINK).unwrap();
    slow(&group, SLOW_LINK);
    group.play_until(target as u32, DEADLINE);

    group.assert_confirmed(
        GameSetup::LastStand {
            arena: sb_sim::LastStandArenaId::Flat,
        },
        GAME_SEED,
        (&round.received, &round.sums),
        checked,
        &context,
    );

    // Au dernier pas, la fin de la manche est confirmée depuis longtemps et plus aucune entrée ne
    // compte : les parties en cours sont la partie jouée d'une traite, état entier compris.
    let mut straight = LastStand::new(players, GAME_SEED);
    straight_sums(&mut straight, &round.received[..target]);
    let ranking = straight.ranking();
    assert_eq!(ranking.len(), players, "{context}");
    for (slot, side) in group.sides.iter().enumerate() {
        let game = &side.session.game().game;
        assert_eq!(game.checksum(), straight.checksum(), "{context}: {slot}");
        assert_eq!(*game, straight, "{context}: side {slot}");
        assert_eq!(game.ranking(), ranking, "{context}: side {slot}");
        assert!(
            common::duel::in_game(side.session.status()),
            "{context}: side {slot} is {:?}",
            side.session.status()
        );
    }

    // Ce que les rollbacks ont traversé, contre la manche confirmée.
    let truth = &round.events[..checked];
    for (slot, side) in group.sides.iter().enumerate() {
        let side_context = format!("{context}, side {slot}");
        let crossed: Crossed = crossed(&side.log.borrow(), truth, &side_context);
        assert!(side.stats.rollbacks > 0, "{side_context}: no rollback");
        assert_eq!(crossed.rollbacks, side.stats.rollbacks, "{side_context}");
        assert_eq!(crossed.replayed, side.stats.replayed, "{side_context}");
        assert!(
            group.divergent_steps(slot, &round.sums) > 0,
            "{side_context}: never had a wrong first pass, the test proves nothing"
        );
        for (total, count) in totals.through.iter_mut().zip(crossed.through) {
            *total += count;
        }
        for (total, count) in totals.corrected.iter_mut().zip(crossed.corrected) {
            *total += count;
        }
        totals.inside_parry_window += crossed.inside_parry_window;
        totals.full_windows += side.stats.blocked;
        println!("{side_context}: {:?}", side.stats);
    }
    println!(
        "{context}: synchronized in {sync_tours} tours, {} tours in all, {:?}, {checked} steps \
         checked",
        group.mesh.tour(),
        started.elapsed(),
    );
}

// Critère 23 (Last Stand) : 3 joueurs.
#[test]
fn a_whole_round_of_3_players_crosses_every_rule_under_rollback() {
    play_rounds(3, 3);
}

// Critère 23 (Last Stand) : 5 joueurs.
#[test]
fn a_whole_round_of_5_players_crosses_every_rule_under_rollback() {
    play_rounds(5, 3);
}

// Critère 23 (Last Stand) : 8 joueurs.
#[test]
fn a_whole_round_of_8_players_crosses_every_rule_under_rollback() {
    play_rounds(8, 1);
}

// Test principal de `sb_net`, sans réseau : la manche entière sous une `SyncTestSession`, qui
// rejoue 2 ou 7 pas à chaque image et compare les sommes. Le journal et la session comptent les
// mêmes rollbacks, qui traversent chaque événement.
#[test]
fn sync_test_passes_on_whole_rounds() {
    for players in [2, 3, 5, 8] {
        let round = round_of(players, AFTER_OVER);
        let steps = round.inputs.len();
        for check_distance in [2, 7] {
            let settings = SyncSettings {
                players,
                check_distance,
                input_delay: INPUT_DELAY,
            };
            let context = format!("Last Stand, {settings:?}");
            let (mut game, log) = common::duel::Logged::new(LastStand::new(players, GAME_SEED));
            log.borrow_mut().probe = Some(last_stand_probe);
            let run = run_sync_test(&mut game, settings, &round.inputs)
                .unwrap_or_else(|failure| panic!("{context}: {failure:?}"));
            assert_not_idle(&run, settings, steps, &context);
            assert!(run.inputs == round.received, "{context}: inputs received");
            let wrong = run.sums.iter().zip(&round.sums).position(|(a, b)| a != b);
            assert_eq!(wrong, None, "{context}: first step with another sum");
            assert_eq!(run.sums.len(), steps, "{context}");
            assert_eq!(game.game, round.end, "{context}");
            let crossed = crossed(&log.borrow(), &round.events, &context);
            assert_eq!(
                (crossed.rollbacks, crossed.replayed),
                (run.loads, run.resimulated),
                "{context}"
            );
            for (event, through) in Event::ALL.iter().zip(crossed.through) {
                assert!(through > 0, "{context}: no rollback through {event:?}");
            }
        }
    }
}

/// Delays of GGRS on the real clock, too long to be reached during a test.
const NOTIFY_DELAY: Duration = Duration::from_secs(1_800);
const DISCONNECT_TIMEOUT: Duration = Duration::from_secs(3_600);

/// Most tours a phase may take; everything advances by tours.
const MAX_TOURS: usize = 20_000;

/// The round of `players` players, slot `cut` cut off whole once every side has simulated
/// `cut_at` steps: the session ends for the whole group (behaviour of the prototype), without an
/// error, everyone else naming `cut`; the steps confirmed before are those of the round played
/// straight through, and nothing moves afterwards.
///
/// On slow and lossy links (`CUT_LINK`). The rollbacks cross the cut: after it, with the inputs
/// of the cut player missing for good, at least one of the others loads a state from before the
/// cut and replays from there.
fn a_cut_player_ends_the_round(round: &Round, players: usize, cut: usize, cut_at: u32) {
    let context = format!("Last Stand, {players} players, slot {cut} cut at step {cut_at}");
    let clock = SessionClock::manual();
    let settings = SessionSettings {
        disconnect_notify_delay: NOTIFY_DELAY,
        disconnect_timeout: DISCONNECT_TIMEOUT,
        ..SessionSettings::group()
    };
    let mut group = Group::with_settings(
        LastStand::new(players, GAME_SEED),
        players,
        round.inputs.clone(),
        LinkSettings {
            loss_percent: 0,
            ..CUT_LINK
        },
        MESH_SEED,
        settings,
    );
    for side in &mut group.sides {
        side.session.set_clock(clock.clone());
    }
    // Les pertes après la poignée de main seulement, comme dans `play_round`.
    group.synchronize(SYNC_TOURS);
    group.mesh.set_defaults(CUT_LINK).unwrap();
    let tours_until = |group: &mut Group<LastStand>, done: &dyn Fn(&Group<LastStand>) -> bool| {
        for _ in 0..MAX_TOURS {
            if done(group) {
                return;
            }
            let progress = group.tour(u32::MAX);
            if !progress && group.mesh.in_flight() == 0 {
                // Seul le renvoi de GGRS, après 200 ms d'horloge réelle, débloque la suite.
                std::thread::sleep(FRAME);
            }
        }
        panic!("{context}: not done after {MAX_TOURS} tours");
    };
    tours_until(&mut group, &|group| {
        group.sides.iter().all(|side| side.step() >= cut_at)
    });
    group.mesh.set_end_cut(GROUP_IDS[cut], true).unwrap();
    let at_cut: Vec<u32> = group.sides.iter().map(|side| side.step()).collect();
    let rollbacks_at_cut: Vec<usize> = group
        .sides
        .iter()
        .map(|side| side.log.borrow().rollbacks().len())
        .collect();
    let lost_at_cut = group.link_totals().lost;
    assert!(lost_at_cut > 0, "{context}: no message lost");
    // Fenêtre pleine partout, et tout ce qui pouvait arriver des autres est arrivé, renvois
    // compris : chacun n'attend plus que le joueur coupé.
    tours_until(&mut group, &|group| {
        group.sides.iter().enumerate().all(|(slot, side)| {
            let waited = side.session.waiting_for();
            if slot == cut {
                !waited.is_empty()
            } else {
                waited == [cut]
            }
        })
    });
    // Un rollback traverse la coupure s'il a lieu après elle et recharge un état d'avant : il
    // rejoue des pas simulés quand le joueur coupé était encore là.
    let crossing: Vec<usize> = (0..players)
        .map(|slot| {
            let rollbacks = group.sides[slot].log.borrow().rollbacks();
            rollbacks[rollbacks_at_cut[slot]..]
                .iter()
                .filter(|rollback| rollback.from <= at_cut[slot])
                .count()
        })
        .collect();
    let among_the_others = crossing.iter().sum::<usize>() - crossing[cut];
    assert!(
        among_the_others > 0,
        "{context}: no rollback crossed the cut"
    );
    clock.advance(DISCONNECT_TIMEOUT);
    let steps: Vec<u32> = group.sides.iter().map(|side| side.step()).collect();
    for _ in 0..20 {
        group.tour(u32::MAX);
    }
    for (slot, side) in group.sides.iter().enumerate() {
        let SessionStatus::Disconnected { slot: named } = side.session.status() else {
            panic!("{context}: side {slot} is {:?}", side.session.status());
        };
        if slot == cut {
            assert_ne!(named, cut, "{context}");
        } else {
            assert_eq!(named, cut, "{context}: side {slot}");
            assert_eq!(side.session.disconnected(), [cut], "{context}: {slot}");
        }
        assert_eq!(side.step(), steps[slot], "{context}: side {slot}");
    }
    let checked = cut_at as usize + 1 - MAX_PREDICTION;
    let common = group.assert_confirmed_steps(
        GameSetup::LastStand {
            arena: sb_sim::LastStandArenaId::Flat,
        },
        GAME_SEED,
        (&round.received, &round.sums),
        checked,
        &context,
    );
    println!(
        "{context}: cut at steps {at_cut:?}, ended at steps {steps:?}, {common} confirmed in \
         common; {lost_at_cut} messages lost before the cut; rollbacks across it: {crossing:?}"
    );
}

/// Whether at least two players other than `cut` change their inputs on step `cut_at` - 3, and
/// again on one of the two next ones: without that, no prediction is wrong there and nothing has
/// to be replayed. On `CUT_LINK` these inputs arrive after the cut, and before the others stop on
/// a full window, about 3 steps after it.
fn busy_cut(round: &Round, players: usize, cut: usize, cut_at: u32) -> bool {
    // What a session predicts from an input: the same buttons held, none pressed.
    let held = |mut input: StepInput| {
        for button in [
            &mut input.action,
            &mut input.jump,
            &mut input.defense,
            &mut input.parry,
        ] {
            button.pressed = false;
        }
        input
    };
    // `received[i]` is played by step `i + 1`.
    let changes = |slot: usize, step: u32| {
        let index = step as usize - 1;
        round.received[index][slot] != held(round.received[index - 1][slot])
    };
    (0..players)
        .filter(|&slot| slot != cut)
        .filter(|&slot| {
            changes(slot, cut_at - 3) && (changes(slot, cut_at - 2) || changes(slot, cut_at - 1))
        })
        .count()
        >= 2
}

// Critère 25, prototype : à 3, 5 et 8 joueurs, un joueur en jeu coupé pendant que des coups et des
// projections sont en cours. La manche s'arrête pour tout le groupe.
#[test]
fn a_player_cut_off_in_the_middle_of_a_round_ends_it_for_everyone() {
    for players in [3, 5, 8] {
        let round = round_of(players, 0);
        // Just after a knockback of the middle of the round, a player in play cut while at least
        // two of the others change their inputs: what the rollbacks correct across the cut.
        let (cut, cut_at) = (1000..round.events.len())
            .filter(|&index| round.events[index] & Event::Knockback.mask() != 0)
            .flat_map(|index| (2..=6).map(move |after| u32::try_from(index).unwrap() + after))
            .flat_map(|cut_at| (0..players).map(move |cut| (cut, cut_at)))
            .find(|&(cut, cut_at)| {
                let out = round.end.contender_view(cut).eliminated_at;
                (out == 0 || out > cut_at + 60) && busy_cut(&round, players, cut, cut_at)
            })
            .expect("a knockback after step 1 000, others pressing");
        a_cut_player_ends_the_round(&round, players, cut, cut_at);
    }
}

// Cas limite de la spec : un joueur déjà éliminé qui quitte arrête les autres comme n'importe quel
// joueur, tant que le moyen de ne pas l'attendre (question T10) n'est pas décidé.
#[test]
fn an_eliminated_player_who_leaves_ends_the_round_too() {
    let players = 8;
    let round = round_of(players, 0);
    let (out_at, cut) = (0..players)
        .map(|slot| (round.end.contender_view(slot).eliminated_at, slot))
        .filter(|&(at, _)| at != 0)
        .min()
        .unwrap();
    assert!(out_at + 100 < round.over_at);
    let cut_at = (out_at + 60..round.over_at)
        .find(|&step| busy_cut(&round, players, cut, step))
        .expect("others pressing");
    a_cut_player_ends_the_round(&round, players, cut, cut_at);
}
