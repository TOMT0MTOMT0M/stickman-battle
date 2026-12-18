//! Lecture du format texte du replay de référence de la spec 001
//! (`crates/sb_sim/tests/reference_replay/*.txt`, décrit en tête de
//! `crates/sb_sim/tests/reference_replay.rs`), et conversion au format de l'ADR 0008 (spec 002,
//! tâche 6, critère 16).
//!
//! Le texte se lit ligne par ligne (`#` : commentaire, lignes vides ignorées) :
//!
//! - `sim_version <n>`, `arena <TestArena|TestTrack>`, `players <n>`, `seed <n>`, une fois chacun ;
//! - `<k> <bits>…` : les mêmes entrées pendant `k` pas (`k` > 0), un `StepInput::to_bits` en
//!   hexadécimal par joueur ;
//! - `sum <pas> <somme> <empreinte>` (hexadécimal) : un point de contrôle.
//!
//! La lecture ne panique jamais : chaque refus est une [`TextError`] avec le numéro de la ligne
//! (à partir de 1). Les points de contrôle sont RECOPIÉS du texte, jamais recalculés : la
//! conversion ([`TextReplay::to_replay`]) vérifie seulement qu'ils tombent aux pas de
//! [`crate::checkpoint_steps`] pour l'intervalle donné.
//!
//! [`shifted_reference_inputs`] fabrique les « entrées de référence décalées » de la spec 002,
//! qui servent aux replays figés de `sb_replay` (tâche 6) et au test de synchronisation de
//! `sb_net` (tâche 7).

use std::fmt;
use std::num::NonZeroU16;

use sb_sim::{ArenaId, MAX_PLAYERS, SIM_VERSION, StepInput};

use crate::{BuildError, Checkpoint, GameSetup, Header, Replay, checkpoint_steps};

/// (H) Checkpoint interval of the reference replay of spec 001: `CHECKPOINT_EVERY` in
/// `crates/sb_sim/tests/reference_replay.rs`. Its `sum` lines fall every 10 steps and after the
/// last one.
pub const REFERENCE_TEXT_INTERVAL: NonZeroU16 = NonZeroU16::new(10).unwrap();

