//! Format des replays (spec 002, tâche 5a) : critère 14 (aller-retour, taille), critère 19
//! (chaque refus, dans l'ordre structure, empreinte du fichier, contenu, sans panique) et cas
//! limites du format (0 pas, plage de plus de 65 535 pas, nombre de pas non multiple de
//! l'intervalle).
//!
//! Les fichiers au contenu invalide sont écrits par `Raw`, une seconde écriture du format faite
//! à la main dans ce test, qui recalcule toujours l'empreinte du fichier ; `rehash` fait de
//! même après une retouche d'octets. Ainsi chaque test de contenu atteint bien le contrôle visé.

use std::num::NonZeroU16;

use sb_replay::{
    BuildError, Checkpoint, DEFAULT_CHECKPOINT_INTERVAL, FORMAT_VERSION, GameSetup, Header, MAGIC,
    Replay, ReplayError, checkpoint_steps,
};
use sb_sim::SabreArenaId;
use sb_sim::{ArenaId, Button, Direction, Horizontal, SIM_VERSION, StepInput, Vertical};

// ---------------------------------------------------------------------------------------------
// Utilities.

/// SplitMix64, for drawn inputs and bytes (the draw of `sb_sim` is private).
struct Gen(u64);

impl Gen {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// In `[0, n[`.
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn byte(&mut self) -> u8 {
        self.next().to_le_bytes()[0]
    }

    /// A valid input: each axis 0 to 2, each button (the parry of ADR 0013 included) any of
    /// its 4 states.
    fn input(&mut self) -> StepInput {
        let bits = self.below(3) | self.below(3) << 2 | self.below(256) << 4;
        StepInput::from_bits(u16::try_from(bits).unwrap()).unwrap()
    }
}

