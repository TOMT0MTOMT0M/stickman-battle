//! Non-régression de la piste technique (spec 007, tâche 6 ; ADR 0017, points 3 et 4).
//!
//! - Critère 14, « sans faire confiance » : 200 modifications d'une seule entrée (un bouton, à un
//!   pas, pour un joueur ; positions tirées à graine fixe ; empreinte du fichier recalculée) dans
//!   le replay figé du bac à sable `arena.sbr` et 200 dans celui du Sabre. Chaque fois, la
//!   vérification rend exactement ce que dit une simulation directe des entrées modifiées : le
//!   refus `Diverged` au premier point de contrôle qui diffère, ou, si aucun ne diffère, le
//!   résultat (somme finale et classement) de ces entrées.
//! - Critère 15, falsification cohérente : entrées changées, points de contrôle et empreinte
//!   recalculés. Elle est **acceptée**, avec le résultat des nouvelles entrées : la vérification
//!   prouve qu'une partie est rejouable, pas qu'un humain l'a jouée.
//! - Critère 17 : les trois fichiers figés donnent le même état final et le même classement par
//!   les trois chemins (`Playback`, `Ghost`, `verify_replay`) et par une simulation directe. Aucune
//!   nouvelle valeur figée : tout est recalculé, et rattaché au seul chiffre que les fichiers figés
//!   portent déjà, la somme de leur dernier point de contrôle. Aucun test de `sb_replay` ne lit
//!   l'horloge, hors la mesure affichée de `tests/cost.rs` (garde plus bas).
//! - Critère 18, pour sa part testable ici : `sb_replay` ne dépend que de `sb_sim`.
//!
//! Les fichiers figés sont lus sans être modifiés ; les copies retouchées le sont en mémoire. Le
//! hasard vient d'un générateur à graine fixe écrit ici.

mod common;

use std::path::{Path, PathBuf};

use common::frozen_path;
use sb_replay::{
    Divergence, Game, Ghost, GhostStatus, Header, Limits, Playback, Recorder, Refusal, Replay,
    Verdict, VerifiedRun, verify_replay,
};
use sb_sim::{Horizontal, MiniGame, StepInput};

const FROZEN: [&str; 7] = [
    "arena.sbr",
    "track.sbr",
    "sabre.sbr",
    "last_stand.sbr",
    "parkour-test.sbr",
    "hop.sbr",
    "hop-solo.sbr",
];

/// Single-input changes per replay (criterion 14, H).
const SINGLE_CHANGES: usize = 200;

const SEED: u64 = 0x5eed_0007_0006_0014;

// ---------------------------------------------------------------------------------------------
// Utilities.

fn frozen(file: &str) -> Vec<u8> {
    let path = frozen_path(file);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// SplitMix64, for the positions of the changes.
struct Draw(u64);

impl Draw {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Integer in `[0, n[`.
    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next_u64() % u64::try_from(n).unwrap()).unwrap()
    }
}

fn steps_of(replay: &Replay) -> Vec<Vec<StepInput>> {
    replay.steps().map(<[StepInput]>::to_vec).collect()
}

/// The direct simulation of `steps` (`steps[n - 1][slot]`) with the game of `header`, without
/// `Playback`, `Ghost` nor `verify_replay`: the replay a recording of it gives (its checkpoints
/// computed by the recorder) and the game after the last step.
fn simulate(header: Header, steps: &[Vec<StepInput>]) -> (Replay, Game) {
    let mut game = Game::from_header(&header).unwrap();
    let mut recorder = Recorder::new(header).unwrap();
    for inputs in steps {
        game.advance(inputs);
        recorder
            .record(game.step(), inputs, game.checksum())
            .unwrap();
    }
    (recorder.finish(), game)
}

/// What the direct simulation says the verification of `steps` against the checkpoints of
/// `original` must give: the first checkpoint that differs, or the result of these inputs.
fn expected_verification(
    original: &Replay,
    steps: &[Vec<StepInput>],
) -> Result<VerifiedRun, Refusal> {
    let (direct, game) = simulate(*original.header(), steps);
    let first_difference = original
        .checkpoints()
        .iter()
        .zip(direct.checkpoints())
        .enumerate()
        .find(|(_, (expected, actual))| expected != actual);
    match first_difference {
        Some((index, (expected, actual))) => Err(Refusal::Diverged(Divergence {
            index,
            expected: *expected,
            actual: *actual,
        })),
        None => Ok(VerifiedRun {
            header: *original.header(),
            steps: direct.step_count(),
            final_state: game.checksum(),
            ranking: game.ranking(),
        }),
    }
}

