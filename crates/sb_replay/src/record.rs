//! Temps vérifié d'un essai de Parkour (ADR 0023, point 8 ; spec 007, critère 28) : le replay est
//! rejoué en entier, comme par [`crate::verify_replay`], puis le temps et les temps de passage sont
//! lus dans le jeu final. Rien de ce résultat n'est lu dans le fichier, qui ne contient aucun temps.
//!
//! Un essai qui n'atteint pas l'arrivée est un replay valide (`verify_replay` réussit) mais pas un
//! record : il est refusé ici. Refus, dans l'ordre : fichier trop gros, autre jeu, format, trop de
//! pas, relecture, point de contrôle faux ou panique, pas d'arrivée. L'autre jeu passe avant le
//! plafond de pas, sinon un long Sabre serait « trop long ».

use std::fmt;

use sb_sim::{CourseId, MAX_GATES, MAX_RUN_STEPS, RunStatus};

use crate::ghost::guard;
use crate::verify::play_to_end;
use crate::{GameSetup, Ghost, Limits, PARKOUR_GAME_ID, Refusal, Replay, VerifiedRun};

/// A run of the Parkour that reaches the finish, played back in full: everything but the header
/// and the step count of `run` is computed by the simulation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedRecord {
    pub run: VerifiedRun,
    pub course: CourseId,
    /// Time at the finish, in milliseconds.
    pub time_ms: i32,
    pub gates_passed: u8,
    /// Split times. Only the first `gates_passed` ones have a meaning.
    pub gate_ms: [i32; MAX_GATES],
}

/// Why [`verify_record`] refuses a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordRefusal {
    /// The replay itself is refused, as by [`crate::verify_replay`].
    Replay(Refusal),
    /// A replay of a game without a time.
    NotARecordGame { game: u8 },
    /// The replay is right, but its run does not reach the finish: how it is after the `steps`
    /// steps of the file.
    NoFinish { status: RunStatus, steps: u32 },
}

impl RecordRefusal {
    /// The reason in French, as [`Refusal::message_fr`].
    pub fn message_fr(&self) -> String {
        match self {
            RecordRefusal::Replay(refusal) => refusal.message_fr(),
            RecordRefusal::NotARecordGame { game } => {
                format!("le jeu {game} n'a pas de record de temps")
            }
            RecordRefusal::NoFinish { status, steps } => {
                let end = match status {
                    RunStatus::Running => "encore en cours",
                    RunStatus::Spiked => "mort sur des piques",
                    RunStatus::OutOfBounds => "sorti des limites du parcours",
                    RunStatus::TimedOut => "5 minutes écoulées",
                    // Never built by `verify_record`.
                    RunStatus::Finished => "état incohérent",
                };
                format!("l'essai n'atteint pas l'arrivée ({end}, replay de {steps} pas)")
            }
        }
    }
}

impl fmt::Display for RecordRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RecordRefusal::Replay(refusal) => refusal.fmt(f),
            RecordRefusal::NotARecordGame { game } => {
                write!(f, "game {game} has no time record")
            }
            RecordRefusal::NoFinish { status, steps } => write!(
                f,
                "the run does not reach the finish ({status:?} after {steps} steps)"
            ),
        }
    }
}

impl std::error::Error for RecordRefusal {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            RecordRefusal::Replay(refusal) => Some(refusal),
            _ => None,
        }
    }
}

impl From<Refusal> for RecordRefusal {
    fn from(refusal: Refusal) -> Self {
        RecordRefusal::Replay(refusal)
    }
}

/// Plays back the replay of a run of the Parkour and gives its time. Refuses it, without
/// panicking whatever the bytes, in the order of the module doc. `limits.max_steps` is lowered to
/// the longest run ([`MAX_RUN_STEPS`]). Steps after the finish are accepted: they change nothing.
pub fn verify_record(bytes: &[u8], limits: Limits) -> Result<VerifiedRecord, RecordRefusal> {
    if bytes.len() > limits.max_bytes {
        return Err(RecordRefusal::Replay(Refusal::TooLarge {
            bytes: bytes.len(),
            max: limits.max_bytes,
        }));
    }
    // A header that cannot be read is refused below, by the format.
    if let Ok(info) = Replay::peek(bytes)
        && info.game != PARKOUR_GAME_ID
    {
        return Err(RecordRefusal::NotARecordGame { game: info.game });
    }
    let limits = Limits {
        max_steps: limits.max_steps.min(MAX_RUN_STEPS),
        ..limits
    };
    let (run, game) = play_to_end(Ghost::from_bytes(bytes, limits)?)?;
    let (GameSetup::Parkour { course }, Some(parkour)) = (run.header.game, game.as_parkour())
    else {
        let game = run.header.game.game_id();
        return Err(RecordRefusal::NotARecordGame { game });
    };
    let view = guard(|| parkour.run_view(), run.steps)?;
    if view.status != RunStatus::Finished {
        return Err(RecordRefusal::NoFinish {
            status: view.status,
            steps: run.steps,
        });
    }
    Ok(VerifiedRecord {
        run,
        course,
        time_ms: view.elapsed_ms,
        gates_passed: view.gates_passed,
        gate_ms: view.gate_ms,
    })
}
