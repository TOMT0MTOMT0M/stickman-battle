//! Logique de l'outil `record-verify` (spec 007, critère 16 ; ADR 0017, point 5) : rejouer un
//! replay en entier et afficher ce que la simulation a calculé.
//!
//! ```text
//! cargo run -p sb_replay --bin record-verify -- <fichier.sbr>
//! ```
//!
//! L'outil affiche le fichier, puis, si l'en-tête se lit ([`Replay::peek`]), la version de la
//! simulation, le jeu, l'arène, les joueurs et les pas ; puis « vérifié » avec le classement et
//! la somme finale, ou « Refusé » avec la raison ([`Refusal::message_fr`]). Pour le Parkour (ADR
//! 0023, point 8), le temps vérifié ([`verify_record`]) suit la somme, et un essai qui n'atteint pas
//! l'arrivée est refusé ([`RecordRefusal::message_fr`]). De même pour un solo de Hop (spec 017, critère
//! 11), avec [`verify_survival`] et [`SurvivalRefusal::message_fr`] ; à plusieurs, pas de temps. Limites :
//! [`Limits::UNLIMITED`]. Codes de sortie : voir [`VerifyStatus::exit_code`], les mêmes que
//! `replay-check`. Le texte et le code sont rendus par [`record_verify`], que les tests appellent
//! sans lancer de processus ; le binaire ne fait que les écrire. `replay-check` ne change pas.

use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::Path;

use sb_sim::{ArenaId, LastStandArenaId, SabreArenaId};

use crate::check::{describe_course, describe_hop, describe_ranking};
use crate::{
    GameSetup, HOP_GAME_ID, Limits, PARKOUR_GAME_ID, RecordRefusal, Refusal, Replay, ReplayInfo,
    SANDBOX_GAME_ID, SurvivalRefusal, VerifiedRun, verify_record, verify_replay, verify_survival,
};

/// Outcome of a verification, and the exit code of the tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerifyStatus {
    /// Played back in full, every checkpoint matched: the result is the one computed.
    Verified,
    /// A checkpoint differs.
    Diverged,
    /// Any other refusal: unreadable file, format, playback, panic of the simulation, run of the
    /// Parkour without a finish, solo of Hop that is not a record.
    Refused,
    /// No file, or more than one argument.
    Usage,
}

impl VerifyStatus {
    /// 0 only for a verified replay; 1 divergence, 2 refused, 3 wrong usage.
    pub fn exit_code(self) -> u8 {
        match self {
            VerifyStatus::Verified => 0,
            VerifyStatus::Diverged => 1,
            VerifyStatus::Refused => 2,
            VerifyStatus::Usage => 3,
        }
    }
}

/// What the tool prints, and how it ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifyReport {
    pub status: VerifyStatus,
    /// Text in French, one line per item, ending with a line break.
    pub text: String,
}

/// Help printed on a wrong usage.
pub const RECORD_VERIFY_USAGE: &str = "\
Usage : record-verify <fichier.sbr>
Rejoue un replay (ADR 0008) en entier avec la simulation de ce build et donne le résultat calculé.
Codes de sortie : 0 vérifié, 1 écart, 2 fichier refusé, 3 mauvais usage.
";

/// The tool: `args` are the arguments after the program name. Reads the file and verifies it.
pub fn record_verify<I>(args: I) -> VerifyReport
where
    I: IntoIterator<Item = OsString>,
{
    let mut args = args.into_iter();
    let (Some(path), None) = (args.next(), args.next()) else {
        return VerifyReport {
            status: VerifyStatus::Usage,
            text: RECORD_VERIFY_USAGE.to_owned(),
        };
    };
    let path = Path::new(&path);
    let name = path.display().to_string();
    match std::fs::read(path) {
        Ok(bytes) => verify_record_bytes(&name, &bytes),
        Err(error) => VerifyReport {
            status: VerifyStatus::Refused,
            text: format!("Fichier : {name}\nRefusé : lecture impossible ({error})\n"),
        },
    }
}