/// The button bits of the compact format (ADR 0006): `pressed` and `held` of jump, action,
/// defense and parry. Flipping one of them always gives a valid input.
const BUTTON_BITS: [u16; 8] = [4, 5, 6, 7, 8, 9, 10, 11];

/// `input` with one button bit flipped.
fn flipped(input: StepInput, bit: u16) -> StepInput {
    StepInput::from_bits(input.to_bits() ^ (1 << bit)).expect("a button bit gives a valid input")
}

/// The opposite horizontal direction, so that a changed input changes the movement.
fn turned(input: StepInput) -> StepInput {
    let mut input = input;
    input.direction.horizontal = match input.direction.horizontal {
        Horizontal::Right => Horizontal::Left,
        Horizontal::Left | Horizontal::None => Horizontal::Right,
    };
    input
}

/// The final checksum and ranking of `bytes` by each of the three paths and by a direct
/// simulation, after checking that the four agree.
fn final_result_by_the_three_paths(file: &str, bytes: &[u8]) -> (u64, Vec<u8>) {
    let replay = Replay::from_bytes(bytes).unwrap_or_else(|e| panic!("{file}: {e}"));
    let total = replay.step_count();

    // Direct simulation, without any reader of `sb_replay`.
    let mut direct = Game::from_header(replay.header()).unwrap();
    for inputs in replay.steps() {
        direct.advance(inputs);
    }
    let expected = (direct.checksum(), direct.ranking());

    // 1. Playback.
    let mut playback = Playback::from_replay(replay.clone()).unwrap();
    assert_eq!(playback.run_to_end(), Verdict::Identical, "{file}");
    let played = playback.into_game();
    assert_eq!(played, direct, "{file}: Playback");

    // 2. Ghost, to the end, then again after a return to step 0.
    let mut ghost = Ghost::from_bytes(bytes, Limits::UNLIMITED).unwrap();
    for pass in 0..2 {
        assert_eq!(ghost.advance_to(total), &GhostStatus::Finished, "{file}");
        assert_eq!(ghost.step(), total, "{file}");
        let game = ghost.game().expect("a finished ghost has its game");
        assert_eq!(game, &direct, "{file}: Ghost, pass {pass}");
        assert_eq!((game.checksum(), game.ranking()), expected, "{file}");
        ghost.rewind();
    }
    assert_eq!(ghost.simulated_steps(), 2 * u64::from(total), "{file}");

    // 3. Verification.
    let run = verify_replay(bytes, Limits::UNLIMITED).unwrap_or_else(|e| panic!("{file}: {e}"));
    assert_eq!(
        run,
        VerifiedRun {
            header: *replay.header(),
            steps: total,
            final_state: expected.0,
            ranking: expected.1.clone(),
        },
        "{file}: verify_replay"
    );

    // Tied to the only value the frozen file already carries: its last checkpoint.
    let last = replay
        .checkpoints()
        .last()
        .expect("a frozen replay has steps");
    assert_eq!(last.step, total, "{file}");
    assert_eq!(
        last.state, expected.0,
        "{file}: last checkpoint of the file"
    );
    expected
}

// ---------------------------------------------------------------------------------------------
// Criterion 17: the frozen files, by the three paths.

