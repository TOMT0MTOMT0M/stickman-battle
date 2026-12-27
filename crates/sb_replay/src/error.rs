//! Erreurs du format : refus d'un fichier à la lecture (ADR 0008, spec 002 critère 19), et
//! données incohérentes à la création d'un replay. Puis erreurs de l'enregistreur (pas dans le
//! désordre, en double, nombre d'entrées faux) et refus d'une relecture avant son premier pas.
//! Un nombre de joueurs refusé est le même contrôle partout : [`PlayerCountRefusal`].

use std::fmt;

/// A player count refused by `GameSetup::check_players`, turned by `?` into the variant of the
/// same meaning of each error type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlayerCountRefusal {
    /// Outside 1 to 8.
    OutOfBounds(u8),
    /// Not the exact count of the game.
    Exact { game: u8, expected: u8, got: u8 },
    /// Outside the range of the game.
    Range { game: u8, min: u8, max: u8, got: u8 },
}

macro_rules! from_player_count_refusal {
    ($($error:ident),+) => {$(
        impl From<PlayerCountRefusal> for $error {
            fn from(refusal: PlayerCountRefusal) -> Self {
                match refusal {
                    PlayerCountRefusal::OutOfBounds(players) => $error::PlayerCount(players),
                    PlayerCountRefusal::Exact {
                        game,
                        expected,
                        got,
                    } => $error::GamePlayerCount {
                        game,
                        expected,
                        got,
                    },
                    PlayerCountRefusal::Range {
                        game,
                        min,
                        max,
                        got,
                    } => $error::GamePlayerRange {
                        game,
                        min,
                        max,
                        got,
                    },
                }
            }
        }
    )+};
}

from_player_count_refusal!(ReplayError, BuildError, RecordError, PlaybackError);

fn write_player_range(
    f: &mut fmt::Formatter<'_>,
    game: u8,
    min: u8,
    max: u8,
    got: u8,
) -> fmt::Result {
    let s = if got == 1 { "" } else { "s" };
    write!(
        f,
        "{got} player{s} for game {game}, which takes {min} to {max}"
    )
}

fn player_range_fr(game: u8, min: u8, max: u8, got: u8) -> String {
    let s = if got > 1 { "s" } else { "" };
    format!("{got} joueur{s} pour le jeu {game}, qui en demande de {min} à {max}")
}

/// Why a replay file is refused before playing it back. The checks run in the order of
/// ADR 0008: structure, then file hash, then content. Never a panic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayError {
    // Structure.
    /// The file does not start with `SBRP`.
    UnknownMagic([u8; 4]),
    /// Format version other than [`crate::FORMAT_VERSION`].
    UnknownFormatVersion(u16),
    /// The file ends before its last field.
    Truncated,
    /// Bytes left after the file hash.
    TrailingBytes { extra: usize },
    /// A run of 0 steps; `step` is the first step it would cover (from 1).
    ZeroLengthRun { step: u32 },
    /// A run longer, on its own, than the step count of the header.
    RunExceedsStepCount {
        step: u32,
        duration: u16,
        step_count: u32,
    },
    /// The durations of the runs add up past the step count of the header; `sum` is the
    /// total at the first run that goes past it.
    DurationSumMismatch { sum: u64, step_count: u32 },
    /// Checkpoint interval of 0.
    ZeroCheckpointInterval,
    // File hash.
    /// The FNV-1a 64 of the bytes is not the one stored at the end of the file.
    FileHashMismatch { stored: u64, computed: u64 },
    // Content.
    /// Recorded with other simulation rules.
    SimVersion { recorded: u32, expected: u32 },
    /// Game number not in the list of `sb_replay`.
    UnknownGame(u8),
    /// Options length not the one of the game.
    UnexpectedOptionsLength { game: u8, length: u16 },
    /// Arena number unknown to the game of the header (sandbox, sabre duel, Last Stand).
    UnknownArena(u8),
    /// Course number unknown to the Parkour.
    UnknownCourse(u8),
    /// The course changed since the recording: the print in the file is not the one of this build
    /// (ADR 0022, point 4).
    CoursePrint {
        course: u8,
        recorded: u64,
        expected: u64,
    },
    /// Player count outside 1 to 8.
    PlayerCount(u8),
    /// Player count from 1 to 8, but not the one the game requires (the sabre duel: 2, the
    /// Parkour: 1).
    GamePlayerCount { game: u8, expected: u8, got: u8 },
    /// Player count from 1 to 8, but outside the range of the game (Last Stand: 2 to 8).
    GamePlayerRange { game: u8, min: u8, max: u8, got: u8 },
    /// Input bits that `StepInput::from_bits` refuses; `step` is the first step of the run.
    InvalidInputBits { step: u32, slot: u8, bits: u16 },
}