/// Why a reference replay text is refused, with the line (from 1) when there is one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextError {
    /// The first word of the line is neither a keyword nor a step count.
    UnknownKeyword { line: usize, word: String },
    /// Not the number of words the line needs.
    WordCount {
        line: usize,
        expected: usize,
        got: usize,
    },
    /// A word that is not a number of the expected base and size.
    InvalidNumber { line: usize, word: String },
    /// Arena name other than `TestArena` and `TestTrack`.
    UnknownArena { line: usize, name: String },
    /// `sim_version`, `arena`, `players` or `seed` given a second time.
    Repeated { line: usize, field: &'static str },
    /// Player count outside 1 to 8.
    PlayerCount { line: usize, players: u64 },
    /// An input line before the `players` line.
    InputsBeforePlayers { line: usize },
    /// An input line of 0 steps.
    ZeroLengthRun { line: usize },
    /// Input bits that `StepInput::from_bits` refuses; `slot` from 0.
    InvalidInputBits { line: usize, slot: usize, bits: u16 },
    /// The input lines add up past `u32::MAX` steps.
    TooManySteps { line: usize },
    /// A header line is missing.
    Missing { field: &'static str },
    // Conversion.
    /// Recorded with other simulation rules: converting it would relabel it.
    SimVersion {
        line: usize,
        recorded: u32,
        expected: u32,
    },
    /// The `sum` line is not at the step of the interval asked for.
    CheckpointStep {
        line: usize,
        expected: u32,
        got: u32,
    },
    /// Not one `sum` line per checkpoint step of the interval asked for.
    CheckpointCount { expected: usize, got: usize },
    /// Refused by [`Replay::new`]; the checks above come first, so it should not happen.
    Build(BuildError),
}

impl fmt::Display for TextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TextError::UnknownKeyword { line, word } => {
                write!(f, "line {line}: unknown keyword {word:?}")
            }
            TextError::WordCount {
                line,
                expected,
                got,
            } => write!(f, "line {line}: {got} words, expected {expected}"),
            TextError::InvalidNumber { line, word } => {
                write!(f, "line {line}: invalid number {word:?}")
            }
            TextError::UnknownArena { line, name } => {
                write!(f, "line {line}: unknown arena {name:?}")
            }
            TextError::Repeated { line, field } => {
                write!(f, "line {line}: {field} given a second time")
            }
            TextError::PlayerCount { line, players } => write!(
                f,
                "line {line}: {players} players, expected 1 to {MAX_PLAYERS}"
            ),
            TextError::InputsBeforePlayers { line } => {
                write!(f, "line {line}: inputs before the players line")
            }
            TextError::ZeroLengthRun { line } => write!(f, "line {line}: inputs for 0 steps"),
            TextError::InvalidInputBits { line, slot, bits } => write!(
                f,
                "line {line}: invalid input bits {bits:#05x} for slot {slot}"
            ),
            TextError::TooManySteps { line } => {
                write!(f, "line {line}: more than {} steps", u32::MAX)
            }
            TextError::Missing { field } => write!(f, "no {field} line"),
            TextError::SimVersion {
                line,
                recorded,
                expected,
            } => write!(
                f,
                "line {line}: recorded with simulation version {recorded}, this build has \
                 version {expected}"
            ),
            TextError::CheckpointStep {
                line,
                expected,
                got,
            } => write!(
                f,
                "line {line}: checkpoint at step {got}, expected step {expected}"
            ),
            TextError::CheckpointCount { expected, got } => {
                write!(f, "{got} sum lines, expected {expected}")
            }
            TextError::Build(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for TextError {}

/// `count` steps with the same inputs, one per player.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TextRun {
    count: u32,
    inputs: Vec<StepInput>,
}

/// A reference replay text, read. Invariants: 1 to 8 players, one input per player at each
/// step, at most `u32::MAX` steps. The checkpoints are those of the `sum` lines, as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextReplay {
    sim_version: u32,
    sim_version_line: usize,
    arena: ArenaId,
    players: u8,
    seed: u64,
    step_count: u32,
    runs: Vec<TextRun>,
    checkpoints: Vec<Checkpoint>,
    /// Line of each checkpoint.
    checkpoint_lines: Vec<usize>,
}