/// Verifies the bytes of a replay file named `name` (only displayed), with
/// [`Limits::UNLIMITED`].
pub fn verify_record_bytes(name: &str, bytes: &[u8]) -> VerifyReport {
    let mut text = format!("Fichier : {name}\n");
    let info = Replay::peek(bytes).ok();
    let result = verify(bytes, info.as_ref());
    if let Some(info) = &info {
        // The words of the game and the arena only for a file the format accepts.
        let accepted = !matches!(
            result,
            Err(NotVerified::Replay(
                Refusal::TooLarge { .. } | Refusal::Format(_)
            ))
        );
        describe_info(&mut text, info, accepted);
    }
    let status = match result {
        Ok((run, time_ms)) => {
            text.push_str("Résultat : vérifié\n");
            let ranking = describe_ranking(&run.ranking);
            writeln!(text, "Classement : {ranking}").unwrap();
            writeln!(text, "Somme finale : {:016x}", run.final_state).unwrap();
            if let Some(ms) = time_ms {
                writeln!(text, "Temps : {} ({ms} ms)", seconds_text(ms)).unwrap();
            }
            VerifyStatus::Verified
        }
        Err(refusal) => {
            let (message, status) = match refusal {
                NotVerified::Replay(refusal) => (refusal.message_fr(), status_of(&refusal)),
                NotVerified::NoRecord(message) => (message, VerifyStatus::Refused),
            };
            writeln!(text, "Refusé : {message}").unwrap();
            status
        }
    };
    VerifyReport { status, text }
}

/// Why a file has no result.
enum NotVerified {
    /// The replay itself is refused.
    Replay(Refusal),
    /// The replay is right, but it is not a record of its game: the reason in French.
    NoRecord(String),
}

/// The run of `bytes`, and its time for the games that have one: the Parkour, and Hop alone.
fn verify(
    bytes: &[u8],
    info: Option<&ReplayInfo>,
) -> Result<(VerifiedRun, Option<i32>), NotVerified> {
    let limits = Limits::UNLIMITED;
    match info.map(|info| (info.game, info.players)) {
        Some((PARKOUR_GAME_ID, _)) => match verify_record(bytes, limits) {
            Ok(record) => Ok((record.run, Some(record.time_ms))),
            Err(RecordRefusal::Replay(refusal)) => Err(NotVerified::Replay(refusal)),
            Err(refusal) => Err(NotVerified::NoRecord(refusal.message_fr())),
        },
        Some((HOP_GAME_ID, 1)) => match verify_survival(bytes, limits) {
            Ok(solo) => Ok((solo.run, Some(solo.time_ms))),
            Err(SurvivalRefusal::Replay(refusal)) => Err(NotVerified::Replay(refusal)),
            Err(refusal) => Err(NotVerified::NoRecord(refusal.message_fr())),
        },
        _ => verify_replay(bytes, limits)
            .map(|run| (run, None))
            .map_err(NotVerified::Replay),
    }
}

/// A time in seconds, with its three decimals. Never negative: one hour at most.
fn seconds_text(ms: i32) -> String {
    format!("{},{:03} s", ms / 1000, ms % 1000)
}

fn status_of(refusal: &Refusal) -> VerifyStatus {
    match refusal {
        Refusal::Diverged(_) => VerifyStatus::Diverged,
        Refusal::TooLarge { .. }
        | Refusal::Format(_)
        | Refusal::TooLong { .. }
        | Refusal::Playback(_)
        | Refusal::Panicked { .. } => VerifyStatus::Refused,
    }
}