/// Inputs held for 1 to 40 steps, different for each player.
fn drawn_steps(draw: &mut Gen, players: usize, steps: usize) -> Vec<Vec<StepInput>> {
    let mut current: Vec<StepInput> = (0..players).map(|_| draw.input()).collect();
    let mut left: Vec<u64> = (0..players).map(|_| draw.below(40) + 1).collect();
    let mut out = Vec::with_capacity(steps);
    for _ in 0..steps {
        for slot in 0..players {
            left[slot] -= 1;
            if left[slot] == 0 {
                current[slot] = draw.input();
                left[slot] = draw.below(40) + 1;
            }
        }
        out.push(current.clone());
    }
    out
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Rewrites the file hash after the bytes were changed by hand.
fn rehash(bytes: &mut [u8]) {
    let body = bytes.len() - 8;
    let hash = fnv(&bytes[..body]);
    bytes[body..].copy_from_slice(&hash.to_le_bytes());
}

/// Checkpoints from the checksum after each step (`sums[step - 1]`), as in
/// `crates/sb_sim/tests/reference_replay.rs`.
fn checkpoints_from_sums(sums: &[u64], interval: NonZeroU16) -> Vec<Checkpoint> {
    let interval = u32::from(interval.get());
    let mut out = Vec::new();
    let mut digest = fnv(&[]);
    for (index, &sum) in sums.iter().enumerate() {
        for byte in sum.to_le_bytes() {
            digest = (digest ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        let step = u32::try_from(index + 1).unwrap();
        if step.is_multiple_of(interval) || index + 1 == sums.len() {
            out.push(Checkpoint {
                step,
                state: sum,
                digest,
            });
            digest = fnv(&[]);
        }
    }
    out
}

fn header(arena: ArenaId, players: u8, interval: NonZeroU16) -> Header {
    Header {
        game: GameSetup::Sandbox { arena },
        players,
        seed: 0x0123_4567_89ab_cdef,
        checkpoint_interval: interval,
    }
}

fn interval(n: u16) -> NonZeroU16 {
    NonZeroU16::new(n).unwrap()
}

/// A replay of drawn inputs, with drawn checksums standing for the state.
fn drawn_replay(seed: u64, arena: ArenaId, players: u8, steps: usize, every: u16) -> Replay {
    let mut draw = Gen(seed);
    let inputs = drawn_steps(&mut draw, usize::from(players), steps);
    let sums: Vec<u64> = (0..steps).map(|_| draw.next()).collect();
    let checkpoints = checkpoints_from_sums(&sums, interval(every));
    Replay::new(
        header(arena, players, interval(every)),
        &inputs,
        checkpoints,
    )
    .unwrap()
}

/// Reads `bytes`; a file that is accepted must write back to the same bytes.
fn read(bytes: &[u8]) -> Result<Replay, ReplayError> {
    let result = Replay::from_bytes(bytes);
    if let Ok(replay) = &result {
        assert_eq!(
            replay.to_bytes(),
            bytes,
            "an accepted file writes back the same"
        );
    }
    result
}

/// A file written field by field, any value allowed, file hash always recomputed.
#[derive(Clone)]
struct Raw {
    magic: [u8; 4],
    version: u16,
    sim_version: u32,
    game: u8,
    players: u8,
    seed: u64,
    options: Vec<u8>,
    step_count: u32,
    interval: u16,
    runs: Vec<(u16, Vec<u16>)>,
    checkpoints: Vec<(u64, u64)>,
}

impl Raw {
    /// 2 players, 5 steps in two runs, checkpoints at steps 2, 4 and 5.
    fn valid() -> Raw {
        Raw {
            magic: *b"SBRP",
            version: 1,
            sim_version: SIM_VERSION,
            game: 0,
            players: 2,
            seed: 42,
            options: vec![0],
            step_count: 5,
            interval: 2,
            runs: vec![(3, vec![0, 0]), (2, vec![0x30, 0x01])],
            checkpoints: vec![(1, 2), (3, 4), (5, 6)],
        }
    }

    fn body(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&self.magic);
        out.extend_from_slice(&self.version.to_le_bytes());
        out.extend_from_slice(&self.sim_version.to_le_bytes());
        out.push(self.game);
        out.push(self.players);
        out.extend_from_slice(&self.seed.to_le_bytes());
        let options_len = u16::try_from(self.options.len()).unwrap();
        out.extend_from_slice(&options_len.to_le_bytes());
        out.extend_from_slice(&self.options);
        out.extend_from_slice(&self.step_count.to_le_bytes());
        out.extend_from_slice(&self.interval.to_le_bytes());
        for (duration, bits) in &self.runs {
            out.extend_from_slice(&duration.to_le_bytes());
            for b in bits {
                out.extend_from_slice(&b.to_le_bytes());
            }
        }
        for (state, digest) in &self.checkpoints {
            out.extend_from_slice(&state.to_le_bytes());
            out.extend_from_slice(&digest.to_le_bytes());
        }
        out
    }

    fn bytes(&self) -> Vec<u8> {
        let mut out = self.body();
        let hash = fnv(&out);
        out.extend_from_slice(&hash.to_le_bytes());
        out
    }

    fn read(&self) -> Result<Replay, ReplayError> {
        read(&self.bytes())
    }

    /// Same file, file hash wrong.
    fn read_with_bad_hash(&self) -> Result<Replay, ReplayError> {
        let mut bytes = self.bytes();
        let last = bytes.len() - 1;
        bytes[last] ^= 0x40;
        read(&bytes)
    }
}

fn is_structure_error(error: ReplayError) -> bool {
    matches!(
        error,
        ReplayError::UnknownMagic(_)
            | ReplayError::UnknownFormatVersion(_)
            | ReplayError::Truncated
            | ReplayError::TrailingBytes { .. }
            | ReplayError::ZeroLengthRun { .. }
            | ReplayError::RunExceedsStepCount { .. }
            | ReplayError::DurationSumMismatch { .. }
            | ReplayError::ZeroCheckpointInterval
    )
}

/// Offsets in the header of a sandbox replay.
const SIM_VERSION_AT: usize = 6;
const PLAYERS_AT: usize = 11;
const ARENA_AT: usize = 22;

// ---------------------------------------------------------------------------------------------
// Criterion 14: round trip and size.

#[test]
fn a_written_replay_reads_back_equal() {
    for (seed, arena, players) in [
        (1, ArenaId::TestArena, 8),
        (2, ArenaId::TestTrack, 8),
        (3, ArenaId::TestArena, 1),
        (4, ArenaId::TestTrack, 1),
    ] {
        let replay = drawn_replay(seed, arena, players, 3_600, 60);
        let bytes = replay.to_bytes();
        let back = read(&bytes).unwrap();
        assert_eq!(back, replay);
        assert_eq!(back.header(), replay.header());
        assert_eq!(back.runs(), replay.runs());
        assert_eq!(back.checkpoints(), replay.checkpoints());
        assert_eq!(back.step_count(), 3_600);
        assert_eq!(back.checkpoints().len(), 60);
    }
}

#[test]
fn steps_gives_back_the_inputs_of_each_step() {
    let mut draw = Gen(7);
    let inputs = drawn_steps(&mut draw, 8, 500);
    let sums: Vec<u64> = (0..500).map(|_| draw.next()).collect();
    let every = interval(60);
    let replay = Replay::new(
        header(ArenaId::TestArena, 8, every),
        &inputs,
        checkpoints_from_sums(&sums, every),
    )
    .unwrap();
    let back = read(&replay.to_bytes()).unwrap();
    let steps: Vec<Vec<StepInput>> = back.steps().map(<[StepInput]>::to_vec).collect();
    assert_eq!(steps, inputs);
    // Runs group identical consecutive steps, and only those.
    for pair in back.runs().windows(2) {
        assert_ne!(pair[0].inputs(), pair[1].inputs());
    }
    assert!(back.runs().len() < 500);
}

#[test]
fn six_hundred_idle_steps_at_eight_players_fit_in_256_bytes() {
    let steps = vec![[StepInput::default(); 8]; 600];
    let sums = vec![0xdead_beef_u64; 600];
    let every = DEFAULT_CHECKPOINT_INTERVAL;
    assert_eq!(every.get(), 60);
    let replay = Replay::new(
        header(ArenaId::TestArena, 8, every),
        &steps,
        checkpoints_from_sums(&sums, every),
    )
    .unwrap();
    assert_eq!(replay.runs().len(), 1);
    let bytes = replay.to_bytes();
    // Header 29, one run 2 + 8 × 2, 10 checkpoints of 16, file hash 8.
    assert_eq!(bytes.len(), 29 + 18 + 160 + 8);
    assert!(bytes.len() < 256);
    assert_eq!(read(&bytes).unwrap(), replay);
}

#[test]
fn the_bytes_follow_adr_0008_exactly() {
    let jump = StepInput {
        jump: Button {
            pressed: true,
            held: true,
        },
        ..StepInput::default()
    };
    let left = StepInput {
        direction: Direction {
            horizontal: Horizontal::Left,
            vertical: Vertical::Down,
        },
        ..StepInput::default()
    };
    let idle = StepInput::default();
    let replay = Replay::new(
        Header {
            game: GameSetup::Sandbox {
                arena: ArenaId::TestTrack,
            },
            players: 2,
            seed: 0x0807_0605_0403_0201,
            checkpoint_interval: interval(2),
        },
        [[idle, jump], [idle, jump], [left, idle]],
        vec![
            Checkpoint {
                step: 2,
                state: 0x1112_1314_1516_1718,
                digest: 0x2122_2324_2526_2728,
            },
            Checkpoint {
                step: 3,
                state: 0x3132_3334_3536_3738,
                digest: 0x4142_4344_4546_4748,
            },
        ],
    )
    .unwrap();

    let mut expected: Vec<u8> = Vec::new();
    expected.extend_from_slice(b"SBRP");
    expected.extend_from_slice(&[1, 0]); // format version
    expected.extend_from_slice(&SIM_VERSION.to_le_bytes());
    expected.extend_from_slice(&[0, 2]); // sandbox, 2 players
    expected.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]); // seed
    expected.extend_from_slice(&[1, 0, 1]); // 1 option byte: the track
    expected.extend_from_slice(&[3, 0, 0, 0]); // 3 steps
    expected.extend_from_slice(&[2, 0]); // interval
    expected.extend_from_slice(&[2, 0, 0x00, 0x00, 0x30, 0x00]); // 2 steps: idle, jump
    expected.extend_from_slice(&[1, 0, 0x09, 0x00, 0x00, 0x00]); // 1 step: left + down, idle
    expected.extend_from_slice(&[0x18, 0x17, 0x16, 0x15, 0x14, 0x13, 0x12, 0x11]);
    expected.extend_from_slice(&[0x28, 0x27, 0x26, 0x25, 0x24, 0x23, 0x22, 0x21]);
    expected.extend_from_slice(&[0x38, 0x37, 0x36, 0x35, 0x34, 0x33, 0x32, 0x31]);
    expected.extend_from_slice(&[0x48, 0x47, 0x46, 0x45, 0x44, 0x43, 0x42, 0x41]);
    let hash = fnv(&expected);
    expected.extend_from_slice(&hash.to_le_bytes());

    assert_eq!(replay.to_bytes(), expected);
    assert_eq!(read(&expected).unwrap(), replay);
    assert_eq!(&expected[..4], &MAGIC);
    assert_eq!(FORMAT_VERSION, 1);
}

