//! Lecteur de fantôme (spec 007, tâche 3 ; ADR 0017, point 3) : critères 1 à 4 et 7 sur les
//! replays figés et sur des replays d'entrées tirées, critère 9 pour `Ghost::from_bytes`, et les
//! limites (`Limits`) dans l'ordre de l'ADR. Les fichiers figés sont lus sans être modifiés ; les
//! copies retouchées le sont en mémoire. Aucun test ne lit l'horloge : les entrées tirées viennent
//! d'un générateur à graine fixe écrit ici.

mod common;

use std::num::NonZeroU16;

use common::frozen_path;
use sb_replay::{
    Checkpoint, DEFAULT_CHECKPOINT_INTERVAL, Game, GameSetup, Ghost, GhostStatus, Header, Limits,
    MAX_PLAYBACK_STEPS, Playback, PlaybackError, Recorder, Refusal, Replay, ReplayError,
    checkpoint_steps,
};
use sb_sim::{ArenaId, Beam, Button, Horizontal, MAX_PLAYERS, MiniGame, SIM_VERSION, StepInput};

const FROZEN: [&str; 7] = [
    "arena.sbr",
    "track.sbr",
    "sabre.sbr",
    "last_stand.sbr",
    "parkour-test.sbr",
    "hop.sbr",
    "hop-solo.sbr",
];
const SABRE_SIM2_FILE: &str = "sabre-sim2.sbr";
/// Offset of the simulation version in the header (ADR 0008).
const SIM_VERSION_AT: usize = 6;
const SEED: u64 = 0x5eed_5b00_0000_0007;

// ---------------------------------------------------------------------------------------------
// Utilities.

