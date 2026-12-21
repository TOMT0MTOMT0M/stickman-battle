//! Mesures du lag à 8 joueurs (spec 006, critères 24 et 28 ; tâche 23), sur **Last Stand** avec les
//! règles finales, et sur le bac à sable, mesuré avant lui et gardé pour comparer.
//!
//! Last Stand joue les 3 600 premiers pas d'une manche du pilote (`common/last_stand.rs`). Ce
//! pilote change ses touches plus souvent qu'un joueur, et les éliminés continuent d'appuyer : la
//! part de prédictions fausses, donc de pas rejoués, est plutôt majorée.
//!
//! Trois profils de réseau sur le maillage en mémoire (`MemoryMesh`), le même sur les 56 liens
//! dirigés une fois les 8 bouts synchronisés. Le retard est compté en tours : un tour est un
//! appel de chaque session, soit une image de 16,7 ms ; tout message prend déjà un tour (le tour
//! de base), `delay_tours` s'y ajoute :
//!
//! - « bon » : 1 tour de plus (33 ms à sens unique), gigue de 0 à 1 tour, perte de 1 % ;
//! - « moyen » : 3 tours (67 ms), gigue 2, perte 2 % ;
//! - « mauvais » : 6 tours (117 ms), gigue 3, perte 5 %.
//!
//! Réglages de l'ADR 0010 (délai d'entrée de 2 images, 8 images de prédiction), 3 600 pas
//! (une minute de jeu), conduite de `common/group.rs`. La poignée de main se
//! fait avec le retard et la gigue du profil, sans perte (comme `group_session.rs` : pendant la
//! poignée de main, une demande perdue n'est relancée qu'après 200 ms d'horloge réelle).
//!
//! Vérifié pour chaque profil : aucune erreur ni désynchronisation (`Side::play` s'arrête sur
//! toute erreur), et les pas confirmés des 8 bouts sont ceux d'une partie jouée d'une traite,
//! identiques entre eux, sommes comprises (`Group::assert_confirmed_steps`).
//!
//! Affiché pour chaque profil, sur une ligne qui commence par `group-measures:` (visible avec
//! `cargo test -p sb_net --test group_measures -- --nocapture`), depuis la synchronisation, lu
//! dans les compteurs de chaque session (`Session::counters`) : part des appels sans nouveau pas
//! (fenêtre pleine), pas rejoués par seconde de jeu, rollbacks, profondeur maximale de rollback,
//! débit moyen envoyé par session en octets par seconde de jeu, plus longue attente (en appels ;
//! en millisecondes d'horloge réelle, pour information seulement).
//!
//! Limites (H, critère 24) : fenêtre pleine sur 1 % des appels au plus (« bon ») et 5 % au plus
//! (« moyen »), sur chaque bout ; « mauvais » : mesuré, sans limite. Débit (critère 28) : sous
//! 64 Kio/s envoyés par session, affirmé sur « bon » et « moyen » (« mauvais » : affiché).
//!
//! Les limites portent sur des comptes (appels, pas, octets), jamais sur l'horloge réelle.
//! Graine et tours sont fixés, mais GGRS cadence une partie de ses messages (maintien, rapports
//! de qualité, relances après 200 ms) sur l'horloge réelle : la suite des envois, donc celle des
//! pertes tirées, peut changer un peu d'une exécution à l'autre, et les chiffres avec elle.
//!
//! Attente et horloge réelle : quand toutes les fenêtres sont pleines et que rien n'est en route
//! (des pertes au mauvais moment), seule la relance de GGRS après 200 ms d'horloge réelle débloque
//! la partie. `Group::play_until` dort alors une image par tour : l'attente compte une douzaine
//! d'appels, comme en jeu. Jusqu'au 21 décembre 2026 il dormait 1 ms, et la même attente comptait
//! environ 200 appels : la part de fenêtre pleine était surestimée (« mauvais » : 17 % au lieu de
//! 14 %) et un seul blocage aurait suffi à faire passer « moyen » au-dessus de sa limite.
//!
//! `last_stand_paced_at_60_frames_per_second` contrôle ce conducteur : il joue les trois profils au
//! rythme réel, un tour toutes les 1/60 s. Il dure plus d'une minute : ignoré par défaut, à lancer à
//! la main avec `cargo test --release -p sb_net --test group_measures -- --ignored --nocapture`.

mod common;

use common::group::Group;
use common::last_stand::whole_round;
use common::sync::{delayed, straight_sums};
use common::{DRAWN_SEED, DRAWN_STEPS, drawn_inputs};
use sb_net::transport::memory::LinkSettings;
use sb_net::{FPS, INPUT_DELAY, MAX_PREDICTION, SessionCounters};
use sb_replay::GameSetup;
use sb_sim::{ArenaId, LastStand, MAX_PLAYERS, MiniGame, Sandbox, StepInput};
use std::time::{Duration, Instant};

