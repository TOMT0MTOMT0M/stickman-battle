//! Vérifie qu'un fichier de replay se rejoue à l'identique (spec 002, critère 21) :
//!
//! ```text
//! cargo run -p sb_replay --bin replay-check -- <fichier.sbr>
//! ```
//!
//! Toute la logique est dans `sb_replay::replay_check`, testée sans lancer ce binaire.

use std::io::Write as _;
use std::process::ExitCode;

use sb_replay::{CheckStatus, replay_check};

fn main() -> ExitCode {
    let report = replay_check(std::env::args_os().skip(1));
    // Identical or diverged: the answer, on the standard output. Refused or wrong usage: on the
    // error output.
    let written = match report.status {
        CheckStatus::Identical | CheckStatus::Diverged => {
            std::io::stdout().write_all(report.text.as_bytes())
        }
        CheckStatus::Refused | CheckStatus::Usage => {
            std::io::stderr().write_all(report.text.as_bytes())
        }
    };
    // A closed output changes nothing to the verdict, which the exit code carries.
    drop(written);
    ExitCode::from(report.status.exit_code())
}