impl fmt::Display for ReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            ReplayError::UnknownMagic(magic) => {
                write!(
                    f,
                    "not a replay file (magic {magic:02x?}, expected \"SBRP\")"
                )
            }
            ReplayError::UnknownFormatVersion(version) => write!(
                f,
                "unknown replay format version {version} (this build reads version {})",
                crate::FORMAT_VERSION
            ),
            ReplayError::Truncated => write!(f, "truncated replay file"),
            ReplayError::TrailingBytes { extra } => {
                write!(f, "{extra} unexpected bytes after the end of the replay")
            }
            ReplayError::ZeroLengthRun { step } => {
                write!(f, "input run of 0 steps at step {step}")
            }
            ReplayError::RunExceedsStepCount {
                step,
                duration,
                step_count,
            } => write!(
                f,
                "input run of {duration} steps at step {step} is longer than the replay \
                 ({step_count} steps)"
            ),
            ReplayError::DurationSumMismatch { sum, step_count } => write!(
                f,
                "input runs cover {sum} steps or more, the replay has {step_count} steps"
            ),
            ReplayError::ZeroCheckpointInterval => write!(f, "checkpoint interval of 0"),
            ReplayError::FileHashMismatch { stored, computed } => write!(
                f,
                "corrupted replay file (hash {computed:#018x}, expected {stored:#018x})"
            ),
            ReplayError::SimVersion { recorded, expected } => write!(
                f,
                "replay recorded with simulation version {recorded}, this build has version \
                 {expected}"
            ),
            ReplayError::UnknownGame(game) => write!(f, "unknown game {game}"),
            ReplayError::UnexpectedOptionsLength { game, length } => {
                write!(f, "unexpected options length {length} for game {game}")
            }
            ReplayError::UnknownArena(arena) => write!(f, "unknown arena {arena}"),
            ReplayError::UnknownCourse(course) => write!(f, "unknown course {course}"),
            ReplayError::CoursePrint {
                course,
                recorded,
                expected,
            } => write!(
                f,
                "course {course} changed since the recording (print {recorded:#018x}, this build \
                 has {expected:#018x})"
            ),
            ReplayError::PlayerCount(players) => {
                write!(
                    f,
                    "{players} players, expected 1 to {}",
                    sb_sim::MAX_PLAYERS
                )
            }
            ReplayError::GamePlayerCount {
                game,
                expected,
                got,
            } => write!(f, "{got} players for game {game}, which takes {expected}"),
            ReplayError::GamePlayerRange {
                game,
                min,
                max,
                got,
            } => write_player_range(f, game, min, max, got),
            ReplayError::InvalidInputBits { step, slot, bits } => write!(
                f,
                "invalid input bits {bits:#06x} for slot {slot} at step {step}"
            ),
        }
    }
}

impl std::error::Error for ReplayError {}

/// Why [`crate::Replay::new`] refuses its data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildError {
    /// Player count outside 1 to 8.
    PlayerCount(u8),
    /// Player count from 1 to 8, but not the one the game requires.
    GamePlayerCount { game: u8, expected: u8, got: u8 },
    /// Player count from 1 to 8, but outside the range of the game (Last Stand: 2 to 8).
    GamePlayerRange { game: u8, min: u8, max: u8, got: u8 },
    /// A step (from 1) without one input per player.
    InputCount { step: u32, expected: u8, got: usize },
    /// More than `u32::MAX` steps.
    TooManySteps,
    /// Not one checkpoint per checkpoint step ([`crate::checkpoint_steps`]).
    CheckpointCount { expected: u32, got: usize },
    /// Checkpoint `index` is not at the expected step.
    CheckpointStep {
        index: usize,
        expected: u32,
        got: u32,
    },
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            BuildError::PlayerCount(players) => {
                write!(
                    f,
                    "{players} players, expected 1 to {}",
                    sb_sim::MAX_PLAYERS
                )
            }
            BuildError::GamePlayerCount {
                game,
                expected,
                got,
            } => write!(f, "{got} players for game {game}, which takes {expected}"),
            BuildError::GamePlayerRange {
                game,
                min,
                max,
                got,
            } => write_player_range(f, game, min, max, got),
            BuildError::InputCount {
                step,
                expected,
                got,
            } => write!(f, "step {step} has {got} inputs, expected {expected}"),
            BuildError::TooManySteps => write!(f, "more than {} steps", u32::MAX),
            BuildError::CheckpointCount { expected, got } => {
                write!(f, "{got} checkpoints, expected {expected}")
            }
            BuildError::CheckpointStep {
                index,
                expected,
                got,
            } => write!(
                f,
                "checkpoint {index} is at step {got}, expected step {expected}"
            ),
        }
    }
}

