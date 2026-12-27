//! Rejeu de vérification (spec 007, tâche 4 ; ADR 0017, point 4) : critère 12 sur les trois
//! fichiers figés (même état final et même classement que la relecture `Playback`), critère 9
//! pour `verify_replay`, et les refus du critère 13 dans l'ordre de l'ADR. Les fichiers figés sont
//! lus sans être modifiés ; les copies retouchées le sont en mémoire. Aucune valeur attendue n'est
//! figée ici : tout est recalculé par la simulation. Aucun test ne lit l'horloge.

mod common;

use std::num::NonZeroU16;

use common::{frozen_path, record_with_simulation};
use sb_replay::{
    Checkpoint, Divergence, Game, GameSetup, Header, Limits, MAX_PLAYBACK_STEPS, Playback,
    PlaybackError, Refusal, Replay, ReplayError, Verdict, VerifiedRun, checkpoint_steps,
    verify_replay, verify_replay_with,
};
use sb_sim::SabreArenaId;
use sb_sim::{ArenaId, Horizontal, MiniGame, SIM_VERSION, StepInput};

const FROZEN: [&str; 7] = [
    "arena.sbr",
    "track.sbr",
    "sabre.sbr",
    "last_stand.sbr",
    "parkour-test.sbr",
    "hop.sbr",
    "hop-solo.sbr",
];
/// The frozen files short enough to be tried at each of their bytes (the time grows with the
/// square of the size, and `last_stand.sbr` has 82 KB).
const SHORT: [&str; 3] = ["arena.sbr", "track.sbr", "sabre.sbr"];
const SABRE_SIM2_FILE: &str = "sabre-sim2.sbr";
/// Offset of the simulation version in the header (ADR 0008).
const SIM_VERSION_AT: usize = 6;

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

/// SplitMix64, for the damaged files.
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

/// The game after a separate playback of `replay` by `Playback`, which must say identical.
fn played_back(replay: &Replay) -> Game {
    let mut playback = Playback::from_replay(replay.clone()).unwrap();
    assert_eq!(playback.run_to_end(), Verdict::Identical);
    playback.into_game()
}

fn steps_of(replay: &Replay) -> Vec<Vec<StepInput>> {
    replay.steps().map(<[StepInput]>::to_vec).collect()
}

/// `replay` with the inputs `steps` and its own checkpoints (the file hash is computed again by
/// `to_bytes`): the checkpoints no longer match the inputs.
fn with_inputs(replay: &Replay, steps: &[Vec<StepInput>]) -> Vec<u8> {
    Replay::new(*replay.header(), steps, replay.checkpoints().to_vec())
        .unwrap()
        .to_bytes()
}

