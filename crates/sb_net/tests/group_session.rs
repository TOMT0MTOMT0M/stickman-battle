//! N `Session` en pair à pair sur le maillage en mémoire (spec 006, critère 23) : le bac à
//! sable (tâche 5) et Last Stand (tâche 20) à 3, 5 et 8 joueurs, avec les réglages de l'ADR 0010 (délai d'entrée de
//! 2 images, 8 images de prédiction) et 3 600 pas d'entrées tirées, une par emplacement.
//! Conduite : `common/group.rs`.
//!
//! Réseau : tous les liens dirigés ont un retard de 2 tours et une gigue de 0 à 2 tours ; le
//! lien du dernier emplacement vers l'emplacement 0 est lent (8 tours, gigue de 2). L'emplacement
//! 0 prédit donc longtemps les entrées du dernier : sa fenêtre de prédiction se remplit (la
//! pause), et le retard qu'il prend fait prédire les autres à leur tour. Perte de 5 % sur tous
//! les liens une fois les N bouts synchronisés (comme `duel_session.rs` : pendant la poignée de
//! main, une demande perdue n'est relancée qu'après 200 ms d'horloge réelle).
//!
//! Vérifié : de vraies prédictions fausses et de vrais rollbacks sur chaque bout, au moins une
//! fenêtre pleine, aucune erreur ; chaque appel garde les contrôles du duel (une entrée prise
//! par image, pas confirmés sans trou ni double, image confirmée décalée d'un pas) ; à la fin,
//! les N bouts ont reçu les entrées tirées et calculé les sommes d'une partie jouée d'une
//! traite, leurs pas confirmés sont identiques et égaux à cette partie, et leurs replays sont
//! égaux octet pour octet et se rejouent (`common/group.rs`).
//!
//! À Last Stand, chaque combat tiré et les rollbacks de ses bouts traversent les trois coups, la
//! charge, la parade, la parade ratée, la projection et l'élimination : compté, pas supposé.
//!
//! Les chiffres affichés (rollbacks, pas rejoués, fenêtres pleines, messages et octets par
//! seconde de jeu) sont des mesures, pas des limites : GGRS cadence une partie de ses messages
//! (maintien, rapports de qualité, relances) sur l'horloge réelle, et ils varient d'une
//! exécution à l'autre.

mod common;

use std::any::Any;
use std::time::{Duration, Instant};

use common::duel::Flags;
use common::group::{GROUP_IDS, Group};
use common::last_stand::round::{Event, named};
use common::last_stand::{FIGHT_EVENTS, crossed, fight_events, last_stand_probe};
use common::sync::{delayed, straight_sums};
use common::{DRAWN_SEED, DRAWN_STEPS, drawn_fight, drawn_inputs};
use sb_net::transport::memory::LinkSettings;
use sb_net::{FPS, INPUT_DELAY, MAX_PREDICTION};
use sb_replay::GameSetup;
use sb_sim::{ArenaId, LastStand, MiniGame, Sandbox, StepInput};

const GAME_SEED: u64 = 0x5eed_0006;

/// Seed of the drawn fights of Last Stand. Not `DRAWN_SEED` since the parry window of 14 steps
/// (`SIM_VERSION` 11): its fight of 3 players had no downward strike any more, those of 5 and 8
/// a single one.
const FIGHT_SEED: u64 = 2947;

/// Seed of the losses and jitter of the mesh.
const MESH_SEED: u64 = 0x0006_0005;

/// Steps checked against a game played straight through: one minute of play.
const CHECKED_STEPS: usize = DRAWN_STEPS;

/// Steps each side simulates, so that the checked ones are confirmed.
const TARGET_STEPS: u32 = (CHECKED_STEPS + MAX_PREDICTION) as u32;

/// Real time after which a game is declared stuck.
const DEADLINE: Duration = Duration::from_secs(300);

/// Most tours allowed for the handshake: 5 round trips with each of the 7 peers, each of
/// `2 × (1 + 8 + 2)` tours at most on the slow link.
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