impl std::error::Error for BuildError {}

/// Why [`crate::Recorder`] refuses a step. The recorder is left as it was: under rollback,
/// only confirmed steps are given, once each and in order (spec 002, edge cases).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordError {
    /// Player count of the header outside 1 to 8.
    PlayerCount(u8),
    /// Player count of the header from 1 to 8, but not the one the game requires.
    GamePlayerCount { game: u8, expected: u8, got: u8 },
    /// Player count from 1 to 8, but outside the range of the game (Last Stand: 2 to 8).
    GamePlayerRange { game: u8, min: u8, max: u8, got: u8 },
    /// `step` is already recorded (or is 0, the state before the first step); `expected` is
    /// the next step to record.
    StepRepeated { step: u32, expected: u32 },
    /// `step` comes after `expected`, the next step to record: steps are missing.
    StepSkipped { step: u32, expected: u32 },
    /// Not one input per player.
    InputCount { step: u32, expected: u8, got: usize },
}

impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            RecordError::PlayerCount(players) => {
                write!(
                    f,
                    "{players} players, expected 1 to {}",
                    sb_sim::MAX_PLAYERS
                )
            }
            RecordError::GamePlayerCount {
                game,
                expected,
                got,
            } => write!(f, "{got} players for game {game}, which takes {expected}"),
            RecordError::GamePlayerRange {
                game,
                min,
                max,
                got,
            } => write_player_range(f, game, min, max, got),
            RecordError::StepRepeated { step, expected } => write!(
                f,
                "step {step} is already recorded, the next step to record is {expected}"
            ),
            RecordError::StepSkipped { step, expected } => write!(
                f,
                "step {step} given before step {expected}, the next step to record"
            ),
            RecordError::InputCount {
                step,
                expected,
                got,
            } => write!(f, "step {step} has {got} inputs, expected {expected}"),
        }
    }
}

impl std::error::Error for RecordError {}

/// Why a replay is refused before its first step is played back. A wrong checkpoint is not
/// an error but the result of the playback ([`crate::Verdict::Diverged`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackError {
    /// Player count of the header outside 1 to 8: the game cannot be created.
    PlayerCount(u8),
    /// Player count of the header from 1 to 8, but not the one the game requires: the game
    /// cannot be created either.
    GamePlayerCount { game: u8, expected: u8, got: u8 },
    /// Player count from 1 to 8, but outside the range of the game (Last Stand: 2 to 8).
    GamePlayerRange { game: u8, min: u8, max: u8, got: u8 },
    /// More steps than [`crate::MAX_PLAYBACK_STEPS`]. A short and valid file can announce
    /// billions of steps (runs of 65 535 steps): the playback refuses it, the format does not.
    TooManySteps { steps: u32, max: u32 },
    /// The game given to the playback has already played `step` steps.
    GameNotAtStart { step: u32 },
}

impl fmt::Display for PlaybackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            PlaybackError::PlayerCount(players) => {
                write!(
                    f,
                    "{players} players, expected 1 to {}",
                    sb_sim::MAX_PLAYERS
                )
            }
            PlaybackError::GamePlayerCount {
                game,
                expected,
                got,
            } => write!(f, "{got} players for game {game}, which takes {expected}"),
            PlaybackError::GamePlayerRange {
                game,
                min,
                max,
                got,
            } => write_player_range(f, game, min, max, got),
            PlaybackError::TooManySteps { steps, max } => write!(
                f,
                "replay of {steps} steps, the playback stops at {max} steps (24 hours)"
            ),
            PlaybackError::GameNotAtStart { step } => write!(
                f,
                "the game has already played {step} steps, a playback starts at step 0"
            ),
        }
    }
}

