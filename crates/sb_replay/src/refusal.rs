//! Refus unique du fantôme et du rejeu de vérification (ADR 0017, point 2 ; spec 007,
//! critères 11 et 13). [`Refusal`] enveloppe les erreurs existantes sans les changer, et ajoute
//! les refus que ni le format ni la relecture ne connaissent : fichier trop gros, replay trop
//! long, écart à un point de contrôle, panique de la simulation.
//!
//! L'ordre des variantes est celui des contrôles : taille, format, nombre de pas, création de la
//! relecture, pas rejoués. Les variantes `Diverged` et `Panicked` ne sont produites par aucun
//! code de cette tâche : le rejeu gardé arrive avec la tâche 3.
//!
//! [`Limits`] n'a pas de valeur par défaut : les limites d'un fichier reçu d'ailleurs attendent
//! Tom (spec 007, T12). [`Limits::UNLIMITED`] n'ajoute rien au plafond de 24 h de la relecture.

use std::fmt;

use crate::{Divergence, MAX_PLAYBACK_STEPS, PlaybackError, ReplayError};

/// Bounds on a replay that does not come from this build: checked before reading a byte
/// (`max_bytes`) and before playing a step (`max_steps`). No `Default` on purpose (ADR 0017).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub max_bytes: usize,
    pub max_steps: u32,
}

impl Limits {
    /// No bound besides the existing one: any size, [`MAX_PLAYBACK_STEPS`] steps. For the tool
    /// and for a file the player wrote himself.
    pub const UNLIMITED: Limits = Limits {
        max_bytes: usize::MAX,
        max_steps: MAX_PLAYBACK_STEPS,
    };
}

/// Why a ghost or a verification refuses a replay. The variants follow the order of the checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// More than `max` bytes; refused before reading any byte.
    TooLarge { bytes: usize, max: usize },
    /// Refused by the format ([`crate::Replay::from_bytes`]), another `SIM_VERSION` included.
    Format(ReplayError),
    /// More than `max` steps; refused before playing any step.
    TooLong { steps: u32, max: u32 },
    /// Refused by the playback before its first step.
    Playback(PlaybackError),
    /// A checkpoint differs.
    Diverged(Divergence),
    /// The simulation panicked while playing back `step` (from 1); `message` is the payload of
    /// the panic when it is text.
    Panicked { step: u32, message: String },
}

impl Refusal {
    /// The reason in French, for a person: no prefix, no final full stop; the caller writes
    /// « Refusé : » before it. A tool text: what a player reads in a menu is not decided here.
    pub fn message_fr(&self) -> String {
        match self {
            Refusal::TooLarge { bytes, max } => {
                format!("fichier de {bytes} octets, la limite est de {max} octets")
            }
            Refusal::Format(error) => error.message_fr(),
            Refusal::TooLong { steps, max } => {
                format!("replay de {steps} pas, la limite est de {max} pas")
            }
            Refusal::Playback(error) => error.message_fr(),
            Refusal::Diverged(divergence) => format!(
                "écart au point de contrôle {} (pas {}) : somme de l'état {:016x}, attendue \
                 {:016x} ; empreinte des pas {:016x}, attendue {:016x}",
                divergence.index + 1,
                divergence.step(),
                divergence.actual.state,
                divergence.expected.state,
                divergence.actual.digest,
                divergence.expected.digest
            ),
            Refusal::Panicked { step, message } => {
                format!("la simulation s'est arrêtée sur une erreur au pas {step} ({message})")
            }
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::TooLarge { bytes, max } => {
                write!(f, "replay file of {bytes} bytes, the limit is {max} bytes")
            }
            Refusal::Format(error) => error.fmt(f),
            Refusal::TooLong { steps, max } => {
                write!(f, "replay of {steps} steps, the limit is {max} steps")
            }
            Refusal::Playback(error) => error.fmt(f),
            Refusal::Diverged(divergence) => divergence.fmt(f),
            Refusal::Panicked { step, message } => {
                write!(f, "the simulation panicked at step {step} ({message})")
            }
        }
    }
}

impl std::error::Error for Refusal {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Refusal::Format(error) => Some(error),
            Refusal::Playback(error) => Some(error),
            _ => None,
        }
    }
}

impl From<ReplayError> for Refusal {
    fn from(error: ReplayError) -> Self {
        Refusal::Format(error)
    }
}