#[test]
fn the_hand_written_file_reads_as_the_built_replay() {
    let raw = Raw::valid();
    let replay = raw.read().unwrap();
    let a = StepInput::from_bits(0x30).unwrap();
    let b = StepInput::from_bits(0x01).unwrap();
    let idle = StepInput::default();
    let built = Replay::new(
        Header {
            game: GameSetup::Sandbox {
                arena: ArenaId::TestArena,
            },
            players: 2,
            seed: 42,
            checkpoint_interval: interval(2),
        },
        [[idle, idle], [idle, idle], [idle, idle], [a, b], [a, b]],
        [(2, 1, 2), (4, 3, 4), (5, 5, 6)]
            .into_iter()
            .map(|(step, state, digest)| Checkpoint {
                step,
                state,
                digest,
            })
            .collect(),
    )
    .unwrap();
    assert_eq!(replay, built);
    assert_eq!(built.to_bytes(), raw.bytes());
}

// Determinism: the same data gives the same bytes, every time.
#[test]
fn writing_and_reading_are_deterministic() {
    let a = drawn_replay(99, ArenaId::TestTrack, 8, 1_000, 60);
    let b = drawn_replay(99, ArenaId::TestTrack, 8, 1_000, 60);
    assert_eq!(a, b);
    let (bytes_a, bytes_b) = (a.to_bytes(), b.to_bytes());
    assert_eq!(bytes_a, bytes_b);
    assert_eq!(fnv(&bytes_a), fnv(&bytes_b));
    assert_eq!(read(&bytes_a).unwrap(), read(&bytes_b).unwrap());
    // Another arena, another file.
    let c = drawn_replay(99, ArenaId::TestArena, 8, 1_000, 60);
    assert_ne!(c.to_bytes(), bytes_a);
}

