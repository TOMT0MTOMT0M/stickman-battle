//! Replays figés de `sb_replay` (spec 002, tâche 6, critère 17) : un par arène, dans
//! `tests/data/` (`arena.sbr`, `track.sbr`), à 8 joueurs, avec les entrées de référence
//! décalées (le joueur `k` joue le replay de référence de la spec 001 avec `k` pas de retard),
//! la graine du replay de référence et l'intervalle par défaut (60 pas). Leur longueur est celle
//! de la référence plus 7 pas, pour que le dernier joueur finisse la sienne.
//!
//! Le test lit chaque fichier, le rejoue à l'identique (la CI le lance sous Windows et Linux, en
//! debug et en release), vérifie que les 8 joueurs passent par les onze poses dans l'arène, puis
//! que le fichier est octet pour octet ce que redonnerait un enregistrement des mêmes entrées
//! avec la simulation actuelle : un fichier périmé ne passe pas en silence.
//!
//! **Régénérer** après un changement voulu d'une règle ou d'une valeur, dans cet ordre
//! (procédure de `SIM_VERSION`, ADR 0002) : monter `sb_sim::SIM_VERSION`, réenregistrer le
//! replay de référence de `sb_sim` (`SB_SIM_RECORD_REPLAY=1 cargo test -p sb_sim --test
//! reference_replay`), puis :
//!
//! ```text
//! SB_REPLAY_RECORD=1 cargo test -p sb_replay --test frozen_replays
//! ```
//!
//! Ce n'est pas un test désactivé : avec la variable, le même test réécrit les fichiers
//! `tests/data/*.sbr` à partir du replay de référence de `sb_sim`, puis fait toutes les
//! vérifications habituelles. Seule la valeur `1` enregistre, et jamais quand la variable `CI`
//! est définie. Les fichiers sont binaires (`*.sbr binary` dans `.gitattributes`) : relire leur
//! taille et la sortie de `replay-check` plutôt qu'un diff.
//!
//! Si les règles changent sans régénérer ces fichiers, ce test échoue : la relecture diverge, ou
//! le fichier n'est plus celui d'un nouvel enregistrement. Le message rappelle la procédure.
//! Limite, la même que pour le replay de référence de `sb_sim` (ADR 0002) : régénérer sans
//! monter `SIM_VERSION` repasse le test. C'est la relecture de la PR qui doit le voir.

mod common;

use common::{FROZEN_PLAYERS, SESSIONS, frozen_inputs, frozen_path, frozen_recording, reference};
use sb_replay::{
    Advance, DEFAULT_CHECKPOINT_INTERVAL, GameSetup, Playback, Replay, ReplayError, Verdict,
};
use sb_sim::{ArenaId, Pose, SIM_VERSION};

/// Environment variable that records the frozen replays again before checking them.
const RECORD_VAR: &str = "SB_REPLAY_RECORD";

const PROCEDURE: &str = "If the simulation changed on purpose: bump sb_sim::SIM_VERSION \
     (ADR 0002), record the reference replay of sb_sim again (SB_SIM_RECORD_REPLAY=1 cargo test \
     -p sb_sim --test reference_replay), then the frozen replays of sb_replay \
     (SB_REPLAY_RECORD=1 cargo test -p sb_replay --test frozen_replays). If not, the \
     simulation changed by mistake: it is no longer deterministic or a rule moved.";

const POSES: [Pose; 11] = [
    Pose::Idle,
    Pose::Run,
    Pose::Jump,
    Pose::DoubleJump,
    Pose::Fall,
    Pose::Land,
    Pose::Dash,
    Pose::Slide,
    Pose::WallSlide,
    Pose::WallJump,
    Pose::Ceiling,
];

fn pose_index(pose: Pose) -> usize {
    POSES.iter().position(|&p| p == pose).unwrap()
}

