//! Enregistreur et relecture (spec 002, tâche 5b) : critère 15 (enregistrer puis rejouer à
//! l'identique), critère 18 (un écart est localisé, même quand il disparaît avant le point
//! suivant), cas limites de l'enregistreur et de la relecture, déterminisme.
//!
//! Les entrées tirées viennent d'un petit générateur à graine fixe écrit ici, comme
//! `long_inputs` de `crates/sb_sim/tests/determinism.rs` : touches tenues sur plusieurs pas,
//! uniquement des entrées valides, différentes pour chaque joueur.

use std::num::NonZeroU16;

use sb_replay::{
    Advance, Checkpoint, DEFAULT_CHECKPOINT_INTERVAL, Divergence, Game, GameSetup, Header,
    MAX_PLAYBACK_STEPS, Playback, PlaybackError, RecordError, Recorder, Replay, Verdict,
    checkpoint_steps, play_back, play_back_with,
};
use sb_sim::{
    ArenaId, Button, Horizontal, MAX_PLAYERS, MiniGame, Pose, Sandbox, StepInput, Vertical,
};

// ---------------------------------------------------------------------------------------------
// Utilities.

const SEED: u64 = 0x5eed_5b00_0000_0002;
const DRAWN_STEPS: usize = 3600;

/// SplitMix64, for the drawn inputs (the draw of `sb_sim` is private).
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
    fn below(&mut self, n: u32) -> u32 {
        u32::try_from(((self.next_u64() >> 32) * u64::from(n)) >> 32).unwrap()
    }
}

/// Next input of a player who keeps a direction for a while, holds jump, and taps the buttons
/// now and then: the law of `draw_input` in `crates/sb_sim/tests/determinism.rs`, plus a draw
/// for the parry (so the sequence of draws is no longer the same).
fn draw_input(draw: &mut Draw, last: StepInput) -> StepInput {
    let mut input = last;
    input.jump.pressed = false;
    input.action.pressed = false;
    input.defense.pressed = false;
    input.parry.pressed = false;
    if draw.below(20) == 0 {
        input.direction.horizontal = [
            Horizontal::None,
            Horizontal::Left,
            Horizontal::Right,
            Horizontal::Right,
        ][draw.below(4) as usize];
    }
    if draw.below(40) == 0 {
        input.direction.vertical =
            [Vertical::None, Vertical::Up, Vertical::Down][draw.below(3) as usize];
    }
    if draw.below(8) == 0 {
        let down = !input.jump.held;
        input.jump = Button {
            pressed: down || draw.below(4) == 0,
            held: down,
        };
    }
    if draw.below(30) == 0 {
        input.jump.pressed = true;
    }
    input.action.pressed = draw.below(50) == 0;
    input.defense.pressed = draw.below(60) == 0;
    // Parry (ADR 0013): read by no rule yet, carried like the other buttons.
    if draw.below(45) == 0 {
        let down = !input.parry.held;
        input.parry = Button {
            pressed: down,
            held: down,
        };
    }
    input
}

/// `steps` steps of drawn inputs for `players` players (`inputs[step - 1][slot]`), one draw
/// shared by the players in slot order, so that each player gets different inputs.
fn drawn_inputs(seed: u64, players: usize, steps: usize) -> Vec<Vec<StepInput>> {
    let mut draw = Draw(seed);
    let mut last = vec![StepInput::default(); players];
    (0..steps)
        .map(|_| {
            for input in &mut last {
                *input = draw_input(&mut draw, *input);
            }
            last.clone()
        })
        .collect()
}

fn interval(n: u16) -> NonZeroU16 {
    NonZeroU16::new(n).unwrap()
}

fn header(arena: ArenaId, players: u8, every: NonZeroU16) -> Header {
    Header {
        game: GameSetup::Sandbox { arena },
        players,
        seed: SEED,
        checkpoint_interval: every,
    }
}

/// A recorded game: the replay and the checksum after each step (`sums[step - 1]`).
struct Recording {
    replay: Replay,
    sums: Vec<u64>,
}