/// The header as written. Game and arena: the words of `replay-check` when `accepted`, their
/// numbers otherwise; no arena line when the file holds no arena number.
fn describe_info(text: &mut String, info: &ReplayInfo, accepted: bool) {
    writeln!(text, "Version de la simulation : {}", info.sim_version).unwrap();
    let setup = accepted
        .then(|| GameSetup::decode(info.game, &info.options).ok())
        .flatten();
    match setup {
        Some(GameSetup::Sandbox { arena }) => {
            writeln!(text, "Jeu : bac à sable").unwrap();
            let arena = match arena {
                ArenaId::TestArena => "arène de test",
                ArenaId::TestTrack => "piste de test",
                ArenaId::Sabre => "arène du sabre",
                ArenaId::LastStand => "cadre du Last Stand",
            };
            writeln!(text, "Arène : {arena}").unwrap();
        }
        Some(GameSetup::Sabre { arena }) => {
            writeln!(text, "Jeu : duel au sabre").unwrap();
            let arena = match arena {
                SabreArenaId::Flat => "arène du sabre",
                SabreArenaId::Ledges => "Les Corniches",
            };
            writeln!(text, "Arène : {arena}").unwrap();
        }
        Some(GameSetup::LastStand { arena }) => {
            writeln!(text, "Jeu : Last Stand").unwrap();
            let arena = match arena {
                LastStandArenaId::Flat => "cadre du Last Stand",
                LastStandArenaId::HangingRoof => "Le Toit suspendu",
            };
            writeln!(text, "Arène : {arena}").unwrap();
        }
        Some(GameSetup::Parkour { course }) => describe_course(text, course),
        Some(GameSetup::Hop) => describe_hop(text),
        None => {
            writeln!(text, "Jeu : {}", info.game).unwrap();
            if let (SANDBOX_GAME_ID, &[arena]) = (info.game, info.options.as_slice()) {
                writeln!(text, "Arène : {arena}").unwrap();
            }
        }
    }
    writeln!(text, "Joueurs : {}", info.players).unwrap();
    writeln!(text, "Pas : {}", info.step_count).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Checkpoint, Divergence, PlaybackError, ReplayError};

    #[test]
    fn a_time_keeps_its_three_decimals() {
        for (ms, text) in [(0, "0,000 s"), (5042, "5,042 s"), (75123, "75,123 s")] {
            assert_eq!(seconds_text(ms), text);
        }
    }

    #[test]
    fn exit_codes_are_those_of_replay_check() {
        let codes = [
            VerifyStatus::Verified,
            VerifyStatus::Diverged,
            VerifyStatus::Refused,
            VerifyStatus::Usage,
        ]
        .map(VerifyStatus::exit_code);
        assert_eq!(codes, [0, 1, 2, 3]);
    }

    #[test]
    fn only_a_divergence_exits_with_1() {
        let checkpoint = Checkpoint {
            step: 60,
            state: 1,
            digest: 2,
        };
        let divergence = Divergence {
            index: 0,
            expected: checkpoint,
            actual: Checkpoint {
                state: 3,
                ..checkpoint
            },
        };
        assert_eq!(
            status_of(&Refusal::Diverged(divergence)),
            VerifyStatus::Diverged
        );
        for refusal in [
            Refusal::TooLarge { bytes: 9, max: 8 },
            Refusal::Format(ReplayError::Truncated),
            Refusal::TooLong { steps: 9, max: 8 },
            Refusal::Playback(PlaybackError::TooManySteps { steps: 9, max: 8 }),
            // ADR 0017, open question 4: a panic exits as the other refusals for now.
            Refusal::Panicked {
                step: 1,
                message: "boom".to_owned(),
            },
        ] {
            assert_eq!(status_of(&refusal), VerifyStatus::Refused, "{refusal}");
        }
    }

    #[test]
    fn an_unknown_game_is_shown_by_its_number() {
        let info = |game, options: &[u8]| ReplayInfo {
            format_version: crate::FORMAT_VERSION,
            sim_version: 3,
            game,
            options: options.to_vec(),
            players: 2,
            seed: 0,
            step_count: 10,
            checkpoint_interval: crate::DEFAULT_CHECKPOINT_INTERVAL,
        };
        let shown = |info: ReplayInfo, accepted| {
            let mut text = String::new();
            describe_info(&mut text, &info, accepted);
            text
        };
        assert_eq!(
            shown(info(7, &[1, 2]), false),
            "Version de la simulation : 3\nJeu : 7\nJoueurs : 2\nPas : 10\n"
        );
        assert_eq!(
            shown(info(0, &[9]), false),
            "Version de la simulation : 3\nJeu : 0\nArène : 9\nJoueurs : 2\nPas : 10\n"
        );
        assert_eq!(
            shown(info(0, &[1]), true),
            "Version de la simulation : 3\nJeu : bac à sable\nArène : piste de test\n\
             Joueurs : 2\nPas : 10\n"
        );
        assert_eq!(
            shown(info(1, &[]), false),
            "Version de la simulation : 3\nJeu : 1\nJoueurs : 2\nPas : 10\n"
        );
    }
}