impl TextReplay {
    /// Reads a reference replay text. Refuses it, without panicking, with the first error
    /// found in line order, then a missing header line.
    pub fn parse(text: &str) -> Result<Self, TextError> {
        let mut sim_version: Option<(u32, usize)> = None;
        let mut arena: Option<ArenaId> = None;
        let mut players: Option<u8> = None;
        let mut seed: Option<u64> = None;
        let mut step_count: u32 = 0;
        let mut runs = Vec::new();
        let mut checkpoints = Vec::new();
        let mut checkpoint_lines = Vec::new();

        for (index, raw) in text.lines().enumerate() {
            let line = index + 1;
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let words: Vec<&str> = trimmed.split_whitespace().collect();
            let count_words = |expected: usize| {
                if words.len() == expected {
                    Ok(())
                } else {
                    Err(TextError::WordCount {
                        line,
                        expected,
                        got: words.len(),
                    })
                }
            };
            // `words` is not empty: the line has a non-blank character.
            match words[0] {
                "sim_version" => {
                    count_words(2)?;
                    let value = decimal::<u32>(line, words[1])?;
                    set_once(&mut sim_version, (value, line), line, "sim_version")?;
                }
                "arena" => {
                    count_words(2)?;
                    let value = match words[1] {
                        "TestArena" => ArenaId::TestArena,
                        "TestTrack" => ArenaId::TestTrack,
                        name => {
                            return Err(TextError::UnknownArena {
                                line,
                                name: name.to_owned(),
                            });
                        }
                    };
                    set_once(&mut arena, value, line, "arena")?;
                }
                "players" => {
                    count_words(2)?;
                    let value = decimal::<u64>(line, words[1])?;
                    let value = u8::try_from(value)
                        .ok()
                        .filter(|&n| (1..=MAX_PLAYERS).contains(&usize::from(n)))
                        .ok_or(TextError::PlayerCount {
                            line,
                            players: value,
                        })?;
                    set_once(&mut players, value, line, "players")?;
                }
                "seed" => {
                    count_words(2)?;
                    let value = decimal::<u64>(line, words[1])?;
                    set_once(&mut seed, value, line, "seed")?;
                }
                "sum" => {
                    count_words(4)?;
                    checkpoints.push(Checkpoint {
                        step: decimal::<u32>(line, words[1])?,
                        state: hex_u64(line, words[2])?,
                        digest: hex_u64(line, words[3])?,
                    });
                    checkpoint_lines.push(line);
                }
                first => {
                    if !first.starts_with(|c: char| c.is_ascii_digit()) {
                        return Err(TextError::UnknownKeyword {
                            line,
                            word: first.to_owned(),
                        });
                    }
                    let players = players.ok_or(TextError::InputsBeforePlayers { line })?;
                    count_words(1 + usize::from(players))?;
                    let count = decimal::<u32>(line, first)?;
                    if count == 0 {
                        return Err(TextError::ZeroLengthRun { line });
                    }
                    let mut inputs = Vec::with_capacity(usize::from(players));
                    for (slot, word) in words[1..].iter().enumerate() {
                        let bits = hex_u16(line, word)?;
                        let input = StepInput::from_bits(bits)
                            .ok_or(TextError::InvalidInputBits { line, slot, bits })?;
                        inputs.push(input);
                    }
                    step_count = step_count
                        .checked_add(count)
                        .ok_or(TextError::TooManySteps { line })?;
                    runs.push(TextRun { count, inputs });
                }
            }
        }

        let (sim_version, sim_version_line) = sim_version.ok_or(TextError::Missing {
            field: "sim_version",
        })?;
        Ok(TextReplay {
            sim_version,
            sim_version_line,
            arena: arena.ok_or(TextError::Missing { field: "arena" })?,
            players: players.ok_or(TextError::Missing { field: "players" })?,
            seed: seed.ok_or(TextError::Missing { field: "seed" })?,
            step_count,
            runs,
            checkpoints,
            checkpoint_lines,
        })
    }

    /// Simulation version written in the text, not checked by [`TextReplay::parse`].
    pub fn sim_version(&self) -> u32 {
        self.sim_version
    }

    pub fn arena(&self) -> ArenaId {
        self.arena
    }

    /// 1 to 8.
    pub fn players(&self) -> u8 {
        self.players
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Steps of the input lines, added up.
    pub fn step_count(&self) -> u32 {
        self.step_count
    }

    /// Inputs of each step in order, one slice per step (`inputs[slot]`).
    pub fn steps(&self) -> impl Iterator<Item = &[StepInput]> {
        self.runs.iter().flat_map(|run| {
            // `count` fits in a `u32`, which fits in a `usize` on the targets of the game.
            std::iter::repeat_n(
                run.inputs.as_slice(),
                usize::try_from(run.count).unwrap_or(usize::MAX),
            )
        })
    }

    /// Inputs of player `slot` (from 0) at each step. `None` if there is no such player.
    pub fn player_inputs(&self, slot: usize) -> Option<impl Iterator<Item = StepInput> + '_> {
        (slot < usize::from(self.players)).then(|| self.steps().map(move |inputs| inputs[slot]))
    }

    /// Checkpoints of the `sum` lines, as written, in file order.
    pub fn checkpoints(&self) -> &[Checkpoint] {
        &self.checkpoints
    }