// ---------------------------------------------------------------------------------------------
// Edge cases of the format.

#[test]
fn a_replay_of_zero_steps_is_valid() {
    let replay = Replay::new(
        header(ArenaId::TestArena, 4, DEFAULT_CHECKPOINT_INTERVAL),
        Vec::<Vec<StepInput>>::new(),
        Vec::new(),
    )
    .unwrap();
    assert_eq!(replay.step_count(), 0);
    assert!(replay.runs().is_empty());
    assert!(replay.checkpoints().is_empty());
    assert_eq!(replay.steps().count(), 0);
    let bytes = replay.to_bytes();
    // Header and file hash, nothing else.
    assert_eq!(bytes.len(), 29 + 8);
    assert_eq!(read(&bytes).unwrap(), replay);
}

#[test]
fn a_run_longer_than_65535_steps_is_cut() {
    let steps = vec![[StepInput::default()]; 70_000];
    let sums = vec![7_u64; 70_000];
    let every = DEFAULT_CHECKPOINT_INTERVAL;
    let replay = Replay::new(
        header(ArenaId::TestTrack, 1, every),
        &steps,
        checkpoints_from_sums(&sums, every),
    )
    .unwrap();
    let durations: Vec<u16> = replay.runs().iter().map(|run| run.duration()).collect();
    assert_eq!(durations, [65_535, 4_465]);
    let back = read(&replay.to_bytes()).unwrap();
    assert_eq!(back, replay);
    assert_eq!(back.steps().count(), 70_000);

    // Exactly 65 535 steps: one run; one more: two.
    for (count, runs) in [(65_535, 1), (65_536, 2), (131_070, 2), (131_071, 3)] {
        let steps = vec![[StepInput::default()]; count];
        let sums = vec![0_u64; count];
        let replay = Replay::new(
            header(ArenaId::TestTrack, 1, every),
            &steps,
            checkpoints_from_sums(&sums, every),
        )
        .unwrap();
        assert_eq!(replay.runs().len(), runs, "{count} steps");
        assert_eq!(read(&replay.to_bytes()).unwrap(), replay);
    }
}

#[test]
fn a_last_checkpoint_follows_a_step_count_that_is_not_a_multiple() {
    let replay = drawn_replay(5, ArenaId::TestArena, 3, 125, 60);
    let steps: Vec<u32> = replay.checkpoints().iter().map(|c| c.step).collect();
    assert_eq!(steps, [60, 120, 125]);
    assert_eq!(read(&replay.to_bytes()).unwrap(), replay);

    let replay = drawn_replay(5, ArenaId::TestArena, 3, 120, 60);
    let steps: Vec<u32> = replay.checkpoints().iter().map(|c| c.step).collect();
    assert_eq!(steps, [60, 120]);

    let replay = drawn_replay(5, ArenaId::TestArena, 3, 7, 60);
    let steps: Vec<u32> = replay.checkpoints().iter().map(|c| c.step).collect();
    assert_eq!(steps, [7]);
    assert_eq!(read(&replay.to_bytes()).unwrap(), replay);
}

// ---------------------------------------------------------------------------------------------
// Creation from data already computed.