impl From<PlaybackError> for Refusal {
    fn from(error: PlaybackError) -> Self {
        Refusal::Playback(error)
    }
}

impl From<Divergence> for Refusal {
    fn from(divergence: Divergence) -> Self {
        Refusal::Diverged(divergence)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Checkpoint;

    fn divergence() -> Divergence {
        Divergence {
            index: 2,
            expected: Checkpoint {
                step: 180,
                state: 0x1111,
                digest: 0x2222,
            },
            actual: Checkpoint {
                step: 180,
                state: 0xaaaa,
                digest: 0x2222,
            },
        }
    }

    #[test]
    fn unlimited_adds_no_bound_to_the_playback_ceiling() {
        assert_eq!(Limits::UNLIMITED.max_bytes, usize::MAX);
        assert_eq!(Limits::UNLIMITED.max_steps, MAX_PLAYBACK_STEPS);
    }

    #[test]
    fn conversions_wrap_without_changing_the_error() {
        let format = ReplayError::SimVersion {
            recorded: 2,
            expected: 3,
        };
        assert_eq!(Refusal::from(format), Refusal::Format(format));
        let playback = PlaybackError::GameNotAtStart { step: 4 };
        assert_eq!(Refusal::from(playback), Refusal::Playback(playback));
        assert_eq!(Refusal::from(divergence()), Refusal::Diverged(divergence()));
    }

    #[test]
    fn a_wrapped_error_keeps_its_texts() {
        let errors = [
            ReplayError::Truncated,
            ReplayError::SimVersion {
                recorded: 41,
                expected: 73,
            },
        ];
        for error in errors {
            let refusal = Refusal::from(error);
            assert_eq!(refusal.message_fr(), error.message_fr());
            assert_eq!(refusal.to_string(), error.to_string());
        }
        // Spec 007, criterion 9: both versions are in the text.
        let text = Refusal::from(errors[1]).message_fr();
        assert!(text.contains("41") && text.contains("73"), "{text}");

        let error = PlaybackError::TooManySteps { steps: 9, max: 8 };
        assert_eq!(Refusal::from(error).message_fr(), error.message_fr());
        assert_eq!(Refusal::from(error).to_string(), error.to_string());
    }

    #[test]
    fn the_new_refusals_have_the_texts_of_adr_0017() {
        assert_eq!(
            Refusal::TooLarge {
                bytes: 5000,
                max: 4096
            }
            .message_fr(),
            "fichier de 5000 octets, la limite est de 4096 octets"
        );
        assert_eq!(
            Refusal::TooLong {
                steps: 2701,
                max: 2700
            }
            .message_fr(),
            "replay de 2701 pas, la limite est de 2700 pas"
        );
        assert_eq!(
            Refusal::Diverged(divergence()).message_fr(),
            "écart au point de contrôle 3 (pas 180) : somme de l'état 000000000000aaaa, attendue \
             0000000000001111 ; empreinte des pas 0000000000002222, attendue 0000000000002222"
        );
        assert_eq!(
            Refusal::Panicked {
                step: 12,
                message: "boom".to_owned()
            }
            .message_fr(),
            "la simulation s'est arrêtée sur une erreur au pas 12 (boom)"
        );
    }

    #[test]
    fn every_refusal_has_a_distinct_text_in_each_language() {
        let refusals = [
            Refusal::TooLarge { bytes: 9, max: 8 },
            Refusal::Format(ReplayError::Truncated),
            Refusal::TooLong { steps: 9, max: 8 },
            Refusal::Playback(PlaybackError::TooManySteps { steps: 9, max: 8 }),
            Refusal::Diverged(divergence()),
            Refusal::Panicked {
                step: 1,
                message: "x".to_owned(),
            },
        ];
        let mut french = Vec::new();
        let mut english = Vec::new();
        for refusal in &refusals {
            let (fr, en) = (refusal.message_fr(), refusal.to_string());
            assert!(!fr.is_empty() && !en.is_empty());
            assert!(!fr.ends_with('.') && !fr.starts_with("Refusé"), "{fr}");
            assert!(!french.contains(&fr), "{fr}");
            assert!(!english.contains(&en), "{en}");
            french.push(fr);
            english.push(en);
        }
        use std::error::Error as _;
        assert!(refusals[1].source().is_some());
        assert!(refusals[3].source().is_some());
        assert!(refusals[0].source().is_none());
    }
}
