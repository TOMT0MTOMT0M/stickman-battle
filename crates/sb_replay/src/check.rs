//! Logique de l'outil `replay-check` (spec 002, critère 21) : vérifier à la main qu'un fichier
//! de replay se rejoue à l'identique.
//!
//! ```text
//! cargo run -p sb_replay --bin replay-check -- <fichier.sbr>
//! ```
//!
//! L'outil affiche le jeu, l'arène, le nombre de joueurs et le nombre de pas, puis
//! « identique », le premier écart (pas, sommes et empreintes attendues et obtenues) ou le refus
//! (fichier illisible, refusé par le format ou par la relecture). Un Last Stand ou un Hop identique affiche
//! aussi son classement : la place de chaque joueur, dans l'ordre des emplacements. Codes de
//! sortie : voir [`CheckStatus::exit_code`]. Le texte et le code sont rendus par [`replay_check`], que les
//! tests appellent sans lancer de processus ; le binaire ne fait que les écrire.

use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::Path;

use sb_sim::{ArenaId, CourseId, LastStandArenaId, MiniGame as _, SabreArenaId};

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
            // Only for Last Stand and Hop: the text of the other games does not change.
            let game = playback.game();
            if game.as_last_stand().is_some() || game.as_hop().is_some() {
                let ranking = describe_ranking(&game.ranking());
                writeln!(text, "Classement : {ranking}").unwrap();
            }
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
                ArenaId::LastStand => "cadre du Last Stand",
            };
            writeln!(text, "Arène : {arena}").unwrap();
        }
        GameSetup::Sabre { arena } => {
            writeln!(text, "Jeu : duel au sabre").unwrap();
            let arena = match arena {
                SabreArenaId::Flat => "arène du sabre",
                SabreArenaId::Ledges => "Les Corniches",
            };
            writeln!(text, "Arène : {arena}").unwrap();
        }
        GameSetup::LastStand { arena } => {
            writeln!(text, "Jeu : Last Stand").unwrap();
            let arena = match arena {
                LastStandArenaId::Flat => "cadre du Last Stand",
                LastStandArenaId::HangingRoof => "Le Toit suspendu",
            };
            writeln!(text, "Arène : {arena}").unwrap();
        }
        GameSetup::Parkour { course } => describe_course(text, course),
        GameSetup::Hop => describe_hop(text),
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

/// The lines of the game and of its course for the Parkour, « Flow » on screen (ADR 0023, point 8).
/// The words of `replay-check` and `record-verify`.
pub(crate) fn describe_course(text: &mut String, course: CourseId) {
    writeln!(text, "Jeu : Flow").unwrap();
    let (number, name) = (course as u8, course.data().name);
    writeln!(text, "Arène : parcours {number} ({name})").unwrap();
}

/// The lines of the game and of its only arena for Hop. The words of `replay-check` and
/// `record-verify`.
pub(crate) fn describe_hop(text: &mut String) {
    writeln!(text, "Jeu : Hop").unwrap();
    writeln!(text, "Arène : piste de Hop").unwrap();
}

/// The place of each player, in slot order; « aucun » while the game has no ranking. The words
/// of `replay-check` and `record-verify`.
pub(crate) fn describe_ranking(ranking: &[u8]) -> String {
    if ranking.is_empty() {
        return "aucun".to_owned();
    }
    ranking
        .iter()
        .map(u8::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

fn describe_replay_error(error: &ReplayError) -> String {
    error.message_fr()
}

fn describe_playback_error(error: &PlaybackError) -> String {
    error.message_fr()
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
            ReplayError::UnknownCourse(5),
            ReplayError::CoursePrint {
                course: 5,
                recorded: 1,
                expected: 2,
            },
            ReplayError::PlayerCount(9),
            ReplayError::GamePlayerCount {
                game: 1,
                expected: 2,
                got: 3,
            },
            ReplayError::GamePlayerRange {
                game: 2,
                min: 2,
                max: 8,
                got: 1,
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
            PlaybackError::GamePlayerRange {
                game: 2,
                min: 2,
                max: 8,
                got: 1,
            },
            PlaybackError::TooManySteps { steps: 9, max: 8 },
            PlaybackError::GameNotAtStart { step: 4 },
        ] {
            assert!(!describe_playback_error(&error).is_empty());
        }
    }
}
