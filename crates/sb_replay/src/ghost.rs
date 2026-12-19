//! Lecteur de fantôme (ADR 0017, point 3 ; spec 007, critères 1 à 8). Un [`Ghost`] rejoue un
//! replay **à côté** d'une partie : il possède son replay et son propre jeu, ne connaît que des
//! numéros de pas donnés par l'appelant, et n'entre dans l'état d'aucun `MiniGame`.
//!
//! Il s'appuie sur [`Playback`] (une seule implémentation du pas rejoué et des points de
//! contrôle) et ajoute : le pas cible ([`Ghost::advance_to`]), le retour au pas 0
//! ([`Ghost::rewind`], depuis un clone du jeu au pas 0, sans relire ni recopier le replay), la fin
//! tenue, et la panique contenue : chaque pas passe par une seule fonction gardée par
//! `catch_unwind`, et après une panique le jeu à moitié calculé est détruit (ADR 0002).

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};

use sb_sim::MiniGame;

use crate::{Advance, Divergence, Game, Limits, Playback, Refusal, Replay, Verdict};

/// Where a [`Ghost`] stands. `Diverged` and `Failed` are final: create another ghost.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GhostStatus {
    /// Steps remain to be played.
    Running,
    /// Every step played, every checkpoint matched; the state of the last step is held.
    Finished,
    /// A checkpoint differs; the state of its step is held and no step is played any more.
    Diverged(Divergence),
    /// The simulation panicked while playing `step` (the last whole step plus one); the game
    /// was dropped and `message` is the payload of the panic when it is text.
    Failed { step: u32, message: String },
}

impl GhostStatus {
    /// The refusal that matches a final failure (`Diverged`, `Failed`), `None` otherwise.
    pub fn refusal(&self) -> Option<Refusal> {
        match self {
            GhostStatus::Running | GhostStatus::Finished => None,
            GhostStatus::Diverged(divergence) => Some(Refusal::Diverged(*divergence)),
            GhostStatus::Failed { step, message } => Some(Refusal::Panicked {
                step: *step,
                message: message.clone(),
            }),
        }
    }
}

/// What the ghost holds.
#[derive(Clone, Debug)]
enum Reader<G: MiniGame> {
    /// The playback, and the game at step 0 that [`Ghost::rewind`] starts again from.
    Playing { playback: Playback<G>, start: G },
    /// After a panic: the replay is kept, both games are dropped. `last_step` is the last whole
    /// step played.
    Failed { replay: Replay, last_step: u32 },
    /// Only while [`Ghost::rewind`] or [`Ghost::fail`] moves the playback; never seen between
    /// two public calls unless `G::drop` or `G::step` panicked in the middle of a rewind.
    Moving,
}

/// Step by step reader of a replay, driven by step numbers (ADR 0017). It has no clock and no
/// reference to the game in progress.
#[derive(Clone, Debug)]
pub struct Ghost<G: MiniGame> {
    reader: Reader<G>,
    status: GhostStatus,
    /// Steps simulated since the creation, rewinds included (for the tests).
    simulated: u64,
}

impl Ghost<Game> {
    /// Ghost of a replay file that does not come from this build. Checks, in this order: size
    /// (`TooLarge`, before reading a byte), format and simulation version (`Format`), step count
    /// (`TooLong`, before any step), creation of the playback (`Playback`, the 24 hour ceiling
    /// included). A panic while creating the game gives `Panicked` at step 0.
    pub fn from_bytes(bytes: &[u8], limits: Limits) -> Result<Self, Refusal> {
        if bytes.len() > limits.max_bytes {
            return Err(Refusal::TooLarge {
                bytes: bytes.len(),
                max: limits.max_bytes,
            });
        }
        let replay = Replay::from_bytes(bytes)?;
        let steps = replay.step_count();
        if steps > limits.max_steps {
            return Err(Refusal::TooLong {
                steps,
                max: limits.max_steps,
            });
        }
        Ghost::from_replay(replay)
    }

    /// Ghost of a replay already read, on the game created from its header: only the 24 hour
    /// ceiling of the playback applies.
    pub fn from_replay(replay: Replay) -> Result<Self, Refusal> {
        let playback = guard(|| Playback::from_replay(replay), 0)??;
        Ghost::from_playback(playback)
    }
}

impl<G: MiniGame> Ghost<G> {
    /// Ghost of `replay` on `game`, under the conditions of [`Playback::new`]: `game` at step 0,
    /// created with the players, the seed and the options of the header (not checked).
    pub fn new(replay: Replay, game: G) -> Result<Self, Refusal> {
        let playback = guard(|| Playback::new(replay, game), 0)??;
        Ghost::from_playback(playback)
    }

