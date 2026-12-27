//! Déterminisme du bac à sable (ADR 0002, ADR 0006 tests 1 et 2, spec 001 critère 26), par
//! l'interface publique seule.

use sb_sim::{
    ArenaId, Button, Direction, Horizontal, MAX_PLAYERS, MiniGame, SIM_VERSION, Sandbox, StepInput,
    Vertical,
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
        parry: button(h >> 48, 11),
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

/// FNV-1a 64 of the checksums of a run, little-endian bytes, one after the other.
fn digest(sums: &[u64]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in sums.iter().flat_map(|sum| sum.to_le_bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Frozen values of the long run, for `SIM_VERSION` 14 (the same as for 5: spec 009, tasks 6 and 2 and the walls restart
/// only change the sabre duel, spec 006 task 11 only adds Last Stand, spec 007 task 11 the Parkour, version 11 the parry window of the sabre duel and of Last Stand, version 12 their arenas, version 14 only adds Hop to the replays; spec 009, task 3: the slide jump and the hang change the sandbox;
/// versions 3 and 4 kept the values of version 2): checksum of the
/// state after step 3 600, and `digest` of the 3 600 checksums, one per step. The same on Windows and Linux,
/// in debug and in release (criterion 26), with 8 players, as the CI checks.
///
/// After a change of the simulation (a rule, a value, a rounding: bump `SIM_VERSION`, ADR
/// 0002), the failure message of `long_run_with_eight_players_is_deterministic` prints the
/// new values to copy here, with the new version in the `assert_eq!` next to them.
const FROZEN_LONG_RUN: [(ArenaId, u64, u64); 2] = [
    (
        ArenaId::TestArena,
        0x3a0e_5fee_c8b4_1580,
        0x9c4d_b938_d7a6_205e,
    ),
    (
        ArenaId::TestTrack,
        0x8bf5_35da_fdcf_328d,
        0x3eb2_5580_bf07_6533,
    ),
];

// Spec 001, tests attendus, et ADR 0002 : 8 joueurs, dans l'arène et sur la piste, 3 600 pas
// d'entrées tirées à graine fixe (une minute de jeu). Deux exécutions identiques, même somme à
// chaque pas et même état ; puis sauvegarde au pas 1 800, suite de la partie, restauration et
// reprise : mêmes sommes, même état. Puis un rollback : une partie sauvegardée au pas 1 800
// joue elle-même 120 pas d'une autre branche, est écrasée par la sauvegarde (`clone_from`) et
// reprend avec les vraies entrées : mêmes sommes, même état, et la sauvegarde n'a pas bougé.
// Enfin, la somme de l'état au dernier pas et l'empreinte des 3 600 sommes sont figées, pour
// que la CI compare Windows et Linux à 8 joueurs. Les entrées passent par le format compact
// (`to_bits`, `from_bits`), comme dans un replay ou sur le réseau.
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
    let mut actual = Vec::new();
    for arena in [ArenaId::TestArena, ArenaId::TestTrack] {
        let mut a = Sandbox::new(MAX_PLAYERS, SEED, arena);
        let mut b = Sandbox::new(MAX_PLAYERS, SEED, arena);
        let first_a = replay(&mut a, &inputs, middle);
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

        // Rollback: the live game plays another branch, then the save is loaded into it.
        let mut live = Sandbox::new(MAX_PLAYERS, SEED, arena);
        replay(&mut live, &inputs, middle);
        let save = live.clone();
        let branch_sums = replay(&mut live, &other, middle + 120);
        assert_ne!(
            branch_sums,
            tail_a[..120],
            "{arena:?}: the branch must differ"
        );
        assert_eq!(save, saved, "{arena:?}: the branch moved the save");
        live.clone_from(&save);
        assert_eq!(live.step(), middle);
        assert_eq!(replay(&mut live, &inputs, LONG_STEPS), tail_a, "{arena:?}");
        assert_eq!(live, a, "{arena:?}");

        let all: Vec<u64> = first_a.iter().chain(&tail_a).copied().collect();
        assert_eq!(all.len(), LONG_STEPS as usize);
        actual.push((arena, a.checksum(), digest(&all)));
    }

    // Frozen values, the same on every platform and in every build.
    assert_eq!(
        SIM_VERSION, 14,
        "new simulation version: freeze the new values below"
    );
    let new_values: String = actual
        .iter()
        .map(|(arena, state, digest)| {
            format!("    (ArenaId::{arena:?}, 0x{state:016x}, 0x{digest:016x}),\n")
        })
        .collect();
    assert_eq!(
        actual, FROZEN_LONG_RUN,
        "the long run changed. If the simulation changed on purpose (SIM_VERSION bumped), \
         copy into FROZEN_LONG_RUN:\n{new_values}"
    );
}

/// Seeds of `long_runs_reach_every_pose`: one run of 3 600 steps per seed and per arena.
const COVERAGE_SEEDS: u64 = 5;

// Le test long n'est pas à vide : sur `COVERAGE_SEEDS` tirages de 3 600 pas à 8 joueurs
// (graines 2026 à 2030, celle du test long comprise), chaque pose possible dans l'arène est
// vue et des joueurs sortent des limites et reviennent au départ. Les compteurs sont cumulés
// sur plusieurs tirages, comme dans le test du mouvement de la crate : un changement de règle
// sans défaut ne peut pas faire tomber un compteur à 0 par le hasard d'un seul tirage.
#[test]
fn long_runs_reach_every_pose() {
    for arena in [ArenaId::TestArena, ArenaId::TestTrack] {
        let mut poses = [0_u32; 11];
        let mut respawns = 0;
        for seed in LONG_SEED..LONG_SEED + COVERAGE_SEEDS {
            let inputs = long_inputs(seed);
            let mut game = Sandbox::new(MAX_PLAYERS, SEED, arena);
            for step in &inputs {
                let before: Vec<_> = (0..MAX_PLAYERS).map(|slot| game.view(slot)).collect();
                game.advance(step);
                for (slot, was) in before.iter().enumerate() {
                    let view = game.view(slot);
                    poses[view.pose as usize] += 1;
                    respawns += u32::from(
                        view.pos == game.arena().spawn
                            && view.prev_pos == view.pos
                            && was.pos != view.pos,
                    );
                }
            }
        }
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
