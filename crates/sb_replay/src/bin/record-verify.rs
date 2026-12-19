//! Rejoue un fichier de replay en entier et affiche le résultat calculé par la simulation
//! (spec 007, critère 16 ; ADR 0017, point 5) :
//!
//! ```text
//! cargo run -p sb_replay --bin record-verify -- <fichier.sbr>
//! ```
//!
//! Toute la logique est dans `sb_replay::record_verify`, testée sans lancer ce binaire.

use std::io::Write as _;
use std::process::ExitCode;

use sb_replay::{VerifyStatus, record_verify};

fn main() -> ExitCode {
    let report = record_verify(std::env::args_os().skip(1));
    // Only a verified result goes to the standard output; a divergence, any other refusal and a
    // wrong usage go to the error output (ADR 0017, point 5).
    let written = match report.status {
        VerifyStatus::Verified => std::io::stdout().write_all(report.text.as_bytes()),
        VerifyStatus::Diverged | VerifyStatus::Refused | VerifyStatus::Usage => {
            std::io::stderr().write_all(report.text.as_bytes())
        }
    };
    // A closed output changes nothing to the result, which the exit code carries.
    drop(written);
    ExitCode::from(report.status.exit_code())
}