    /// Header of the replay of ADR 0008 for this text: sandbox in its arena, its players and
    /// its seed, checkpoints every `interval` steps.
    pub fn header(&self, interval: NonZeroU16) -> Header {
        Header {
            game: GameSetup::Sandbox { arena: self.arena },
            players: self.players,
            seed: self.seed,
            checkpoint_interval: interval,
        }
    }

    /// The replay of ADR 0008 with the same header, the same inputs and the checkpoints
    /// COPIED from the `sum` lines, which must fall at the steps of [`checkpoint_steps`] for
    /// `interval` ([`REFERENCE_TEXT_INTERVAL`] for the reference replay). Refuses a text of
    /// another `SIM_VERSION`: the replay would carry the version of this build.
    pub fn to_replay(&self, interval: NonZeroU16) -> Result<Replay, TextError> {
        if self.sim_version != SIM_VERSION {
            return Err(TextError::SimVersion {
                line: self.sim_version_line,
                recorded: self.sim_version,
                expected: SIM_VERSION,
            });
        }
        let mut expected_count = 0;
        for step in checkpoint_steps(self.step_count, interval) {
            match self.checkpoints.get(expected_count) {
                Some(checkpoint) if checkpoint.step == step => expected_count += 1,
                Some(checkpoint) => {
                    return Err(TextError::CheckpointStep {
                        line: self.checkpoint_lines[expected_count],
                        expected: step,
                        got: checkpoint.step,
                    });
                }
                None => {
                    expected_count += 1;
                }
            }
        }
        if expected_count != self.checkpoints.len() {
            return Err(TextError::CheckpointCount {
                expected: expected_count,
                got: self.checkpoints.len(),
            });
        }
        Replay::new(
            self.header(interval),
            self.steps(),
            self.checkpoints.clone(),
        )
        .map_err(TextError::Build)
    }
}

/// The shifted reference inputs of spec 002 (`inputs[step - 1][slot]`, `steps` steps): the
/// player of slot `k` (from 0) gets the empty input for `k` steps, then `reference`, then the
/// empty input once it is over. With `steps = reference.len() + players - 1`, the last player
/// ends its reference at the last step.
pub fn shifted_reference_inputs(
    reference: &[StepInput],
    players: usize,
    steps: usize,
) -> Vec<Vec<StepInput>> {
    (0..steps)
        .map(|step| {
            (0..players)
                .map(|slot| {
                    step.checked_sub(slot)
                        .and_then(|index| reference.get(index))
                        .copied()
                        .unwrap_or_default()
                })
                .collect()
        })
        .collect()
}

/// Sets a header field read at `line`, refused the second time.
fn set_once<T>(
    field: &mut Option<T>,
    value: T,
    line: usize,
    name: &'static str,
) -> Result<(), TextError> {
    if field.is_some() {
        return Err(TextError::Repeated { line, field: name });
    }
    *field = Some(value);
    Ok(())
}

fn decimal<T: std::str::FromStr>(line: usize, word: &str) -> Result<T, TextError> {
    // Digits only: `FromStr` would also take a leading `+`.
    if !word.bytes().all(|b| b.is_ascii_digit()) {
        return Err(TextError::InvalidNumber {
            line,
            word: word.to_owned(),
        });
    }
    word.parse().map_err(|_| TextError::InvalidNumber {
        line,
        word: word.to_owned(),
    })
}

/// Hexadecimal digits only (`from_str_radix` would also take a leading `+`), at most 64 bits.
fn hex_u64(line: usize, word: &str) -> Result<u64, TextError> {
    let invalid = || TextError::InvalidNumber {
        line,
        word: word.to_owned(),
    };
    if !word.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid());
    }
    u64::from_str_radix(word, 16).map_err(|_| invalid())
}

/// Like [`hex_u64`], at most 16 bits.
fn hex_u16(line: usize, word: &str) -> Result<u16, TextError> {
    u16::try_from(hex_u64(line, word)?).map_err(|_| TextError::InvalidNumber {
        line,
        word: word.to_owned(),
    })
}
