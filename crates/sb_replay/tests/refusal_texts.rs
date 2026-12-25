//! Textes français des refus (spec 007, critère 11 ; ADR 0017, point 2) : le texte exact de
//! chacune des 19 variantes de `ReplayError` et des 5 de `PlaybackError`, recopié de `check.rs`
//! avant que ces textes ne déménagent dans `message_fr` (sauf `GamePlayerRange`, ajoutée par la
//! spec 006, tâche 16, et `UnknownCourse` et `CoursePrint`, par la spec 007, tâche 12). Ce fichier ne doit pas changer quand
//! les textes bougent : s'il échoue, la sortie de `replay-check` a changé.

use sb_replay::{CheckStatus, PlaybackError, Replay, ReplayError, check_replay_bytes};

/// Position of the variant in the declaration of `ReplayError`. No wildcard: a new variant
/// does not compile until it has a frozen text below.
fn replay_variant(error: &ReplayError) -> usize {
    match error {
        ReplayError::UnknownMagic(_) => 0,
        ReplayError::UnknownFormatVersion(_) => 1,
        ReplayError::Truncated => 2,
        ReplayError::TrailingBytes { .. } => 3,
        ReplayError::ZeroLengthRun { .. } => 4,
        ReplayError::RunExceedsStepCount { .. } => 5,
        ReplayError::DurationSumMismatch { .. } => 6,
        ReplayError::ZeroCheckpointInterval => 7,
        ReplayError::FileHashMismatch { .. } => 8,
        ReplayError::SimVersion { .. } => 9,
        ReplayError::UnknownGame(_) => 10,
        ReplayError::UnexpectedOptionsLength { .. } => 11,
        ReplayError::UnknownArena(_) => 12,
        ReplayError::PlayerCount(_) => 13,
        ReplayError::GamePlayerCount { .. } => 14,
        ReplayError::InvalidInputBits { .. } => 15,
        ReplayError::GamePlayerRange { .. } => 16,
        ReplayError::UnknownCourse(_) => 17,
        ReplayError::CoursePrint { .. } => 18,
    }
}

/// Same for `PlaybackError`.
fn playback_variant(error: &PlaybackError) -> usize {
    match error {
        PlaybackError::PlayerCount(_) => 0,
        PlaybackError::GamePlayerCount { .. } => 1,
        PlaybackError::TooManySteps { .. } => 2,
        PlaybackError::GameNotAtStart { .. } => 3,
        PlaybackError::GamePlayerRange { .. } => 4,
    }
}

fn replay_texts() -> Vec<(ReplayError, &'static str)> {
    vec![
        (
            ReplayError::UnknownMagic(*b"ABCD"),
            "ce n'est pas un replay (début [41, 42, 43, 44], attendu « SBRP »)",
        ),
        (
            ReplayError::UnknownFormatVersion(9),
            "version de format 9 inconnue (ce build lit la version 1)",
        ),
        (ReplayError::Truncated, "fichier tronqué"),
        (
            ReplayError::TrailingBytes { extra: 3 },
            "3 octets en trop après la fin du replay",
        ),
        (
            ReplayError::ZeroLengthRun { step: 4 },
            "plage de 0 pas au pas 4",
        ),
        (
            ReplayError::RunExceedsStepCount {
                step: 1,
                duration: 9,
                step_count: 5,
            },
            "plage de 9 pas au pas 1, plus longue que le replay (5 pas)",
        ),
        (
            ReplayError::DurationSumMismatch {
                sum: 7,
                step_count: 5,
            },
            "les plages couvrent au moins 7 pas, le replay en a 5",
        ),
        (
            ReplayError::ZeroCheckpointInterval,
            "intervalle des points de contrôle de 0",
        ),
        (
            ReplayError::FileHashMismatch {
                stored: 1,
                computed: 0xabc,
            },
            "fichier abîmé (empreinte du fichier 0000000000000abc, attendue 0000000000000001)",
        ),
        (
            ReplayError::SimVersion {
                recorded: 2,
                expected: 3,
            },
            "enregistré avec la version 2 de la simulation, ce build a la version 3",
        ),
        (ReplayError::UnknownGame(7), "jeu 7 inconnu"),
        (
            ReplayError::UnexpectedOptionsLength { game: 0, length: 2 },
            "options de 2 octets inattendues pour le jeu 0",
        ),
        (ReplayError::UnknownArena(5), "arène 5 inconnue"),
        (ReplayError::PlayerCount(9), "9 joueurs, attendu de 1 à 8"),
        (
            ReplayError::GamePlayerCount {
                game: 1,
                expected: 2,
                got: 3,
            },
            "3 joueurs pour le jeu 1, qui en demande 2",
        ),
        (
            ReplayError::InvalidInputBits {
                step: 3,
                slot: 1,
                bits: 0x1000,
            },
            "entrée invalide 0x1000 pour le joueur 1 au pas 3",
        ),
        (
            ReplayError::GamePlayerRange {
                game: 2,
                min: 2,
                max: 8,
                got: 1,
            },
            "1 joueur pour le jeu 2, qui en demande de 2 à 8",
        ),
        (ReplayError::UnknownCourse(5), "parcours 5 inconnu"),
        (
            ReplayError::CoursePrint {
                course: 5,
                recorded: 0xabc,
                expected: 0x1234_5678_9abc_def0,
            },
            "parcours 5 modifié depuis l'enregistrement (empreinte 0000000000000abc, ce build a \
             123456789abcdef0)",
        ),
    ]
}