/// The divergence that `steps`, played by the simulation, must give against the checkpoints of
/// `replay`: the first checkpoint that differs, with the values computed directly.
fn expected_divergence(replay: &Replay, steps: &[Vec<StepInput>]) -> Divergence {
    let direct = record_with_simulation(*replay.header(), steps);
    let (index, (expected, actual)) = replay
        .checkpoints()
        .iter()
        .zip(direct.checkpoints())
        .enumerate()
        .find(|(_, (expected, actual))| expected != actual)
        .expect("the change must show in a checkpoint");
    Divergence {
        index,
        expected: *expected,
        actual: *actual,
    }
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

fn limits(max_bytes: usize, max_steps: u32) -> Limits {
    Limits {
        max_bytes,
        max_steps,
    }
}

// ---------------------------------------------------------------------------------------------
// Criterion 12: what the simulation computed.

#[test]
fn frozen_replays_verify_as_the_playback_computes() {
    for file in FROZEN {
        let bytes = frozen(file);
        let replay = Replay::from_bytes(&bytes).unwrap();
        let game = played_back(&replay);

        let run =
            verify_replay(&bytes, Limits::UNLIMITED).unwrap_or_else(|e| panic!("{file}: {e}"));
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

        // The generic form gives the same run and the same game.
        let fresh = Game::from_header(replay.header()).unwrap();
        let (generic, last) = verify_replay_with(replay.clone(), fresh).unwrap();
        assert_eq!(generic, run, "{file}");
        assert_eq!(last, game, "{file}");
    }
}

#[test]
fn the_frozen_sabre_replay_has_a_ranking() {
    let run = verify_replay(&frozen("sabre.sbr"), Limits::UNLIMITED).unwrap();
    assert_eq!(
        run.header.game,
        GameSetup::Sabre {
            arena: SabreArenaId::Flat,
        }
    );
    assert_eq!(run.ranking.len(), 2);
    let mut places = run.ranking.clone();
    places.sort_unstable();
    assert_eq!(places, [1, 2]);
    // The sandbox never ends: its ranking is empty, and that is a success.
    for file in ["arena.sbr", "track.sbr"] {
        let run = verify_replay(&frozen(file), Limits::UNLIMITED).unwrap();
        assert!(run.ranking.is_empty(), "{file}");
        assert_eq!(run.header.players, 8, "{file}");
    }
}

// Determinism: two verifications of the same file give the same result.
#[test]
fn two_verifications_of_the_same_file_agree() {
    for file in FROZEN {
        let bytes = frozen(file);
        let first = verify_replay(&bytes, Limits::UNLIMITED);
        let second = verify_replay(&bytes, Limits::UNLIMITED);
        assert!(first.is_ok(), "{file}");
        assert_eq!(first, second, "{file}");
    }
    let old = frozen(SABRE_SIM2_FILE);
    assert_eq!(
        verify_replay(&old, Limits::UNLIMITED),
        verify_replay(&old, Limits::UNLIMITED)
    );
}

#[test]
fn a_replay_of_0_steps_is_verified_at_step_0() {
    let header = Header {
        game: GameSetup::Sandbox {
            arena: ArenaId::TestTrack,
        },
        players: 3,
        seed: 99,
        checkpoint_interval: NonZeroU16::new(60).unwrap(),
    };
    let bytes = Replay::new(header, Vec::<Vec<StepInput>>::new(), Vec::new())
        .unwrap()
        .to_bytes();
    let start = Game::from_header(&header).unwrap();
    assert_eq!(
        verify_replay(&bytes, Limits::UNLIMITED),
        Ok(VerifiedRun {
            header,
            steps: 0,
            final_state: start.checksum(),
            ranking: Vec::new(),
        })
    );
}

// ---------------------------------------------------------------------------------------------
// Changed inputs with the original checkpoints: `Diverged` at the right step, no result.

#[test]
fn changed_inputs_diverge_at_the_first_checkpoint_they_change() {
    // Player 3 of the arena holds Right and jump from step 50 to step 59: checkpoint 1 (step 60).
    let replay = Replay::from_bytes(&frozen("arena.sbr")).unwrap();
    let mut steps = steps_of(&replay);
    for step in &mut steps[49..59] {
        step[3] = StepInput::from_bits(0x022).unwrap();
    }
    let divergence = expected_divergence(&replay, &steps);
    assert_eq!((divergence.index, divergence.step()), (0, 60));
    assert_eq!(
        verify_replay(&with_inputs(&replay, &steps), Limits::UNLIMITED),
        Err(Refusal::Diverged(divergence))
    );
}

#[test]
fn changed_inputs_in_the_middle_diverge_at_their_checkpoint() {
    for file in FROZEN {
        let replay = Replay::from_bytes(&frozen(file)).unwrap();
        let mut steps = steps_of(&replay);
        // Every player turns round for 5 steps around the middle of the replay.
        let middle = steps.len() / 2;
        for step in &mut steps[middle..middle + 5] {
            for input in step.iter_mut() {
                *input = turned(*input);
            }
        }
        let divergence = expected_divergence(&replay, &steps);
        let interval = u32::from(replay.header().checkpoint_interval.get());
        let first_changed = u32::try_from(middle + 1).unwrap();
        assert!(divergence.step() >= first_changed, "{file}");
        assert_eq!(
            verify_replay(&with_inputs(&replay, &steps), Limits::UNLIMITED),
            Err(Refusal::Diverged(divergence)),
            "{file}"
        );
        // The sandbox never ends, so the change shows at the very next checkpoint.
        if file != "sabre.sbr" {
            assert_eq!(
                divergence.step(),
                first_changed.div_ceil(interval) * interval
            );
        }
    }
}

#[test]
fn changed_inputs_at_the_last_step_diverge_at_the_last_checkpoint() {
    for file in ["arena.sbr", "track.sbr"] {
        let replay = Replay::from_bytes(&frozen(file)).unwrap();
        let mut steps = steps_of(&replay);
        let last_step = steps.last_mut().unwrap();
        for input in last_step.iter_mut() {
            *input = turned(*input);
        }
        let divergence = expected_divergence(&replay, &steps);
        assert_eq!(divergence.index, replay.checkpoints().len() - 1, "{file}");
        assert_eq!(divergence.step(), replay.step_count(), "{file}");
        assert_eq!(
            verify_replay(&with_inputs(&replay, &steps), Limits::UNLIMITED),
            Err(Refusal::Diverged(divergence)),
            "{file}"
        );
    }
}

#[test]
fn a_wrong_last_checkpoint_is_refused_at_the_last_step() {
    // The inputs are those of the file; only the last checkpoint is wrong: it is compared too,
    // and the final result is computed, not read in it.
    for file in FROZEN {
        let replay = Replay::from_bytes(&frozen(file)).unwrap();
        let mut checkpoints = replay.checkpoints().to_vec();
        let last = checkpoints.len() - 1;
        let actual = checkpoints[last];
        checkpoints[last].state ^= 0x8000_0000_0000_0001;
        let bytes = Replay::new(*replay.header(), steps_of(&replay), checkpoints.clone())
            .unwrap()
            .to_bytes();
        assert_eq!(
            verify_replay(&bytes, Limits::UNLIMITED),
            Err(Refusal::Diverged(Divergence {
                index: last,
                expected: checkpoints[last],
                actual,
            })),
            "{file}"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Criterion 13: the refusals of the format, in the order of ADR 0017.

#[test]
fn a_truncated_file_is_refused_as_the_format_refuses_it() {
    for file in SHORT {
        let bytes = frozen(file);
        for len in 0..bytes.len() {
            let truncated = &bytes[..len];
            assert_eq!(
                verify_replay(truncated, Limits::UNLIMITED),
                Err(Refusal::Format(Replay::from_bytes(truncated).unwrap_err())),
                "{file}, {len} bytes"
            );
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(
            matches!(
                verify_replay(&longer, Limits::UNLIMITED),
                Err(Refusal::Format(_))
            ),
            "{file}"
        );
    }
    assert_eq!(
        verify_replay(&[], Limits::UNLIMITED),
        Err(Refusal::Format(ReplayError::Truncated))
    );
}

#[test]
fn a_damaged_file_is_refused_as_the_format_refuses_it() {
    for file in SHORT {
        let bytes = frozen(file);
        // Every byte changed in turn, file hash left as it was: never verified.
        for at in 0..bytes.len() {
            let mut damaged = bytes.clone();
            damaged[at] ^= 0x01;
            assert_eq!(
                verify_replay(&damaged, Limits::UNLIMITED),
                Err(Refusal::Format(Replay::from_bytes(&damaged).unwrap_err())),
                "{file}, byte {at}"
            );
        }
    }
    let mut bytes = frozen("sabre.sbr");
    let last = bytes.len() - 9;
    bytes[last] ^= 0x01;
    assert!(matches!(
        verify_replay(&bytes, Limits::UNLIMITED),
        Err(Refusal::Format(ReplayError::FileHashMismatch { .. }))
    ));
}

#[test]
fn arbitrary_bytes_never_panic() {
    let mut draw = Draw(0x5eed_0007_0004_0001);
    let base = frozen("sabre.sbr");
    for _ in 0..200 {
        let mut bytes = base.clone();
        for _ in 0..1 + draw.below(4) {
            let at = draw.below(bytes.len());
            bytes[at] = u8::try_from(draw.below(256)).unwrap();
        }
        if draw.below(2) == 0 {
            rehash(&mut bytes);
        }
        // Refused or verified, nothing escapes; a second verification agrees.
        let result = verify_replay(&bytes, limits(1 << 20, 100_000));
        assert_eq!(result, verify_replay(&bytes, limits(1 << 20, 100_000)));
    }
}

// Criterion 9: another simulation version is refused before any step, with both versions.
#[test]
fn another_simulation_version_is_refused_with_both_versions() {
    let refused = verify_replay(&frozen(SABRE_SIM2_FILE), Limits::UNLIMITED).unwrap_err();
    assert_eq!(
        refused,
        Refusal::Format(ReplayError::SimVersion {
            recorded: 2,
            expected: SIM_VERSION
        })
    );
    assert_eq!(
        refused.message_fr(),
        format!(
            "enregistré avec la version 2 de la simulation, ce build a la version {SIM_VERSION}"
        )
    );
    // Refused as such whatever the step limit: the format comes first.
    assert_eq!(
        verify_replay(&frozen(SABRE_SIM2_FILE), limits(usize::MAX, 0)),
        Err(refused)
    );

    let next = SIM_VERSION + 1;
    for file in FROZEN {
        let mut bytes = frozen(file);
        bytes[SIM_VERSION_AT..SIM_VERSION_AT + 4].copy_from_slice(&next.to_le_bytes());
        rehash(&mut bytes);
        let refused = verify_replay(&bytes, Limits::UNLIMITED).unwrap_err();
        assert_eq!(
            refused,
            Refusal::Format(ReplayError::SimVersion {
                recorded: next,
                expected: SIM_VERSION
            }),
            "{file}"
        );
        let text = refused.message_fr();
        assert!(
            text.contains(&next.to_string()) && text.contains(&SIM_VERSION.to_string()),
            "{text}"
        );
    }
}

#[test]
fn a_file_larger_than_max_bytes_is_refused_before_reading() {
    let bytes = frozen("track.sbr");
    let len = bytes.len();
    assert_eq!(
        verify_replay(&bytes, limits(len - 1, MAX_PLAYBACK_STEPS)),
        Err(Refusal::TooLarge {
            bytes: len,
            max: len - 1
        })
    );
    assert!(verify_replay(&bytes, limits(len, MAX_PLAYBACK_STEPS)).is_ok());
    // Before the format: garbage, or a file of another version, is first too large.
    assert_eq!(
        verify_replay(&[0xff; 64], limits(63, MAX_PLAYBACK_STEPS)),
        Err(Refusal::TooLarge { bytes: 64, max: 63 })
    );
    assert!(matches!(
        verify_replay(&frozen(SABRE_SIM2_FILE), limits(10, MAX_PLAYBACK_STEPS)),
        Err(Refusal::TooLarge { max: 10, .. })
    ));
}

#[test]
fn a_replay_longer_than_max_steps_is_refused_before_any_step() {
    let bytes = frozen("sabre.sbr");
    let steps = Replay::from_bytes(&bytes).unwrap().step_count();
    assert_eq!(
        verify_replay(&bytes, limits(usize::MAX, steps - 1)),
        Err(Refusal::TooLong {
            steps,
            max: steps - 1
        })
    );
    assert!(verify_replay(&bytes, limits(usize::MAX, steps)).is_ok());
}

/// A replay of `steps` idle steps, 1 player, checkpoints of 0: a short and valid file.
fn long_idle_replay(steps: u32) -> Replay {
    let header = Header {
        game: GameSetup::Sandbox {
            arena: ArenaId::TestArena,
        },
        players: 1,
        seed: 1,
        checkpoint_interval: NonZeroU16::new(u16::MAX).unwrap(),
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
    assert_eq!(
        verify_replay(&bytes, limits(usize::MAX, u32::MAX)),
        Err(Refusal::Playback(PlaybackError::TooManySteps {
            steps: MAX_PLAYBACK_STEPS + 1,
            max: MAX_PLAYBACK_STEPS,
        }))
    );
    assert_eq!(
        verify_replay(&bytes, Limits::UNLIMITED),
        Err(Refusal::TooLong {
            steps: MAX_PLAYBACK_STEPS + 1,
            max: MAX_PLAYBACK_STEPS
        })
    );
    let read = Replay::from_bytes(&bytes).unwrap();
    let game = Game::from_header(read.header()).unwrap();
    assert_eq!(
        verify_replay_with(read, game).map(|(run, _)| run),
        Err(Refusal::Playback(PlaybackError::TooManySteps {
            steps: MAX_PLAYBACK_STEPS + 1,
            max: MAX_PLAYBACK_STEPS,
        }))
    );
}

#[test]
fn a_game_of_the_wrong_header_is_refused_by_the_playback() {
    let replay = Replay::from_bytes(&frozen("sabre.sbr")).unwrap();
    let mut started = Game::from_header(replay.header()).unwrap();
    started.advance(&[StepInput::default(); 2]);
    assert_eq!(
        verify_replay_with(replay, started).map(|(run, _)| run),
        Err(Refusal::Playback(PlaybackError::GameNotAtStart { step: 1 }))
    );
}