/// Seeds of Last Stand and of its pilot: a round longer than the steps measured.
const LAST_STAND_SEED: u64 = 0x5eed_0621;
const PILOT_SEED: u64 = 8;

/// Seed of the sandbox.
const SANDBOX_SEED: u64 = 0x5eed_0023;

/// Arena of the sandbox measured.
const ARENA: ArenaId = ArenaId::TestArena;

/// Players of the measure: a full group.
const PLAYERS: usize = MAX_PLAYERS;

/// Steps checked against a game played straight through: one minute of play.
const CHECKED_STEPS: usize = DRAWN_STEPS;

/// Steps each side simulates, so that the checked ones are confirmed.
const TARGET_STEPS: u32 = (CHECKED_STEPS + MAX_PREDICTION) as u32;

/// Real time after which a game is declared stuck: a guard, not a measure.
const DEADLINE: Duration = Duration::from_secs(300);

/// Most tours allowed for the handshake: 5 round trips with each of the 7 peers, each of
/// `2 × (1 + 6 + 3)` tours at most on the bad profile.
const SYNC_TOURS: usize = 400;

/// Highest mean rate sent by one session, in bytes per second of game (H, criterion 28).
const MAX_SENT_BYTES_PER_SECOND: u64 = 64 * 1024;

/// A network profile of criterion 24, on every directed link once synchronized.
struct Profile {
    name: &'static str,
    link: LinkSettings,
    /// Seed of the losses and jitter of the mesh.
    mesh_seed: u64,
    /// Highest share of calls in game without a new step (full window), in percent, on each
    /// side; `None`: measured without a limit.
    max_blocked_percent: Option<u64>,
}

const GOOD: Profile = Profile {
    name: "good",
    link: LinkSettings {
        delay_tours: 1,
        jitter_tours: 1,
        loss_percent: 1,
    },
    mesh_seed: 0x0006_0023_0001,
    max_blocked_percent: Some(1),
};

const MEDIUM: Profile = Profile {
    name: "medium",
    link: LinkSettings {
        delay_tours: 3,
        jitter_tours: 2,
        loss_percent: 2,
    },
    mesh_seed: 0x0006_0023_0002,
    max_blocked_percent: Some(5),
};

const BAD: Profile = Profile {
    name: "bad",
    link: LinkSettings {
        delay_tours: 6,
        jitter_tours: 3,
        loss_percent: 5,
    },
    mesh_seed: 0x0006_0023_0003,
    max_blocked_percent: None,
};

/// What one session did between the synchronization and the end of the game.
#[derive(Debug)]
struct SideMeasure {
    new_steps: u64,
    blocked_calls: u64,
    replayed_steps: u64,
    rollbacks: u64,
    deepest_rollback: u64,
    longest_wait_calls: u64,
    longest_wait: Duration,
    sent_bytes: u64,
    interruptions: u64,
}

fn sent_bytes(counters: &SessionCounters) -> u64 {
    counters.peers.iter().map(|peer| peer.sent_bytes).sum()
}

impl SideMeasure {
    /// Counters at the end minus those at the synchronization. The deepest rollback and the
    /// longest wait are over the whole session: nothing is replayed nor blocked before it.
    fn between(start: &SessionCounters, end: &SessionCounters) -> Self {
        SideMeasure {
            new_steps: end.new_steps - start.new_steps,
            blocked_calls: end.blocked_calls - start.blocked_calls,
            replayed_steps: end.replayed_steps - start.replayed_steps,
            rollbacks: end.rollbacks - start.rollbacks,
            deepest_rollback: end.deepest_rollback,
            longest_wait_calls: end.longest_wait_calls,
            longest_wait: end.longest_wait,
            sent_bytes: sent_bytes(end) - sent_bytes(start),
            interruptions: end.peers.iter().map(|peer| peer.interruptions).sum(),
        }
    }

    /// Calls in game: each simulated a new step or found the window full.
    fn calls(&self) -> u64 {
        self.new_steps + self.blocked_calls
    }

    /// Mean rate sent, in bytes per second of game (`FPS` new steps make one second).
    fn sent_per_second(&self) -> u64 {
        self.sent_bytes * FPS as u64 / self.new_steps.max(1)
    }

    /// Steps replayed per second of game.
    fn replayed_per_second(&self) -> u64 {
        self.replayed_steps * FPS as u64 / self.new_steps.max(1)
    }
}

/// `part / whole` in percent, with two decimals, without floating point.
fn percent(part: u64, whole: u64) -> String {
    let hundredths = part * 10_000 / whole.max(1);
    format!("{}.{:02} %", hundredths / 100, hundredths % 100)
}

