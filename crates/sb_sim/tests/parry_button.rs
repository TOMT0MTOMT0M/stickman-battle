//! Le bouton de parade (ADR 0013, spec 005 tâche 2). Le kit (bac à sable) l'ignore : la même
//! partie, avec ou sans parade, donne les mêmes sommes de contrôle à chaque pas. Depuis la tâche 3
//! de la spec 005, le Sabre le lit : la parade change ses sommes, et deux exécutions avec la
//! parade restent identiques.

use sb_sim::{
    ArenaId, Button, FighterAction, Horizontal, MAX_PLAYERS, MiniGame, Sabre, Sandbox, StepInput,
    Vertical,
};

/// Test-only SplitMix64, fixed seed.
struct Draw(u64);

impl Draw {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u32) -> u32 {
        u32::try_from(((self.next_u64() >> 32) * u64::from(n)) >> 32).unwrap()
    }
}

/// A player who moves, jumps, attacks, dashes and parries now and then.
fn draw_input(draw: &mut Draw, last: StepInput) -> StepInput {
    let mut input = last;
    input.jump.pressed = false;
    input.action.pressed = false;
    input.defense.pressed = false;
    input.parry.pressed = false;
    if draw.below(15) == 0 {
        input.direction.horizontal =
            [Horizontal::None, Horizontal::Left, Horizontal::Right][draw.below(3) as usize];
    }
    if draw.below(30) == 0 {
        input.direction.vertical =
            [Vertical::None, Vertical::Up, Vertical::Down][draw.below(3) as usize];
    }
    if draw.below(10) == 0 {
        let down = !input.jump.held;
        input.jump = Button {
            pressed: down,
            held: down,
        };
    }
    input.action.pressed = draw.below(20) == 0;
    input.action.held = input.action.pressed;
    input.defense.pressed = draw.below(40) == 0;
    input.defense.held = input.defense.pressed;
    if draw.below(6) == 0 {
        let down = !input.parry.held;
        input.parry = Button {
            pressed: down || draw.below(3) == 0,
            held: down,
        };
    }
    input
}

/// `steps` steps of drawn inputs for `players` players, parry included.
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

/// The same inputs with the parry always released.
fn without_parry(inputs: &[Vec<StepInput>]) -> Vec<Vec<StepInput>> {
    inputs
        .iter()
        .map(|step| {
            step.iter()
                .map(|input| StepInput {
                    parry: Button::default(),
                    ..*input
                })
                .collect()
        })
        .collect()
}

/// Checksum of every step, and the final state: a field left out of the checksum is compared too.
fn run<G: MiniGame>(mut game: G, inputs: &[Vec<StepInput>]) -> (Vec<u64>, G) {
    let sums = inputs
        .iter()
        .map(|step| {
            game.advance(step);
            game.checksum()
        })
        .collect();
    (sums, game)
}

fn parries(inputs: &[Vec<StepInput>]) -> usize {
    inputs.iter().flatten().filter(|i| i.parry.pressed).count()
}

#[test]
fn the_sandbox_ignores_the_parry() {
    for arena in [ArenaId::TestArena, ArenaId::TestTrack] {
        let inputs = drawn_inputs(0x5eed_0013, MAX_PLAYERS, 1800);
        assert!(parries(&inputs) > 500, "the drawn inputs parry");
        let new = || Sandbox::new(MAX_PLAYERS, 0x5eed_0013, arena);
        let with = run(new(), &inputs);
        assert_eq!(
            with,
            run(new(), &inputs),
            "{arena:?}: same seed, same inputs"
        );
        assert_eq!(with, run(new(), &without_parry(&inputs)), "{arena:?}");
    }
}

// Spec 005, tâche 3 : le Sabre lit la parade. Mêmes graine et entrées, parade comprise : mêmes
// sommes ; sans la parade, les sommes changent, et des parades se sont ouvertes.
#[test]
fn the_sabre_reads_the_parry() {
    for seed in [0x5eed_0013, 0x5eed_0014, 0x5eed_0015] {
        let inputs = drawn_inputs(seed, 2, 3600);
        assert!(parries(&inputs) > 200, "the drawn inputs parry");
        let with = run(Sabre::new(2, seed), &inputs);
        assert_eq!(
            with,
            run(Sabre::new(2, seed), &inputs),
            "same seed, same inputs"
        );
        assert_ne!(with.0, run(Sabre::new(2, seed), &without_parry(&inputs)).0);
        let mut game = Sabre::new(2, seed);
        let mut opened = 0;
        for step in &inputs {
            game.advance(step);
            opened += (0..2)
                .filter(|&slot| {
                    let v = game.fighter_view(slot);
                    v.action == FighterAction::Parry && v.action_since == game.step()
                })
                .count();
        }
        assert!(opened > 20, "only {opened} parries opened");
    }
}