#[test]
fn frozen_replays_give_the_same_end_by_playback_ghost_and_verification() {
    for file in FROZEN {
        let bytes = frozen(file);
        let (state, ranking) = final_result_by_the_three_paths(file, &bytes);
        // Determinism: a second run of the three paths gives the same result.
        assert_eq!(
            final_result_by_the_three_paths(file, &bytes),
            (state, ranking.clone()),
            "{file}"
        );
        if file == "sabre.sbr" {
            let mut places = ranking;
            places.sort_unstable();
            assert_eq!(places, [1, 2], "the frozen Sabre match has a ranking");
        } else if file == "last_stand.sbr" {
            let mut places = ranking;
            places.sort_unstable();
            assert!(
                places.iter().copied().eq(1..=8),
                "the frozen round of Last Stand has a ranking: {places:?}"
            );
        } else if file == "parkour-test.sbr" {
            assert_eq!(
                ranking,
                [1],
                "the frozen run of the Parkour reaches the finish"
            );
        } else if file == "hop.sbr" {
            assert_eq!(ranking, [2, 3, 1, 4], "the frozen round of Hop is over");
        } else if file == "hop-solo.sbr" {
            assert_eq!(ranking, [1], "the player of the frozen solo of Hop fell");
        } else {
            assert!(ranking.is_empty(), "{file}: the sandbox never ends");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Criterion 14: one changed input, the checkpoints of the file kept.

/// Runs the 200 single-input changes of criterion 14 on `file` and returns how many were
/// refused and how many accepted.
fn single_input_changes(file: &str, seed: u64) -> (usize, usize) {
    let replay = Replay::from_bytes(&frozen(file)).unwrap();
    let original = steps_of(&replay);
    let players = usize::from(replay.header().players);
    let mut draw = Draw(seed);
    let (mut refused, mut accepted) = (0, 0);
    for change in 0..SINGLE_CHANGES {
        let at = draw.below(original.len());
        let slot = draw.below(players);
        let bit = BUTTON_BITS[draw.below(BUTTON_BITS.len())];
        let mut steps = original.clone();
        steps[at][slot] = flipped(steps[at][slot], bit);
        let what = format!(
            "{file}, change {change}: step {}, slot {slot}, bit {bit}",
            at + 1
        );

        // The checkpoints of the file are kept; `to_bytes` writes the file hash again.
        let bytes = Replay::new(*replay.header(), &steps, replay.checkpoints().to_vec())
            .unwrap()
            .to_bytes();
        let expected = expected_verification(&replay, &steps);
        let verified = verify_replay(&bytes, Limits::UNLIMITED);
        assert_eq!(verified, expected, "{what}");

        match expected {
            Err(Refusal::Diverged(divergence)) => {
                // No checkpoint before the change can differ.
                let changed_step = u32::try_from(at + 1).unwrap();
                assert!(divergence.step() >= changed_step, "{what}");
                refused += 1;
            }
            Ok(_) => accepted += 1,
            Err(other) => panic!("{what}: unexpected refusal {other}"),
        }
    }
    (refused, accepted)
}

#[test]
fn a_single_changed_input_is_refused_or_verified_as_the_direct_simulation_says() {
    for (file, seed) in [("arena.sbr", SEED), ("sabre.sbr", SEED ^ 0x5ab2e)] {
        let (refused, accepted) = single_input_changes(file, seed);
        println!("criterion 14: {file}: {refused} refused, {accepted} verified");
        assert_eq!(refused + accepted, SINGLE_CHANGES, "{file}");
        assert!(refused > 0, "{file}: some changes must change the game");
        assert!(accepted > 0, "{file}: some changes must be absorbed");
    }
}

// Determinism: the same seed gives the same changes and the same answers.
#[test]
fn the_single_input_changes_are_the_same_with_the_same_seed() {
    let replay = Replay::from_bytes(&frozen("sabre.sbr")).unwrap();
    let draws = |seed| {
        let mut draw = Draw(seed);
        (0..SINGLE_CHANGES)
            .map(|_| {
                let at = draw.below(replay.step_count() as usize);
                let slot = draw.below(usize::from(replay.header().players));
                (at, slot, BUTTON_BITS[draw.below(BUTTON_BITS.len())])
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(draws(SEED), draws(SEED));
    assert_ne!(draws(SEED), draws(SEED ^ 1));
}

// ---------------------------------------------------------------------------------------------
// Criterion 15: the coherent forgery.

/// Step of the last elimination of a replay of Hop; `None` for another game.
fn last_fall(replay: &Replay) -> Option<u32> {
    let (_, game) = simulate(*replay.header(), &steps_of(replay));
    let hop = game.as_hop()?;
    (0..hop.player_count())
        .map(|slot| hop.hopper_view(slot).eliminated_at)
        .max()
}

/// LIMIT WRITTEN DOWN ON PURPOSE (ADR 0008, ADR 0017 point 4, GDD p. 29): a coherent forgery —
/// inputs changed, then the checkpoints and the file hash computed again by the simulation — is
/// ACCEPTED by `verify_replay`, with the result of the new inputs. The verification proves that
/// these inputs, with this seed and these rules, give this result: the game can be played back.
/// It does NOT prove that a human played it. A bot, or a file made by hand and recorded with
/// the simulation, passes. This test fails the day it is refused, so that the limit cannot
/// change in silence.
#[test]
fn a_coherent_forgery_is_accepted_the_verification_proves_replayable_not_played_by_a_human() {
    for file in FROZEN {
        let bytes = frozen(file);
        let replay = Replay::from_bytes(&bytes).unwrap();
        let honest = verify_replay(&bytes, Limits::UNLIMITED).unwrap();

        // Forged inputs: every player turns round for 30 steps from a third of the replay. In a
        // round of Hop, for the 30 steps up to the last fall: earlier, the next end of the track
        // that stops a player puts both games back in the same place.
        let mut steps = steps_of(&replay);
        let from = match last_fall(&replay) {
            Some(fall) => fall as usize - 30,
            None => steps.len() / 3,
        };
        for step in &mut steps[from..from + 30] {
            for input in step.iter_mut() {
                *input = turned(*input);
            }
        }
        // The forger records them with the simulation: new checkpoints, new file hash.
        let (forged, game) = simulate(*replay.header(), &steps);
        assert_ne!(
            forged.checkpoints(),
            replay.checkpoints(),
            "{file}: the forgery changes the game"
        );
        let forged_bytes = forged.to_bytes();
        assert_ne!(forged_bytes, bytes, "{file}");

        // Accepted, with the result of the forged inputs, not the one of the honest file.
        let run = verify_replay(&forged_bytes, Limits::UNLIMITED)
            .unwrap_or_else(|e| panic!("{file}: a coherent forgery is accepted, got {e}"));
        assert_eq!(
            run,
            VerifiedRun {
                header: *replay.header(),
                steps: replay.step_count(),
                final_state: game.checksum(),
                ranking: game.ranking(),
            },
            "{file}"
        );
        // The sandbox never ends, so the forged end differs from the honest one. The Sabre match
        // of the file may end on the same state: the forgery shows in its checkpoints (above).
        if file != "sabre.sbr" {
            assert_ne!(run.final_state, honest.final_state, "{file}");
        }
    }
}

/// The same limit, with inputs that no one played: a whole 8-player sandbox game made of drawn
/// inputs and recorded with the simulation is verified like any other. Nothing in the file
/// says, nor can say, who or what produced the inputs.
#[test]
fn a_replay_made_of_drawn_inputs_is_verified_like_a_played_one() {
    let header = *Replay::from_bytes(&frozen("track.sbr")).unwrap().header();
    let players = usize::from(header.players);
    let mut draw = Draw(SEED ^ 0x15);
    let mut drawn_input = || {
        // An axis is 0 to 2 (3 is not an input), the 8 button bits are free.
        let horizontal = draw.below(3);
        let vertical = draw.below(3);
        let buttons = draw.below(1 << 8);
        let bits = u16::try_from(horizontal | vertical << 2 | buttons << 4).unwrap();
        StepInput::from_bits(bits).unwrap()
    };
    let steps: Vec<Vec<StepInput>> = (0..600)
        .map(|_| (0..players).map(|_| drawn_input()).collect())
        .collect();
    let (made, game) = simulate(header, &steps);
    assert_eq!(
        verify_replay(&made.to_bytes(), Limits::UNLIMITED),
        Ok(VerifiedRun {
            header,
            steps: 600,
            final_state: game.checksum(),
            ranking: game.ranking(),
        })
    );
}

// ---------------------------------------------------------------------------------------------
// Criteria 17 and 18: no real clock, no new dependency.

fn rust_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, files);
        } else if path.extension().is_some_and(|e| e == "rs") {
            files.push(path);
        }
    }
}

/// Criterion 17: no code nor test of `sb_replay` reads the real clock, except the displayed
/// measure of criterion 19 (`tests/cost.rs`), which asserts nothing on a duration.
#[test]
fn no_code_nor_test_of_sb_replay_reads_the_real_clock() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&root.join("src"), &mut files);
    rust_files(&root.join("tests"), &mut files);
    files.sort();
    let measure = root.join("tests").join("cost.rs");
    // Written in two pieces, so that this file does not find itself.
    let clocks = [
        ["Inst", "ant"],
        ["System", "Time"],
        ["std::", "time"],
        ["thread::", "sleep"],
    ];
    let mut found = Vec::new();
    for file in files.iter().filter(|f| **f != measure) {
        let text = std::fs::read_to_string(file).unwrap();
        for [a, b] in clocks {
            if text.contains(&format!("{a}{b}")) {
                found.push(format!("{}: {a}{b}", file.display()));
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
    assert!(
        files.contains(&measure),
        "the measure of criterion 19 exists"
    );
}

/// Criterion 18, its part that a test can read: `sb_replay` depends on `sb_sim` only.
#[test]
fn sb_replay_depends_on_sb_sim_only() {
    let manifest =
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
            .unwrap();
    let mut section = "";
    let mut dependencies = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line;
        } else if section.contains("dependencies") && !line.is_empty() && !line.starts_with('#') {
            dependencies.push((section, line.split(['.', '=', ' ']).next().unwrap()));
        }
    }
    assert_eq!(dependencies, [("[dependencies]", "sb_sim")]);
}
