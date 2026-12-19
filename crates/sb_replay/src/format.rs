//! Format binaire des replays (ADR 0008), écrit et lu à la main, entiers en petit-boutiste :
//!
//! | Partie | Contenu |
//! |---|---|
//! | En-tête | `SBRP`, version du format (`u16`), `SIM_VERSION` (`u32`), jeu (`u8`), joueurs (`u8`), graine (`u64`), longueur des options (`u16`) et options, nombre de pas (`u32`), intervalle des points de contrôle (`u16`) |
//! | Entrées | Plages : durée (`u16`, jamais 0), puis un `u16` par joueur (`StepInput::to_bits`) ; la somme des durées est le nombre de pas |
//! | Points de contrôle | Aux pas de [`checkpoint_steps`] : somme de l'état (`u64`), empreinte des pas (`u64`) |
//! | Fin | Empreinte du fichier : FNV-1a 64 de tous les octets précédents |
//!
//! La lecture refuse un fichier dans l'ordre de l'ADR : structure, puis empreinte du fichier,
//! puis contenu. Le nombre de plages n'est pas écrit : on lit des plages jusqu'à couvrir le
//! nombre de pas, puis autant de points de contrôle que l'en-tête en annonce.

use std::num::NonZeroU16;

use sb_sim::{MAX_PLAYERS, SIM_VERSION, StepInput};

use crate::{BuildError, FORMAT_VERSION, Fnv1a64, GameSetup, ReplayError};

/// First 4 bytes of a replay file.
pub const MAGIC: [u8; 4] = *b"SBRP";

/// One checkpoint per second (ADR 0008).
pub const DEFAULT_CHECKPOINT_INTERVAL: NonZeroU16 = NonZeroU16::new(60).unwrap();

/// Longest run of identical steps in the file; longer runs are cut.
pub const MAX_RUN_LENGTH: u16 = u16::MAX;

/// Header bytes besides the options: magic 4, format version 2, `SIM_VERSION` 4, game 1,
/// players 1, seed 8, options length 2, step count 4, interval 2.
const HEADER_SIZE_WITHOUT_OPTIONS: usize = 28;

/// Size of the file hash at the end of the file.
const FILE_HASH_SIZE: usize = 8;

/// Size of one checkpoint in the file.
const CHECKPOINT_SIZE: usize = 16;

/// What the game is and how it starts. The file also stores `SIM_VERSION`, always the one of
/// this build for a [`Replay`], and the step count, given by the inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub game: GameSetup,
    /// Player count, 1 to 8.
    pub players: u8,
    pub seed: u64,
    pub checkpoint_interval: NonZeroU16,
}

/// Checksum of the state after `step`, and the step digest: FNV-1a 64 of the checksums
/// (8 little-endian bytes each) of every step since the previous checkpoint, `step` included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    /// Step after which the checksum is taken, from 1. Not written in the file: it follows
    /// from the step count and the interval ([`checkpoint_steps`]).
    pub step: u32,
    pub state: u64,
    pub digest: u64,
}

/// `duration` consecutive steps with the same inputs, one per player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputRun {
    /// Never 0.
    duration: u16,
    inputs: Vec<StepInput>,
}

impl InputRun {
    pub fn duration(&self) -> u16 {
        self.duration
    }

    /// `inputs()[slot]`.
    pub fn inputs(&self) -> &[StepInput] {
        &self.inputs
    }

    /// Adds one step at the end of `runs`: to the last run if it has the same inputs and room
    /// left, to a new run otherwise. The only grouping rule, shared by [`Replay::new`] and the
    /// recorder, so that both give the same runs.
    pub(crate) fn push_step(runs: &mut Vec<InputRun>, inputs: &[StepInput]) {
        match runs.last_mut() {
            Some(run) if run.duration < MAX_RUN_LENGTH && run.inputs == inputs => {
                run.duration += 1;
            }
            _ => runs.push(InputRun {
                duration: 1,
                inputs: inputs.to_vec(),
            }),
        }
    }
}

/// A replay: header, inputs of each step grouped in runs, checkpoints.
///
/// Two replays are equal if they have the same header, the same runs and the same checkpoints.
/// [`Replay::new`] groups identical steps in the longest runs; a file read by
/// [`Replay::from_bytes`] keeps its runs as written, so that [`Replay::to_bytes`] gives the
/// same bytes back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replay {
    header: Header,
    step_count: u32,
    runs: Vec<InputRun>,
    checkpoints: Vec<Checkpoint>,
}