/// Inputs and checksums of every step the drawn inputs reach, from a game played straight
/// through: beyond any step a side simulates.
fn truth<G: MiniGame>(mut game: G, inputs: &[Vec<StepInput>]) -> (Vec<Vec<StepInput>>, Vec<u64>) {
    let expected = delayed(inputs, INPUT_DELAY);
    let sums = straight_sums(&mut game, &expected);
    (expected, sums)
}

/// Synchronizes and plays one group, then checks criterion 23 and prints the measures. The logs of
/// the sides, in the group returned, hold what `probe` read.
fn play_group<G: MiniGame + 'static>(
    game: G,
    setup: GameSetup,
    inputs: Vec<Vec<StepInput>>,
    probe: Option<fn(&dyn Any) -> Flags>,
) -> Group<G> {
    let players = inputs[0].len();
    let context = format!("{players} players, {setup:?}");
    let started = Instant::now();
    let (expected, sums) = truth(game.clone(), &inputs);
    let mut group = Group::new(
        game,
        players,
        inputs,
        LinkSettings {
            loss_percent: 0,
            ..LINK
        },
        MESH_SEED,
    );
    for side in &group.sides {
        side.log.borrow_mut().probe = probe;
    }
    let (first, last) = (GROUP_IDS[0], GROUP_IDS[players - 1]);
    let slow = |loss_percent| LinkSettings {
        loss_percent,
        ..SLOW_LINK
    };
    group
        .mesh
        .set_link_settings(last, first, Some(slow(0)))
        .unwrap();

    let sync_tours = group.synchronize(SYNC_TOURS);
    let at_sync = group.link_totals();
    let steps_at_sync = group.sides.iter().map(|side| side.step()).max().unwrap();
    group.mesh.set_defaults(LINK).unwrap();
    group
        .mesh
        .set_link_settings(last, first, Some(slow(SLOW_LINK.loss_percent)))
        .unwrap();
    group.play_until(TARGET_STEPS, DEADLINE);

    group.assert_confirmed(
        setup,
        GAME_SEED,
        (&expected, &sums),
        CHECKED_STEPS,
        &context,
    );
    for (slot, side) in group.sides.iter().enumerate() {
        assert!(
            common::duel::in_game(side.session.status()),
            "{context}: side {slot} is {:?}",
            side.session.status()
        );
        assert!(
            side.stats.rollbacks > 0,
            "{context}: side {slot} never rolled back"
        );
        assert!(side.stats.replayed >= side.stats.rollbacks);
        assert!(
            group.divergent_steps(slot, &sums) > 0,
            "{context}: side {slot} never had a wrong first pass, the test proves nothing"
        );
    }
    // Fenêtre pleine exigée sur l'ensemble des bouts, pas sur chacun : seul le bout au lien
    // entrant lent se bloque à coup sûr.
    let full_windows: usize = group.sides.iter().map(|side| side.stats.blocked).sum();
    assert!(full_windows > 0, "{context}: no prediction window was full");
    for id in &GROUP_IDS[..players] {
        let end = group.mesh.end_stats(*id).unwrap();
        assert_eq!(
            (end.misaddressed, end.too_large),
            (0, 0),
            "{context}: {id:?}"
        );
    }
    let totals = group.link_totals();
    let sent = totals.sent - at_sync.sent;
    let lost = totals.lost - at_sync.lost;
    assert!(
        lost * 100 >= sent * 5 / 2 && lost * 100 <= sent * 5 * 2,
        "{context}: {lost} lost out of {sent} sent in game"
    );

    // Mesures (critère 28, ordre de grandeur) : par seconde de jeu, depuis la synchronisation.
    let seconds = f64::from(TARGET_STEPS - steps_at_sync) / FPS as f64;
    let bytes = totals.sent_bytes - at_sync.sent_bytes;
    let per_end = players as f64 * seconds;
    let replayed: usize = group.sides.iter().map(|side| side.stats.replayed).sum();
    let rollbacks: usize = group.sides.iter().map(|side| side.stats.rollbacks).sum();
    let new_steps: usize = group.sides.iter().map(|side| side.stats.new_steps).sum();
    eprintln!(
        "{context}: synchronized in {sync_tours} tours, {} tours in all, {:?}, longest lead {} \
         steps; {rollbacks} rollbacks, {replayed} steps replayed for {new_steps} new steps \
         ({:.2} replayed per step), {full_windows} calls with a full window; \
         {:.0} messages and {:.0} bytes per second of game per end ({:.0} bytes per message), \
         {:.0} messages and {:.0} bytes per second in the whole mesh",
        group.mesh.tour(),
        started.elapsed(),
        group.max_lead,
        replayed as f64 / new_steps as f64,
        sent as f64 / per_end,
        bytes as f64 / per_end,
        bytes as f64 / sent as f64,
        sent as f64 / seconds,
        bytes as f64 / seconds,
    );
    for (slot, side) in group.sides.iter().enumerate() {
        eprintln!(
            "{context}: side {slot} {:?}, {} divergent steps",
            side.stats,
            group.divergent_steps(slot, &sums)
        );
    }
    group
}

