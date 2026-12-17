//! Déterminisme du bac à sable (ADR 0006, tests 1 et 2), par l'interface publique seule.

use sb_sim::{
    ArenaId, Button, Direction, Horizontal, MAX_PLAYERS, MiniGame, Sandbox, StepInput, Vertical,
};

const SEED: u64 = 0x5eed_0001;

/// Test-only input generator (the simulation's own draw arrives at task 3).
fn mix(step: u32, slot: usize) -> u64 {
    let mut x = (u64::from(step) << 8) ^ (slot as u64) ^ 0x9e37_79b9_7f4a_7c15;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

fn button(bits: u64, press_one_in: u64) -> Button {
    Button {
        pressed: bits.is_multiple_of(press_one_in),
        held: (bits >> 8).is_multiple_of(2),
    }
}

fn input(step: u32, slot: usize) -> StepInput {
    let h = mix(step, slot);
    StepInput {
        direction: Direction {
            horizontal: match h % 3 {
                0 => Horizontal::None,
                1 => Horizontal::Left,
                _ => Horizontal::Right,
            },
            vertical: match (h >> 4) % 3 {
                0 => Vertical::None,
                1 => Vertical::Up,
                _ => Vertical::Down,
            },
        },
        jump: button(h >> 12, 97),
        action: button(h >> 24, 7),
        defense: button(h >> 36, 5),
    }
}

fn inputs(step: u32) -> Vec<StepInput> {
    (0..MAX_PLAYERS).map(|slot| input(step, slot)).collect()
}

/// Advances to `last` included, returning the checksum after each step.
fn run(game: &mut Sandbox, last: u32) -> Vec<u64> {
    let mut sums = Vec::new();
    while game.step() < last {
        let next = game.step() + 1;
        game.advance(&inputs(next));
        sums.push(game.checksum());
    }
    sums
}

// Test 1 : deux parties à 8 joueurs, même graine et mêmes entrées, même somme à chaque pas.
#[test]
fn same_seed_and_inputs_give_same_checksums() {
    for arena in [ArenaId::TestArena, ArenaId::TestTrack] {
        let mut a = Sandbox::new(MAX_PLAYERS, SEED, arena);
        let mut b = Sandbox::new(MAX_PLAYERS, SEED, arena);
        let sums_a = run(&mut a, 600);
        let sums_b = run(&mut b, 600);
        assert_eq!(sums_a.len(), 600);
        assert_eq!(sums_a, sums_b, "{arena:?}");
        assert_eq!(a, b);
        // The sum follows the state: it is not constant over the game.
        let mut distinct = sums_a.clone();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(distinct.len(), sums_a.len());
    }
}

#[test]
fn different_seeds_give_different_checksums() {
    let a = Sandbox::new(MAX_PLAYERS, SEED, ArenaId::TestArena);
    let b = Sandbox::new(MAX_PLAYERS, SEED + 1, ArenaId::TestArena);
    assert_ne!(a.checksum(), b.checksum());
}

// Test 2 : clone au pas 300, suite de la partie, reprise depuis le clone.
#[test]
fn restoring_a_clone_replays_the_same_game() {
    for arena in [ArenaId::TestArena, ArenaId::TestTrack] {
        let mut game = Sandbox::new(MAX_PLAYERS, SEED, arena);
        run(&mut game, 300);
        let saved = game.clone();
        let untouched = saved.clone();

        let original_sums = run(&mut game, 600);
        assert_eq!(saved, untouched, "the clone moved with the original");
        assert_eq!(saved.step(), 300);

        let mut restored = saved;
        let restored_sums = run(&mut restored, 600);
        assert_eq!(original_sums, restored_sums, "{arena:?}");
        assert_eq!(restored, game);
    }
}
