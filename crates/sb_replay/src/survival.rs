//! Temps vérifié d'un solo de Hop (spec 017, critère 11) : le replay est rejoué en entier, comme
//! par [`crate::verify_replay`], puis le pas de l'élimination est lu dans le jeu final. Rien de ce
//! résultat n'est lu dans le fichier, qui ne contient aucun temps. Le pendant, pour un temps tenu,
//! de [`crate::verify_record`], qui lit un temps d'arrivée.
//!
//! Refus, dans l'ordre : fichier trop gros, autre jeu, format, trop de pas, plus d'un joueur, autre
//! graine que [`HOP_SOLO_SEED`], relecture, point de contrôle faux ou panique, joueur encore debout.
//! Tout ce que dit l'en-tête est donc refusé avant de jouer un pas.
//!
//! Un solo n'a pas de fin : rien dans le jeu ne borne sa durée. Le plafond est ici
//! ([`MAX_SURVIVAL_STEPS`]), plus bas que les 24 h de toute relecture (ADR 0008).

use std::fmt;

use sb_sim::HOP_SOLO_SEED;

use crate::ghost::guard;
use crate::verify::play_to_end;
use crate::{Ghost, HOP_GAME_ID, Limits, Refusal, Replay, VerifiedRun};

/// (P) Longest solo of Hop whose time is verified: one hour at 60 steps per second, steps after
/// the elimination included.
pub const MAX_SURVIVAL_STEPS: u32 = 60 * 60 * 60;

/// A solo of Hop, played back in full until its player is eliminated: everything but the header
/// and the step count of `run` is computed by the simulation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedSurvival {
    pub run: VerifiedRun,
    /// Step of the elimination.
    pub eliminated_at: u32,
    /// Time held, in milliseconds: `eliminated_at × 50 / 3`, rounded down.
    pub time_ms: i32,
}

/// Why [`verify_survival`] refuses a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SurvivalRefusal {
    /// The replay itself is refused, as by [`crate::verify_replay`].
    Replay(Refusal),
    /// A replay of a game without a time held.
    NotASurvivalGame { game: u8 },
    /// A round of several players.
    NotSolo { players: u8 },
    /// A solo on other passes than those of everyone.
    WrongSeed { seed: u64 },
    /// The replay is right, but its player still stands after the `steps` steps of the file.
    StillStanding { steps: u32 },
}

impl SurvivalRefusal {
    /// The reason in French, as [`Refusal::message_fr`].
    pub fn message_fr(&self) -> String {
        match self {
            SurvivalRefusal::Replay(refusal) => refusal.message_fr(),
            SurvivalRefusal::NotASurvivalGame { game } => {
                format!("le jeu {game} n'a pas de record de temps tenu")
            }
            SurvivalRefusal::NotSolo { players } => {
                format!("un record se joue seul, ce replay a {players} joueurs")
            }
            SurvivalRefusal::WrongSeed { seed } => {
                format!("un record se joue avec la graine {HOP_SOLO_SEED}, ce replay a la {seed}")
            }
            SurvivalRefusal::StillStanding { steps } => {
                format!("le joueur est encore debout à la fin du replay ({steps} pas)")
            }
        }
    }
}

impl fmt::Display for SurvivalRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SurvivalRefusal::Replay(refusal) => refusal.fmt(f),
            SurvivalRefusal::NotASurvivalGame { game } => {
                write!(f, "game {game} has no survival record")
            }
            SurvivalRefusal::NotSolo { players } => {
                write!(
                    f,
                    "a record is played alone, this replay has {players} players"
                )
            }
            SurvivalRefusal::WrongSeed { seed } => write!(
                f,
                "a record is played with the seed {HOP_SOLO_SEED}, this replay has {seed}"
            ),
            SurvivalRefusal::StillStanding { steps } => {
                write!(f, "the player still stands after the {steps} steps")
            }
        }
    }
}

impl std::error::Error for SurvivalRefusal {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            SurvivalRefusal::Replay(refusal) => Some(refusal),
            _ => None,
        }
    }
}

impl From<Refusal> for SurvivalRefusal {
    fn from(refusal: Refusal) -> Self {
        SurvivalRefusal::Replay(refusal)
    }
}

/// Plays back the replay of a solo of Hop and gives the time held. Refuses it, without panicking
/// whatever the bytes, in the order of the module doc. `limits.max_steps` is lowered to
/// [`MAX_SURVIVAL_STEPS`]. Steps after the elimination are accepted: they change nothing.
pub fn verify_survival(bytes: &[u8], limits: Limits) -> Result<VerifiedSurvival, SurvivalRefusal> {
    if bytes.len() > limits.max_bytes {
        return Err(SurvivalRefusal::Replay(Refusal::TooLarge {
            bytes: bytes.len(),
            max: limits.max_bytes,
        }));
    }
    // A header that cannot be read is refused below, by the format.
    if let Ok(info) = Replay::peek(bytes)
        && info.game != HOP_GAME_ID
    {
        return Err(SurvivalRefusal::NotASurvivalGame { game: info.game });
    }
    let limits = Limits {
        max_steps: limits.max_steps.min(MAX_SURVIVAL_STEPS),
        ..limits
    };
    let ghost = Ghost::from_bytes(bytes, limits)?;
    let header = *ghost.replay().header();
    if header.players != 1 {
        return Err(SurvivalRefusal::NotSolo {
            players: header.players,
        });
    }
    if header.seed != HOP_SOLO_SEED {
        return Err(SurvivalRefusal::WrongSeed { seed: header.seed });
    }
    let (run, game) = play_to_end(ghost)?;
    let Some(hop) = game.as_hop() else {
        let game = run.header.game.game_id();
        return Err(SurvivalRefusal::NotASurvivalGame { game });
    };
    let eliminated_at = guard(|| hop.hopper_view(0).eliminated_at, run.steps)?;
    if eliminated_at == 0 {
        return Err(SurvivalRefusal::StillStanding { steps: run.steps });
    }
    Ok(VerifiedSurvival {
        run,
        eliminated_at,
        time_ms: time_ms(eliminated_at),
    })
}

/// Milliseconds of `steps` steps, rounded down, as for the Parkour.
fn time_ms(steps: u32) -> i32 {
    // At most one hour of steps: 10 800 000 before the division.
    i32::try_from(steps * 50 / 3).expect("a verified solo lasts at most MAX_SURVIVAL_STEPS")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_is_rounded_down_to_the_millisecond() {
        for (steps, ms) in [
            (1, 16),
            (2, 33),
            (3, 50),
            (240, 4_000),
            (MAX_SURVIVAL_STEPS, 3_600_000),
        ] {
            assert_eq!(time_ms(steps), ms, "{steps}");
        }
    }
}
