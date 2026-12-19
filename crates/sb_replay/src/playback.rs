//! Relecture d'un replay (ADR 0008, spec 002 tâche 5b) : la simulation rejoue les entrées pas
//! à pas et compare, à chaque point de contrôle, la somme de l'état ET l'empreinte des pas.
//! Résultat : identique, ou le premier point faux, avec son pas et les valeurs attendues et
//! obtenues. Grâce à l'empreinte, un écart passager entre deux points est signalé aussi.
//!
//! [`Playback`] avance d'un pas à la fois et rend l'état courant : Godot s'en sert pour
//! afficher la relecture image par image (tâche 8b). [`play_back`] et [`play_back_with`]
//! rejouent tout d'un coup en s'appuyant dessus.
//!
//! La relecture refuse un replay de plus de [`MAX_PLAYBACK_STEPS`] pas : un fichier court et
//! valide peut en annoncer des milliards. C'est un refus de la relecture, pas du format.

use std::fmt;

use sb_sim::MiniGame;

use crate::{Checkpoint, Fnv1a64, Game, PlaybackError, Replay};

/// (H) Longest replay played back: 24 hours of play at 60 steps per second.
pub const MAX_PLAYBACK_STEPS: u32 = 24 * 60 * 60 * 60;

/// The first checkpoint whose checksum or step digest differs from the replay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Divergence {
    /// Index of the checkpoint in [`Replay::checkpoints`].
    pub index: usize,
    /// As stored in the replay.
    pub expected: Checkpoint,
    /// As computed by the playback, at the same step.
    pub actual: Checkpoint,
}

impl Divergence {
    pub fn step(&self) -> u32 {
        self.expected.step
    }

    /// The checksum of the state after the step is the expected one.
    pub fn state_matches(&self) -> bool {
        self.expected.state == self.actual.state
    }

    /// The step digest since the previous checkpoint is the expected one.
    pub fn digest_matches(&self) -> bool {
        self.expected.digest == self.actual.digest
    }
}

impl fmt::Display for Divergence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Divergence {
            index,
            expected,
            actual,
        } = self;
        write!(
            f,
            "checkpoint {index} at step {} differs: checksum {:#018x}, expected {:#018x}; \
             step digest {:#018x}, expected {:#018x}",
            expected.step, actual.state, expected.state, actual.digest, expected.digest
        )
    }
}

/// Result of a playback that went to its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Every checkpoint matches.
    Identical,
    /// The first checkpoint that differs; the playback stopped at its step.
    Diverged(Divergence),
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Verdict::Identical => write!(f, "identical"),
            Verdict::Diverged(divergence) => divergence.fmt(f),
        }
    }
}

/// What one call to [`Playback::advance`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Advance {
    /// Step `step` played, no checkpoint at it.
    Played { step: u32 },
    /// Step `step` played, its checkpoint matches. After the last step, the verdict is
    /// [`Verdict::Identical`].
    Checked { step: u32 },
    /// The step played, its checkpoint differs: the playback stops here.
    Diverged(Divergence),
    /// Nothing played: the playback is over, see [`Playback::verdict`].
    Over,
}

/// Step by step playback of a replay on a game `G`.
#[derive(Clone, Debug)]
pub struct Playback<G: MiniGame> {
    replay: Replay,
    game: G,
    /// Steps played.
    step: u32,
    /// Position of the next step: run index, and steps of that run already played.
    run: usize,
    in_run: u16,
    /// Index of the next checkpoint to compare.
    next_checkpoint: usize,
    /// Step digest since the last checkpoint.
    digest: Fnv1a64,
    verdict: Option<Verdict>,
}

impl Playback<Game> {
    /// Playback on the game created from the header of `replay` (ADR 0008).
    pub fn from_replay(replay: Replay) -> Result<Self, PlaybackError> {
        check_length(&replay)?;
        let game = Game::from_header(replay.header())?;
        Playback::new(replay, game)
    }
}

