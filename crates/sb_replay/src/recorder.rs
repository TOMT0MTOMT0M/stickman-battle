//! Enregistreur de replays (ADR 0008, spec 002 tâche 5b). Il reçoit, pour chaque pas, son
//! numéro, les entrées et la somme de l'état après ce pas, et calcule au fil de l'eau les
//! points de contrôle : somme de l'état et empreinte des pas, le FNV-1a 64 des sommes de chaque
//! pas depuis le point précédent (même calcul que le replay de référence de la spec 001).
//!
//! Il ne fait pas tourner la simulation : sous rollback, l'appelant ne lui donne que les pas
//! confirmés, une fois chacun et dans l'ordre. Un pas en double, dans le désordre ou avec un
//! nombre d'entrées faux est refusé par une erreur, sans panique et sans rien changer.

use sb_sim::{MAX_PLAYERS, StepInput};

use crate::{Checkpoint, Fnv1a64, Header, InputRun, RecordError, Replay};

/// Records a game step by step and gives back a [`Replay`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recorder {
    header: Header,
    /// Steps recorded, the last one is `step_count`.
    step_count: u32,
    runs: Vec<InputRun>,
    /// Checkpoints at the multiples of the interval already reached.
    checkpoints: Vec<Checkpoint>,
    /// Step digest since the last checkpoint.
    digest: Fnv1a64,
    /// Checksum of the state after the last step recorded.
    last_state: u64,
}

impl Recorder {
    /// An empty recording of the game of `header`. Refuses a player count outside 1 to 8, then
    /// one that is not the count of the game.
    pub fn new(header: Header) -> Result<Self, RecordError> {
        if !(1..=MAX_PLAYERS).contains(&usize::from(header.players)) {
            return Err(RecordError::PlayerCount(header.players));
        }
        if let Some(expected) = header.game.wrong_player_count(header.players) {
            return Err(RecordError::GamePlayerCount {
                game: header.game.game_id(),
                expected,
                got: header.players,
            });
        }
        Ok(Recorder {
            header,
            step_count: 0,
            runs: Vec::new(),
            checkpoints: Vec::new(),
            digest: Fnv1a64::new(),
            last_state: 0,
        })
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    /// Steps recorded so far: the last one recorded, 0 before the first.
    pub fn step_count(&self) -> u32 {
        self.step_count
    }

    /// Records step `step` (from 1): `inputs[slot]`, one per player, and `state`, the
    /// checksum of the state after this step. `step` must be the step after the last one
    /// recorded. On an error nothing is recorded.
    pub fn record(
        &mut self,
        step: u32,
        inputs: &[StepInput],
        state: u64,
    ) -> Result<(), RecordError> {
        if step <= self.step_count {
            // Saturating: after `u32::MAX` steps no step can follow, and nothing overflows.
            return Err(RecordError::StepRepeated {
                step,
                expected: self.step_count.saturating_add(1),
            });
        }
        // `step > step_count`: no overflow.
        let expected = self.step_count + 1;
        if step != expected {
            return Err(RecordError::StepSkipped { step, expected });
        }
        if inputs.len() != usize::from(self.header.players) {
            return Err(RecordError::InputCount {
                step,
                expected: self.header.players,
                got: inputs.len(),
            });
        }
        InputRun::push_step(&mut self.runs, inputs);
        self.step_count = step;
        self.last_state = state;
        self.digest.write_u64(state);
        if step.is_multiple_of(self.interval()) {
            self.checkpoints.push(Checkpoint {
                step,
                state,
                digest: self.digest.finish(),
            });
            self.digest = Fnv1a64::new();
        }
        Ok(())
    }

    /// The replay of the steps recorded so far; the recording can go on.
    pub fn to_replay(&self) -> Replay {
        let mut checkpoints = self.checkpoints.clone();
        checkpoints.extend(self.last_checkpoint());
        Replay::from_parts(self.header, self.step_count, self.runs.clone(), checkpoints)
    }

    /// The replay of the steps recorded, without copying them.
    pub fn finish(self) -> Replay {
        let last = self.last_checkpoint();
        let Recorder {
            header,
            step_count,
            runs,
            mut checkpoints,
            ..
        } = self;
        checkpoints.extend(last);
        Replay::from_parts(header, step_count, runs, checkpoints)
    }

    fn interval(&self) -> u32 {
        u32::from(self.header.checkpoint_interval.get())
    }

    /// The checkpoint after the last step when it is not a multiple of the interval
    /// (ADR 0008). None for a recording of 0 steps.
    fn last_checkpoint(&self) -> Option<Checkpoint> {
        (!self.step_count.is_multiple_of(self.interval())).then(|| Checkpoint {
            step: self.step_count,
            state: self.last_state,
            digest: self.digest.finish(),
        })
    }
}