/// Steps that carry a checkpoint, from 1: every `interval` steps, then after the last step if
/// it is not already one. None for a replay of 0 steps.
pub fn checkpoint_steps(step_count: u32, interval: NonZeroU16) -> impl Iterator<Item = u32> {
    let interval = u32::from(interval.get());
    (1..=step_count.div_ceil(interval)).map(move |k| {
        k.checked_mul(interval)
            .map_or(step_count, |step| step.min(step_count))
    })
}

impl Replay {
    /// Builds a replay from data already computed: the inputs of each step (`steps[n - 1]` for
    /// step `n`, one input per player) and the checkpoints, which must be exactly at the steps
    /// of [`checkpoint_steps`]. Identical consecutive steps are grouped in runs.
    pub fn new<I, S>(
        header: Header,
        steps: I,
        checkpoints: Vec<Checkpoint>,
    ) -> Result<Self, BuildError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<[StepInput]>,
    {
        let players = usize::from(header.players);
        if !(1..=MAX_PLAYERS).contains(&players) {
            return Err(BuildError::PlayerCount(header.players));
        }
        if let Some(expected) = header.game.wrong_player_count(header.players) {
            return Err(BuildError::GamePlayerCount {
                game: header.game.game_id(),
                expected,
                got: header.players,
            });
        }
        let mut runs: Vec<InputRun> = Vec::new();
        let mut step_count: u32 = 0;
        for inputs in steps {
            let inputs = inputs.as_ref();
            step_count = step_count.checked_add(1).ok_or(BuildError::TooManySteps)?;
            if inputs.len() != players {
                return Err(BuildError::InputCount {
                    step: step_count,
                    expected: header.players,
                    got: inputs.len(),
                });
            }
            InputRun::push_step(&mut runs, inputs);
        }
        let expected = step_count.div_ceil(u32::from(header.checkpoint_interval.get()));
        if usize::try_from(expected).ok() != Some(checkpoints.len()) {
            return Err(BuildError::CheckpointCount {
                expected,
                got: checkpoints.len(),
            });
        }
        let schedule = checkpoint_steps(step_count, header.checkpoint_interval);
        for (index, (checkpoint, step)) in checkpoints.iter().zip(schedule).enumerate() {
            if checkpoint.step != step {
                return Err(BuildError::CheckpointStep {
                    index,
                    expected: step,
                    got: checkpoint.step,
                });
            }
        }
        Ok(Replay {
            header,
            step_count,
            runs,
            checkpoints,
        })
    }

    /// Replay from parts already consistent: 1 to 8 players, runs of `header.players` inputs
    /// whose durations add up to `step_count`, checkpoints at the steps of
    /// [`checkpoint_steps`]. Used by the recorder, which keeps these invariants step by step.
    pub(crate) fn from_parts(
        header: Header,
        step_count: u32,
        runs: Vec<InputRun>,
        checkpoints: Vec<Checkpoint>,
    ) -> Self {
        debug_assert!(
            runs.iter().map(|run| u64::from(run.duration)).sum::<u64>() == u64::from(step_count)
        );
        debug_assert!(
            checkpoints
                .iter()
                .map(|checkpoint| checkpoint.step)
                .eq(checkpoint_steps(step_count, header.checkpoint_interval))
        );
        Replay {
            header,
            step_count,
            runs,
            checkpoints,
        }
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    pub fn step_count(&self) -> u32 {
        self.step_count
    }

    /// Runs in step order; their durations add up to [`Replay::step_count`].
    pub fn runs(&self) -> &[InputRun] {
        &self.runs
    }

    /// Inputs of each step in order, one slice per step (`inputs[slot]`).
    pub fn steps(&self) -> impl Iterator<Item = &[StepInput]> {
        self.runs
            .iter()
            .flat_map(|run| std::iter::repeat_n(run.inputs(), usize::from(run.duration)))
    }

    /// Checkpoints in step order, at the steps of [`checkpoint_steps`].
    pub fn checkpoints(&self) -> &[Checkpoint] {
        &self.checkpoints
    }

    /// The file of ADR 0008, file hash included.
    pub fn to_bytes(&self) -> Vec<u8> {
        let Replay {
            header,
            step_count,
            runs,
            checkpoints,
        } = self;
        let Header {
            game,
            players,
            seed,
            checkpoint_interval,
        } = *header;
        let options = game.options();
        let run_size = 2 + 2 * usize::from(players);
        let mut out = Vec::with_capacity(
            HEADER_SIZE_WITHOUT_OPTIONS
                + options.len()
                + runs.len() * run_size
                + checkpoints.len() * CHECKPOINT_SIZE
                + FILE_HASH_SIZE,
        );
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        out.extend_from_slice(&SIM_VERSION.to_le_bytes());
        out.push(game.game_id());
        out.push(players);
        out.extend_from_slice(&seed.to_le_bytes());
        let options_len = u16::try_from(options.len()).expect("game options fit in a u16");
        out.extend_from_slice(&options_len.to_le_bytes());
        out.extend_from_slice(&options);
        out.extend_from_slice(&step_count.to_le_bytes());
        out.extend_from_slice(&checkpoint_interval.get().to_le_bytes());
        for run in runs {
            out.extend_from_slice(&run.duration.to_le_bytes());
            for input in &run.inputs {
                out.extend_from_slice(&input.to_bits().to_le_bytes());
            }
        }
        for checkpoint in checkpoints {
            out.extend_from_slice(&checkpoint.state.to_le_bytes());
            out.extend_from_slice(&checkpoint.digest.to_le_bytes());
        }
        let hash = Fnv1a64::hash(&out);
        out.extend_from_slice(&hash.to_le_bytes());
        out
    }

    /// Reads a file of ADR 0008. Refuses it, without panicking whatever the bytes, with the
    /// first error found: structure, then file hash, then content.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ReplayError> {
        RawReplay::read(bytes)?.validate()
    }