impl<G: MiniGame> Playback<G> {
    /// Playback of `replay` on `game`, which must be at step 0, created with the players,
    /// the seed and the options of the header: the trait does not expose them, so they are
    /// not checked here, and a wrong player count panics in `MiniGame::advance`. Prefer
    /// [`Playback::from_replay`], which creates the game from the header.
    pub fn new(replay: Replay, game: G) -> Result<Self, PlaybackError> {
        check_length(&replay)?;
        if game.step() != 0 {
            return Err(PlaybackError::GameNotAtStart { step: game.step() });
        }
        // A replay of 0 steps has no checkpoint: it is identical at once.
        let verdict = (replay.step_count() == 0).then_some(Verdict::Identical);
        Ok(Playback {
            replay,
            game,
            step: 0,
            run: 0,
            in_run: 0,
            next_checkpoint: 0,
            digest: Fnv1a64::new(),
            verdict,
        })
    }

    pub fn replay(&self) -> &Replay {
        &self.replay
    }

    /// The game after the steps played.
    pub fn game(&self) -> &G {
        &self.game
    }

    pub fn into_game(self) -> G {
        self.game
    }

    /// The replay, without copying it; the game is dropped. Lets a reader start again from
    /// step 0 on the same replay (ADR 0017, `Ghost`).
    pub fn into_replay(self) -> Replay {
        self.replay
    }

    /// Steps played, 0 before the first.
    pub fn step(&self) -> u32 {
        self.step
    }

    /// `None` while the playback goes on.
    pub fn verdict(&self) -> Option<Verdict> {
        self.verdict
    }

    pub fn is_over(&self) -> bool {
        self.verdict.is_some()
    }

    /// Plays the next step and compares its checkpoint if it has one. Does nothing once the
    /// playback is over (all steps played, or a checkpoint differed).
    pub fn advance(&mut self) -> Advance {
        if self.verdict.is_some() {
            return Advance::Over;
        }
        let runs = self.replay.runs();
        // Not over: `step < step_count`, so the run exists.
        let run = &runs[self.run];
        self.game.advance(run.inputs());
        self.in_run += 1;
        if self.in_run == run.duration() {
            self.run += 1;
            self.in_run = 0;
        }
        self.step += 1;
        let step = self.step;
        let state = self.game.checksum();
        self.digest.write_u64(state);

        let Some(&expected) = self.replay.checkpoints().get(self.next_checkpoint) else {
            return Advance::Played { step };
        };
        if expected.step != step {
            return Advance::Played { step };
        }
        let actual = Checkpoint {
            step,
            state,
            digest: self.digest.finish(),
        };
        self.digest = Fnv1a64::new();
        let index = self.next_checkpoint;
        self.next_checkpoint += 1;
        if actual != expected {
            let divergence = Divergence {
                index,
                expected,
                actual,
            };
            self.verdict = Some(Verdict::Diverged(divergence));
            return Advance::Diverged(divergence);
        }
        if step == self.replay.step_count() {
            self.verdict = Some(Verdict::Identical);
        }
        Advance::Checked { step }
    }

    /// Plays the remaining steps, up to the end or the first checkpoint that differs.
    pub fn run_to_end(&mut self) -> Verdict {
        loop {
            if let Some(verdict) = self.verdict {
                return verdict;
            }
            self.advance();
        }
    }
}

/// Plays `replay` back from start to end on the game created from its header.
pub fn play_back(replay: &Replay) -> Result<Verdict, PlaybackError> {
    check_length(replay)?;
    Ok(Playback::from_replay(replay.clone())?.run_to_end())
}

/// Plays `replay` back on `game`, under the conditions of [`Playback::new`].
pub fn play_back_with<G: MiniGame>(replay: &Replay, game: G) -> Result<Verdict, PlaybackError> {
    check_length(replay)?;
    Ok(Playback::new(replay.clone(), game)?.run_to_end())
}

/// Refuses a replay longer than [`MAX_PLAYBACK_STEPS`], before copying or playing anything.
fn check_length(replay: &Replay) -> Result<(), PlaybackError> {
    let steps = replay.step_count();
    if steps > MAX_PLAYBACK_STEPS {
        return Err(PlaybackError::TooManySteps {
            steps,
            max: MAX_PLAYBACK_STEPS,
        });
    }
    Ok(())
}