fn playback_texts() -> Vec<(PlaybackError, &'static str)> {
    vec![
        (PlaybackError::PlayerCount(0), "0 joueurs, attendu de 1 à 8"),
        (
            PlaybackError::GamePlayerCount {
                game: 1,
                expected: 2,
                got: 3,
            },
            "3 joueurs pour le jeu 1, qui en demande 2",
        ),
        (
            PlaybackError::TooManySteps { steps: 9, max: 8 },
            "replay de 9 pas, la relecture s'arrête à 8 pas (24 heures)",
        ),
        (
            PlaybackError::GameNotAtStart { step: 4 },
            "le jeu a déjà joué 4 pas, une relecture part du pas 0",
        ),
        (
            PlaybackError::GamePlayerRange {
                game: 2,
                min: 2,
                max: 8,
                got: 1,
            },
            "1 joueur pour le jeu 2, qui en demande de 2 à 8",
        ),
    ]
}

#[test]
fn every_refusal_keeps_its_exact_french_text() {
    let replay = replay_texts();
    let mut seen: Vec<usize> = replay.iter().map(|(e, _)| replay_variant(e)).collect();
    seen.sort_unstable();
    assert_eq!(seen, (0..19).collect::<Vec<_>>(), "one text per variant");
    for (error, text) in &replay {
        assert_eq!(error.message_fr(), *text, "{error:?}");
    }

    let playback = playback_texts();
    let mut seen: Vec<usize> = playback.iter().map(|(e, _)| playback_variant(e)).collect();
    seen.sort_unstable();
    assert_eq!(seen, (0..5).collect::<Vec<_>>(), "one text per variant");
    for (error, text) in &playback {
        assert_eq!(error.message_fr(), *text, "{error:?}");
    }

    assert_eq!(replay.len() + playback.len(), 24);
}

/// The refusal line of `replay-check` is the public text, word for word.
#[test]
fn replay_check_prints_the_public_text() {
    let mut damaged: Vec<Vec<u8>> = vec![
        Vec::new(),
        b"ABCD".to_vec(),
        b"SBRP\x09\x00".to_vec(),
        b"SBRP\x01\x00".to_vec(),
    ];
    let frozen = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/sabre-sim2.sbr"),
    )
    .unwrap();
    damaged.push(frozen.clone());
    let mut flipped = frozen.clone();
    flipped[40] ^= 1;
    damaged.push(flipped);
    let mut longer = frozen;
    longer.push(0);
    damaged.push(longer);
    for bytes in &damaged {
        let error = Replay::from_bytes(bytes).unwrap_err();
        let report = check_replay_bytes("f.sbr", bytes);
        assert_eq!(report.status, CheckStatus::Refused);
        assert_eq!(
            report.text,
            format!("Fichier : f.sbr\nRefusé : {}\n", error.message_fr())
        );
    }
}