#[test]
fn new_refuses_inconsistent_data() {
    let idle = StepInput::default();
    let every = interval(2);
    let three = |state| {
        vec![
            Checkpoint {
                step: 2,
                state,
                digest: 0,
            },
            Checkpoint {
                step: 3,
                state,
                digest: 0,
            },
        ]
    };
    for players in [0, 9, 255] {
        assert_eq!(
            Replay::new(
                header(ArenaId::TestArena, players, every),
                Vec::<Vec<StepInput>>::new(),
                Vec::new()
            ),
            Err(BuildError::PlayerCount(players))
        );
    }
    assert_eq!(
        Replay::new(
            header(ArenaId::TestArena, 2, every),
            vec![vec![idle, idle], vec![idle], vec![idle, idle]],
            three(0)
        ),
        Err(BuildError::InputCount {
            step: 2,
            expected: 2,
            got: 1
        })
    );
    assert_eq!(
        Replay::new(
            header(ArenaId::TestArena, 1, every),
            [[idle]; 3],
            three(0)[..1].to_vec()
        ),
        Err(BuildError::CheckpointCount {
            expected: 2,
            got: 1
        })
    );
    let mut wrong = three(0);
    wrong[1].step = 4;
    assert_eq!(
        Replay::new(header(ArenaId::TestArena, 1, every), [[idle]; 3], wrong),
        Err(BuildError::CheckpointStep {
            index: 1,
            expected: 3,
            got: 4
        })
    );
    assert!(Replay::new(header(ArenaId::TestArena, 1, every), [[idle]; 3], three(0)).is_ok());
    assert_eq!(
        checkpoint_steps(3, every).collect::<Vec<_>>(),
        [2, 3],
        "the schedule new() checks against"
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 19, structure.

#[test]
fn refuses_an_unknown_magic() {
    for magic in [*b"SBRQ", *b"PRBS", [0; 4], *b"sbrp"] {
        let raw = Raw {
            magic,
            ..Raw::valid()
        };
        assert_eq!(raw.read(), Err(ReplayError::UnknownMagic(magic)));
    }
}

#[test]
fn refuses_an_unknown_format_version() {
    for version in [0, 2, u16::MAX] {
        let raw = Raw {
            version,
            ..Raw::valid()
        };
        assert_eq!(raw.read(), Err(ReplayError::UnknownFormatVersion(version)));
    }
}

#[test]
fn refuses_a_file_truncated_at_every_length() {
    for bytes in [
        Raw::valid().bytes(),
        drawn_replay(11, ArenaId::TestTrack, 8, 300, 7).to_bytes(),
        drawn_replay(12, ArenaId::TestArena, 1, 0, 60).to_bytes(),
    ] {
        assert!(read(&bytes).is_ok());
        for len in 0..bytes.len() {
            assert_eq!(
                read(&bytes[..len]),
                Err(ReplayError::Truncated),
                "length {len} of {}",
                bytes.len()
            );
        }
    }
}

#[test]
fn refuses_trailing_bytes() {
    for extra in [1, 8, 9, 100] {
        let mut bytes = Raw::valid().bytes();
        bytes.extend(std::iter::repeat_n(0, extra));
        assert_eq!(read(&bytes), Err(ReplayError::TrailingBytes { extra }));
    }
}

#[test]
fn refuses_a_run_of_zero_steps() {
    let raw = Raw {
        runs: vec![(0, vec![0, 0]), (5, vec![0, 0])],
        ..Raw::valid()
    };
    assert_eq!(raw.read(), Err(ReplayError::ZeroLengthRun { step: 1 }));
    let raw = Raw {
        runs: vec![(3, vec![0, 0]), (0, vec![0, 0]), (2, vec![0, 0])],
        ..Raw::valid()
    };
    assert_eq!(raw.read(), Err(ReplayError::ZeroLengthRun { step: 4 }));
}

#[test]
fn refuses_a_run_longer_than_the_replay() {
    let raw = Raw {
        runs: vec![(6, vec![0, 0])],
        ..Raw::valid()
    };
    assert_eq!(
        raw.read(),
        Err(ReplayError::RunExceedsStepCount {
            step: 1,
            duration: 6,
            step_count: 5
        })
    );
    let raw = Raw {
        runs: vec![(1, vec![0, 0]), (u16::MAX, vec![0, 0])],
        ..Raw::valid()
    };
    assert_eq!(
        raw.read(),
        Err(ReplayError::RunExceedsStepCount {
            step: 2,
            duration: u16::MAX,
            step_count: 5
        })
    );
}

#[test]
fn refuses_durations_that_do_not_add_up_to_the_step_count() {
    // Each run fits, their sum goes past the step count.
    let raw = Raw {
        runs: vec![(3, vec![0, 0]), (3, vec![0, 0])],
        ..Raw::valid()
    };
    assert_eq!(
        raw.read(),
        Err(ReplayError::DurationSumMismatch {
            sum: 6,
            step_count: 5
        })
    );
    // Runs that stop short: the next bytes are read as runs, and the file is refused on its
    // structure (here, the first checkpoint reads as a run of 1 step, then one of 0).
    let raw = Raw {
        runs: vec![(3, vec![0, 0])],
        ..Raw::valid()
    };
    let error = raw.read().unwrap_err();
    assert!(is_structure_error(error), "{error:?}");
}

#[test]
fn refuses_a_checkpoint_interval_of_zero() {
    let raw = Raw {
        interval: 0,
        ..Raw::valid()
    };
    assert_eq!(raw.read(), Err(ReplayError::ZeroCheckpointInterval));
}

// ---------------------------------------------------------------------------------------------
// Criterion 19, file hash.

#[test]
fn refuses_a_wrong_file_hash() {
    let bytes = drawn_replay(21, ArenaId::TestArena, 8, 400, 60).to_bytes();
    let stored = u64::from_le_bytes(bytes[bytes.len() - 8..].try_into().unwrap());
    // One bit flipped anywhere after the header fields that structure reads as such:
    // in the inputs, in a checkpoint, in the seed, in the stored hash.
    let input_byte = 29 + 2;
    let checkpoint_byte = bytes.len() - 8 - 3;
    for at in [12, input_byte, checkpoint_byte, bytes.len() - 1] {
        let mut broken = bytes.clone();
        broken[at] ^= 0x01;
        match read(&broken) {
            Err(ReplayError::FileHashMismatch {
                stored: s,
                computed: c,
            }) => {
                assert_ne!(s, c);
                if at < bytes.len() - 8 {
                    assert_eq!(s, stored);
                } else {
                    assert_eq!(c, stored);
                }
            }
            other => panic!("byte {at}: {other:?}"),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Criterion 19, content (file hash recomputed every time).

#[test]
fn refuses_another_simulation_version_and_names_both() {
    let raw = Raw {
        sim_version: SIM_VERSION + 1,
        ..Raw::valid()
    };
    let error = raw.read().unwrap_err();
    assert_eq!(
        error,
        ReplayError::SimVersion {
            recorded: SIM_VERSION + 1,
            expected: SIM_VERSION
        }
    );
    let message = error.to_string();
    assert!(
        message.contains(&(SIM_VERSION + 1).to_string()),
        "{message}"
    );
    assert!(message.contains(&SIM_VERSION.to_string()), "{message}");

    // Same check on a real replay with the field patched and the hash recomputed.
    let mut bytes = drawn_replay(31, ArenaId::TestTrack, 8, 200, 60).to_bytes();
    bytes[SIM_VERSION_AT..SIM_VERSION_AT + 4].copy_from_slice(&(SIM_VERSION - 1).to_le_bytes());
    rehash(&mut bytes);
    assert_eq!(
        read(&bytes),
        Err(ReplayError::SimVersion {
            recorded: SIM_VERSION - 1,
            expected: SIM_VERSION
        })
    );
}

#[test]
fn refuses_an_unknown_game() {
    // Number 3 is the Parkour since spec 007 (criterion 28): 4 is the first unknown.
    for game in [4, 5, u8::MAX] {
        let raw = Raw {
            game,
            ..Raw::valid()
        };
        assert_eq!(raw.read(), Err(ReplayError::UnknownGame(game)));
    }
}

#[test]
fn refuses_an_unexpected_options_length() {
    for options in [vec![], vec![0, 0], vec![1; 300]] {
        let length = u16::try_from(options.len()).unwrap();
        let raw = Raw {
            options,
            ..Raw::valid()
        };
        assert_eq!(
            raw.read(),
            Err(ReplayError::UnexpectedOptionsLength { game: 0, length })
        );
    }
}

#[test]
fn refuses_an_unknown_arena() {
    // Number 3 is the frame of Last Stand (ADR 0015, point 6): 4 is the first unknown.
    for arena in [4, 5, u8::MAX] {
        let raw = Raw {
            options: vec![arena],
            ..Raw::valid()
        };
        assert_eq!(raw.read(), Err(ReplayError::UnknownArena(arena)));
    }
    let mut bytes = drawn_replay(41, ArenaId::TestArena, 8, 200, 60).to_bytes();
    bytes[ARENA_AT] = 4;
    rehash(&mut bytes);
    assert_eq!(read(&bytes), Err(ReplayError::UnknownArena(4)));
    // The four known numbers read back as their arena.
    for arena in [
        ArenaId::TestArena,
        ArenaId::TestTrack,
        ArenaId::Sabre,
        ArenaId::LastStand,
    ] {
        let replay = drawn_replay(42, arena, 2, 10, 60);
        let back = read(&replay.to_bytes()).unwrap();
        assert_eq!(back.header().game, GameSetup::Sandbox { arena });
    }
}

#[test]
fn refuses_zero_or_nine_players() {
    for players in [0_u8, 9, u8::MAX] {
        let raw = Raw {
            players,
            runs: vec![(5, vec![0; usize::from(players)])],
            ..Raw::valid()
        };
        assert_eq!(raw.read(), Err(ReplayError::PlayerCount(players)));
    }
    // 1 and 8 players are accepted.
    for players in [1_u8, 8] {
        let raw = Raw {
            players,
            runs: vec![(5, vec![0; usize::from(players)])],
            ..Raw::valid()
        };
        assert!(raw.read().is_ok(), "{players} players");
    }
    // Patched on a real replay: the runs are then read with another size, so the file is
    // refused, never accepted, and never with a panic.
    let mut bytes = drawn_replay(51, ArenaId::TestArena, 8, 200, 60).to_bytes();
    bytes[PLAYERS_AT] = 9;
    rehash(&mut bytes);
    assert!(read(&bytes).is_err());
}

#[test]
fn refuses_invalid_input_bits() {
    for bits in [0b11, 0b1100, 1 << 12, 1 << 15, 0xffff] {
        let raw = Raw {
            runs: vec![(3, vec![0, 0]), (2, vec![0, bits])],
            ..Raw::valid()
        };
        assert_eq!(
            raw.read(),
            Err(ReplayError::InvalidInputBits {
                step: 4,
                slot: 1,
                bits
            })
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Criterion 19, order of the checks.

#[test]
fn structure_is_checked_before_the_file_hash() {
    let zero_interval = Raw {
        interval: 0,
        ..Raw::valid()
    };
    assert_eq!(
        zero_interval.read_with_bad_hash(),
        Err(ReplayError::ZeroCheckpointInterval)
    );
    let zero_run = Raw {
        runs: vec![(0, vec![0, 0])],
        ..Raw::valid()
    };
    assert_eq!(
        zero_run.read_with_bad_hash(),
        Err(ReplayError::ZeroLengthRun { step: 1 })
    );
    let mut trailing = Raw::valid().bytes();
    let last = trailing.len() - 1;
    trailing[last] ^= 1;
    trailing.push(0);
    assert_eq!(
        read(&trailing),
        Err(ReplayError::TrailingBytes { extra: 1 })
    );
}

#[test]
fn the_file_hash_is_checked_before_the_content() {
    let cases = [
        Raw {
            sim_version: SIM_VERSION + 1,
            ..Raw::valid()
        },
        Raw {
            game: 7,
            ..Raw::valid()
        },
        Raw {
            options: vec![],
            ..Raw::valid()
        },
        Raw {
            options: vec![9],
            ..Raw::valid()
        },
        Raw {
            players: 0,
            runs: vec![(5, vec![])],
            ..Raw::valid()
        },
        Raw {
            runs: vec![(5, vec![3, 0])],
            ..Raw::valid()
        },
    ];
    for raw in cases {
        assert!(raw.read().is_err());
        assert!(matches!(
            raw.read_with_bad_hash(),
            Err(ReplayError::FileHashMismatch { .. })
        ));
    }
}

#[test]
fn structure_checks_follow_the_reading_order() {
    let raw = Raw {
        magic: *b"XXXX",
        version: 9,
        interval: 0,
        ..Raw::valid()
    };
    assert_eq!(raw.read(), Err(ReplayError::UnknownMagic(*b"XXXX")));
    // A wrong version is reported even if the rest is missing.
    assert_eq!(
        read(&[b'S', b'B', b'R', b'P', 2, 0]),
        Err(ReplayError::UnknownFormatVersion(2))
    );
    let raw = Raw {
        version: 9,
        interval: 0,
        ..Raw::valid()
    };
    assert_eq!(raw.read(), Err(ReplayError::UnknownFormatVersion(9)));
}

#[test]
fn content_checks_follow_the_order_of_adr_0008() {
    let wrong_sim = |raw: Raw| Raw {
        sim_version: SIM_VERSION + 3,
        ..raw
    };
    let unknown_game = |raw: Raw| Raw { game: 4, ..raw };
    let bad_options = |raw: Raw| Raw {
        options: vec![0, 0],
        ..raw
    };
    let unknown_arena = |raw: Raw| Raw {
        options: vec![5],
        ..raw
    };
    let nine_players = |raw: Raw| Raw {
        players: 9,
        runs: vec![(5, vec![0xffff; 9])],
        ..raw
    };
    let bad_bits = |raw: Raw| Raw {
        runs: vec![(5, vec![0, 0xffff])],
        ..raw
    };
    let base = Raw::valid;
    assert_eq!(
        wrong_sim(unknown_game(bad_options(nine_players(base())))).read(),
        Err(ReplayError::SimVersion {
            recorded: SIM_VERSION + 3,
            expected: SIM_VERSION
        })
    );
    assert_eq!(
        unknown_game(bad_options(nine_players(base()))).read(),
        Err(ReplayError::UnknownGame(4))
    );
    assert_eq!(
        bad_options(nine_players(base())).read(),
        Err(ReplayError::UnexpectedOptionsLength { game: 0, length: 2 })
    );
    assert_eq!(
        unknown_arena(nine_players(base())).read(),
        Err(ReplayError::UnknownArena(5))
    );
    assert_eq!(
        nine_players(base()).read(),
        Err(ReplayError::PlayerCount(9))
    );
    assert_eq!(
        bad_bits(base()).read(),
        Err(ReplayError::InvalidInputBits {
            step: 1,
            slot: 1,
            bits: 0xffff
        })
    );
}

// ---------------------------------------------------------------------------------------------
// Never a panic.

#[test]
fn arbitrary_bytes_never_panic() {
    let mut draw = Gen(0x5eed_0001);
    let valid_prefix: Vec<u8> = Raw::valid().bytes()[..6].to_vec();
    for round in 0..20_000 {
        let len = usize::try_from(draw.below(160)).unwrap();
        let mut bytes: Vec<u8> = (0..len).map(|_| draw.byte()).collect();
        // A third with a valid magic and version, a third of those with a valid hash too, to
        // go past the first checks.
        if round % 3 != 0 && bytes.len() >= 14 {
            bytes[..6].copy_from_slice(&valid_prefix);
            if round % 3 == 2 {
                rehash(&mut bytes);
            }
        }
        let _ = read(&bytes);
    }
}

#[test]
fn damaged_replays_never_panic() {
    let originals = [
        Raw::valid().bytes(),
        drawn_replay(61, ArenaId::TestArena, 8, 300, 13).to_bytes(),
        drawn_replay(62, ArenaId::TestTrack, 1, 90, 60).to_bytes(),
        drawn_replay(63, ArenaId::TestTrack, 3, 0, 60).to_bytes(),
    ];
    let mut draw = Gen(0x5eed_0002);
    let mut accepted = 0;
    let mut content_errors = 0;
    for round in 0..20_000 {
        let original = &originals[round % originals.len()];
        let mut bytes = original.clone();
        for _ in 0..=draw.below(3) {
            let at = usize::try_from(draw.below(u64::try_from(bytes.len()).unwrap())).unwrap();
            bytes[at] = draw.byte();
        }
        if draw.below(2) == 0 {
            rehash(&mut bytes);
        }
        match read(&bytes) {
            Ok(_) => accepted += 1,
            Err(error) if !is_structure_error(error) => {
                if !matches!(error, ReplayError::FileHashMismatch { .. }) {
                    content_errors += 1;
                }
            }
            Err(_) => {}
        }
    }
    // The damage reached every stage, so the test proves something.
    assert!(accepted > 0);
    assert!(content_errors > 0);
}

// ---------------------------------------------------------------------------------------------
// Spec 003, criterion 10: the sabre duel is game 1, options empty, exactly 2 players.

/// A valid file of the sabre duel: game 1, no options, 2 players.
fn raw_sabre() -> Raw {
    Raw {
        game: 1,
        options: vec![],
        ..Raw::valid()
    }
}

#[test]
fn a_sabre_file_reads_as_game_1() {
    let replay = raw_sabre().read().unwrap();
    assert_eq!(
        replay.header().game,
        GameSetup::Sabre {
            arena: SabreArenaId::Flat,
        }
    );
    assert_eq!(replay.header().players, 2);
    assert_eq!(
        GameSetup::Sabre {
            arena: SabreArenaId::Flat,
        }
        .game_id(),
        1
    );
    assert_eq!(
        GameSetup::Sabre {
            arena: SabreArenaId::Flat,
        }
        .required_players(),
        Some(2)
    );
    for arena in [ArenaId::TestArena, ArenaId::TestTrack, ArenaId::Sabre] {
        assert_eq!(GameSetup::Sandbox { arena }.required_players(), None);
    }
    // Header bytes: game 1, players 2, options length 0, nothing between it and the step count.
    let bytes = replay.to_bytes();
    assert_eq!(bytes, raw_sabre().bytes());
    assert_eq!((bytes[10], bytes[11]), (1, 2));
    assert_eq!(&bytes[20..22], &[0, 0]);
    assert_eq!(&bytes[22..26], &5_u32.to_le_bytes());
}

// Options non vides pour le Sabre : erreur existante de longueur d'options.
#[test]
fn refuses_options_for_the_sabre() {
    // One byte is an arena number (spec 016): 0 and an unknown number are refused as such.
    for number in [0, 4] {
        let raw = Raw {
            options: vec![number],
            ..raw_sabre()
        };
        assert_eq!(raw.read(), Err(ReplayError::UnknownArena(number)));
    }
    for options in [vec![0, 0], vec![1; 300]] {
        let length = u16::try_from(options.len()).unwrap();
        let raw = Raw {
            options,
            ..raw_sabre()
        };
        assert_eq!(
            raw.read(),
            Err(ReplayError::UnexpectedOptionsLength { game: 1, length })
        );
    }
}

// Nombre de joueurs qui n'est pas celui du jeu : nouvelle erreur, avec le jeu, le nombre attendu
// et le nombre lu.
#[test]
fn refuses_a_player_count_other_than_the_one_of_the_game() {
    for players in [1_u8, 3, 8] {
        let raw = Raw {
            players,
            runs: vec![(5, vec![0; usize::from(players)])],
            ..raw_sabre()
        };
        assert_eq!(
            raw.read(),
            Err(ReplayError::GamePlayerCount {
                game: 1,
                expected: 2,
                got: players
            })
        );
        // The file hash comes first.
        assert!(matches!(
            raw.read_with_bad_hash(),
            Err(ReplayError::FileHashMismatch { .. })
        ));
    }
    // The sandbox takes any count from 1 to 8.
    for players in 1..=8_u8 {
        let raw = Raw {
            players,
            runs: vec![(5, vec![0; usize::from(players)])],
            ..Raw::valid()
        };
        assert!(raw.read().is_ok(), "{players} players");
    }
}

// Ordre des refus : longueur d'options, puis joueurs hors de 1 à 8, puis joueurs du jeu, puis
// bits d'entrée.
#[test]
fn the_player_count_of_the_game_is_checked_after_1_to_8_and_before_the_inputs() {
    let players = |n: u8, raw: Raw| Raw {
        players: n,
        runs: vec![(5, vec![0xffff; usize::from(n)])],
        ..raw
    };
    let options = |raw: Raw| Raw {
        options: vec![0, 0],
        ..raw
    };
    assert_eq!(
        options(players(9, raw_sabre())).read(),
        Err(ReplayError::UnexpectedOptionsLength { game: 1, length: 2 })
    );
    assert_eq!(
        options(players(3, raw_sabre())).read(),
        Err(ReplayError::UnexpectedOptionsLength { game: 1, length: 2 })
    );
    for n in [0, 9] {
        assert_eq!(
            players(n, raw_sabre()).read(),
            Err(ReplayError::PlayerCount(n))
        );
    }
    assert_eq!(
        players(3, raw_sabre()).read(),
        Err(ReplayError::GamePlayerCount {
            game: 1,
            expected: 2,
            got: 3
        })
    );
    assert_eq!(
        players(2, raw_sabre()).read(),
        Err(ReplayError::InvalidInputBits {
            step: 1,
            slot: 0,
            bits: 0xffff
        })
    );
}
