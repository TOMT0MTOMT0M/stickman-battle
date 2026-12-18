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
//! - Critère 11 : deux jeux fautifs, qui enveloppent le bac à sable, font échouer la session
//!   avec `MismatchedChecksum` ; la même enveloppe sans la faute passe.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use common::sync::{SyncFailure, SyncRun, SyncSettings, delayed, run_sync_test, straight_sums};
use common::{DRAWN_SEED, DRAWN_STEPS, drawn_inputs};
use ggrs::GgrsError;
use sb_sim::{ArenaId, Button, Horizontal, MAX_PLAYERS, MiniGame, Sandbox, StepInput};

const GAME_SEED: u64 = 0x5eed_0003;

const CHECK_DISTANCES: [usize; 2] = [2, 7];

const INPUT_DELAYS: [usize; 2] = [0, 2];

/// Critères 8 et 10 pour une arène et un nombre de joueurs, sur les quatre réglages de la
/// session.
fn sync_test_passes(arena: ArenaId, players: usize) {
    let inputs = drawn_inputs(DRAWN_SEED, players, DRAWN_STEPS);
    for check_distance in CHECK_DISTANCES {
        for input_delay in INPUT_DELAYS {
            let settings = SyncSettings {
                players,
                check_distance,
                input_delay,
            };
            let context = format!("{arena:?}, {settings:?}");
            let mut game = Sandbox::new(players, GAME_SEED, arena);
            let run = run_sync_test(&mut game, settings, &inputs)
                .unwrap_or_else(|failure| panic!("{context}: {failure:?}"));
            assert_eq!(game.step() as usize, DRAWN_STEPS, "{context}");
            assert_not_idle(&run, settings, &context);

            // Inputs received at the first pass: those given, delayed by `input_delay` (the
            // drawn inputs start empty: the empty first steps are checked by
            // `with_an_input_delay_of_2_the_first_two_steps_get_the_empty_input`).
            let received = delayed(&inputs, input_delay);
            assert!(run.inputs == received, "{context}: inputs received");

            // Critère 10 : same checksums, step by step, as a game played straight through.
            let mut reference = Sandbox::new(players, GAME_SEED, arena);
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

/// The session really rolled back and compared: one load per image past `check_distance`,
/// `check_distance` resimulated steps per load, every save with a checksum, no prediction.
fn assert_not_idle(run: &SyncRun, settings: SyncSettings, context: &str) {
    let distance = settings.check_distance;
    let loads = DRAWN_STEPS - 1 - distance;
    assert_eq!(run.loads, loads, "{context}: loads");
    assert_eq!(
        run.resimulated,
        loads * distance,
        "{context}: resimulated steps"
    );
    assert_eq!(
        run.saves,
        DRAWN_STEPS + loads * (distance - 1),
        "{context}: saves"
    );
    assert_eq!(
        run.missing_checksums, 0,
        "{context}: saves without checksum"
    );
    assert_eq!(run.unconfirmed, 0, "{context}: a sync test never predicts");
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
// vide. Les entrées tirées commencent vides ; ici, chaque joueur tient une touche dès le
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