    /// Reads the header of a file of ADR 0008 without checking its content: the first two
    /// steps of [`Replay::from_bytes`] (structure, then file hash), with the same errors, and
    /// none of its content checks. A file of another `SIM_VERSION`, of an unknown game or with
    /// invalid inputs is read; [`crate::same_rules`] tells whether it plays back.
    ///
    /// The whole file is read: time and memory grow with its size, as for `from_bytes`.
    pub fn peek(bytes: &[u8]) -> Result<ReplayInfo, ReplayError> {
        RawReplay::read(bytes).map(|raw| raw.info())
    }
}

/// The header of a replay file as written, read by [`Replay::peek`]: nothing in it is judged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayInfo {
    /// Always [`FORMAT_VERSION`] today: a file of another format version is refused, its
    /// structure being unknown.
    pub format_version: u16,
    pub sim_version: u32,
    /// Game number, known to `sb_replay` or not.
    pub game: u8,
    /// Options of the game, of any length.
    pub options: Vec<u8>,
    /// Player count, 0 to 255.
    pub players: u8,
    pub seed: u64,
    pub step_count: u32,
    pub checkpoint_interval: NonZeroU16,
}

/// A file whose structure is sound, content not yet checked.
struct RawReplay<'a> {
    format_version: u16,
    sim_version: u32,
    game: u8,
    players: u8,
    seed: u64,
    options: &'a [u8],
    step_count: u32,
    interval: NonZeroU16,
    /// Duration and input bits of each run.
    runs: Vec<(u16, Vec<u16>)>,
    checkpoints: Vec<Checkpoint>,
    /// Every byte before the file hash.
    hashed: &'a [u8],
    file_hash: u64,
}

impl<'a> RawReplay<'a> {
    /// Structure, then file hash: everything but the content checks.
    fn read(bytes: &'a [u8]) -> Result<Self, ReplayError> {
        let raw = RawReplay::parse(bytes)?;
        let computed = Fnv1a64::hash(raw.hashed);
        if computed != raw.file_hash {
            return Err(ReplayError::FileHashMismatch {
                stored: raw.file_hash,
                computed,
            });
        }
        Ok(raw)
    }

