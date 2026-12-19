//! Logique de l'outil `replay-check` (spec 002, critère 21) : vérifier à la main qu'un fichier
//! de replay se rejoue à l'identique.
//!
//! ```text
//! cargo run -p sb_replay --bin replay-check -- <fichier.sbr>
//! ```
//!
//! L'outil affiche le jeu, l'arène, le nombre de joueurs et le nombre de pas, puis
//! « identique », le premier écart (pas, sommes et empreintes attendues et obtenues) ou le refus
//! (fichier illisible, refusé par le format ou par la relecture). Codes de sortie : voir
//! [`CheckStatus::exit_code`]. Le texte et le code sont rendus par [`replay_check`], que les
//! tests appellent sans lancer de processus ; le binaire ne fait que les écrire.

use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::Path;

use sb_sim::ArenaId;

use crate::{GameSetup, Playback, PlaybackError, Replay, ReplayError, Verdict};

/// Outcome of a check, and the exit code of the tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckStatus {
    /// Every checkpoint matches.
    Identical,
    /// A checkpoint differs.
    Diverged,
    /// The file cannot be read, or the format or the playback refuses it.
    Refused,
    /// No file, or more than one argument.
    Usage,
}

impl CheckStatus {
    /// 0 only for an identical replay; 1 divergence, 2 refused, 3 wrong usage.
    pub fn exit_code(self) -> u8 {
        match self {
            CheckStatus::Identical => 0,
            CheckStatus::Diverged => 1,
            CheckStatus::Refused => 2,
            CheckStatus::Usage => 3,
        }
    }
}

/// What the tool prints, and how it ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckReport {
    pub status: CheckStatus,
    /// Text in French, one line per item, ending with a line break.
    pub text: String,
}

/// Help printed on a wrong usage.
pub const USAGE: &str = "\
Usage : replay-check <fichier.sbr>
Vérifie qu'un replay (ADR 0008) se rejoue à l'identique avec la simulation de ce build.
Codes de sortie : 0 identique, 1 écart, 2 fichier refusé, 3 mauvais usage.
";

/// The tool: `args` are the arguments after the program name. Reads the file and checks it.
pub fn replay_check<I>(args: I) -> CheckReport
where
    I: IntoIterator<Item = OsString>,
{
    let mut args = args.into_iter();
    let (Some(path), None) = (args.next(), args.next()) else {
        return CheckReport {
            status: CheckStatus::Usage,
            text: USAGE.to_owned(),
        };
    };
    let path = Path::new(&path);
    let name = path.display().to_string();
    match std::fs::read(path) {
        Ok(bytes) => check_replay_bytes(&name, &bytes),
        Err(error) => CheckReport {
            status: CheckStatus::Refused,
            text: format!("Fichier : {name}\nRefusé : lecture impossible ({error})\n"),
        },
    }
}

/// Checks the bytes of a replay file named `name` (only displayed).
pub fn check_replay_bytes(name: &str, bytes: &[u8]) -> CheckReport {
    let mut text = format!("Fichier : {name}\n");
    let replay = match Replay::from_bytes(bytes) {
        Ok(replay) => replay,
        Err(error) => {
            writeln!(text, "Refusé : {}", describe_replay_error(&error)).unwrap();
            return CheckReport {
                status: CheckStatus::Refused,
                text,
            };
        }
    };
    describe_header(&mut text, &replay);
    let mut playback = match Playback::from_replay(replay) {
        Ok(playback) => playback,
        Err(error) => {
            writeln!(text, "Refusé : {}", describe_playback_error(&error)).unwrap();
            return CheckReport {
                status: CheckStatus::Refused,
                text,
            };
        }
    };
    let status = match playback.run_to_end() {
        Verdict::Identical => {
            text.push_str("Résultat : identique\n");
            CheckStatus::Identical
        }
        Verdict::Diverged(divergence) => {
            let same = |equal: bool| if equal { "identique" } else { "différente" };
            writeln!(
                text,
                "Résultat : écart au point de contrôle {} (pas {})",
                divergence.index + 1,
                divergence.step()
            )
            .unwrap();
            writeln!(
                text,
                "  somme de l'état : attendue {:016x}, obtenue {:016x} ({})",
                divergence.expected.state,
                divergence.actual.state,
                same(divergence.state_matches())
            )
            .unwrap();
            writeln!(
                text,
                "  empreinte des pas : attendue {:016x}, obtenue {:016x} ({})",
                divergence.expected.digest,
                divergence.actual.digest,
                same(divergence.digest_matches())
            )
            .unwrap();
            CheckStatus::Diverged
        }
    };
    CheckReport { status, text }
}