/// Plays `inputs` on the sandbox of `header` and records every step, as a game would.
fn record(header: Header, inputs: &[Vec<StepInput>]) -> Recording {
    let GameSetup::Sandbox { arena } = header.game else {
        panic!("these tests record the sandbox");
    };
    let mut game = Sandbox::new(usize::from(header.players), header.seed, arena);
    let mut recorder = Recorder::new(header).unwrap();
    let mut sums = Vec::with_capacity(inputs.len());
    for step_inputs in inputs {
        game.advance(step_inputs);
        let sum = game.checksum();
        recorder.record(game.step(), step_inputs, sum).unwrap();
        sums.push(sum);
    }
    Recording {
        replay: recorder.finish(),
        sums,
    }
}

/// Checkpoints computed as in `crates/sb_sim/tests/reference_replay.rs`, from the checksum
/// after each step: every `every` steps and after the last one.
fn reference_checkpoints(sums: &[u64], every: NonZeroU16) -> Vec<Checkpoint> {
    const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
    let every = u32::from(every.get());
    let mut out = Vec::new();
    let mut digest = FNV_OFFSET;
    for (index, &sum) in sums.iter().enumerate() {
        for byte in sum.to_le_bytes() {
            digest = (digest ^ u64::from(byte)).wrapping_mul(FNV_PRIME);
        }
        let step = u32::try_from(index + 1).unwrap();
        if step.is_multiple_of(every) || index + 1 == sums.len() {
            out.push(Checkpoint {
                step,
                state: sum,
                digest,
            });
            digest = FNV_OFFSET;
        }
    }
    out
}

/// Writes `replay` to bytes and reads it back, as a file would be.
fn through_bytes(replay: &Replay) -> Replay {
    let read = Replay::from_bytes(&replay.to_bytes()).unwrap();
    assert_eq!(&read, replay);
    read
}

/// `replay` with other inputs and the SAME checkpoints: the file hash is computed again by
/// the writing, so the file is valid and only the playback can see the change.
fn with_inputs(replay: &Replay, inputs: &[Vec<StepInput>]) -> Replay {
    let changed = Replay::new(*replay.header(), inputs, replay.checkpoints().to_vec()).unwrap();
    through_bytes(&changed)
}

/// Index of the first checkpoint at `step` or after.
fn first_checkpoint_from(replay: &Replay, step: u32) -> usize {
    replay
        .checkpoints()
        .iter()
        .position(|checkpoint| checkpoint.step >= step)
        .unwrap()
}

fn on_the_ground(pose: Pose) -> bool {
    matches!(pose, Pose::Idle | Pose::Run | Pose::Land)
}

// ---------------------------------------------------------------------------------------------
// Criterion 15: a recorded replay plays back identical, at every checkpoint.

#[test]
fn recorded_replays_play_back_identical() {
    for arena in [ArenaId::TestArena, ArenaId::TestTrack] {
        for players in [1, MAX_PLAYERS] {
            let inputs = drawn_inputs(SEED ^ players as u64, players, DRAWN_STEPS);
            if players > 1 {
                assert!(
                    (1..players).all(|slot| inputs.iter().any(|step| step[slot] != step[0])),
                    "each player has its own inputs"
                );
            }
            let presses = inputs.iter().flatten().filter(|i| i.jump.pressed).count();
            assert!(presses >= 100 * players, "the drawn inputs jump");

            let header = header(
                arena,
                u8::try_from(players).unwrap(),
                DEFAULT_CHECKPOINT_INTERVAL,
            );
            let Recording { replay, sums } = record(header, &inputs);
            let context = format!("{arena:?}, {players} players");

            // The recorder computes the checkpoints of the reference replay of spec 001.
            assert_eq!(replay.step_count(), 3600, "{context}");
            assert_eq!(replay.checkpoints().len(), 60, "{context}");
            assert_eq!(
                replay.checkpoints(),
                reference_checkpoints(&sums, DEFAULT_CHECKPOINT_INTERVAL),
                "{context}"
            );
            assert!(replay.steps().eq(inputs.iter().map(Vec::as_slice)));

            let parries = inputs.iter().flatten().filter(|i| i.parry.pressed).count();
            assert!(parries >= 10 * players, "the drawn inputs parry (ADR 0013)");

            let read = through_bytes(&replay);
            // Every button, the parry included, comes back from the bytes.
            assert!(
                read.steps().eq(inputs.iter().map(Vec::as_slice)),
                "{context}"
            );
            assert_eq!(play_back(&read), Ok(Verdict::Identical), "{context}");

            // Step by step: the current game is the recorded one at every step, and every
            // checkpoint is checked.
            let mut playback = Playback::from_replay(read).unwrap();
            let mut checked = 0;
            while let advance @ (Advance::Played { step } | Advance::Checked { step }) =
                playback.advance()
            {
                assert_eq!(playback.step(), step);
                assert_eq!(playback.game().step(), step);
                let sum = playback.game().checksum();
                assert_eq!(sum, sums[step as usize - 1], "{context}, step {step}");
                if matches!(advance, Advance::Checked { .. }) {
                    checked += 1;
                }
            }
            assert_eq!(checked, 60, "{context}");
            assert_eq!(playback.step(), 3600);
            assert_eq!(playback.verdict(), Some(Verdict::Identical));
            assert_eq!(playback.advance(), Advance::Over);
            assert_eq!(playback.step(), 3600, "nothing is played once over");
        }
    }
}

