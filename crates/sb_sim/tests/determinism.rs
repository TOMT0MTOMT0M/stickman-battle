//! Déterminisme du bac à sable (ADR 0002, ADR 0006 tests 1 et 2, spec 001 critère 26), par
//! l'interface publique seule.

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
    }
}

#[test]
fn different_seeds_give_different_checksums() {
    let a = Sandbox::new(MAX_PLAYERS, SEED, ArenaId::TestArena);
    let b = Sandbox::new(MAX_PLAYERS, SEED + 1, ArenaId::TestArena);
    assert_ne!(a.checksum(), b.checksum());
}

/// Test-only draw, fixed seed: SplitMix64 written again here, because `sb_sim` exposes only
/// `Rng::from_seed` (ADR 0006). Same algorithm as the crate, so the same reference values.
struct Draw(u64);

impl Draw {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Integer in `[0, n[`, from the high 32 bits of one draw (ADR 0002).
    fn below(&mut self, n: u32) -> u32 {
        u32::try_from(((self.next_u64() >> 32) * u64::from(n)) >> 32).unwrap()
    }
}

/// Next input of a player who keeps a direction for a while, holds jump, and taps the buttons
/// now and then, so that every move of the kit happens (same law as the test of the crate).
fn draw_input(draw: &mut Draw, last: StepInput) -> StepInput {
    let mut input = last;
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
    input
}

#[test]
fn test_draw_matches_the_reference_values() {
    let mut draw = Draw(0);
    assert_eq!(draw.next_u64(), 0xe220_a839_7b1d_cdaf);
    let mut draw = Draw(1_234_567);
    assert_eq!(draw.next_u64(), 6_457_827_717_110_365_317);
}

/// Inputs of `LONG_STEPS` steps for every player, drawn from `seed`.
fn long_inputs(seed: u64) -> Vec<Vec<StepInput>> {
    let mut draw = Draw(seed);
    let mut last = vec![StepInput::default(); MAX_PLAYERS];
    (0..LONG_STEPS)
        .map(|_| {
            for input in &mut last {
                *input = draw_input(&mut draw, *input);
            }
            last.clone()
        })
        .collect()
}

const LONG_STEPS: u32 = 3600;
const LONG_SEED: u64 = 2026;

/// Plays `inputs` from the step of `game` to `last` included; checksum after each step.
fn replay(game: &mut Sandbox, inputs: &[Vec<StepInput>], last: u32) -> Vec<u64> {
    let mut sums = Vec::new();
    while game.step() < last {
        game.advance(&inputs[game.step() as usize]);
        sums.push(game.checksum());
    }
    sums
}

// Spec 001, tests attendus, et ADR 0002 : 8 joueurs, dans l'arène et sur la piste, 3 600 pas
// d'entrées tirées à graine fixe (une minute de jeu). Deux exécutions identiques, même somme à
// chaque pas et même état ; puis sauvegarde au pas 1 800, suite de la partie, restauration et
// reprise : mêmes sommes, même état. Enfin, comme le ferait un rollback, la sauvegarde est
// reprise après une suite jouée avec d'autres entrées : la reprise ne garde aucune trace de la
// branche abandonnée. Les entrées passent par le format compact (`to_bits`, `from_bits`),
// comme dans un replay ou sur le réseau.
#[test]
fn long_run_with_eight_players_is_deterministic() {
    let inputs: Vec<Vec<StepInput>> = long_inputs(LONG_SEED)
        .into_iter()
        .map(|step| {
            step.into_iter()
                .map(|input| StepInput::from_bits(input.to_bits()).unwrap())
                .collect()
        })
        .collect();
    let other = long_inputs(LONG_SEED + 1);
    let middle = LONG_STEPS / 2;
    for arena in [ArenaId::TestArena, ArenaId::TestTrack] {
        let mut a = Sandbox::new(MAX_PLAYERS, SEED, arena);
        let mut b = Sandbox::new(MAX_PLAYERS, SEED, arena);
        let mut poses = [0_u32; 11];
        let mut respawns = 0;
        let mut first_a = Vec::new();
        while a.step() < middle {
            let before: Vec<_> = (0..MAX_PLAYERS).map(|slot| a.view(slot)).collect();
            a.advance(&inputs[a.step() as usize]);
            first_a.push(a.checksum());
            for (slot, was) in before.iter().enumerate() {
                let view = a.view(slot);
                poses[view.pose as usize] += 1;
                respawns += u32::from(
                    view.pos == a.arena().spawn && view.prev_pos == view.pos && was.pos != view.pos,
                );
            }
        }
        let first_b = replay(&mut b, &inputs, middle);
        assert_eq!(first_a.len(), middle as usize);
        assert_eq!(first_a, first_b, "{arena:?}");
        assert_eq!(a, b, "{arena:?}");

        let saved = a.clone();
        let tail_a = replay(&mut a, &inputs, LONG_STEPS);
        let tail_b = replay(&mut b, &inputs, LONG_STEPS);
        assert_eq!(tail_a, tail_b, "{arena:?}");
        assert_eq!(a, b, "{arena:?}");
        assert_eq!(saved.step(), middle, "the save moved with the game");

        let mut restored = saved.clone();
        assert_eq!(
            replay(&mut restored, &inputs, LONG_STEPS),
            tail_a,
            "{arena:?}"
        );
        assert_eq!(restored, a, "{arena:?}");

        // Another branch from the save, then back to the save and the real inputs.
        let mut branch = saved.clone();
        let branch_sums = replay(&mut branch, &other, middle + 120);
        assert_ne!(
            branch_sums,
            tail_a[..120],
            "{arena:?}: the branch must differ"
        );
        let mut rolled_back = saved;
        assert_eq!(
            replay(&mut rolled_back, &inputs, LONG_STEPS),
            tail_a,
            "{arena:?}"
        );
        assert_eq!(rolled_back, a, "{arena:?}");

        // The run is not idle: every pose possible in this arena is reached in the first
        // half, and players leave the bounds and come back to the start.
        println!("{arena:?}: steps per pose {poses:?}, respawns {respawns}");
        let track = arena == ArenaId::TestTrack;
        for (pose, &n) in poses.iter().enumerate() {
            // No wall nor ceiling on the track: no wall slide, wall jump nor hang.
            let impossible = track && (8..=10).contains(&pose);
            assert_eq!(n == 0, impossible, "{arena:?}: pose {pose} {poses:?}");
        }
        assert!(respawns > 0, "{arena:?}");
    }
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