impl std::error::Error for PlaybackError {}

impl ReplayError {
    /// The reason in French, for a person: no prefix, no final full stop; the caller writes
    /// « Refusé : » before it. The text printed by `replay-check` (ADR 0017, point 2).
    pub fn message_fr(&self) -> String {
        match *self {
            ReplayError::UnknownMagic(magic) => {
                format!("ce n'est pas un replay (début {magic:02x?}, attendu « SBRP »)")
            }
            ReplayError::UnknownFormatVersion(version) => format!(
                "version de format {version} inconnue (ce build lit la version {})",
                crate::FORMAT_VERSION
            ),
            ReplayError::Truncated => "fichier tronqué".to_owned(),
            ReplayError::TrailingBytes { extra } => {
                format!("{extra} octets en trop après la fin du replay")
            }
            ReplayError::ZeroLengthRun { step } => format!("plage de 0 pas au pas {step}"),
            ReplayError::RunExceedsStepCount {
                step,
                duration,
                step_count,
            } => format!(
                "plage de {duration} pas au pas {step}, plus longue que le replay ({step_count} pas)"
            ),
            ReplayError::DurationSumMismatch { sum, step_count } => {
                format!("les plages couvrent au moins {sum} pas, le replay en a {step_count}")
            }
            ReplayError::ZeroCheckpointInterval => {
                "intervalle des points de contrôle de 0".to_owned()
            }
            ReplayError::FileHashMismatch { stored, computed } => {
                format!(
                    "fichier abîmé (empreinte du fichier {computed:016x}, attendue {stored:016x})"
                )
            }
            ReplayError::SimVersion { recorded, expected } => format!(
                "enregistré avec la version {recorded} de la simulation, ce build a la version \
                 {expected}"
            ),
            ReplayError::UnknownGame(game) => format!("jeu {game} inconnu"),
            ReplayError::UnexpectedOptionsLength { game, length } => {
                format!("options de {length} octets inattendues pour le jeu {game}")
            }
            ReplayError::UnknownArena(arena) => format!("arène {arena} inconnue"),
            ReplayError::UnknownCourse(course) => format!("parcours {course} inconnu"),
            ReplayError::CoursePrint {
                course,
                recorded,
                expected,
            } => format!(
                "parcours {course} modifié depuis l'enregistrement (empreinte {recorded:016x}, ce \
                 build a {expected:016x})"
            ),
            ReplayError::PlayerCount(players) => {
                format!("{players} joueurs, attendu de 1 à {}", sb_sim::MAX_PLAYERS)
            }
            ReplayError::GamePlayerCount {
                game,
                expected,
                got,
            } => format!("{got} joueurs pour le jeu {game}, qui en demande {expected}"),
            ReplayError::GamePlayerRange {
                game,
                min,
                max,
                got,
            } => player_range_fr(game, min, max, got),
            ReplayError::InvalidInputBits { step, slot, bits } => {
                format!("entrée invalide {bits:#06x} pour le joueur {slot} au pas {step}")
            }
        }
    }
}

impl PlaybackError {
    /// The reason in French, as [`ReplayError::message_fr`].
    pub fn message_fr(&self) -> String {
        match *self {
            PlaybackError::PlayerCount(players) => {
                format!("{players} joueurs, attendu de 1 à {}", sb_sim::MAX_PLAYERS)
            }
            PlaybackError::GamePlayerCount {
                game,
                expected,
                got,
            } => format!("{got} joueurs pour le jeu {game}, qui en demande {expected}"),
            PlaybackError::GamePlayerRange {
                game,
                min,
                max,
                got,
            } => player_range_fr(game, min, max, got),
            PlaybackError::TooManySteps { steps, max } => {
                format!("replay de {steps} pas, la relecture s'arrête à {max} pas (24 heures)")
            }
            PlaybackError::GameNotAtStart { step } => {
                format!("le jeu a déjà joué {step} pas, une relecture part du pas 0")
            }
        }
    }
}
