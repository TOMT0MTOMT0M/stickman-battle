//! Outil `replay-check` (spec 002, tâche 6, critère 21) : la logique, appelée sans processus,
//! puis le binaire lancé pour de vrai (`CARGO_BIN_EXE_replay-check`), sur les fichiers figés du
//! bac à sable et du Sabre (identiques ; spec 003, critère 28 pour le Sabre), un fichier abîmé
//! (refusé), un replay valide mais divergent (écart) et sans argument (mode d'emploi).

mod common;

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Command, Output};

use common::{frozen_path, reference};
use sb_replay::{
    CheckStatus, Limits, Replay, USAGE, check_replay_bytes, replay_check, verify_replay,
};
use sb_sim::StepInput;

fn frozen_bytes() -> Vec<u8> {
    std::fs::read(frozen_path("arena.sbr")).unwrap()
}

/// The frozen replay of the arena with a byte changed in its last checkpoint, just before the
/// file hash: the structure holds, the file hash no longer matches.
fn damaged_bytes() -> Vec<u8> {
    let mut bytes = frozen_bytes();
    let last_checkpoint_byte = bytes.len() - 9;
    bytes[last_checkpoint_byte] ^= 0x01;
    bytes
}

/// A valid replay (file hash computed again) whose inputs differ from the recording: player 3
/// holds Right and jump from step 50 to step 59, so the first checkpoint (step 60) differs.
fn divergent_bytes() -> Vec<u8> {
    let replay = Replay::from_bytes(&frozen_bytes()).unwrap();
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

// ---------------------------------------------------------------------------------------------
// The logic, without a process.

#[test]
fn a_frozen_replay_is_identical() {
    let steps = reference("arena.txt").step_count() + 7;
    let report = check_replay_bytes("arena.sbr", &frozen_bytes());
    assert_eq!(report.status, CheckStatus::Identical, "{}", report.text);
    assert_eq!(report.status.exit_code(), 0);
    assert_eq!(
        report.text,
        format!(
            "Fichier : arena.sbr\n\
             Jeu : bac à sable\n\
             Arène : arène de test\n\
             Joueurs : 8\n\
             Pas : {steps}\n\
             Points de contrôle : {}, tous les 60 pas\n\
             Résultat : identique\n",
            steps.div_ceil(60)
        )
    );
    let track = std::fs::read(frozen_path("track.sbr")).unwrap();
    let report = check_replay_bytes("track.sbr", &track);
    assert_eq!(report.status, CheckStatus::Identical, "{}", report.text);
    assert!(report.text.contains("Arène : piste de test\n"));
}

// Critère 28 : le replay figé du Sabre passe `replay-check`, qui affiche le jeu.
#[test]
fn the_frozen_sabre_replay_is_identical() {
    let bytes = std::fs::read(frozen_path("sabre.sbr")).unwrap();
    let replay = Replay::from_bytes(&bytes).unwrap();
    let steps = replay.step_count();
    let report = check_replay_bytes("sabre.sbr", &bytes);
    assert_eq!(report.status, CheckStatus::Identical, "{}", report.text);
    assert_eq!(
        report.text,
        format!(
            "Fichier : sabre.sbr\n\
             Jeu : duel au sabre\n\
             Arène : arène du sabre\n\
             Joueurs : 2\n\
             Pas : {steps}\n\
             Points de contrôle : {}, tous les 60 pas\n\
             Résultat : identique\n",
            steps.div_ceil(60)
        )
    );
}

// Spec 006, critère 21 : le replay figé de Last Stand passe `replay-check`.
#[test]
fn the_frozen_last_stand_replay_is_identical() {
    let bytes = std::fs::read(frozen_path("last_stand.sbr")).unwrap();
    let steps = Replay::from_bytes(&bytes).unwrap().step_count();
    let run = verify_replay(&bytes, Limits::UNLIMITED).unwrap();
    let places: Vec<String> = run.ranking.iter().map(u8::to_string).collect();
    assert_eq!(places.len(), 8);
    let report = check_replay_bytes("last_stand.sbr", &bytes);
    assert_eq!(report.status, CheckStatus::Identical, "{}", report.text);
    assert_eq!(
        report.text,
        format!(
            "Fichier : last_stand.sbr\n\
             Jeu : Last Stand\n\
             Arène : cadre du Last Stand\n\
             Joueurs : 8\n\
             Pas : {steps}\n\
             Points de contrôle : {}, tous les 60 pas\n\
             Résultat : identique\n\
             Classement : {}\n",
            steps.div_ceil(60),
            places.join(", ")
        )
    );
}

#[test]
fn a_damaged_file_is_refused() {
    let report = check_replay_bytes("abîmé.sbr", &damaged_bytes());
    assert_eq!(report.status, CheckStatus::Refused, "{}", report.text);
    assert_eq!(report.status.exit_code(), 2);
    assert!(
        report
            .text
            .starts_with("Fichier : abîmé.sbr\nRefusé : fichier abîmé (empreinte du fichier ")
    );

    let mut bytes = frozen_bytes();
    bytes[0] = b'X';
    let report = check_replay_bytes("x.sbr", &bytes);
    assert_eq!(report.status, CheckStatus::Refused);
    assert!(
        report.text.contains("Refusé : ce n'est pas un replay"),
        "{}",
        report.text
    );

    let report = check_replay_bytes("vide.sbr", &[]);
    assert_eq!(report.status, CheckStatus::Refused);
    assert!(
        report.text.contains("Refusé : fichier tronqué"),
        "{}",
        report.text
    );
}

#[test]
fn a_divergent_replay_gives_the_first_checkpoint_that_differs() {
    let bytes = divergent_bytes();
    let replay = Replay::from_bytes(&bytes).unwrap();
    let expected = replay.checkpoints()[0];
    let report = check_replay_bytes("écart.sbr", &bytes);
    assert_eq!(report.status, CheckStatus::Diverged, "{}", report.text);
    assert_eq!(report.status.exit_code(), 1);
    assert!(report.text.contains("Joueurs : 8\n"), "{}", report.text);
    assert!(
        report
            .text
            .contains("Résultat : écart au point de contrôle 1 (pas 60)\n"),
        "{}",
        report.text
    );
    assert!(
        report.text.contains(&format!(
            "  somme de l'état : attendue {:016x}, obtenue ",
            expected.state
        )),
        "{}",
        report.text
    );
    assert!(
        report.text.contains(&format!(
            "  empreinte des pas : attendue {:016x}, obtenue ",
            expected.digest
        )),
        "{}",
        report.text
    );
    assert!(report.text.contains("différente"), "{}", report.text);
}

#[test]
fn a_wrong_usage_gives_the_help() {
    for args in [vec![], vec!["a.sbr", "b.sbr"]] {
        let report = replay_check(args.into_iter().map(OsString::from));
        assert_eq!(report.status, CheckStatus::Usage);
        assert_eq!(report.status.exit_code(), 3);
        assert_eq!(report.text, USAGE);
    }
}

#[test]
fn a_missing_file_is_refused() {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("does-not-exist.sbr");
    let report = replay_check([path.into_os_string()]);
    assert_eq!(report.status, CheckStatus::Refused);
    assert!(
        report.text.contains("Refusé : lecture impossible"),
        "{}",
        report.text
    );
}

#[test]
fn reading_the_file_gives_the_same_report_as_its_bytes() {
    let path = frozen_path("arena.sbr");
    let name = path.display().to_string();
    let report = replay_check([path.into_os_string()]);
    assert_eq!(report, check_replay_bytes(&name, &frozen_bytes()));
}

// ---------------------------------------------------------------------------------------------
// The binary.

fn run(args: &[&std::ffi::OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_replay-check"))
        .args(args)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[test]
fn the_binary_says_identical_for_a_frozen_replay() {
    let path = frozen_path("arena.sbr");
    let output = run(&[path.as_os_str()]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let stdout = text(&output.stdout);
    assert!(stdout.ends_with("Résultat : identique\n"), "{stdout}");
    assert!(stdout.contains("Joueurs : 8\n"), "{stdout}");
    assert!(output.stderr.is_empty());
}

#[test]
fn the_binary_says_identical_for_the_frozen_sabre_replay() {
    let path = frozen_path("sabre.sbr");
    let output = run(&[path.as_os_str()]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let stdout = text(&output.stdout);
    assert!(stdout.ends_with("Résultat : identique\n"), "{stdout}");
    assert!(stdout.contains("Jeu : duel au sabre\n"), "{stdout}");
    assert!(stdout.contains("Joueurs : 2\n"), "{stdout}");
    assert!(output.stderr.is_empty());
}

// Spec 005, critère 19 : le binaire refuse le replay figé du Sabre de la version 2, avec le
// message lisible, sur la sortie d'erreur.
#[test]
fn the_binary_refuses_the_sabre_replay_of_version_2() {
    let path = frozen_path("sabre-sim2.sbr");
    let output = run(&[path.as_os_str()]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    // Le fichier est nommé par le chemin donné au binaire.
    assert_eq!(
        text(&output.stderr),
        format!(
            "Fichier : {}\n\
             Refusé : enregistré avec la version 2 de la simulation, ce build a la version 10\n",
            path.display()
        )
    );
    assert!(output.stdout.is_empty());
}

#[test]
fn the_binary_refuses_a_damaged_file() {
    let path = write_temp("replay-check-damaged.sbr", &damaged_bytes());
    let output = run(&[path.as_os_str()]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(
        text(&output.stderr).contains("Refusé : fichier abîmé"),
        "{output:?}"
    );
    assert!(output.stdout.is_empty());
}

#[test]
fn the_binary_reports_a_divergence() {
    let path = write_temp("replay-check-divergent.sbr", &divergent_bytes());
    let output = run(&[path.as_os_str()]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        text(&output.stdout).contains("Résultat : écart au point de contrôle 1 (pas 60)"),
        "{output:?}"
    );
}

#[test]
fn the_binary_without_argument_gives_the_help() {
    let output = run(&[]);
    assert_eq!(output.status.code(), Some(3), "{output:?}");
    assert_eq!(text(&output.stderr), USAGE);
    assert!(output.stdout.is_empty());
}
