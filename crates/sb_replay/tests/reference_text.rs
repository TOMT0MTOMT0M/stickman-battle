//! Format texte du replay de référence de la spec 001 (spec 002, tâche 6) : critère 16 (les
//! deux fichiers texte de `sb_sim`, lus à leur place, convertis au format de l'ADR 0008 avec un
//! intervalle de 10 pas, sommes et empreintes RECOPIÉES, se rejouent à l'identique), refus du
//! texte avec le numéro de ligne, et entrées de référence décalées.

mod common;

use std::num::NonZeroU16;

use common::{SESSIONS, reference, reference_text};
use sb_replay::{
    Advance, Checkpoint, GameSetup, Playback, REFERENCE_TEXT_INTERVAL, Replay, TextError,
    TextReplay, Verdict, play_back, shifted_reference_inputs,
};
use sb_sim::{ArenaId, Button, Direction, Horizontal, SIM_VERSION, StepInput, Vertical};

fn convert(text: &str) -> Replay {
    TextReplay::parse(text)
        .unwrap()
        .to_replay(REFERENCE_TEXT_INTERVAL)
        .unwrap()
}

fn through_bytes(replay: &Replay) -> Replay {
    let back = Replay::from_bytes(&replay.to_bytes()).unwrap();
    assert_eq!(&back, replay);
    back
}

// ---------------------------------------------------------------------------------------------
// Criterion 16.

#[test]
fn the_reference_replays_convert_and_play_back_identical_at_every_checkpoint() {
    assert_eq!(REFERENCE_TEXT_INTERVAL.get(), 10);
    for (arena, file, _) in SESSIONS {
        let text = reference(file);
        assert_eq!(text.sim_version(), SIM_VERSION, "{file}");
        assert_eq!(text.arena(), arena, "{file}");
        assert_eq!(text.players(), 1, "{file}");
        assert!(text.step_count() > 0, "{file}");

        let replay = text.to_replay(REFERENCE_TEXT_INTERVAL).unwrap();
        let header = replay.header();
        assert_eq!(header.game, GameSetup::Sandbox { arena });
        assert_eq!(header.players, 1);
        assert_eq!(header.seed, text.seed());
        assert_eq!(header.checkpoint_interval, REFERENCE_TEXT_INTERVAL);
        assert_eq!(replay.step_count(), text.step_count());
        assert!(replay.steps().eq(text.steps()), "{file}: inputs");
        // Copied from the `sum` lines, not computed by the simulation.
        assert_eq!(replay.checkpoints(), text.checkpoints(), "{file}");

        let replay = through_bytes(&replay);
        let mut playback = Playback::from_replay(replay.clone()).unwrap();
        let mut checked = 0;
        loop {
            match playback.advance() {
                Advance::Played { .. } => {}
                Advance::Checked { .. } => checked += 1,
                Advance::Diverged(divergence) => panic!("{file}: {divergence}"),
                Advance::Over => break,
            }
        }
        assert_eq!(checked, replay.checkpoints().len(), "{file}");
        assert_eq!(playback.verdict(), Some(Verdict::Identical), "{file}");
        assert_eq!(playback.step(), text.step_count());
    }
}

/// The text with word `word` (from 0) of its `n`-th `sum` line (from 0) xor-ed with 1.
fn with_sum_changed(text: &str, n: usize, word: usize) -> String {
    let mut seen = 0;
    let mut out = String::new();
    for line in text.lines() {
        if line.starts_with("sum ") {
            if seen == n {
                let mut words: Vec<String> = line.split(' ').map(str::to_owned).collect();
                let value = u64::from_str_radix(&words[word], 16).unwrap() ^ 1;
                words[word] = format!("{value:016x}");
                out.push_str(&words.join(" "));
                out.push('\n');
                seen += 1;
                continue;
            }
            seen += 1;
        }
        out.push_str(line);
        out.push('\n');
    }
    assert!(seen > n, "not enough sum lines");
    out
}