    /// Keeps a clone of the game at step 0, under the guard.
    fn from_playback(playback: Playback<G>) -> Result<Self, Refusal> {
        let start = guard(|| playback.game().clone(), 0)?;
        let status = if playback.replay().step_count() == 0 {
            GhostStatus::Finished
        } else {
            GhostStatus::Running
        };
        Ok(Ghost {
            reader: Reader::Playing { playback, start },
            status,
            simulated: 0,
        })
    }

    pub fn replay(&self) -> &Replay {
        match &self.reader {
            Reader::Playing { playback, .. } => playback.replay(),
            Reader::Failed { replay, .. } => replay,
            Reader::Moving => moving(),
        }
    }

    /// Steps played: after `Diverged`, the step of the checkpoint that differs; after `Failed`,
    /// the last whole step.
    pub fn step(&self) -> u32 {
        match &self.reader {
            Reader::Playing { playback, .. } => playback.step(),
            Reader::Failed { last_step, .. } => *last_step,
            Reader::Moving => moving(),
        }
    }

    /// Steps of the replay; still known after `Failed`.
    pub fn total_steps(&self) -> u32 {
        self.replay().step_count()
    }

    pub fn status(&self) -> &GhostStatus {
        &self.status
    }

    /// The game after [`Ghost::step`] steps; `None` after `Failed`, never a half computed state.
    pub fn game(&self) -> Option<&G> {
        match &self.reader {
            Reader::Playing { playback, .. } => Some(playback.game()),
            Reader::Failed { .. } | Reader::Moving => None,
        }
    }

    /// The game by value, the replay and the game at step 0 being dropped; `None` after
    /// `Failed`. For the verification (ADR 0017, point 4), which plays a ghost to its end.
    pub(crate) fn into_game(self) -> Option<G> {
        match self.reader {
            Reader::Playing { playback, .. } => Some(playback.into_game()),
            Reader::Failed { .. } | Reader::Moving => None,
        }
    }

    /// Steps simulated since the creation, rewinds included. For the tests: no clock is read.
    pub fn simulated_steps(&self) -> u64 {
        self.simulated
    }

    /// Goes to step `min(step, total_steps())`. Forward, plays exactly the missing steps; back,
    /// is [`Ghost::rewind`] then `advance_to(step)`. Does nothing after `Diverged` or `Failed`.
    /// The work of one call is not bounded: the caller sets the pace.
    pub fn advance_to(&mut self, step: u32) -> &GhostStatus {
        if self.is_final() {
            return &self.status;
        }
        let target = step.min(self.total_steps());
        if target < self.step() {
            self.rewind();
        }
        while self.status == GhostStatus::Running && self.step() < target {
            self.play_one();
        }
        &self.status
    }

    /// Back to step 0, from the clone of the game at step 0, without reading the bytes again nor
    /// copying the replay. Does nothing after `Diverged` or `Failed`. Checkpoints are compared
    /// again on each pass.
    pub fn rewind(&mut self) {
        if self.is_final() || self.step() == 0 {
            return;
        }
        let Reader::Playing { start, .. } = &self.reader else {
            return;
        };
        // Cloned before anything is moved: if the clone panics, the ghost is left as it was.
        let fresh = start.clone();
        let Reader::Playing { playback, start } =
            std::mem::replace(&mut self.reader, Reader::Moving)
        else {
            unreachable!("checked just above");
        };
        let playback = match Playback::new(playback.into_replay(), fresh) {
            Ok(playback) => playback,
            // The same replay and a clone of a game that `Playback::new` accepted at creation:
            // only a `G` that breaks the `MiniGame` contract (`step()` of a clone) gets here.
            Err(error) => panic!("rewind refused by the playback: {error}"),
        };
        self.status = if playback.replay().step_count() == 0 {
            GhostStatus::Finished
        } else {
            GhostStatus::Running
        };
        self.reader = Reader::Playing { playback, start };
    }

    fn is_final(&self) -> bool {
        matches!(
            self.status,
            GhostStatus::Diverged(_) | GhostStatus::Failed { .. }
        )
    }