/// How the tours follow one another.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pace {
    /// As fast as the machine allows, but for the waits on the resend timer of GGRS.
    Free,
    /// One tour every 1/60 s of real time, as in the game.
    Real,
}

/// Plays the group until every side has simulated `TARGET_STEPS` steps, one tour every 1/60 s.
/// Returns the tours that started more than a frame late, on a machine busy with something else.
fn play_paced<G: MiniGame + 'static>(group: &mut Group<G>) -> u32 {
    let frame = Duration::from_secs(1) / u32::try_from(FPS).unwrap();
    let start = Instant::now();
    let (mut tour, mut late) = (0, 0);
    while group.sides.iter().any(|side| side.step() < TARGET_STEPS) {
        let due = frame * tour;
        match due.checked_sub(start.elapsed()) {
            Some(early) => std::thread::sleep(early),
            None => late += u32::from(start.elapsed() > due + frame),
        }
        group.tour(TARGET_STEPS);
        tour += 1;
        assert!(start.elapsed() < DEADLINE, "stuck after {tour} tours");
    }
    late
}

/// 8 sandboxes on `profile`, with drawn inputs.
fn measure_sandbox(profile: &Profile) {
    let inputs = drawn_inputs(DRAWN_SEED, PLAYERS, TARGET_STEPS as usize + 1);
    let setup = GameSetup::Sandbox { arena: ARENA };
    let game = Sandbox::new(PLAYERS, SANDBOX_SEED, ARENA);
    measure(
        game,
        ("sandbox", setup, SANDBOX_SEED),
        inputs,
        profile,
        Pace::Free,
    );
}

/// 8 players of Last Stand on `profile`, on the first steps of a round of the pilot.
fn measure_last_stand(profile: &Profile, pace: Pace) {
    let mut inputs = whole_round(PLAYERS, LAST_STAND_SEED, PILOT_SEED, 0).inputs;
    assert!(
        inputs.len() > TARGET_STEPS as usize,
        "the round is too short"
    );
    inputs.truncate(TARGET_STEPS as usize + 1);
    let game = LastStand::new(PLAYERS, LAST_STAND_SEED);
    let name = match pace {
        Pace::Free => "Last Stand",
        Pace::Real => "Last Stand at 60 frames per second",
    };
    let setup = (name, GameSetup::LastStand, LAST_STAND_SEED);
    measure(game, setup, inputs, profile, pace);
}