fn describe_header(text: &mut String, replay: &Replay) {
    let header = replay.header();
    match header.game {
        GameSetup::Sandbox { arena } => {
            writeln!(text, "Jeu : bac à sable").unwrap();
            let arena = match arena {
                ArenaId::TestArena => "arène de test",
                ArenaId::TestTrack => "piste de test",
                ArenaId::Sabre => "arène du sabre",
            };
            writeln!(text, "Arène : {arena}").unwrap();
        }
        GameSetup::Sabre => {
            writeln!(text, "Jeu : duel au sabre").unwrap();
            writeln!(text, "Arène : arène du sabre").unwrap();
        }
    }
    writeln!(text, "Joueurs : {}", header.players).unwrap();
    writeln!(text, "Pas : {}", replay.step_count()).unwrap();
    writeln!(
        text,
        "Points de contrôle : {}, tous les {} pas",
        replay.checkpoints().len(),
        header.checkpoint_interval
    )
    .unwrap();
}

pub(crate) fn describe_replay_error(error: &ReplayError) -> String {
    match *error {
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
        ReplayError::ZeroCheckpointInterval => "intervalle des points de contrôle de 0".to_owned(),
        ReplayError::FileHashMismatch { stored, computed } => {
            format!("fichier abîmé (empreinte du fichier {computed:016x}, attendue {stored:016x})")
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
        ReplayError::PlayerCount(players) => {
            format!("{players} joueurs, attendu de 1 à {}", sb_sim::MAX_PLAYERS)
        }
        ReplayError::GamePlayerCount {
            game,
            expected,
            got,
        } => format!("{got} joueurs pour le jeu {game}, qui en demande {expected}"),
        ReplayError::InvalidInputBits { step, slot, bits } => {
            format!("entrée invalide {bits:#06x} pour le joueur {slot} au pas {step}")
        }
    }
}

pub(crate) fn describe_playback_error(error: &PlaybackError) -> String {
    match *error {
        PlaybackError::PlayerCount(players) => {
            format!("{players} joueurs, attendu de 1 à {}", sb_sim::MAX_PLAYERS)
        }
        PlaybackError::GamePlayerCount {
            game,
            expected,
            got,
        } => format!("{got} joueurs pour le jeu {game}, qui en demande {expected}"),
        PlaybackError::TooManySteps { steps, max } => {
            format!("replay de {steps} pas, la relecture s'arrête à {max} pas (24 heures)")
        }
        PlaybackError::GameNotAtStart { step } => {
            format!("le jeu a déjà joué {step} pas, une relecture part du pas 0")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_codes_are_distinct_and_zero_only_when_identical() {
        let codes = [
            CheckStatus::Identical,
            CheckStatus::Diverged,
            CheckStatus::Refused,
            CheckStatus::Usage,
        ]
        .map(CheckStatus::exit_code);
        assert_eq!(codes, [0, 1, 2, 3]);
    }

    #[test]
    fn every_refusal_has_a_french_message() {
        let errors = [
            ReplayError::UnknownMagic(*b"ABCD"),
            ReplayError::UnknownFormatVersion(9),
            ReplayError::Truncated,
            ReplayError::TrailingBytes { extra: 3 },
            ReplayError::ZeroLengthRun { step: 4 },
            ReplayError::RunExceedsStepCount {
                step: 1,
                duration: 9,
                step_count: 5,
            },
            ReplayError::DurationSumMismatch {
                sum: 7,
                step_count: 5,
            },
            ReplayError::ZeroCheckpointInterval,
            ReplayError::FileHashMismatch {
                stored: 1,
                computed: 2,
            },
            ReplayError::SimVersion {
                recorded: 1,
                expected: 2,
            },
            ReplayError::UnknownGame(7),
            ReplayError::UnexpectedOptionsLength { game: 0, length: 2 },
            ReplayError::UnknownArena(5),
            ReplayError::PlayerCount(9),
            ReplayError::GamePlayerCount {
                game: 1,
                expected: 2,
                got: 3,
            },
            ReplayError::InvalidInputBits {
                step: 3,
                slot: 1,
                bits: 0x1000,
            },
        ];
        let mut seen = Vec::new();
        for error in &errors {
            let message = describe_replay_error(error);
            assert!(!message.is_empty());
            assert!(!seen.contains(&message), "{message}");
            seen.push(message);
        }
        assert!(
            // Both versions are in the message (spec 002, cas limites).
            {
                let message = describe_replay_error(&ReplayError::SimVersion {
                    recorded: 41,
                    expected: 73,
                });
                message.contains("41") && message.contains("73")
            }
        );
        for error in [
            PlaybackError::PlayerCount(0),
            PlaybackError::GamePlayerCount {
                game: 1,
                expected: 2,
                got: 3,
            },
            PlaybackError::TooManySteps { steps: 9, max: 8 },
            PlaybackError::GameNotAtStart { step: 4 },
        ] {
            assert!(!describe_playback_error(&error).is_empty());
        }
    }
}