    /// The only place where a step is played: `Playback::advance` under `catch_unwind`.
    fn play_one(&mut self) {
        let Reader::Playing { playback, .. } = &mut self.reader else {
            return;
        };
        let before = playback.step();
        match catch_unwind(AssertUnwindSafe(|| playback.advance())) {
            Ok(Advance::Played { .. } | Advance::Checked { .. }) => {
                self.simulated += 1;
                self.status = match playback.verdict() {
                    None => GhostStatus::Running,
                    Some(Verdict::Identical) => GhostStatus::Finished,
                    Some(Verdict::Diverged(divergence)) => GhostStatus::Diverged(divergence),
                };
            }
            Ok(Advance::Diverged(divergence)) => {
                self.simulated += 1;
                self.status = GhostStatus::Diverged(divergence);
            }
            // Not reached while `Running`; kept consistent anyway.
            Ok(Advance::Over) => {
                self.status = match playback.verdict() {
                    Some(Verdict::Diverged(divergence)) => GhostStatus::Diverged(divergence),
                    _ => GhostStatus::Finished,
                };
            }
            Err(payload) => {
                let message = panic_message(payload.as_ref());
                self.fail(before, message);
            }
        }
    }

    /// Drops both games, keeps the replay (ADR 0017: destroyed, not only hidden).
    fn fail(&mut self, last_step: u32, message: String) {
        if let Reader::Playing { playback, start } =
            std::mem::replace(&mut self.reader, Reader::Moving)
        {
            drop(start);
            self.reader = Reader::Failed {
                replay: playback.into_replay(),
                last_step,
            };
        }
        self.status = GhostStatus::Failed {
            step: last_step.saturating_add(1),
            message,
        };
    }
}

/// Runs `f` under `catch_unwind`; a panic becomes `Refusal::Panicked` at `step`.
pub(crate) fn guard<T>(f: impl FnOnce() -> T, step: u32) -> Result<T, Refusal> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|payload| Refusal::Panicked {
        step,
        message: panic_message(payload.as_ref()),
    })
}

/// The text of a panic payload, empty when it is not text (same rule as the bridge).
fn panic_message(payload: &(dyn Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_owned()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        String::new()
    }
}

#[cold]
fn moving() -> ! {
    unreachable!("a panic in G::drop or G::step interrupted a rewind")
}

#[cfg(test)]
mod tests {
    //! Critères 1, 5, 6 et 8 de la spec 007 sur un petit jeu de test : un compteur, qui panique
    //! au pas choisi.

    use core::num::NonZeroU16;

    use sb_sim::{ArenaId, Button, StepInput};

    use super::*;
    use crate::{Checkpoint, GameSetup, Header, PlaybackError, Recorder};

    /// Counts the jumps; panics while playing step `panic_at` if it is set.
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Counter {
        players: usize,
        step: u32,
        jumps: u64,
        panic_at: Option<u32>,
    }

    impl Counter {
        fn new(players: usize) -> Self {
            Counter {
                players,
                step: 0,
                jumps: 0,
                panic_at: None,
            }
        }

        fn panicking_at(players: usize, step: u32) -> Self {
            Counter {
                panic_at: Some(step),
                ..Counter::new(players)
            }
        }
    }

    impl MiniGame for Counter {
        fn advance(&mut self, inputs: &[StepInput]) {
            assert_eq!(inputs.len(), self.players);
            // Half computed on purpose: the count changes before the panic.
            self.jumps += inputs.iter().filter(|input| input.jump.pressed).count() as u64;
            if self.panic_at == Some(self.step + 1) {
                panic!("counter panics at step {}", self.step + 1);
            }
            self.step += 1;
        }

        fn step(&self) -> u32 {
            self.step
        }

        fn checksum(&self) -> u64 {
            (u64::from(self.step) << 32) ^ self.jumps
        }

        fn ranking(&self) -> Vec<u8> {
            Vec::new()
        }
    }

    const PLAYERS: usize = 2;

    fn header(every: u16) -> Header {
        Header {
            game: GameSetup::Sandbox {
                arena: ArenaId::TestArena,
            },
            players: PLAYERS as u8,
            seed: 7,
            checkpoint_interval: NonZeroU16::new(every).unwrap(),
        }
    }

    /// Inputs of `steps` steps: player 0 jumps every third step, player 1 every fifth.
    fn inputs(steps: u32) -> Vec<Vec<StepInput>> {
        (1..=steps)
            .map(|step| {
                (0..PLAYERS)
                    .map(|slot| StepInput {
                        jump: Button {
                            pressed: step.is_multiple_of([3, 5][slot]),
                            held: false,
                        },
                        ..StepInput::default()
                    })
                    .collect()
            })
            .collect()
    }

    /// Records `inputs` played by the counter.
    fn record(inputs: &[Vec<StepInput>], every: u16) -> Replay {
        let mut game = Counter::new(PLAYERS);
        let mut recorder = Recorder::new(header(every)).unwrap();
        for step_inputs in inputs {
            game.advance(step_inputs);
            recorder
                .record(game.step(), step_inputs, game.checksum())
                .unwrap();
        }
        recorder.finish()
    }