fn play_sandbox(players: usize, arena: ArenaId) {
    play_group(
        Sandbox::new(players, GAME_SEED, arena),
        GameSetup::Sandbox { arena },
        drawn_inputs(DRAWN_SEED, players, TARGET_STEPS as usize + 1),
        None,
    );
}

/// Last Stand past the end of the round: `drawn_fight` finishes it well before `CHECKED_STEPS`.
/// The fight goes through all of `FIGHT_EVENTS`, and so do the rollbacks of the sides, each
/// event counted when a replayed step sees it again as in the confirmed game.
fn play_last_stand(players: usize) {
    let context = format!("Last Stand, {players} players");
    let new_game = || LastStand::new(players, GAME_SEED);
    let inputs = drawn_fight(FIGHT_SEED, new_game(), players, TARGET_STEPS as usize + 1);
    let received = delayed(&inputs, INPUT_DELAY);
    let group = play_group(
        new_game(),
        GameSetup::LastStand {
            arena: sb_sim::LastStandArenaId::Flat,
        },
        inputs,
        Some(last_stand_probe),
    );

    let mut through = [0; Event::ALL.len()];
    let events = fight_events(new_game(), &received[..CHECKED_STEPS], &context);
    assert!(
        events.iter().any(|step| step & Event::Over.mask() != 0),
        "{context}: the round is not over"
    );
    for side in &group.sides {
        let crossed = crossed(&side.log.borrow(), &events, &context);
        for (total, count) in through.iter_mut().zip(crossed.through) {
            *total += count;
        }
    }
    eprintln!(
        "{context}: rollbacks through each event: {}",
        named(&through)
    );
    for event in FIGHT_EVENTS {
        assert!(
            through[event as usize] > 0,
            "{context}: no rollback went through {event:?}"
        );
    }
}

// Critère 23 (bac à sable) : 3 joueurs, dans l'arène.
#[test]
fn three_players_in_the_arena() {
    play_sandbox(3, ArenaId::TestArena);
}

// Critère 23 (bac à sable) : 5 joueurs, sur la piste.
#[test]
fn five_players_on_the_track() {
    play_sandbox(5, ArenaId::TestTrack);
}

// Critère 23 (bac à sable) : 8 joueurs, dans l'arène.
#[test]
fn eight_players_in_the_arena() {
    play_sandbox(8, ArenaId::TestArena);
}

// Critère 23 (Last Stand) : 3, 5 et 8 joueurs. Ce que chaque combat et ses rollbacks traversent
// (coups, charges, parades, touches, éliminations) est vérifié par `play_last_stand`.
#[test]
fn three_players_at_the_last_stand() {
    play_last_stand(3);
}

#[test]
fn five_players_at_the_last_stand() {
    play_last_stand(5);
}

#[test]
fn eight_players_at_the_last_stand() {
    play_last_stand(8);
}