/// The generic form plays the same replay on a game given by the caller.
#[test]
fn the_generic_form_plays_back_on_a_given_game() {
    let inputs = drawn_inputs(SEED, MAX_PLAYERS, 600);
    let header = header(ArenaId::TestTrack, 8, DEFAULT_CHECKPOINT_INTERVAL);
    let Recording { replay, sums } = record(header, &inputs);
    let game = Sandbox::new(MAX_PLAYERS, SEED, ArenaId::TestTrack);
    assert_eq!(play_back_with(&replay, game), Ok(Verdict::Identical));

    let game = Sandbox::new(MAX_PLAYERS, SEED, ArenaId::TestTrack);
    let mut playback = Playback::new(replay.clone(), game).unwrap();
    assert_eq!(playback.run_to_end(), Verdict::Identical);
    assert_eq!(playback.into_game().checksum(), sums[599]);

    // Another seed than the header's: the first checkpoint already differs.
    let game = Sandbox::new(MAX_PLAYERS, SEED + 1, ArenaId::TestTrack);
    let Ok(Verdict::Diverged(divergence)) = play_back_with(&replay, game) else {
        panic!("another seed must diverge");
    };
    assert_eq!(divergence.index, 0);
}

#[test]
fn the_game_is_created_from_the_header() {
    for arena in [ArenaId::TestArena, ArenaId::TestTrack] {
        for players in 1..=8 {
            let header = header(arena, players, DEFAULT_CHECKPOINT_INTERVAL);
            let game = Game::from_header(&header).unwrap();
            let expected = Sandbox::new(usize::from(players), SEED, arena);
            assert_eq!(game, Game::Sandbox(expected.clone()));
            assert_eq!(game.as_sandbox(), Some(&expected));
            assert_eq!(game.step(), 0);
            assert_eq!(game.checksum(), expected.checksum());
        }
    }
    for players in [0, 9, u8::MAX] {
        let header = header(ArenaId::TestArena, players, DEFAULT_CHECKPOINT_INTERVAL);
        assert_eq!(
            Game::from_header(&header),
            Err(PlaybackError::PlayerCount(players))
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Criterion 18: a difference is located.

/// A jump pressed on the ground is removed from a valid replay: the first checkpoint at that
/// step or after is reported, with the expected and actual values.
#[test]
fn a_removed_jump_is_located_at_the_next_checkpoint() {
    let every = DEFAULT_CHECKPOINT_INTERVAL;
    let arena = ArenaId::TestArena;
    let inputs = drawn_inputs(SEED, MAX_PLAYERS, DRAWN_STEPS);
    let original = record(header(arena, 8, every), &inputs);

    // First jump pressed on the ground after the first two checkpoints, whose removal changes
    // the state after its step.
    let mut game = Sandbox::new(MAX_PLAYERS, SEED, arena);
    let mut found = None;
    'search: for (index, step_inputs) in inputs.iter().enumerate() {
        let step = u32::try_from(index + 1).unwrap();
        if step > 150 {
            for (slot, input) in step_inputs.iter().enumerate() {
                if input.jump.pressed && on_the_ground(game.view(slot).pose) {
                    let mut without = game.clone();
                    let mut changed = step_inputs.clone();
                    changed[slot].jump = Button::default();
                    without.advance(&changed);
                    let mut with = game.clone();
                    with.advance(step_inputs);
                    if without.checksum() != with.checksum() {
                        assert_eq!(with.view(slot).pose, Pose::Jump, "the press jumped");
                        assert!(on_the_ground(without.view(slot).pose));
                        found = Some((step, slot));
                        break 'search;
                    }
                }
            }
        }
        game.advance(step_inputs);
    }
    let (step, slot) = found.expect("a jump pressed on the ground");

    let mut changed_inputs = inputs.clone();
    changed_inputs[step as usize - 1][slot].jump = Button::default();
    let changed = with_inputs(&original.replay, &changed_inputs);
    // What the changed inputs really give, recorded on their own.
    let actual = record(*original.replay.header(), &changed_inputs);
    assert_ne!(
        actual.sums[step as usize - 1],
        original.sums[step as usize - 1]
    );

    let index = first_checkpoint_from(&original.replay, step);
    assert!(index >= 2, "earlier checkpoints still match");
    let expected = Divergence {
        index,
        expected: original.replay.checkpoints()[index],
        actual: actual.replay.checkpoints()[index],
    };
    assert_eq!(play_back(&changed), Ok(Verdict::Diverged(expected)));
    assert!(expected.step() >= step && expected.step() < step + 60);
    assert!(!expected.digest_matches());

    // Step by step, the playback stops at that checkpoint.
    let mut playback = Playback::from_replay(changed).unwrap();
    loop {
        match playback.advance() {
            Advance::Played { .. } | Advance::Checked { .. } => {}
            Advance::Diverged(divergence) => {
                assert_eq!(divergence, expected);
                break;
            }
            Advance::Over => panic!("over before the divergence"),
        }
    }
    assert_eq!(playback.step(), expected.step());
    assert_eq!(playback.verdict(), Some(Verdict::Diverged(expected)));
    assert_eq!(playback.advance(), Advance::Over);
    assert_eq!(playback.step(), expected.step(), "nothing is played after");
    let message = expected.to_string();
    assert!(
        message.contains(&format!("at step {}", expected.step())),
        "{message}"
    );
    assert!(
        message.contains(&format!("{:#018x}", expected.expected.state)),
        "{message}"
    );
    assert!(
        message.contains(&format!("{:#018x}", expected.actual.digest)),
        "{message}"
    );
}

/// An input whose effect is gone before the next checkpoint: the checksum of the checkpoint
/// is right, only the step digest sees the difference.
///
/// One player, interval of 600 steps. The valid replay taps jump at step `FIRST_JUMP`, lands,
/// stands still, then taps jump again at step `SECOND_JUMP` and lands. The changed replay
/// removes the first tap. The first jump leaves traces in the state (`landed_at`, `pose_since`),
/// but the second jump, the same in both, writes over them: after its landing, the two states
/// are equal again.
#[test]
fn a_difference_gone_before_the_checkpoint_is_seen_by_the_step_digest() {
    const STEPS: usize = 600;
    const FIRST_JUMP: usize = 120;
    const SECOND_JUMP: usize = 360;
    let every = interval(600);
    let tap = StepInput {
        jump: Button {
            pressed: true,
            held: true,
        },
        ..StepInput::default()
    };
    let mut inputs = vec![vec![StepInput::default()]; STEPS];
    inputs[FIRST_JUMP - 1][0] = tap;
    inputs[SECOND_JUMP - 1][0] = tap;
    let mut changed_inputs = inputs.clone();
    changed_inputs[FIRST_JUMP - 1][0] = StepInput::default();

    for arena in [ArenaId::TestArena, ArenaId::TestTrack] {
        let original = record(header(arena, 1, every), &inputs);
        let actual = record(header(arena, 1, every), &changed_inputs);

        // The first tap jumped from the ground...
        let mut game = Sandbox::new(1, SEED, arena);
        for step_inputs in &inputs[..FIRST_JUMP - 1] {
            game.advance(step_inputs);
        }
        assert_eq!(game.view(0).pose, Pose::Idle, "{arena:?}: standing still");
        game.advance(&inputs[FIRST_JUMP - 1]);
        assert_eq!(game.view(0).pose, Pose::Jump, "{arena:?}");
        // ...the states differ from that step to the second landing...
        assert_ne!(
            original.sums[FIRST_JUMP - 1],
            actual.sums[FIRST_JUMP - 1],
            "{arena:?}"
        );
        assert_ne!(
            original.sums[SECOND_JUMP - 2],
            actual.sums[SECOND_JUMP - 2],
            "{arena:?}: the first jump left traces until the second"
        );
        // ...and are equal again at the checkpoint: its checksum cannot see the change.
        assert_eq!(
            original.sums[STEPS - 1],
            actual.sums[STEPS - 1],
            "{arena:?}: the states converge again"
        );

        let changed = with_inputs(&original.replay, &changed_inputs);
        let Ok(Verdict::Diverged(divergence)) = play_back(&changed) else {
            panic!("{arena:?}: the step digest must see the change");
        };
        assert_eq!(divergence.index, 0);
        assert_eq!(divergence.step(), 600);
        assert!(divergence.state_matches(), "{arena:?}");
        assert!(!divergence.digest_matches(), "{arena:?}");
        assert_eq!(divergence.expected, original.replay.checkpoints()[0]);
        assert_eq!(divergence.actual, actual.replay.checkpoints()[0]);
    }
}

/// A wrong checksum given to the recorder at one step only is seen the same way.
#[test]
fn a_wrong_checksum_between_two_checkpoints_is_seen() {
    let inputs = drawn_inputs(SEED, 2, 300);
    let header = header(ArenaId::TestArena, 2, DEFAULT_CHECKPOINT_INTERVAL);
    let mut game = Sandbox::new(2, SEED, ArenaId::TestArena);
    let mut recorder = Recorder::new(header).unwrap();
    for step_inputs in &inputs {
        game.advance(step_inputs);
        let mut sum = game.checksum();
        if game.step() == 130 {
            sum ^= 1;
        }
        recorder.record(game.step(), step_inputs, sum).unwrap();
    }
    let Ok(Verdict::Diverged(divergence)) = play_back(&recorder.finish()) else {
        panic!("the wrong checksum must be seen");
    };
    assert_eq!((divergence.index, divergence.step()), (2, 180));
    assert!(divergence.state_matches());
    assert!(!divergence.digest_matches());
}

// ---------------------------------------------------------------------------------------------
// Edge cases of the recorder.

fn small_recorder(players: u8) -> Recorder {
    Recorder::new(header(ArenaId::TestArena, players, interval(4))).unwrap()
}

#[test]
fn the_recorder_refuses_a_step_given_twice() {
    let mut recorder = small_recorder(1);
    let input = [StepInput::default()];
    assert_eq!(
        recorder.record(0, &input, 0),
        Err(RecordError::StepRepeated {
            step: 0,
            expected: 1
        })
    );
    recorder.record(1, &input, 11).unwrap();
    recorder.record(2, &input, 12).unwrap();
    let before = recorder.clone();
    for step in [2, 1, 0] {
        assert_eq!(
            recorder.record(step, &input, 99),
            Err(RecordError::StepRepeated { step, expected: 3 })
        );
    }
    assert_eq!(recorder, before, "nothing recorded");
    assert_eq!(recorder.step_count(), 2);
}

#[test]
fn the_recorder_refuses_a_step_out_of_order() {
    let mut recorder = small_recorder(2);
    let inputs = [StepInput::default(); 2];
    let before = recorder.clone();
    assert_eq!(
        recorder.record(2, &inputs, 0),
        Err(RecordError::StepSkipped {
            step: 2,
            expected: 1
        })
    );
    recorder.record(1, &inputs, 1).unwrap();
    for step in [3, 4, u32::MAX] {
        assert_eq!(
            recorder.record(step, &inputs, 0),
            Err(RecordError::StepSkipped { step, expected: 2 })
        );
    }
    let mut once = before;
    once.record(1, &inputs, 1).unwrap();
    assert_eq!(recorder, once, "nothing recorded");
}

#[test]
fn the_recorder_refuses_a_wrong_input_count() {
    for players in [1, 3, 8] {
        let mut recorder = small_recorder(players);
        let before = recorder.clone();
        for got in [0, usize::from(players) - 1, usize::from(players) + 1, 9] {
            if got == usize::from(players) {
                continue;
            }
            let inputs = vec![StepInput::default(); got];
            assert_eq!(
                recorder.record(1, &inputs, 0),
                Err(RecordError::InputCount {
                    step: 1,
                    expected: players,
                    got
                })
            );
        }
        assert_eq!(recorder, before, "nothing recorded");
    }
    for players in [0, 9] {
        assert_eq!(
            Recorder::new(header(ArenaId::TestArena, players, interval(4))),
            Err(RecordError::PlayerCount(players))
        );
    }
}

#[test]
fn the_errors_say_what_happened() {
    let message = RecordError::StepRepeated {
        step: 5,
        expected: 7,
    }
    .to_string();
    assert!(message.contains('5') && message.contains('7'), "{message}");
    let message = RecordError::StepSkipped {
        step: 9,
        expected: 7,
    }
    .to_string();
    assert!(message.contains('9') && message.contains('7'), "{message}");
    let message = PlaybackError::TooManySteps {
        steps: MAX_PLAYBACK_STEPS + 1,
        max: MAX_PLAYBACK_STEPS,
    }
    .to_string();
    assert!(
        message.contains("5184001") && message.contains("5184000"),
        "{message}"
    );
}

#[test]
fn a_recording_of_zero_steps_is_a_valid_replay() {
    let header = header(ArenaId::TestTrack, 8, DEFAULT_CHECKPOINT_INTERVAL);
    let recorder = Recorder::new(header).unwrap();
    let replay = recorder.to_replay();
    assert_eq!(replay, recorder.finish());
    assert_eq!(replay.step_count(), 0);
    assert!(replay.runs().is_empty());
    assert!(replay.checkpoints().is_empty());
    assert_eq!(
        replay,
        Replay::new(header, Vec::<Vec<StepInput>>::new(), Vec::new()).unwrap()
    );
    let read = through_bytes(&replay);
    assert_eq!(play_back(&read), Ok(Verdict::Identical));
    let mut playback = Playback::from_replay(read).unwrap();
    assert_eq!(playback.verdict(), Some(Verdict::Identical));
    assert_eq!(playback.advance(), Advance::Over);
    assert_eq!(playback.game().step(), 0);
}

#[test]
fn a_last_checkpoint_follows_a_step_count_that_is_not_a_multiple() {
    let inputs = drawn_inputs(SEED, 3, 125);
    let Recording { replay, sums } = record(
        header(ArenaId::TestArena, 3, DEFAULT_CHECKPOINT_INTERVAL),
        &inputs,
    );
    let steps: Vec<u32> = replay.checkpoints().iter().map(|c| c.step).collect();
    assert_eq!(steps, [60, 120, 125]);
    assert_eq!(
        replay.checkpoints(),
        reference_checkpoints(&sums, DEFAULT_CHECKPOINT_INTERVAL)
    );
    assert_eq!(play_back(&through_bytes(&replay)), Ok(Verdict::Identical));

    // Interval of 1: one checkpoint per step, each digest covering one checksum.
    let Recording { replay, sums } = record(header(ArenaId::TestArena, 3, interval(1)), &inputs);
    assert_eq!(replay.checkpoints().len(), 125);
    assert_eq!(
        replay.checkpoints(),
        reference_checkpoints(&sums, interval(1))
    );
    assert_eq!(play_back(&through_bytes(&replay)), Ok(Verdict::Identical));
}

/// `to_replay` gives the replay of the steps so far and lets the recording go on.
#[test]
fn a_recording_can_be_saved_while_it_goes_on() {
    let inputs = drawn_inputs(SEED, 2, 200);
    let header = header(ArenaId::TestArena, 2, DEFAULT_CHECKPOINT_INTERVAL);
    let mut game = Sandbox::new(2, SEED, ArenaId::TestArena);
    let mut recorder = Recorder::new(header).unwrap();
    for (index, step_inputs) in inputs.iter().enumerate() {
        game.advance(step_inputs);
        recorder
            .record(game.step(), step_inputs, game.checksum())
            .unwrap();
        if index + 1 == 90 {
            let partial = recorder.to_replay();
            assert_eq!(partial, record(header, &inputs[..90]).replay);
            assert_eq!(play_back(&partial), Ok(Verdict::Identical));
        }
    }
    assert_eq!(recorder.step_count(), 200);
    assert_eq!(recorder.to_replay(), record(header, &inputs).replay);
    assert_eq!(recorder.finish(), record(header, &inputs).replay);
}

// ---------------------------------------------------------------------------------------------
// Edge cases of the playback.

/// A replay of `steps` idle steps, 1 player, checkpoints of 0: a short and valid file.
fn long_idle_replay(steps: u32) -> Replay {
    let header = header(ArenaId::TestArena, 1, interval(u16::MAX));
    let input = [StepInput::default()];
    let checkpoints = checkpoint_steps(steps, header.checkpoint_interval)
        .map(|step| Checkpoint {
            step,
            state: 0,
            digest: 0,
        })
        .collect();
    Replay::new(
        header,
        std::iter::repeat_n(&input[..], steps as usize),
        checkpoints,
    )
    .unwrap()
}

#[test]
fn the_playback_refuses_more_than_24_hours() {
    assert_eq!(MAX_PLAYBACK_STEPS, 5_184_000);
    let too_long = long_idle_replay(MAX_PLAYBACK_STEPS + 1);
    let bytes = too_long.to_bytes();
    assert!(bytes.len() < 2048, "a short file: {} bytes", bytes.len());
    let read = Replay::from_bytes(&bytes).expect("the format accepts it");
    let refused = PlaybackError::TooManySteps {
        steps: MAX_PLAYBACK_STEPS + 1,
        max: MAX_PLAYBACK_STEPS,
    };
    assert_eq!(play_back(&read), Err(refused));
    let game = Sandbox::new(1, SEED, ArenaId::TestArena);
    assert_eq!(play_back_with(&read, game.clone()), Err(refused));
    assert_eq!(
        Playback::from_replay(read.clone()).map(|_| ()),
        Err(refused)
    );
    assert_eq!(Playback::new(read, game.clone()).map(|_| ()), Err(refused));

    // Exactly 24 hours is accepted (not played here).
    let longest = long_idle_replay(MAX_PLAYBACK_STEPS);
    assert!(Playback::from_replay(longest.clone()).is_ok());
    assert!(Playback::new(longest, game).is_ok());
}

#[test]
fn the_playback_refuses_a_game_already_started() {
    let inputs = drawn_inputs(SEED, 1, 30);
    let Recording { replay, .. } = record(
        header(ArenaId::TestArena, 1, DEFAULT_CHECKPOINT_INTERVAL),
        &inputs,
    );
    let mut game = Sandbox::new(1, SEED, ArenaId::TestArena);
    game.advance(&inputs[0]);
    assert_eq!(
        play_back_with(&replay, game.clone()),
        Err(PlaybackError::GameNotAtStart { step: 1 })
    );
    assert_eq!(
        Playback::new(replay, game).map(|_| ()),
        Err(PlaybackError::GameNotAtStart { step: 1 })
    );
}

// ---------------------------------------------------------------------------------------------
// Determinism.

#[test]
fn two_identical_recordings_give_the_same_bytes() {
    for arena in [ArenaId::TestArena, ArenaId::TestTrack] {
        let inputs = drawn_inputs(SEED, MAX_PLAYERS, 1200);
        let header = header(arena, 8, DEFAULT_CHECKPOINT_INTERVAL);
        let a = record(header, &inputs);
        let b = record(header, &inputs);
        assert_eq!(a.sums, b.sums);
        assert_eq!(a.replay.to_bytes(), b.replay.to_bytes(), "{arena:?}");

        let mut first = Playback::from_replay(a.replay.clone()).unwrap();
        let mut second = Playback::from_replay(b.replay).unwrap();
        assert_eq!(first.run_to_end(), Verdict::Identical);
        assert_eq!(second.run_to_end(), Verdict::Identical);
        assert_eq!(first.game(), second.game());
        assert_eq!(first.game().checksum(), a.sums[1199]);
    }
}