    /// The counter after the first `steps` steps of `inputs`.
    fn counter_after(inputs: &[Vec<StepInput>], steps: u32) -> Counter {
        let mut game = Counter::new(PLAYERS);
        for step_inputs in &inputs[..steps as usize] {
            game.advance(step_inputs);
        }
        game
    }

    // Criterion 1: created at step 0.
    #[test]
    fn a_ghost_starts_at_step_0() {
        let inputs = inputs(50);
        let ghost = Ghost::new(record(&inputs, 10), Counter::new(PLAYERS)).unwrap();
        assert_eq!(ghost.step(), 0);
        assert_eq!(ghost.total_steps(), 50);
        assert_eq!(ghost.status(), &GhostStatus::Running);
        assert_eq!(ghost.game(), Some(&Counter::new(PLAYERS)));
        assert_eq!(ghost.simulated_steps(), 0);
        assert_eq!(ghost.status().refusal(), None);
    }

    #[test]
    fn a_game_already_started_is_refused() {
        let inputs = inputs(5);
        let game = counter_after(&inputs, 1);
        assert_eq!(
            Ghost::new(record(&inputs, 10), game).map(|_| ()),
            Err(Refusal::Playback(PlaybackError::GameNotAtStart { step: 1 }))
        );
    }

    #[test]
    fn a_panic_while_creating_the_ghost_is_a_refusal() {
        /// A game whose clone panics.
        #[derive(Debug)]
        struct BadClone;
        impl Clone for BadClone {
            fn clone(&self) -> Self {
                panic!("no clone")
            }
        }
        impl MiniGame for BadClone {
            fn advance(&mut self, _: &[StepInput]) {}
            fn step(&self) -> u32 {
                0
            }
            fn checksum(&self) -> u64 {
                0
            }
            fn ranking(&self) -> Vec<u8> {
                Vec::new()
            }
        }
        let refused = Ghost::new(record(&inputs(3), 10), BadClone).map(|_| ());
        assert_eq!(
            refused,
            Err(Refusal::Panicked {
                step: 0,
                message: "no clone".to_owned()
            })
        );
    }

    // Criterion 5: the end is held.
    #[test]
    fn the_last_step_finishes_and_is_held() {
        let inputs = inputs(37);
        let mut ghost = Ghost::new(record(&inputs, 10), Counter::new(PLAYERS)).unwrap();
        assert_eq!(ghost.advance_to(36), &GhostStatus::Running);
        assert_eq!(ghost.advance_to(37), &GhostStatus::Finished);
        let last = counter_after(&inputs, 37);
        assert_eq!(ghost.game(), Some(&last));
        for target in [37, 38, 1000, u32::MAX] {
            assert_eq!(ghost.advance_to(target), &GhostStatus::Finished);
            assert_eq!(ghost.step(), 37);
            assert_eq!(ghost.game(), Some(&last));
        }
        assert_eq!(ghost.simulated_steps(), 37);
        assert_eq!(ghost.status().refusal(), None);

        // Back: running again, then finished again.
        assert_eq!(ghost.advance_to(10), &GhostStatus::Running);
        assert_eq!(ghost.game(), Some(&counter_after(&inputs, 10)));
        ghost.rewind();
        assert_eq!(ghost.step(), 0);
        assert_eq!(ghost.status(), &GhostStatus::Running);
        assert_eq!(ghost.advance_to(u32::MAX), &GhostStatus::Finished);
        assert_eq!(ghost.game(), Some(&last));
    }

    #[test]
    fn a_replay_of_0_steps_is_finished_at_once() {
        let replay = record(&[], 10);
        assert_eq!(replay.step_count(), 0);
        let mut ghost = Ghost::new(replay, Counter::new(PLAYERS)).unwrap();
        assert_eq!(ghost.status(), &GhostStatus::Finished);
        assert_eq!(ghost.advance_to(5), &GhostStatus::Finished);
        ghost.rewind();
        assert_eq!(ghost.status(), &GhostStatus::Finished);
        assert_eq!(ghost.step(), 0);
        assert_eq!(ghost.game(), Some(&Counter::new(PLAYERS)));
        assert_eq!(ghost.simulated_steps(), 0);
    }