fn frozen(file: &str) -> Vec<u8> {
    let path = frozen_path(file);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Rewrites the file hash (FNV-1a 64 of everything before it) after a change by hand.
fn rehash(bytes: &mut [u8]) {
    let body = bytes.len() - 8;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in &bytes[..body] {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    bytes[body..].copy_from_slice(&hash.to_le_bytes());
}

/// SplitMix64, for the drawn inputs.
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

/// `steps` steps of drawn inputs for `players` players (`inputs[step - 1][slot]`): directions
/// kept for a while, jumps and buttons now and then.
fn drawn_inputs(seed: u64, players: usize, steps: usize) -> Vec<Vec<StepInput>> {
    let mut draw = Draw(seed);
    let mut last = vec![StepInput::default(); players];
    (0..steps)
        .map(|_| {
            for input in &mut last {
                input.jump.pressed = false;
                input.action.pressed = false;
                input.defense.pressed = false;
                if draw.below(20) == 0 {
                    input.direction.horizontal = [
                        Horizontal::None,
                        Horizontal::Left,
                        Horizontal::Right,
                        Horizontal::Right,
                    ][draw.below(4) as usize];
                }
                if draw.below(8) == 0 {
                    let down = !input.jump.held;
                    input.jump = Button {
                        pressed: down,
                        held: down,
                    };
                }
                input.action.pressed = draw.below(50) == 0;
                input.defense.pressed = draw.below(60) == 0;
            }
            last.clone()
        })
        .collect()
}

/// Records `inputs` played by the game of `header`.
fn record(header: Header, inputs: &[Vec<StepInput>]) -> Replay {
    let mut game = Game::from_header(&header).unwrap();
    let mut recorder = Recorder::new(header).unwrap();
    for step_inputs in inputs {
        game.advance(step_inputs);
        recorder
            .record(game.step(), step_inputs, game.checksum())
            .unwrap();
    }
    recorder.finish()
}

fn sandbox_header(players: u8) -> Header {
    Header {
        game: GameSetup::Sandbox {
            arena: ArenaId::TestArena,
        },
        players,
        seed: SEED,
        checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
    }
}

/// The game of the header of `replay` after each step, played directly with the inputs of the
/// file (`states[n]` after `n` steps).
fn direct_states(replay: &Replay) -> Vec<Game> {
    let mut game = Game::from_header(replay.header()).unwrap();
    let mut states = vec![game.clone()];
    for inputs in replay.steps() {
        game.advance(inputs);
        states.push(game.clone());
    }
    states
}

/// Equal states, and equal views of every player and equal checksums (criterion 2).
fn assert_same_game(ghost: &Game, direct: &Game, players: usize, what: &str) {
    assert_eq!(ghost.checksum(), direct.checksum(), "{what}");
    match (ghost, direct) {
        (Game::Sandbox(a), Game::Sandbox(b)) => {
            for slot in 0..players {
                assert_eq!(a.view(slot), b.view(slot), "{what}, slot {slot}");
            }
        }
        (Game::Sabre(a), Game::Sabre(b)) => {
            assert_eq!(a.match_view(), b.match_view(), "{what}");
            for slot in 0..players {
                assert_eq!(
                    a.player_view(slot),
                    b.player_view(slot),
                    "{what}, slot {slot}"
                );
                assert_eq!(
                    a.fighter_view(slot),
                    b.fighter_view(slot),
                    "{what}, slot {slot}"
                );
            }
        }
        (Game::LastStand(a), Game::LastStand(b)) => {
            assert_eq!(a.round_view(), b.round_view(), "{what}");
            assert_eq!(a.platform_view(), b.platform_view(), "{what}");
            for slot in 0..players {
                assert_eq!(
                    a.player_view(slot),
                    b.player_view(slot),
                    "{what}, slot {slot}"
                );
                assert_eq!(
                    a.contender_view(slot),
                    b.contender_view(slot),
                    "{what}, slot {slot}"
                );
            }
        }
        (Game::Parkour(a), Game::Parkour(b)) => {
            assert_eq!(a.player_view(), b.player_view(), "{what}");
            assert_eq!(a.run_view(), b.run_view(), "{what}");
        }
        (Game::Hop(a), Game::Hop(b)) => {
            assert_eq!(a.round_view(), b.round_view(), "{what}");
            for beam in [Beam::Low, Beam::High] {
                assert_eq!(a.beam_view(beam), b.beam_view(beam), "{what}, {beam:?}");
            }
            for slot in 0..players {
                assert_eq!(
                    a.player_view(slot),
                    b.player_view(slot),
                    "{what}, slot {slot}"
                );
                assert_eq!(
                    a.hopper_view(slot),
                    b.hopper_view(slot),
                    "{what}, slot {slot}"
                );
            }
        }
        _ => panic!("{what}: not the same game"),
    }
    assert_eq!(ghost, direct, "{what}");
}

fn ghost_of(file: &str) -> Ghost<Game> {
    Ghost::from_bytes(&frozen(file), Limits::UNLIMITED).unwrap_or_else(|e| panic!("{file}: {e}"))
}

// ---------------------------------------------------------------------------------------------
// Criterion 1: a ghost is created at step 0 for every replay the playback accepts.

#[test]
fn a_ghost_is_created_for_every_accepted_replay() {
    for file in FROZEN {
        let bytes = frozen(file);
        let replay = Replay::from_bytes(&bytes).unwrap();
        let ghost = ghost_of(file);
        assert_eq!(ghost.step(), 0, "{file}");
        assert_eq!(ghost.status(), &GhostStatus::Running, "{file}");
        assert_eq!(ghost.total_steps(), replay.step_count(), "{file}");
        assert_eq!(ghost.replay(), &replay, "{file}");
        assert_eq!(
            ghost.game(),
            Some(&Game::from_header(replay.header()).unwrap()),
            "{file}"
        );
        assert_eq!(ghost.simulated_steps(), 0, "{file}");
    }
    // The sandbox from 1 to 8 players, through bytes, played to its end.
    for players in 1..=MAX_PLAYERS {
        let inputs = drawn_inputs(SEED + players as u64, players, 150);
        let replay = record(sandbox_header(players as u8), &inputs);
        let mut ghost = Ghost::from_bytes(&replay.to_bytes(), Limits::UNLIMITED).unwrap();
        assert_eq!(ghost.step(), 0);
        assert_eq!(ghost.advance_to(u32::MAX), &GhostStatus::Finished);
        assert_eq!(ghost.game(), direct_states(&replay).last());
    }
}

// ---------------------------------------------------------------------------------------------
// Criterion 2: at every step, the state of the ghost is the state of the direct playback.

#[test]
fn the_ghost_of_a_frozen_replay_matches_the_direct_playback_at_every_step() {
    for file in FROZEN {
        let mut ghost = ghost_of(file);
        let replay = ghost.replay().clone();
        let players = usize::from(replay.header().players);
        let states = direct_states(&replay);
        let mut playback = Playback::from_replay(replay.clone()).unwrap();
        for step in 1..=replay.step_count() {
            let status = ghost.advance_to(step).clone();
            playback.advance();
            assert_eq!(ghost.step(), step, "{file}");
            let game = ghost.game().unwrap();
            let what = format!("{file}, step {step}");
            assert_same_game(game, &states[step as usize], players, &what);
            assert_eq!(game, playback.game(), "{what}");
            let expected = if step == replay.step_count() {
                GhostStatus::Finished
            } else {
                GhostStatus::Running
            };
            assert_eq!(status, expected, "{what}");
        }
        assert_eq!(ghost.simulated_steps(), u64::from(replay.step_count()));
    }
}

#[test]
fn advance_to_goes_no_further_than_the_last_step() {
    for file in FROZEN {
        let mut ghost = ghost_of(file);
        let total = ghost.total_steps();
        assert_eq!(ghost.advance_to(total + 100), &GhostStatus::Finished);
        assert_eq!(ghost.step(), total, "{file}");
        assert_eq!(ghost.simulated_steps(), u64::from(total), "{file}");
    }
}

// ---------------------------------------------------------------------------------------------
// Criterion 3: advance_to plays only the missing steps.

#[test]
fn advance_to_plays_exactly_the_missing_steps() {
    let file = "arena.sbr";
    let mut one_call = ghost_of(file);
    let total = one_call.total_steps();
    one_call.advance_to(total);

    let mut many_calls = ghost_of(file);
    let mut draw = Draw(SEED);
    let mut at = 0;
    while at < total {
        let next = (at + 1 + draw.below(97)).min(total);
        let before = many_calls.simulated_steps();
        many_calls.advance_to(next);
        assert_eq!(many_calls.simulated_steps() - before, u64::from(next - at));
        // Asking again for the same step plays nothing.
        many_calls.advance_to(next);
        assert_eq!(many_calls.simulated_steps() - before, u64::from(next - at));
        at = next;
    }
    assert_eq!(many_calls.simulated_steps(), one_call.simulated_steps());
    assert_eq!(many_calls.game(), one_call.game());
    assert_eq!(many_calls.status(), one_call.status());
}

// ---------------------------------------------------------------------------------------------
// Criterion 4: rewind, and advance_to back.

#[test]
fn rewind_goes_back_to_step_0_without_copying_the_replay() {
    let mut ghost = ghost_of("track.sbr");
    let start = ghost.game().unwrap().clone();
    let runs = ghost.replay().runs().as_ptr();
    let checkpoints = ghost.replay().checkpoints().as_ptr();
    ghost.advance_to(200);
    ghost.rewind();
    assert_eq!(ghost.step(), 0);
    assert_eq!(ghost.status(), &GhostStatus::Running);
    assert_eq!(ghost.game(), Some(&start));
    // The same runs and checkpoints in memory: nothing read again nor copied.
    assert_eq!(ghost.replay().runs().as_ptr(), runs);
    assert_eq!(ghost.replay().checkpoints().as_ptr(), checkpoints);
    assert_eq!(ghost.simulated_steps(), 200);
}

#[test]
fn advance_to_back_is_rewind_then_advance_to() {
    let mut back = ghost_of("arena.sbr");
    back.advance_to(300);
    back.advance_to(120);

    let mut rewound = ghost_of("arena.sbr");
    rewound.advance_to(300);
    rewound.rewind();
    rewound.advance_to(120);

    assert_eq!(back.step(), 120);
    assert_eq!(back.game(), rewound.game());
    assert_eq!(back.status(), rewound.status());
    assert_eq!(back.simulated_steps(), 300 + 120);
    assert_eq!(back.simulated_steps(), rewound.simulated_steps());
}

#[test]
fn a_thousand_round_trips_give_the_same_state() {
    // (H) 1 000 round trips, to step K and back.
    const ROUND_TRIPS: u32 = 1000;
    const K: u32 = 45;
    let mut ghost = ghost_of("arena.sbr");
    let states = direct_states(ghost.replay());
    let expected = states[K as usize].clone();
    for trip in 0..ROUND_TRIPS {
        ghost.advance_to(K);
        assert_eq!(ghost.game(), Some(&expected), "round trip {trip}");
        if trip % 2 == 0 {
            ghost.rewind();
        } else {
            // Back by `advance_to`, to a step that depends on the trip.
            let back = trip % K;
            ghost.advance_to(back);
            assert_eq!(ghost.game(), Some(&states[back as usize]), "trip {trip}");
        }
    }
    // And the end is still the end of the direct playback.
    assert_eq!(ghost.advance_to(u32::MAX), &GhostStatus::Finished);
    assert_eq!(ghost.game(), states.last());
}

// ---------------------------------------------------------------------------------------------
// Criterion 5 on a frozen replay: the end is held.

#[test]
fn the_end_of_a_frozen_replay_is_held() {
    let mut ghost = ghost_of("sabre.sbr");
    let total = ghost.total_steps();
    ghost.advance_to(total);
    let last = ghost.game().unwrap().clone();
    let simulated = ghost.simulated_steps();
    for target in [total, total + 1, u32::MAX] {
        assert_eq!(ghost.advance_to(target), &GhostStatus::Finished);
        assert_eq!(ghost.game(), Some(&last));
    }
    assert_eq!(ghost.simulated_steps(), simulated);
}

// ---------------------------------------------------------------------------------------------
// Criterion 6 on the sandbox: inputs changed, checkpoints kept.

#[test]
fn changed_inputs_stop_the_ghost_at_the_next_checkpoint() {
    let header = sandbox_header(2);
    let inputs = drawn_inputs(SEED, 2, 400);
    let recorded = record(header, &inputs);
    // A jump added at step 100 for player 0; the file keeps the recorded checkpoints.
    let mut changed = inputs.clone();
    changed[99][0].jump = Button {
        pressed: true,
        held: true,
    };
    let replay = Replay::new(header, &changed, recorded.checkpoints().to_vec()).unwrap();
    let mut ghost = Ghost::from_bytes(&replay.to_bytes(), Limits::UNLIMITED).unwrap();
    let states = direct_states(&replay);
    let GhostStatus::Diverged(divergence) = ghost.advance_to(400).clone() else {
        panic!("the change is seen: {:?}", ghost.status());
    };
    let step = divergence.step();
    assert!((100..=120).contains(&step), "step {step}");
    assert_eq!(ghost.step(), step);
    assert_eq!(ghost.game(), Some(&states[step as usize]));
    assert_eq!(
        divergence.expected,
        recorded.checkpoints()[divergence.index]
    );
    let frozen_state = ghost.game().cloned();
    ghost.rewind();
    ghost.advance_to(0);
    ghost.advance_to(400);
    assert_eq!(ghost.step(), step);
    assert_eq!(ghost.game().cloned(), frozen_state);
    assert_eq!(ghost.simulated_steps(), u64::from(step));
    assert_eq!(
        ghost.status().refusal(),
        Some(Refusal::Diverged(divergence))
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 7: the ghost does not touch the game in progress.

#[test]
fn a_game_played_beside_a_ghost_is_the_same_game_played_alone() {
    // (H) 3 600 steps of drawn inputs, 4 players.
    const STEPS: usize = 3600;
    let header = Header {
        seed: SEED ^ 0xabcd,
        ..sandbox_header(4)
    };
    let inputs = drawn_inputs(SEED ^ 0x77, 4, STEPS);

    let mut alone = Game::from_header(&header).unwrap();
    let alone_sums: Vec<u64> = inputs
        .iter()
        .map(|step_inputs| {
            alone.advance(step_inputs);
            alone.checksum()
        })
        .collect();

    let mut game = Game::from_header(&header).unwrap();
    let mut ghost = ghost_of("track.sbr");
    let total = ghost.total_steps();
    let mut draw = Draw(SEED ^ 0x99);
    let mut finished = 0;
    let mut rewinds = 0;
    for (index, step_inputs) in inputs.iter().enumerate() {
        // The ghost moves forward, sometimes jumps ahead to its end or goes back.
        match draw.below(100) {
            0 => {
                ghost.rewind();
                rewinds += 1;
            }
            1 => {
                let back = ghost.step() / 2;
                ghost.advance_to(back);
            }
            2 => {
                ghost.advance_to(total);
            }
            _ => {
                ghost.advance_to(ghost.step() + 1);
            }
        }
        if ghost.status() == &GhostStatus::Finished {
            finished += 1;
        }
        game.advance(step_inputs);
        assert_eq!(game.checksum(), alone_sums[index], "step {}", index + 1);
    }
    assert_eq!(game, alone);
    assert!(rewinds > 0 && finished > 0, "{rewinds} rewinds, {finished}");
}

// ---------------------------------------------------------------------------------------------
// Criterion 9 for the ghost: another simulation version is refused before any step.

#[test]
fn a_replay_of_another_simulation_version_is_refused_with_both_versions() {
    let refused = Ghost::from_bytes(&frozen(SABRE_SIM2_FILE), Limits::UNLIMITED).map(|_| ());
    let expected = Refusal::Format(ReplayError::SimVersion {
        recorded: 2,
        expected: SIM_VERSION,
    });
    assert_eq!(refused, Err(expected.clone()));
    let text = expected.message_fr();
    assert!(
        text.contains('2') && text.contains(&SIM_VERSION.to_string()),
        "{text}"
    );

    for file in FROZEN {
        let mut bytes = frozen(file);
        let next = SIM_VERSION + 1;
        bytes[SIM_VERSION_AT..SIM_VERSION_AT + 4].copy_from_slice(&next.to_le_bytes());
        rehash(&mut bytes);
        let refused = Ghost::from_bytes(&bytes, Limits::UNLIMITED).map(|_| ());
        let Err(refusal) = refused else {
            panic!("{file}: accepted");
        };
        assert_eq!(
            refusal,
            Refusal::Format(ReplayError::SimVersion {
                recorded: next,
                expected: SIM_VERSION
            }),
            "{file}"
        );
        let text = refusal.message_fr();
        assert!(
            text.contains(&next.to_string()) && text.contains(&SIM_VERSION.to_string()),
            "{file}: {text}"
        );
    }
}

#[test]
fn a_damaged_file_is_refused_by_the_format() {
    let mut bytes = frozen("arena.sbr");
    let middle = bytes.len() / 2;
    bytes[middle] ^= 0x40;
    assert_eq!(
        Ghost::from_bytes(&bytes, Limits::UNLIMITED).map(|_| ()),
        Err(Refusal::Format(Replay::from_bytes(&bytes).unwrap_err()))
    );
    for len in [0, 3, 20, bytes.len() - 1] {
        let refused = Ghost::from_bytes(&bytes[..len], Limits::UNLIMITED).map(|_| ());
        assert!(matches!(refused, Err(Refusal::Format(_))), "{len} bytes");
    }
}

// ---------------------------------------------------------------------------------------------
// Limits, in the order of ADR 0017.

#[test]
fn a_file_larger_than_max_bytes_is_refused_before_reading() {
    let bytes = frozen("sabre.sbr");
    let len = bytes.len();
    let limits = |max_bytes| Limits {
        max_bytes,
        max_steps: MAX_PLAYBACK_STEPS,
    };
    assert_eq!(
        Ghost::from_bytes(&bytes, limits(len - 1)).map(|_| ()),
        Err(Refusal::TooLarge {
            bytes: len,
            max: len - 1
        })
    );
    assert!(Ghost::from_bytes(&bytes, limits(len)).is_ok());
    // Before the format: a file of another version, or garbage, is first too large.
    let old = frozen(SABRE_SIM2_FILE);
    assert!(matches!(
        Ghost::from_bytes(&old, limits(10)),
        Err(Refusal::TooLarge { max: 10, .. })
    ));
    assert_eq!(
        Ghost::from_bytes(&[0xff; 64], limits(63)).map(|_| ()),
        Err(Refusal::TooLarge { bytes: 64, max: 63 })
    );
}

#[test]
fn a_replay_longer_than_max_steps_is_refused_before_any_step() {
    let bytes = frozen("sabre.sbr");
    let steps = Replay::from_bytes(&bytes).unwrap().step_count();
    let limits = |max_steps| Limits {
        max_bytes: usize::MAX,
        max_steps,
    };
    assert_eq!(
        Ghost::from_bytes(&bytes, limits(steps - 1)).map(|_| ()),
        Err(Refusal::TooLong {
            steps,
            max: steps - 1
        })
    );
    assert!(Ghost::from_bytes(&bytes, limits(steps)).is_ok());
    // After the format: another version is refused as such, whatever the step count.
    assert!(matches!(
        Ghost::from_bytes(&frozen(SABRE_SIM2_FILE), limits(0)),
        Err(Refusal::Format(ReplayError::SimVersion { .. }))
    ));
}

/// A replay of `steps` idle steps, 1 player, checkpoints of 0: a short and valid file.
fn long_idle_replay(steps: u32) -> Replay {
    let header = Header {
        checkpoint_interval: NonZeroU16::new(u16::MAX).unwrap(),
        ..sandbox_header(1)
    };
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
fn a_larger_max_steps_does_not_widen_the_24_hour_ceiling() {
    let bytes = long_idle_replay(MAX_PLAYBACK_STEPS + 1).to_bytes();
    let refused = PlaybackError::TooManySteps {
        steps: MAX_PLAYBACK_STEPS + 1,
        max: MAX_PLAYBACK_STEPS,
    };
    let wide = Limits {
        max_bytes: usize::MAX,
        max_steps: u32::MAX,
    };
    assert_eq!(
        Ghost::from_bytes(&bytes, wide).map(|_| ()),
        Err(Refusal::Playback(refused))
    );
    assert_eq!(
        Ghost::from_bytes(&bytes, Limits::UNLIMITED).map(|_| ()),
        Err(Refusal::TooLong {
            steps: MAX_PLAYBACK_STEPS + 1,
            max: MAX_PLAYBACK_STEPS
        })
    );
    let read = Replay::from_bytes(&bytes).unwrap();
    assert_eq!(
        Ghost::from_replay(read).map(|_| ()),
        Err(Refusal::Playback(refused))
    );
}

#[test]
fn arbitrary_bytes_never_panic() {
    let mut draw = Draw(SEED ^ 0x1234);
    let base = frozen("sabre.sbr");
    for _ in 0..300 {
        let mut bytes = base.clone();
        let changes = 1 + draw.below(4);
        for _ in 0..changes {
            let at = draw.below(u32::try_from(bytes.len()).unwrap()) as usize;
            bytes[at] = draw.below(256) as u8;
        }
        if draw.below(2) == 0 {
            rehash(&mut bytes);
        }
        let limits = Limits {
            max_bytes: 1 << 20,
            max_steps: 100_000,
        };
        if let Ok(mut ghost) = Ghost::from_bytes(&bytes, limits) {
            // Whatever the end (a panic would be `Failed`), nothing escapes the ghost.
            assert_ne!(ghost.advance_to(u32::MAX), &GhostStatus::Running);
        }
    }
}