/// Plays `replay` back step by step; returns, for each slot, the poses seen at the end of a
/// step. Panics with the procedure on a divergence.
fn play_back_and_cover(file: &str, replay: &Replay) -> Vec<[bool; 11]> {
    let players = usize::from(replay.header().players);
    let mut seen = vec![[false; 11]; players];
    let mut playback = Playback::from_replay(replay.clone()).unwrap();
    loop {
        match playback.advance() {
            Advance::Played { .. } | Advance::Checked { .. } => {}
            Advance::Diverged(divergence) => panic!(
                "{file}: the frozen replay diverges with the current simulation: {divergence}.\n\
                 {PROCEDURE}"
            ),
            Advance::Over => break,
        }
        let sandbox = playback.game().as_sandbox().unwrap();
        for (slot, poses) in seen.iter_mut().enumerate() {
            poses[pose_index(sandbox.view(slot).pose)] = true;
        }
    }
    assert_eq!(playback.verdict(), Some(Verdict::Identical), "{file}");
    seen
}

#[test]
fn the_frozen_replays_play_back_identical_and_match_a_new_recording() {
    // Records only for the exact value 1, and never in CI: there, the frozen files would be
    // rewritten, then compared with themselves.
    let record = std::env::var(RECORD_VAR).is_ok_and(|value| value == "1");
    assert!(
        !(record && std::env::var_os("CI").is_some()),
        "{RECORD_VAR}=1 rewrites the frozen replays: it is refused when CI is set"
    );
    for (arena, text_file, file) in SESSIONS {
        let reference = reference(text_file);
        assert_eq!(
            reference.sim_version(),
            SIM_VERSION,
            "{text_file}: the reference replay of sb_sim is not recorded with this SIM_VERSION. \
             {PROCEDURE}"
        );
        let fresh = frozen_recording(&reference).to_bytes();
        let path = frozen_path(file);
        if record {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &fresh).unwrap();
            println!("recorded {} ({} bytes)", path.display(), fresh.len());
        }

        let bytes =
            std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}. {PROCEDURE}", path.display()));
        let replay = match Replay::from_bytes(&bytes) {
            Ok(replay) => replay,
            Err(error @ ReplayError::SimVersion { .. }) => {
                panic!("{file}: {error}. {PROCEDURE}")
            }
            Err(error) => panic!("{file}: refused ({error}); was it changed by hand?"),
        };
        let header = replay.header();
        assert_eq!(header.game, GameSetup::Sandbox { arena }, "{file}");
        assert_eq!(header.players, FROZEN_PLAYERS, "{file}");
        assert_eq!(header.seed, reference.seed(), "{file}");
        assert_eq!(
            header.checkpoint_interval, DEFAULT_CHECKPOINT_INTERVAL,
            "{file}"
        );
        assert_eq!(
            replay.step_count(),
            reference.step_count() + u32::from(FROZEN_PLAYERS) - 1,
            "{file}"
        );
        let expected_inputs = frozen_inputs(&reference);
        assert!(
            replay.steps().eq(expected_inputs.iter().map(Vec::as_slice)),
            "{file}: not the shifted reference inputs of {text_file}. {PROCEDURE}"
        );

        let seen = play_back_and_cover(file, &replay);
        // Each player plays the whole reference: none is left out by the shift.
        assert!(
            seen.iter().all(|poses| *poses == seen[0]),
            "{file}: the players do not all take the same poses: {seen:?}"
        );
        for (slot, poses) in seen.iter().enumerate() {
            let missing: Vec<Pose> = POSES
                .iter()
                .zip(poses)
                .filter(|&(_, &seen)| !seen)
                .map(|(&pose, _)| pose)
                .collect();
            println!(
                "{file}: slot {slot}, poses missing: {missing:?}; {} bytes, {} checkpoints",
                bytes.len(),
                replay.checkpoints().len()
            );
            if arena == ArenaId::TestArena {
                assert!(
                    missing.is_empty(),
                    "{file}: slot {slot} never takes the poses {missing:?}"
                );
            }
        }

        assert!(
            bytes == fresh,
            "{file}: the frozen replay plays back identical, but is not the one a new recording \
             of the shifted reference inputs gives ({} bytes, new recording {} bytes): the \
             reference replay or the recording changed. {PROCEDURE}",
            bytes.len(),
            fresh.len()
        );
    }
}