    /// Structure checks, in reading order.
    fn parse(bytes: &'a [u8]) -> Result<Self, ReplayError> {
        let mut reader = Reader { bytes };
        let magic = reader.array::<4>()?;
        if magic != MAGIC {
            return Err(ReplayError::UnknownMagic(magic));
        }
        let version = reader.u16()?;
        if version != FORMAT_VERSION {
            return Err(ReplayError::UnknownFormatVersion(version));
        }
        let sim_version = reader.u32()?;
        let game = reader.u8()?;
        let players = reader.u8()?;
        let seed = reader.u64()?;
        let options_len = reader.u16()?;
        let options = reader.take(usize::from(options_len))?;
        let step_count = reader.u32()?;
        let interval = NonZeroU16::new(reader.u16()?).ok_or(ReplayError::ZeroCheckpointInterval)?;

        let mut runs = Vec::new();
        let mut covered: u32 = 0;
        while covered < step_count {
            // `covered < step_count <= u32::MAX`: no overflow.
            let step = covered + 1;
            let duration = reader.u16()?;
            if duration == 0 {
                return Err(ReplayError::ZeroLengthRun { step });
            }
            if u32::from(duration) > step_count {
                return Err(ReplayError::RunExceedsStepCount {
                    step,
                    duration,
                    step_count,
                });
            }
            let sum = u64::from(covered) + u64::from(duration);
            if sum > u64::from(step_count) {
                return Err(ReplayError::DurationSumMismatch { sum, step_count });
            }
            let mut bits = Vec::with_capacity(usize::from(players));
            for _ in 0..players {
                bits.push(reader.u16()?);
            }
            runs.push((duration, bits));
            // `sum <= step_count`: no overflow.
            covered += u32::from(duration);
        }

        let count = step_count.div_ceil(u32::from(interval.get()));
        let mut checkpoints = Vec::with_capacity(
            usize::try_from(count)
                .unwrap_or(usize::MAX)
                .min(reader.bytes.len() / CHECKPOINT_SIZE),
        );
        for step in checkpoint_steps(step_count, interval) {
            let state = reader.u64()?;
            let digest = reader.u64()?;
            checkpoints.push(Checkpoint {
                step,
                state,
                digest,
            });
        }

        let hashed_len = bytes.len() - reader.bytes.len();
        let file_hash = reader.u64()?;
        if !reader.bytes.is_empty() {
            return Err(ReplayError::TrailingBytes {
                extra: reader.bytes.len(),
            });
        }
        Ok(RawReplay {
            format_version: version,
            sim_version,
            game,
            players,
            seed,
            options,
            step_count,
            interval,
            runs,
            checkpoints,
            hashed: &bytes[..hashed_len],
            file_hash,
        })
    }

    /// The header fields as written.
    fn info(&self) -> ReplayInfo {
        ReplayInfo {
            format_version: self.format_version,
            sim_version: self.sim_version,
            game: self.game,
            options: self.options.to_vec(),
            players: self.players,
            seed: self.seed,
            step_count: self.step_count,
            checkpoint_interval: self.interval,
        }
    }

    /// Content checks, in the order of ADR 0008.
    fn validate(self) -> Result<Replay, ReplayError> {
        if self.sim_version != SIM_VERSION {
            return Err(ReplayError::SimVersion {
                recorded: self.sim_version,
                expected: SIM_VERSION,
            });
        }
        let game = GameSetup::decode(self.game, self.options)?;
        if !(1..=MAX_PLAYERS).contains(&usize::from(self.players)) {
            return Err(ReplayError::PlayerCount(self.players));
        }
        if let Some(expected) = game.wrong_player_count(self.players) {
            return Err(ReplayError::GamePlayerCount {
                game: self.game,
                expected,
                got: self.players,
            });
        }
        let mut runs = Vec::with_capacity(self.runs.len());
        let mut step: u32 = 1;
        for (duration, bits) in self.runs {
            let mut inputs = Vec::with_capacity(bits.len());
            for (slot, bits) in bits.into_iter().enumerate() {
                let input = StepInput::from_bits(bits).ok_or(ReplayError::InvalidInputBits {
                    step,
                    slot: u8::try_from(slot).unwrap_or(u8::MAX),
                    bits,
                })?;
                inputs.push(input);
            }
            runs.push(InputRun { duration, inputs });
            // The last run may end on `u32::MAX`.
            step = step.saturating_add(u32::from(duration));
        }
        Ok(Replay {
            header: Header {
                game,
                players: self.players,
                seed: self.seed,
                checkpoint_interval: self.interval,
            },
            step_count: self.step_count,
            runs,
            checkpoints: self.checkpoints,
        })
    }
}

/// Little-endian reader that fails with [`ReplayError::Truncated`] instead of panicking.
struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8], ReplayError> {
        let (head, tail) = self
            .bytes
            .split_at_checked(len)
            .ok_or(ReplayError::Truncated)?;
        self.bytes = tail;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], ReplayError> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8, ReplayError> {
        Ok(u8::from_le_bytes(self.array()?))
    }

    fn u16(&mut self) -> Result<u16, ReplayError> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    fn u32(&mut self) -> Result<u32, ReplayError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    fn u64(&mut self) -> Result<u64, ReplayError> {
        Ok(u64::from_le_bytes(self.array()?))
    }
}