/// Plays a group of 8 on `profile`, checks the confirmed steps, prints the measures and holds the
/// limits.
fn measure<G: MiniGame + 'static>(
    new_game: G,
    (name, setup, seed): (&str, GameSetup, u64),
    inputs: Vec<Vec<StepInput>>,
    profile: &Profile,
    pace: Pace,
) {
    let context = format!("{name}, {PLAYERS} players, {}", profile.name);
    let expected = delayed(&inputs, INPUT_DELAY);
    let sums = straight_sums(&mut new_game.clone(), &expected);
    let mut group = Group::new(
        new_game,
        PLAYERS,
        inputs,
        LinkSettings {
            loss_percent: 0,
            ..profile.link
        },
        profile.mesh_seed,
    );

    let sync_tours = group.synchronize(SYNC_TOURS);
    let at_sync: Vec<SessionCounters> = group
        .sides
        .iter()
        .map(|side| side.session.counters())
        .collect();
    group.mesh.set_defaults(profile.link).unwrap();
    match pace {
        Pace::Free => group.play_until(TARGET_STEPS, DEADLINE),
        Pace::Real => {
            let late = play_paced(&mut group);
            println!("group-measures: {context}: {late} tours more than a frame late");
        }
    }

    let common =
        group.assert_confirmed_steps(setup, seed, (&expected, &sums), CHECKED_STEPS, &context);
    let measures: Vec<SideMeasure> = group
        .sides
        .iter()
        .zip(&at_sync)
        .enumerate()
        .map(|(slot, (side, start))| {
            assert!(
                common::duel::in_game(side.session.status()),
                "{context}: side {slot} is {:?}",
                side.session.status()
            );
            let end = side.session.counters();
            assert_eq!(end.unknown_received, 0, "{context}: side {slot}");
            SideMeasure::between(start, &end)
        })
        .collect();

    let all = |field: fn(&SideMeasure) -> u64| measures.iter().map(field).sum::<u64>();
    let worst = |field: fn(&SideMeasure) -> u64| measures.iter().map(field).max().unwrap();
    let (calls, blocked) = (all(SideMeasure::calls), all(|m| m.blocked_calls));
    let worst_blocked = measures
        .iter()
        .map(|m| (m.blocked_calls, m.calls()))
        .max_by_key(|&(blocked, calls)| blocked * 1_000_000 / calls.max(1))
        .unwrap();
    let totals = group.link_totals();
    // Le profil a bien agi : des messages perdus et des rollbacks (comptes, pas des durées).
    assert!(totals.lost > 0, "{context}: no message lost");
    assert!(all(|m| m.rollbacks) > 0, "{context}: no rollback");
    println!(
        "group-measures: {context}: synchronized in {sync_tours} tours, {} tours in all, \
         {common} steps confirmed in common; full window on {} of the calls in game ({blocked} \
         of {calls}), worst side {} ({} of {}); {} steps replayed per second of game per side \
         (worst side {}); {} rollbacks in all (worst side {}), deepest rollback {} steps; \
         sent {} bytes per second of game per session on average (worst session {}); longest \
         wait {} calls (real time {} ms, for information only); {} interruptions; mesh: {} \
         messages sent, {} lost",
        group.mesh.tour(),
        percent(blocked, calls),
        percent(worst_blocked.0, worst_blocked.1),
        worst_blocked.0,
        worst_blocked.1,
        all(SideMeasure::replayed_per_second) / PLAYERS as u64,
        worst(SideMeasure::replayed_per_second),
        all(|m| m.rollbacks),
        worst(|m| m.rollbacks),
        worst(|m| m.deepest_rollback),
        all(SideMeasure::sent_per_second) / PLAYERS as u64,
        worst(SideMeasure::sent_per_second),
        worst(|m| m.longest_wait_calls),
        measures
            .iter()
            .map(|m| m.longest_wait)
            .max()
            .unwrap()
            .as_millis(),
        all(|m| m.interruptions),
        totals.sent,
        totals.lost,
    );
    for (slot, m) in measures.iter().enumerate() {
        println!("group-measures: {context}: side {slot} {m:?}");
    }

    // Limites (H) : sur des comptes, jamais sur l'horloge réelle.
    for (slot, m) in measures.iter().enumerate() {
        if let Some(max) = profile.max_blocked_percent {
            assert!(
                m.blocked_calls * 100 <= m.calls() * max,
                "{context}: side {slot}, full window on {} of the calls ({} of {}), limit {max} %",
                percent(m.blocked_calls, m.calls()),
                m.blocked_calls,
                m.calls()
            );
        }
        // Débit : affirmé sur « bon » et « moyen » seulement. Sur « mauvais », il n'est qu'à 10 %
        // sous la limite et une part du trafic (maintien, rapports, relances de GGRS) suit
        // l'horloge réelle : une machine lente pourrait le faire passer au-dessus. Mesuré et
        // affiché, sans limite.
        if profile.max_blocked_percent.is_some() {
            assert!(
                m.sent_per_second() < MAX_SENT_BYTES_PER_SECOND,
                "{context}: side {slot} sent {} bytes per second of game, limit {MAX_SENT_BYTES_PER_SECOND}",
                m.sent_per_second()
            );
        }
    }
}

// Critères 24 et 28, profil « bon », sur Last Stand.
#[test]
fn last_stand_eight_players_on_a_good_network() {
    measure_last_stand(&GOOD, Pace::Free);
}

// Critères 24 et 28, profil « moyen », sur Last Stand.
#[test]
fn last_stand_eight_players_on_a_medium_network() {
    measure_last_stand(&MEDIUM, Pace::Free);
}

// Critère 24, profil « mauvais », sur Last Stand : mesuré, sans limite (ni fenêtre pleine, ni
// débit).
#[test]
fn last_stand_eight_players_on_a_bad_network() {
    measure_last_stand(&BAD, Pace::Free);
}

// Critères 24 et 28 au rythme réel, les trois profils en même temps : mêmes limites.
#[test]
#[ignore = "one minute of real time: to run by hand for the measures (module doc)"]
fn last_stand_paced_at_60_frames_per_second() {
    std::thread::scope(|scope| {
        for profile in [&GOOD, &MEDIUM, &BAD] {
            scope.spawn(|| measure_last_stand(profile, Pace::Real));
        }
    });
}

// Critère 24, profil « bon », sur le bac à sable.
#[test]
fn sandbox_eight_players_on_a_good_network() {
    measure_sandbox(&GOOD);
}

// Critère 24, profil « moyen », sur le bac à sable.
#[test]
fn sandbox_eight_players_on_a_medium_network() {
    measure_sandbox(&MEDIUM);
}

// Critère 24, profil « mauvais », sur le bac à sable : mesuré, sans limite (ni fenêtre pleine, ni
// débit).
#[test]
fn sandbox_eight_players_on_a_bad_network() {
    measure_sandbox(&BAD);
}
