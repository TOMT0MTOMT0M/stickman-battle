//! Outils partagés par les tests de la tâche 6 (spec 002) : replay de référence de la spec 001,
//! lu à sa place dans `sb_sim` sans le copier, et replays figés à 8 joueurs de `sb_replay`.

// Each test file uses its own part of these tools.
#![allow(dead_code)]

pub mod hop;

use std::path::PathBuf;

use sb_replay::{
    DEFAULT_CHECKPOINT_INTERVAL, Game, Header, Recorder, Replay, TextReplay,
    shifted_reference_inputs,
};
use sb_sim::{ArenaId, MAX_PLAYERS, MiniGame, StepInput};

/// The reference replay of spec 001 (text file in `sb_sim`) and the frozen replay of
/// `sb_replay` made from it, for each arena.
pub const SESSIONS: [(ArenaId, &str, &str); 2] = [
    (ArenaId::TestArena, "arena.txt", "arena.sbr"),
    (ArenaId::TestTrack, "track.txt", "track.sbr"),
];

/// Players of the frozen replays.
pub const FROZEN_PLAYERS: u8 = 8;

pub fn reference_text_path(file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../sb_sim/tests/reference_replay")
        .join(file)
}

pub fn reference_text(file: &str) -> String {
    let path = reference_text_path(file);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

pub fn reference(file: &str) -> TextReplay {
    TextReplay::parse(&reference_text(file)).unwrap_or_else(|e| panic!("{file}: {e}"))
}

pub fn frozen_path(file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(file)
}

/// Records `inputs` (`inputs[step - 1][slot]`) played by the current simulation.
pub fn record_with_simulation(header: Header, inputs: &[Vec<StepInput>]) -> Replay {
    let mut game = Game::from_header(&header).unwrap();
    let mut recorder = Recorder::new(header).unwrap();
    for (index, step_inputs) in inputs.iter().enumerate() {
        game.advance(step_inputs);
        let step = u32::try_from(index + 1).unwrap();
        recorder.record(step, step_inputs, game.checksum()).unwrap();
    }
    recorder.finish()
}

/// The shifted reference inputs of `reference` for the frozen replays: 8 players, the length of
/// the reference plus 7 steps, so that the last player ends its reference.
pub fn frozen_inputs(reference: &TextReplay) -> Vec<Vec<StepInput>> {
    assert_eq!(
        reference.players(),
        1,
        "the reference replay has one player"
    );
    let single: Vec<StepInput> = reference.player_inputs(0).unwrap().collect();
    let players = usize::from(FROZEN_PLAYERS);
    assert_eq!(players, MAX_PLAYERS);
    let steps = single.len() + players - 1;
    shifted_reference_inputs(&single, players, steps)
}

/// What the frozen replay of `reference` must be with the current simulation: its seed and its
/// arena, 8 players, shifted reference inputs, default checkpoint interval.
pub fn frozen_recording(reference: &TextReplay) -> Replay {
    let header = Header {
        players: FROZEN_PLAYERS,
        ..reference.header(DEFAULT_CHECKPOINT_INTERVAL)
    };
    record_with_simulation(header, &frozen_inputs(reference))
}
