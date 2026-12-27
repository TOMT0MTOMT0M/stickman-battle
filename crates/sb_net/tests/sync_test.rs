//! Test de synchronisation GGRS sur le kit de mouvement (spec 002, critères 8, 10 et 11) : le
//! test principal du jalon 2. Une `SyncTestSession` de `ggrs` 0.13.0 revient en arrière à
//! chaque image, rejoue, et compare les sommes : elle voit tout état mal sauvegardé ou mal
//! rechargé, et tout calcul qui dépend d'autre chose que l'état et les entrées.
//!
//! - Critère 8 : les 16 combinaisons (arène et piste, 2 et 8 joueurs, `check_distance` de 2 et
//!   de 7, délai d'entrée de 0 et de 2 images) passent sans erreur, sur 3 600 pas d'entrées
//!   tirées. Le test compte aussi les chargements, les rejeux et les sommes sauvegardées : il ne
//!   passe pas à vide.
//! - Critère 10 : au premier passage de chaque image, la somme est celle d'une partie jouée
//!   d'une traite avec les entrées reçues. Sans délai, ce sont les entrées données ; avec un
//!   délai de 2 images, les deux premiers pas reçoivent l'entrée vide (cas limite de la spec).
//! - Last Stand (spec 006, tâche 20) : le même test à 2, 3, 5 et 8 joueurs, sur des entrées qui
//!   passent par les trois coups, la charge, la parade, les touches et les éliminations.
//! - Critère 11 : deux jeux fautifs, qui enveloppent le bac à sable, font échouer la session
//!   avec `MismatchedChecksum` ; la même enveloppe sans la faute passe.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use common::last_stand::fight_events;
use common::sync::{
    SyncFailure, SyncSettings, assert_not_idle, delayed, run_sync_test, straight_sums,
};
use common::{DRAWN_SEED, DRAWN_STEPS, drawn_fight, drawn_inputs};
use ggrs::GgrsError;
use sb_sim::{
    ArenaId, Button, ContenderAction, Horizontal, LastStand, MAX_PLAYERS, MiniGame, Sandbox,
    StepInput,
};

const GAME_SEED: u64 = 0x5eed_0003;

/// Seed of the drawn fight of Last Stand for each number of players. Not `DRAWN_SEED` since the
/// parry window of 14 steps (`SIM_VERSION` 11): its fight of 8 players had no downward strike any
/// more. That of seed 2562 has none with 3 players, and a single one with 2 and 5.
fn fight_seed(players: usize) -> u64 {
    match players {
        2 => 1204,
        3 => 111,
        5 => 47,
        MAX_PLAYERS => 2562,
        _ => panic!("no fight chosen for {players} players"),
    }
}

const CHECK_DISTANCES: [usize; 2] = [2, 7];

const INPUT_DELAYS: [usize; 2] = [0, 2];

/// Critères 8 et 10 pour une arène et un nombre de joueurs, sur les quatre réglages de la
/// session.
fn sync_test_passes_with<G>(new_game: impl Fn() -> G, name: &str, inputs: &[Vec<StepInput>])
where
    G: MiniGame + PartialEq + std::fmt::Debug + 'static,
{
    let players = inputs[0].len();
    for check_distance in CHECK_DISTANCES {
        for input_delay in INPUT_DELAYS {
            let settings = SyncSettings {
                players,
                check_distance,
                input_delay,
            };
            let context = format!("{name}, {settings:?}");
            let mut game = new_game();
            let run = run_sync_test(&mut game, settings, inputs)
                .unwrap_or_else(|failure| panic!("{context}: {failure:?}"));
            assert_eq!(game.step() as usize, DRAWN_STEPS, "{context}");
            assert_not_idle(&run, settings, DRAWN_STEPS, &context);

            // Inputs received at the first pass: those given, delayed by `input_delay`. The
            // empty first steps are also checked on their own, with a key held from the first
            // step, by `with_an_input_delay_of_2_the_first_two_steps_get_the_empty_input`.
            let received = delayed(inputs, input_delay);
            assert!(run.inputs == received, "{context}: inputs received");

            // Critère 10 : same checksums, step by step, as a game played straight through.
            let mut reference = new_game();
            let reference_sums = straight_sums(&mut reference, &received);
            let first_wrong = run
                .sums
                .iter()
                .zip(&reference_sums)
                .position(|(a, b)| a != b);
            assert_eq!(first_wrong, None, "{context}: first step with another sum");
            assert_eq!(run.sums.len(), DRAWN_STEPS, "{context}");
            assert_eq!(game, reference, "{context}");
        }
    }
}