    // Criterion 6: a wrong checkpoint stops the ghost for good.
    #[test]
    fn a_wrong_checkpoint_stops_the_ghost_at_its_step() {
        let inputs = inputs(45);
        let recorded = record(&inputs, 10);
        // Same inputs, the third checkpoint (step 30) changed.
        let mut checkpoints = recorded.checkpoints().to_vec();
        checkpoints[2].state ^= 1;
        let expected = checkpoints[2];
        let replay = Replay::new(*recorded.header(), &inputs, checkpoints).unwrap();

        let mut ghost = Ghost::new(replay, Counter::new(PLAYERS)).unwrap();
        assert_eq!(ghost.advance_to(29), &GhostStatus::Running);
        let divergence = Divergence {
            index: 2,
            expected,
            actual: Checkpoint {
                state: expected.state ^ 1,
                ..expected
            },
        };
        assert_eq!(
            ghost.advance_to(40),
            &GhostStatus::Diverged(divergence),
            "stops at step 30"
        );
        let at_30 = counter_after(&inputs, 30);
        for _ in 0..3 {
            assert_eq!(ghost.step(), 30);
            assert_eq!(ghost.game(), Some(&at_30));
            assert_eq!(ghost.status(), &GhostStatus::Diverged(divergence));
            ghost.rewind();
            ghost.advance_to(45);
            ghost.advance_to(3);
        }
        assert_eq!(ghost.simulated_steps(), 30);
        assert_eq!(
            ghost.status().refusal(),
            Some(Refusal::Diverged(divergence))
        );
    }

    // Criterion 8: a panic is contained, the half computed game is dropped.
    #[test]
    fn a_panic_of_the_simulation_is_contained() {
        let inputs = inputs(40);
        let replay = record(&inputs, 10);
        let mut ghost = Ghost::new(replay.clone(), Counter::panicking_at(PLAYERS, 23)).unwrap();
        assert_eq!(ghost.advance_to(22), &GhostStatus::Running);
        let failed = GhostStatus::Failed {
            step: 23,
            message: "counter panics at step 23".to_owned(),
        };
        assert_eq!(ghost.advance_to(40), &failed);
        for _ in 0..3 {
            assert_eq!(ghost.status(), &failed);
            assert_eq!(ghost.game(), None);
            assert_eq!(ghost.step(), 22, "the last whole step");
            assert_eq!(ghost.total_steps(), 40, "the replay is kept");
            assert_eq!(ghost.replay(), &replay);
            ghost.rewind();
            ghost.advance_to(10);
            ghost.advance_to(40);
        }
        assert_eq!(ghost.simulated_steps(), 22);
        let refusal = ghost.status().refusal().unwrap();
        assert_eq!(
            refusal,
            Refusal::Panicked {
                step: 23,
                message: "counter panics at step 23".to_owned()
            }
        );
        assert_eq!(
            refusal.message_fr(),
            "la simulation s'est arrêtée sur une erreur au pas 23 (counter panics at step 23)"
        );
    }

    #[test]
    fn a_panic_at_the_first_step_is_contained() {
        let replay = record(&inputs(5), 10);
        let mut ghost = Ghost::new(replay, Counter::panicking_at(PLAYERS, 1)).unwrap();
        assert!(matches!(
            ghost.advance_to(1),
            GhostStatus::Failed { step: 1, .. }
        ));
        assert_eq!(ghost.step(), 0);
        assert_eq!(ghost.game(), None);
    }

    #[test]
    fn a_panic_without_text_gives_an_empty_message() {
        let payload: Box<dyn Any + Send> = Box::new(42_u32);
        assert_eq!(panic_message(payload.as_ref()), "");
        let payload: Box<dyn Any + Send> = Box::new(String::from("text"));
        assert_eq!(panic_message(payload.as_ref()), "text");
    }

    #[test]
    fn running_and_finished_are_not_refusals() {
        assert_eq!(GhostStatus::Running.refusal(), None);
        assert_eq!(GhostStatus::Finished.refusal(), None);
    }

    // Determinism: two ghosts of the same replay, driven the same way, agree at every call.
    #[test]
    fn two_ghosts_driven_alike_agree() {
        let inputs = inputs(60);
        let replay = record(&inputs, 7);
        let mut a = Ghost::new(replay.clone(), Counter::new(PLAYERS)).unwrap();
        let mut b = Ghost::new(replay, Counter::new(PLAYERS)).unwrap();
        for target in [5, 33, 12, 60, 0, 59, 61, 1] {
            assert_eq!(a.advance_to(target), b.advance_to(target));
            assert_eq!(
                a.game().map(MiniGame::checksum),
                b.game().map(MiniGame::checksum)
            );
            assert_eq!(a.step(), b.step());
        }
    }
}
