//! Outil `record-verify` (spec 007, tâche 5, critère 16 ; ADR 0017, point 5) : la logique,
//! appelée sans processus, puis le binaire lancé pour de vrai (`CARGO_BIN_EXE_record-verify`), sur
//! les fichiers figés (vérifiés), `sabre-sim2.sbr` (refusé avec les deux versions), un fichier
//! abîmé (refusé), un replay valide mais divergent (écart) et sans argument (mode d'emploi). Les
//! résultats attendus sont recalculés par la relecture `Playback`, jamais figés ici.

mod common;

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Command, Output};

use common::frozen_path;
use sb_replay::{
    Limits, Playback, RECORD_VERIFY_USAGE, Replay, Verdict, VerifyStatus, check_replay_bytes,
    record_verify, verify_record_bytes, verify_replay,
};
use sb_sim::{MiniGame, SIM_VERSION, StepInput};

const SIM_VERSION_AT: usize = 6;

fn frozen(file: &str) -> Vec<u8> {
    std::fs::read(frozen_path(file)).unwrap()
}

fn rehash(bytes: &mut [u8]) {
    let body = bytes.len() - 8;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in &bytes[..body] {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    bytes[body..].copy_from_slice(&hash.to_le_bytes());
}

/// The frozen replay of the arena with a byte changed in its last checkpoint, just before the
/// file hash: the structure holds, the file hash no longer matches.
fn damaged_bytes() -> Vec<u8> {
    let mut bytes = frozen("arena.sbr");
    let last_checkpoint_byte = bytes.len() - 9;
    bytes[last_checkpoint_byte] ^= 0x01;
    bytes
}

/// A valid replay (file hash computed again) whose inputs differ from the recording: player 3
/// holds Right and jump from step 50 to step 59, so the first checkpoint (step 60) differs.
fn divergent_bytes() -> Vec<u8> {
    let replay = Replay::from_bytes(&frozen("arena.sbr")).unwrap();
    let mut steps: Vec<Vec<StepInput>> = replay.steps().map(<[StepInput]>::to_vec).collect();
    for step in &mut steps[49..59] {
        step[3] = StepInput::from_bits(0x022).unwrap();
    }
    Replay::new(*replay.header(), steps, replay.checkpoints().to_vec())
        .unwrap()
        .to_bytes()
}

fn write_temp(name: &str, bytes: &[u8]) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

/// Checksum and ranking of the game after a separate playback of `file`.
fn played_back(file: &str) -> (u32, u64, Vec<u8>) {
    let replay = Replay::from_bytes(&frozen(file)).unwrap();
    let steps = replay.step_count();
    let mut playback = Playback::from_replay(replay).unwrap();
    assert_eq!(playback.run_to_end(), Verdict::Identical);
    let game = playback.into_game();
    (steps, game.checksum(), game.ranking())
}

// ---------------------------------------------------------------------------------------------
// The logic, without a process.

#[test]
fn a_frozen_sandbox_replay_is_verified() {
    let (steps, state, ranking) = played_back("arena.sbr");
    assert!(ranking.is_empty());
    let report = verify_record_bytes("arena.sbr", &frozen("arena.sbr"));
    assert_eq!(report.status, VerifyStatus::Verified, "{}", report.text);
    assert_eq!(report.status.exit_code(), 0);
    assert_eq!(
        report.text,
        format!(
            "Fichier : arena.sbr\n\
             Version de la simulation : {SIM_VERSION}\n\
             Jeu : bac à sable\n\
             Arène : arène de test\n\
             Joueurs : 8\n\
             Pas : {steps}\n\
             Résultat : vérifié\n\
             Classement : aucun\n\
             Somme finale : {state:016x}\n"
        )
    );
    let report = verify_record_bytes("track.sbr", &frozen("track.sbr"));
    assert_eq!(report.status, VerifyStatus::Verified, "{}", report.text);
    assert!(report.text.contains("Arène : piste de test\n"));
}

#[test]
fn the_frozen_sabre_replay_is_verified_with_its_ranking() {
    let (steps, state, ranking) = played_back("sabre.sbr");
    assert_eq!(ranking.len(), 2);
    let report = verify_record_bytes("sabre.sbr", &frozen("sabre.sbr"));
    assert_eq!(report.status, VerifyStatus::Verified, "{}", report.text);
    assert_eq!(
        report.text,
        format!(
            "Fichier : sabre.sbr\n\
             Version de la simulation : {SIM_VERSION}\n\
             Jeu : duel au sabre\n\
             Arène : arène du sabre\n\
             Joueurs : 2\n\
             Pas : {steps}\n\
             Résultat : vérifié\n\
             Classement : {}, {}\n\
             Somme finale : {state:016x}\n",
            ranking[0], ranking[1]
        )
    );
}

#[test]
fn game_arena_players_and_steps_are_shown_as_replay_check_shows_them() {
    for file in [
        "arena.sbr",
        "track.sbr",
        "sabre.sbr",
        "last_stand.sbr",
        "parkour-test.sbr",
        "hop.sbr",
        "hop-solo.sbr",
    ] {
        let bytes = frozen(file);
        let checked = check_replay_bytes(file, &bytes).text;
        let verified = verify_record_bytes(file, &bytes).text;
        for prefix in ["Jeu : ", "Arène : ", "Joueurs : ", "Pas : "] {
            let line = |text: &str| {
                text.lines()
                    .find(|line| line.starts_with(prefix))
                    .map(str::to_owned)
            };
            assert!(line(&checked).is_some(), "{file}: {prefix}");
            assert_eq!(line(&verified), line(&checked), "{file}: {prefix}");
        }
    }
}

// Criterion 9: the version of the file is shown, and the refusal names both versions.
#[test]
fn the_sabre_replay_of_version_2_is_refused_with_both_versions() {
    let bytes = frozen("sabre-sim2.sbr");
    let steps = Replay::peek(&bytes).unwrap().step_count;
    let report = verify_record_bytes("sabre-sim2.sbr", &bytes);
    assert_eq!(report.status, VerifyStatus::Refused, "{}", report.text);
    assert_eq!(report.status.exit_code(), 2);
    assert_eq!(
        report.text,
        format!(
            "Fichier : sabre-sim2.sbr\n\
             Version de la simulation : 2\n\
             Jeu : 1\n\
             Joueurs : 2\n\
             Pas : {steps}\n\
             Refusé : enregistré avec la version 2 de la simulation, ce build a la version \
             {SIM_VERSION}\n"
        )
    );
}

#[test]
fn a_replay_of_the_next_version_is_refused_with_both_versions() {
    let next = SIM_VERSION + 1;
    let mut bytes = frozen("arena.sbr");
    bytes[SIM_VERSION_AT..SIM_VERSION_AT + 4].copy_from_slice(&next.to_le_bytes());
    rehash(&mut bytes);
    let report = verify_record_bytes("next.sbr", &bytes);
    assert_eq!(report.status, VerifyStatus::Refused, "{}", report.text);
    assert!(
        report.text.starts_with(&format!(
            "Fichier : next.sbr\nVersion de la simulation : {next}\nJeu : 0\nArène : 0\n\
             Joueurs : 8\n"
        )),
        "{}",
        report.text
    );
    assert!(
        report.text.ends_with(&format!(
            "Refusé : enregistré avec la version {next} de la simulation, ce build a la \
             version {SIM_VERSION}\n"
        )),
        "{}",
        report.text
    );
}

#[test]
fn a_damaged_file_is_refused() {
    let report = verify_record_bytes("abîmé.sbr", &damaged_bytes());
    assert_eq!(report.status, VerifyStatus::Refused, "{}", report.text);
    assert_eq!(report.status.exit_code(), 2);
    // The header cannot be trusted: only the refusal.
    assert!(
        report
            .text
            .starts_with("Fichier : abîmé.sbr\nRefusé : fichier abîmé (empreinte du fichier "),
        "{}",
        report.text
    );
    assert_eq!(report.text.lines().count(), 2);

    let mut bytes = frozen("arena.sbr");
    bytes.truncate(bytes.len() / 2);
    let report = verify_record_bytes("tronqué.sbr", &bytes);
    assert_eq!(report.status, VerifyStatus::Refused);
    assert_eq!(
        report.text,
        "Fichier : tronqué.sbr\nRefusé : fichier tronqué\n"
    );
}

#[test]
fn a_divergent_replay_is_refused_at_its_checkpoint() {
    let bytes = divergent_bytes();
    let refusal = verify_replay(&bytes, Limits::UNLIMITED).unwrap_err();
    let report = verify_record_bytes("écart.sbr", &bytes);
    assert_eq!(report.status, VerifyStatus::Diverged, "{}", report.text);
    assert_eq!(report.status.exit_code(), 1);
    assert!(
        report.text.contains("Jeu : bac à sable\n"),
        "{}",
        report.text
    );
    assert!(
        report
            .text
            .ends_with(&format!("\nRefusé : {}\n", refusal.message_fr())),
        "{}",
        report.text
    );
    assert!(
        report
            .text
            .contains("Refusé : écart au point de contrôle 1 (pas 60) : somme de l'état "),
        "{}",
        report.text
    );
    assert!(!report.text.contains("Résultat"), "{}", report.text);
}

#[test]
fn a_wrong_usage_gives_the_help() {
    for args in [vec![], vec!["a.sbr", "b.sbr"]] {
        let report = record_verify(args.into_iter().map(OsString::from));
        assert_eq!(report.status, VerifyStatus::Usage);
        assert_eq!(report.status.exit_code(), 3);
        assert_eq!(report.text, RECORD_VERIFY_USAGE);
    }
}

#[test]
fn a_missing_file_is_refused() {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("record-verify-missing.sbr");
    let report = record_verify([path.into_os_string()]);
    assert_eq!(report.status, VerifyStatus::Refused);
    assert!(
        report.text.contains("Refusé : lecture impossible"),
        "{}",
        report.text
    );
}

#[test]
fn reading_the_file_gives_the_same_report_as_its_bytes() {
    let path = frozen_path("sabre.sbr");
    let name = path.display().to_string();
    let report = record_verify([path.into_os_string()]);
    assert_eq!(report, verify_record_bytes(&name, &frozen("sabre.sbr")));
}

// Determinism: two runs of the tool on the same file give the same report.
#[test]
fn two_runs_give_the_same_report() {
    for file in [
        "arena.sbr",
        "track.sbr",
        "sabre.sbr",
        "last_stand.sbr",
        "parkour-test.sbr",
        "hop.sbr",
        "hop-solo.sbr",
        "sabre-sim2.sbr",
    ] {
        let bytes = frozen(file);
        assert_eq!(
            verify_record_bytes(file, &bytes),
            verify_record_bytes(file, &bytes)
        );
    }
}

// ---------------------------------------------------------------------------------------------
// The binary.

fn run(args: &[&std::ffi::OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_record-verify"))
        .args(args)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[test]
fn the_binary_verifies_a_frozen_replay_on_the_standard_output() {
    for file in [
        "arena.sbr",
        "sabre.sbr",
        "last_stand.sbr",
        "parkour-test.sbr",
        "hop.sbr",
        "hop-solo.sbr",
    ] {
        let path = frozen_path(file);
        let output = run(&[path.as_os_str()]);
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert_eq!(
            text(&output.stdout),
            verify_record_bytes(&path.display().to_string(), &frozen(file)).text
        );
        assert!(text(&output.stdout).contains("Résultat : vérifié\n"));
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn the_binary_reports_a_divergence_on_the_error_output() {
    let path = write_temp("record-verify-divergent.sbr", &divergent_bytes());
    let output = run(&[path.as_os_str()]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        text(&output.stderr).contains("Refusé : écart au point de contrôle 1 (pas 60)"),
        "{output:?}"
    );
    assert!(output.stdout.is_empty());
}

#[test]
fn the_binary_refuses_the_sabre_replay_of_version_2() {
    let path = frozen_path("sabre-sim2.sbr");
    let output = run(&[path.as_os_str()]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = text(&output.stderr);
    assert!(
        stderr.starts_with(&format!(
            "Fichier : {}\nVersion de la simulation : 2\n",
            path.display()
        )),
        "{stderr}"
    );
    assert!(
        stderr.ends_with(&format!(
            "Refusé : enregistré avec la version 2 de la simulation, ce build a la version \
             {SIM_VERSION}\n"
        )),
        "{stderr}"
    );
    assert!(output.stdout.is_empty());
}

#[test]
fn the_binary_refuses_a_damaged_file() {
    let path = write_temp("record-verify-damaged.sbr", &damaged_bytes());
    let output = run(&[path.as_os_str()]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(
        text(&output.stderr).contains("Refusé : fichier abîmé"),
        "{output:?}"
    );
    assert!(output.stdout.is_empty());
}

#[test]
fn the_binary_without_argument_gives_the_help() {
    let output = run(&[]);
    assert_eq!(output.status.code(), Some(3), "{output:?}");
    assert_eq!(text(&output.stderr), RECORD_VERIFY_USAGE);
    assert!(output.stdout.is_empty());
}