fn sync_test_passes(arena: ArenaId, players: usize) {
    sync_test_passes_with(
        || Sandbox::new(players, GAME_SEED, arena),
        &format!("{arena:?}"),
        &drawn_inputs(DRAWN_SEED, players, DRAWN_STEPS),
    );
}

// Last Stand, de la première à la dernière élimination et au-delà. À chaque effectif et avec chaque
// délai d'entrée, le combat traverse tous les `FIGHT_EVENTS`.
#[test]
fn sync_test_passes_at_the_last_stand() {
    for players in [2, 3, 5, MAX_PLAYERS] {
        let inputs = drawn_fight(
            fight_seed(players),
            LastStand::new(players, GAME_SEED),
            players,
            DRAWN_STEPS,
        );
        for input_delay in INPUT_DELAYS {
            fight_events(
                LastStand::new(players, GAME_SEED),
                &delayed(&inputs, input_delay),
                &format!("Last Stand, {players} players, input delay {input_delay}"),
            );
        }
        sync_test_passes_with(|| LastStand::new(players, GAME_SEED), "Last Stand", &inputs);
    }
}

// Les entrées tirées passent bien par tout le jeu : sinon une faute de sauvegarde d'un coup ou
// d'une parade ne serait pas vue.
#[test]
fn the_drawn_fight_reaches_the_whole_last_stand() {
    let inputs = drawn_fight(
        fight_seed(MAX_PLAYERS),
        LastStand::new(MAX_PLAYERS, GAME_SEED),
        MAX_PLAYERS,
        DRAWN_STEPS,
    );
    for input_delay in INPUT_DELAYS {
        let mut game = LastStand::new(MAX_PLAYERS, GAME_SEED);
        let mut strikes = std::collections::BTreeSet::new();
        let (mut charged, mut parried, mut missed, mut hit) = (0, 0, 0, 0);
        for step_inputs in &delayed(&inputs, input_delay) {
            game.advance(step_inputs);
            for slot in 0..MAX_PLAYERS {
                let view = game.contender_view(slot);
                match view.action {
                    ContenderAction::Active => drop(strikes.insert(view.strike as u8)),
                    ContenderAction::Charging => charged += 1,
                    ContenderAction::ParryMissed => missed += 1,
                    _ => {}
                }
                parried += u32::from(view.parried_at == game.step());
                hit += u32::from(view.hit_at == game.step());
            }
        }
        assert_eq!(strikes.len(), 3, "the three strikes");
        assert!(
            charged > 0 && parried > 0 && missed > 0 && hit > 0,
            "steps of charge {charged} and of missed parry {missed}, {parried} parries, {hit} hits"
        );
        let round = game.round_view();
        assert!(
            (600..DRAWN_STEPS as u32).contains(&round.over_at),
            "a whole round, and what follows: {round:?}"
        );
    }
}

#[test]
fn sync_test_passes_in_the_test_arena_with_2_players() {
    sync_test_passes(ArenaId::TestArena, 2);
}

#[test]
fn sync_test_passes_in_the_test_arena_with_8_players() {
    sync_test_passes(ArenaId::TestArena, MAX_PLAYERS);
}

#[test]
fn sync_test_passes_on_the_test_track_with_2_players() {
    sync_test_passes(ArenaId::TestTrack, 2);
}

#[test]
fn sync_test_passes_on_the_test_track_with_8_players() {
    sync_test_passes(ArenaId::TestTrack, MAX_PLAYERS);
}

// Le délai de 2 images décale vraiment les entrées tirées : sinon le test des entrées reçues
// ne prouverait rien.
#[test]
fn the_input_delay_shifts_the_drawn_inputs() {
    for players in [2, MAX_PLAYERS] {
        let inputs = drawn_inputs(DRAWN_SEED, players, DRAWN_STEPS);
        assert_ne!(delayed(&inputs, 2), inputs);
        assert_eq!(delayed(&inputs, 2)[2..], inputs[..DRAWN_STEPS - 2]);
    }
}