#[test]
fn a_copied_checksum_or_digest_that_is_wrong_makes_the_playback_diverge() {
    for (_, file, _) in SESSIONS {
        let text = reference_text(file);
        for (n, word) in [(2, 2), (4, 3), (0, 2), (0, 3)] {
            let replay = through_bytes(&convert(&with_sum_changed(&text, n, word)));
            let Verdict::Diverged(divergence) = play_back(&replay).unwrap() else {
                panic!("{file}: sum line {n}, word {word} changed, still identical");
            };
            assert_eq!(divergence.index, n, "{file}");
            assert_eq!(divergence.step(), replay.checkpoints()[n].step);
            // Only the copied value was changed: the playback computes the original one.
            assert_eq!(divergence.state_matches(), word == 3, "{file}");
            assert_eq!(divergence.digest_matches(), word == 2, "{file}");
        }
    }
}

#[test]
fn the_conversion_is_deterministic() {
    for (_, file, _) in SESSIONS {
        let text = reference_text(file);
        assert_eq!(
            convert(&text).to_bytes(),
            convert(&text).to_bytes(),
            "{file}"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Reading the text.

/// A small valid text of 2 players: 3 steps, checkpoints every 2 steps (values made up).
fn small(sim_version: u32) -> String {
    format!(
        "# comment\n\
         sim_version {sim_version}\n\
         arena TestTrack\n\
         \n\
         players 2\n\
         seed 99\n\
         2 000 022\n\
         1 030 000\n\
         sum 2 00000000000000aa 00000000000000bb\n\
         sum 3 00000000000000cc 00000000000000dd\n"
    )
}

fn right_jump() -> StepInput {
    StepInput {
        direction: Direction {
            horizontal: Horizontal::Right,
            vertical: Vertical::None,
        },
        jump: Button {
            pressed: false,
            held: true,
        },
        ..StepInput::default()
    }
}

#[test]
fn a_valid_text_is_read_whole() {
    let text = TextReplay::parse(&small(SIM_VERSION)).unwrap();
    assert_eq!(text.sim_version(), SIM_VERSION);
    assert_eq!(text.arena(), ArenaId::TestTrack);
    assert_eq!(text.players(), 2);
    assert_eq!(text.seed(), 99);
    assert_eq!(text.step_count(), 3);
    let jump = StepInput::from_bits(0x030).unwrap();
    let idle = StepInput::default();
    let steps: Vec<Vec<StepInput>> = text.steps().map(<[StepInput]>::to_vec).collect();
    assert_eq!(
        steps,
        [
            vec![idle, right_jump()],
            vec![idle, right_jump()],
            vec![jump, idle]
        ]
    );
    let first: Vec<StepInput> = text.player_inputs(0).unwrap().collect();
    assert_eq!(first, [idle, idle, jump]);
    let second: Vec<StepInput> = text.player_inputs(1).unwrap().collect();
    assert_eq!(second, [right_jump(), right_jump(), idle]);
    assert!(text.player_inputs(2).is_none());
    assert_eq!(
        text.checkpoints(),
        [
            Checkpoint {
                step: 2,
                state: 0xaa,
                digest: 0xbb
            },
            Checkpoint {
                step: 3,
                state: 0xcc,
                digest: 0xdd
            }
        ]
    );

    let replay = text.to_replay(NonZeroU16::new(2).unwrap()).unwrap();
    assert_eq!(replay.checkpoints(), text.checkpoints());
    assert!(replay.steps().eq(text.steps()));
    through_bytes(&replay);
}

/// `small` with line `line` (from 1) replaced by `by`.
fn small_with(line: usize, by: &str) -> String {
    small(SIM_VERSION)
        .lines()
        .enumerate()
        .map(|(index, text)| if index + 1 == line { by } else { text })
        .collect::<Vec<_>>()
        .join("\n")
}

fn word(s: &str) -> String {
    s.to_owned()
}

#[test]
fn every_refusal_of_the_text_names_its_line() {
    let cases: Vec<(String, TextError)> = vec![
        (
            small_with(3, "arena TestArena extra"),
            TextError::WordCount {
                line: 3,
                expected: 2,
                got: 3,
            },
        ),
        (
            small_with(3, "level TestArena"),
            TextError::UnknownKeyword {
                line: 3,
                word: word("level"),
            },
        ),
        (
            small_with(3, "arena Moon"),
            TextError::UnknownArena {
                line: 3,
                name: word("Moon"),
            },
        ),
        (
            small_with(2, "sim_version two"),
            TextError::InvalidNumber {
                line: 2,
                word: word("two"),
            },
        ),
        (
            small_with(2, "sim_version +2"),
            TextError::InvalidNumber {
                line: 2,
                word: word("+2"),
            },
        ),
        (
            small_with(2, "sim_version 4294967296"),
            TextError::InvalidNumber {
                line: 2,
                word: word("4294967296"),
            },
        ),
        (
            small_with(4, "seed 3"),
            TextError::Repeated {
                line: 6,
                field: "seed",
            },
        ),
        (
            small_with(5, "players 0"),
            TextError::PlayerCount {
                line: 5,
                players: 0,
            },
        ),
        (
            small_with(5, "players 9"),
            TextError::PlayerCount {
                line: 5,
                players: 9,
            },
        ),
        (
            small_with(5, "players 300"),
            TextError::PlayerCount {
                line: 5,
                players: 300,
            },
        ),
        (
            small_with(5, "1 000 000"),
            TextError::InputsBeforePlayers { line: 5 },
        ),
        (
            small_with(7, "2 000"),
            TextError::WordCount {
                line: 7,
                expected: 3,
                got: 2,
            },
        ),
        (
            small_with(7, "0 000 000"),
            TextError::ZeroLengthRun { line: 7 },
        ),
        (
            small_with(7, "2 000 1000"),
            TextError::InvalidInputBits {
                line: 7,
                slot: 1,
                bits: 0x1000,
            },
        ),
        (
            small_with(7, "2 000 003"),
            TextError::InvalidInputBits {
                line: 7,
                slot: 1,
                bits: 0x003,
            },
        ),
        (
            small_with(7, "2 000 10000"),
            TextError::InvalidNumber {
                line: 7,
                word: word("10000"),
            },
        ),
        (
            small_with(7, "2 000 +22"),
            TextError::InvalidNumber {
                line: 7,
                word: word("+22"),
            },
        ),
        (
            small_with(7, "4294967295 000 000"),
            TextError::TooManySteps { line: 8 },
        ),
        (
            small_with(9, "sum 2 xyz 00000000000000bb"),
            TextError::InvalidNumber {
                line: 9,
                word: word("xyz"),
            },
        ),
        (
            small_with(9, "sum 2 10000000000000000 00000000000000bb"),
            TextError::InvalidNumber {
                line: 9,
                word: word("10000000000000000"),
            },
        ),
        (
            small_with(9, "sum 2 aa"),
            TextError::WordCount {
                line: 9,
                expected: 4,
                got: 3,
            },
        ),
        (
            small_with(2, "# no version"),
            TextError::Missing {
                field: "sim_version",
            },
        ),
        (small_with(3, ""), TextError::Missing { field: "arena" }),
        (small_with(6, ""), TextError::Missing { field: "seed" }),
    ];
    for (text, expected) in cases {
        assert_eq!(TextReplay::parse(&text), Err(expected.clone()), "{text}");
        assert!(expected.to_string().len() > 4);
    }
    // No players line at all, and no input either.
    let text = "sim_version 2\narena TestArena\nseed 1\n";
    assert_eq!(
        TextReplay::parse(text),
        Err(TextError::Missing { field: "players" })
    );
}

#[test]
fn reading_any_text_never_panics() {
    // Every prefix of a real file, and every line of it dropped: an error or a text, no panic.
    let text = reference_text("track.txt");
    let mut boundary = 0;
    while boundary <= text.len() {
        if text.is_char_boundary(boundary) {
            let _ = TextReplay::parse(&text[..boundary]);
        }
        boundary += 7;
    }
    let lines: Vec<&str> = text.lines().collect();
    for skip in 0..lines.len() {
        let without: Vec<&str> = lines
            .iter()
            .enumerate()
            .filter(|&(index, _)| index != skip)
            .map(|(_, line)| *line)
            .collect();
        if let Ok(parsed) = TextReplay::parse(&without.join("\n")) {
            let _ = parsed.to_replay(REFERENCE_TEXT_INTERVAL);
        }
    }
}

#[test]
fn the_conversion_refuses_another_version_and_misplaced_sums() {
    let other = TextReplay::parse(&small(SIM_VERSION + 1)).unwrap();
    assert_eq!(
        other.to_replay(NonZeroU16::new(2).unwrap()),
        Err(TextError::SimVersion {
            line: 2,
            recorded: SIM_VERSION + 1,
            expected: SIM_VERSION
        })
    );

    let text = TextReplay::parse(&small(SIM_VERSION)).unwrap();
    // Every 3 steps: a single checkpoint at step 3; the first sum line is at step 2.
    assert_eq!(
        text.to_replay(NonZeroU16::new(3).unwrap()),
        Err(TextError::CheckpointStep {
            line: 9,
            expected: 3,
            got: 2
        })
    );
    // Every step: three checkpoints, the first sum line is at step 2 instead of 1.
    assert_eq!(
        text.to_replay(NonZeroU16::new(1).unwrap()),
        Err(TextError::CheckpointStep {
            line: 9,
            expected: 1,
            got: 2
        })
    );
    // Every 2 steps, sum lines swapped: the first one is at step 3 instead of 2.
    let (first, second) = (
        "sum 2 00000000000000aa 00000000000000bb",
        "sum 3 00000000000000cc 00000000000000dd",
    );
    let swapped =
        small(SIM_VERSION).replace(&format!("{first}\n{second}"), &format!("{second}\n{first}"));
    assert_eq!(
        TextReplay::parse(&swapped)
            .unwrap()
            .to_replay(NonZeroU16::new(2).unwrap()),
        Err(TextError::CheckpointStep {
            line: 9,
            expected: 2,
            got: 3
        })
    );
    // A sum line too many, or one missing at the end.
    let extra = format!("{}sum 4 0 0\n", small(SIM_VERSION));
    assert_eq!(
        TextReplay::parse(&extra)
            .unwrap()
            .to_replay(NonZeroU16::new(2).unwrap()),
        Err(TextError::CheckpointCount {
            expected: 2,
            got: 3
        })
    );
    let missing = small_with(10, "");
    assert_eq!(
        TextReplay::parse(&missing)
            .unwrap()
            .to_replay(NonZeroU16::new(2).unwrap()),
        Err(TextError::CheckpointCount {
            expected: 2,
            got: 1
        })
    );
    // On the real files, an interval other than 10 is refused at the first sum line.
    let arena = reference("arena.txt");
    assert!(matches!(
        arena.to_replay(NonZeroU16::new(60).unwrap()),
        Err(TextError::CheckpointStep {
            expected: 60,
            got: 10,
            ..
        })
    ));
}

// ---------------------------------------------------------------------------------------------
// Shifted reference inputs.

#[test]
fn the_shifted_reference_inputs_follow_the_spec() {
    let a = StepInput::from_bits(0x030).unwrap();
    let b = StepInput::from_bits(0x002).unwrap();
    let c = StepInput::from_bits(0x304).unwrap();
    let o = StepInput::default();
    // Slot k: k empty steps, the reference, then the empty input.
    assert_eq!(
        shifted_reference_inputs(&[a, b, c], 3, 6),
        [
            vec![a, o, o],
            vec![b, a, o],
            vec![c, b, a],
            vec![o, c, b],
            vec![o, o, c],
            vec![o, o, o],
        ]
    );
    // Cut short: only the steps asked for.
    assert_eq!(
        shifted_reference_inputs(&[a, b, c], 2, 2),
        [vec![a, o], vec![b, a]]
    );
    assert_eq!(
        shifted_reference_inputs(&[a], 1, 3),
        [vec![a], vec![o], vec![o]]
    );
    assert!(shifted_reference_inputs(&[a], 8, 0).is_empty());
    assert!(
        shifted_reference_inputs(&[], 2, 2)
            .iter()
            .flatten()
            .all(|&i| i == o)
    );

    // On the reference replay, at 8 players: each slot plays the whole reference, shifted.
    let text = reference("arena.txt");
    let single: Vec<StepInput> = text.player_inputs(0).unwrap().collect();
    let steps = single.len() + 7;
    let shifted = shifted_reference_inputs(&single, 8, steps);
    assert_eq!(shifted.len(), steps);
    for slot in 0..8 {
        let column: Vec<StepInput> = shifted.iter().map(|step| step[slot]).collect();
        assert!(column[..slot].iter().all(|&i| i == o));
        assert_eq!(column[slot..slot + single.len()], single[..]);
        assert!(column[slot + single.len()..].iter().all(|&i| i == o));
    }
}