// Cas limite de la spec : avec un délai de 2 images, les deux premiers pas reçoivent l'entrée
// vide. Ici, chaque joueur tient une touche dès le
// premier pas, pour que le décalage se voie.
#[test]
fn with_an_input_delay_of_2_the_first_two_steps_get_the_empty_input() {
    let mut held = StepInput::default();
    held.direction.horizontal = Horizontal::Right;
    held.jump = Button {
        pressed: true,
        held: true,
    };
    for players in [2, MAX_PLAYERS] {
        let inputs = vec![vec![held; players]; 120];
        for check_distance in CHECK_DISTANCES {
            let settings = SyncSettings {
                players,
                check_distance,
                input_delay: 2,
            };
            let mut game = Sandbox::new(players, GAME_SEED, ArenaId::TestArena);
            let run = run_sync_test(&mut game, settings, &inputs)
                .unwrap_or_else(|failure| panic!("{settings:?}: {failure:?}"));
            let empty = vec![StepInput::default(); players];
            assert_eq!(run.inputs[..2], [empty.clone(), empty], "{settings:?}");
            assert_eq!(run.inputs[2..], inputs[..118], "{settings:?}");
            let mut reference = Sandbox::new(players, GAME_SEED, ArenaId::TestArena);
            let reference_sums = straight_sums(&mut reference, &delayed(&inputs, 2));
            assert_eq!(run.sums, reference_sums, "{settings:?}");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 11 : le test mord.

/// The sandbox and a counter of the steps it played, mixed into the checksum. `Kept` lives in
/// the state; `Hidden` lives behind a shared pointer, so a clone shares it and a load does not
/// put it back: the fault of a counter kept outside the saved state.
#[derive(Clone)]
struct CountedSandbox {
    sandbox: Sandbox,
    counter: Counter,
}

#[derive(Clone)]
enum Counter {
    Kept(u64),
    Hidden(Arc<AtomicU64>),
}

impl CountedSandbox {
    fn new(players: usize, hidden: bool) -> Self {
        CountedSandbox {
            sandbox: Sandbox::new(players, GAME_SEED, ArenaId::TestArena),
            counter: if hidden {
                Counter::Hidden(Arc::new(AtomicU64::new(0)))
            } else {
                Counter::Kept(0)
            },
        }
    }

    fn count(&self) -> u64 {
        match &self.counter {
            Counter::Kept(count) => *count,
            Counter::Hidden(count) => count.load(Ordering::Relaxed),
        }
    }
}

impl MiniGame for CountedSandbox {
    fn advance(&mut self, inputs: &[StepInput]) {
        self.sandbox.advance(inputs);
        match &mut self.counter {
            Counter::Kept(count) => *count += 1,
            Counter::Hidden(count) => {
                count.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    fn step(&self) -> u32 {
        self.sandbox.step()
    }

    fn checksum(&self) -> u64 {
        mix(self.sandbox.checksum(), self.count())
    }

    fn ranking(&self) -> Vec<u8> {
        self.sandbox.ranking()
    }
}

/// The sandbox and a score that grows at every step, mixed into the checksum. When `forgets`,
/// `Clone` leaves the score out (it starts again from 0): the fault of a clone that forgets a
/// field.
struct ScoredSandbox {
    sandbox: Sandbox,
    score: u64,
    forgets: bool,
}

impl Clone for ScoredSandbox {
    fn clone(&self) -> Self {
        ScoredSandbox {
            sandbox: self.sandbox.clone(),
            score: if self.forgets { 0 } else { self.score },
            forgets: self.forgets,
        }
    }
}

impl ScoredSandbox {
    fn new(players: usize, forgets: bool) -> Self {
        ScoredSandbox {
            sandbox: Sandbox::new(players, GAME_SEED, ArenaId::TestArena),
            score: 0,
            forgets,
        }
    }
}

impl MiniGame for ScoredSandbox {
    fn advance(&mut self, inputs: &[StepInput]) {
        self.sandbox.advance(inputs);
        self.score += 3;
    }

    fn step(&self) -> u32 {
        self.sandbox.step()
    }

    fn checksum(&self) -> u64 {
        mix(self.sandbox.checksum(), self.score)
    }

    fn ranking(&self) -> Vec<u8> {
        self.sandbox.ranking()
    }
}

/// Mixes an extra value into a checksum: any change of `value` changes the result.
fn mix(sum: u64, value: u64) -> u64 {
    sum ^ value.wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

/// Steps of the runs of criterion 11: the faults show at the first comparison, the clean
/// wrappers must pass far beyond it.
const FAULT_STEPS: usize = 600;

/// Settings of the runs of criterion 11.
fn fault_settings(check_distance: usize) -> SyncSettings {
    SyncSettings {
        players: 2,
        check_distance,
        input_delay: 0,
    }
}

/// The mismatch GGRS must report for a fault present from the first step. The first rollback,
/// at frame `d + 1`, reloads frame 1 and saves frames 2 to `d` again; their checksums are
/// compared to the first ones at the next frame, `d + 2`. Frame `d + 1` is saved for the first
/// time after that rollback: its first checksum already includes the fault.
fn expected_mismatch(check_distance: usize) -> SyncFailure {
    let distance = i32::try_from(check_distance).unwrap();
    SyncFailure::Session {
        step: check_distance + 2,
        error: GgrsError::MismatchedChecksum {
            current_frame: distance + 2,
            mismatched_frames: (2..=distance).collect(),
        },
    }
}

#[test]
fn a_counter_outside_the_saved_state_fails_the_sync_test() {
    let inputs = drawn_inputs(DRAWN_SEED, 2, FAULT_STEPS);
    for check_distance in CHECK_DISTANCES {
        let mut game = CountedSandbox::new(2, true);
        let failure = run_sync_test(&mut game, fault_settings(check_distance), &inputs);
        assert_eq!(
            failure,
            Err(expected_mismatch(check_distance)),
            "check distance {check_distance}"
        );
    }
}

#[test]
fn a_clone_that_forgets_a_field_fails_the_sync_test() {
    let inputs = drawn_inputs(DRAWN_SEED, 2, FAULT_STEPS);
    for check_distance in CHECK_DISTANCES {
        let mut game = ScoredSandbox::new(2, true);
        let failure = run_sync_test(&mut game, fault_settings(check_distance), &inputs);
        assert_eq!(
            failure,
            Err(expected_mismatch(check_distance)),
            "check distance {check_distance}"
        );
    }
}

// Contre-épreuve : les mêmes enveloppes, sans la faute, passent. Sinon l'échec viendrait de
// l'enveloppe et ne prouverait rien.
#[test]
fn the_same_wrappers_without_the_fault_pass_the_sync_test() {
    let inputs = drawn_inputs(DRAWN_SEED, 2, FAULT_STEPS);
    let mut reference = Sandbox::new(2, GAME_SEED, ArenaId::TestArena);
    let sandbox_sums = straight_sums(&mut reference, &inputs);
    for check_distance in CHECK_DISTANCES {
        let settings = fault_settings(check_distance);

        let mut counted = CountedSandbox::new(2, false);
        let run = run_sync_test(&mut counted, settings, &inputs);
        let run = run.unwrap_or_else(|failure| panic!("kept counter: {failure:?}"));
        assert_eq!(counted.count(), FAULT_STEPS as u64);
        assert_eq!(counted.sandbox, reference);
        assert_eq!(run.missing_checksums, 0);
        assert!(run.loads > 0 && run.resimulated > 0);
        assert_eq!(run.sums.len(), FAULT_STEPS);
        for (step, (&sum, &sandbox_sum)) in run.sums.iter().zip(&sandbox_sums).enumerate() {
            assert_eq!(
                sum,
                mix(sandbox_sum, step as u64 + 1),
                "kept counter, step {step}"
            );
        }

        let mut scored = ScoredSandbox::new(2, false);
        let run = run_sync_test(&mut scored, settings, &inputs);
        let run = run.unwrap_or_else(|failure| panic!("full clone: {failure:?}"));
        assert_eq!(scored.score, 3 * FAULT_STEPS as u64);
        assert_eq!(scored.sandbox, reference);
        assert!(run.loads > 0 && run.resimulated > 0);
    }
}

// Les entrées tirées font-elles passer la session par le kit ? Une faute de sauvegarde propre
// à un état jamais atteint passerait sans être vue : le test compte donc les poses de la
// partie de référence, pour chaque arène et chaque nombre de joueurs du critère 8 : les onze
// poses dans l'arène, les huit premières sur la piste. Les fenêtres en images (coyote time,
// buffer, bunnyhop) ne sont pas comptées ici : les entrées de référence du critère 9 (tâche 7),
// qui utilisent tout le kit, les font passer par le même test.

/// Poses, by number (ADR 0006), seen by any player in a game played straight through.
fn poses_reached(arena: ArenaId, players: usize) -> std::collections::BTreeSet<u8> {
    let inputs = drawn_inputs(DRAWN_SEED, players, DRAWN_STEPS);
    let mut game = Sandbox::new(players, GAME_SEED, arena);
    let mut poses = std::collections::BTreeSet::new();
    for step_inputs in &inputs {
        game.advance(step_inputs);
        for slot in 0..players {
            poses.insert(game.view(slot).pose as u8);
        }
    }
    poses
}

#[test]
fn the_drawn_inputs_reach_the_poses_of_the_kit() {
    for arena in [ArenaId::TestArena, ArenaId::TestTrack] {
        for players in [2, MAX_PLAYERS] {
            // The track has no wall and no ceiling: poses 8 to 10 only exist in the arena.
            let expected: Vec<u8> = match arena {
                ArenaId::TestArena => (0..=10).collect(),
                ArenaId::TestTrack => (0..=7).collect(),
                ArenaId::Sabre | ArenaId::LastStand => {
                    unreachable!("only the two test arenas are drawn here")
                }
            };
            let reached: Vec<u8> = poses_reached(arena, players).into_iter().collect();
            assert_eq!(reached, expected, "{arena:?}, {players} players");
        }
    }
}
