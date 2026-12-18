//! Déterminisme du Duel au sabre (spec 003, critère 9), par l'interface publique seule. Les
//! sommes ne sont pas encore figées : elles bougent aux tâches 2 à 4 (spec 003, hors périmètre),
//! le test long à sommes figées arrive à la tâche 4.

use sb_sim::{
    Button, FighterView, Horizontal, MatchPhase, MiniGame, PlayerView, Pose, Sabre, StepInput,
    Vertical,
};

const STEPS: u32 = 3600;

/// Test-only draw (SplitMix64, as in `determinism.rs`).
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

/// A direction kept for a while, jump held, buttons tapped now and then: dashes, parries to
/// come, rests and every move of the kit happen.
fn draw_input(draw: &mut Draw, last: StepInput) -> StepInput {
    let mut input = last;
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
    } else {
        input.jump.pressed = draw.below(30) == 0;
    }
    input.action.pressed = draw.below(50) == 0;
    input.defense.pressed = draw.below(25) == 0;
    input
}

/// The inputs of `STEPS` steps for both players, drawn from `seed`.
fn drawn_inputs(seed: u64) -> Vec<[StepInput; 2]> {
    let mut draw = Draw(seed);
    let mut last = [StepInput::default(); 2];
    (0..STEPS)
        .map(|_| {
            for input in &mut last {
                *input = draw_input(&mut draw, *input);
            }
            last
        })
        .collect()
}

/// Plays `inputs` from the step of `game` to `last` included; checksum after each step.
fn play(game: &mut Sabre, inputs: &[[StepInput; 2]], last: u32) -> Vec<u64> {
    let mut sums = Vec::new();
    while game.step() < last {
        game.advance(&inputs[game.step() as usize]);
        sums.push(game.checksum());
    }
    sums
}

/// Everything the views show of a game, to compare two games through the public API.
fn views(game: &Sabre) -> ([PlayerView; 2], [FighterView; 2], sb_sim::MatchView) {
    (
        [game.player_view(0), game.player_view(1)],
        [game.fighter_view(0), game.fighter_view(1)],
        game.match_view(),
    )
}

// Mêmes graine et entrées : mêmes sommes à chaque pas sur 3 600 pas ; un clone pris au milieu
// reprend à l'identique ; une autre graine donne une autre somme dès le départ.
#[test]
fn same_seed_and_inputs_give_same_checksums() {
    let inputs = drawn_inputs(2026);
    let mut a = Sabre::new(2, 0x5eed_0003);
    let mut b = Sabre::new(2, 0x5eed_0003);
    let sums_a = play(&mut a, &inputs, STEPS);
    let sums_b = play(&mut b, &inputs, STEPS);
    assert_eq!(sums_a.len(), STEPS as usize);
    assert_eq!(sums_a, sums_b);
    assert_eq!(a, b);

    let mut game = Sabre::new(2, 0x5eed_0003);
    let head = play(&mut game, &inputs, STEPS / 2);
    let mut saved = game.clone();
    let tail = play(&mut game, &inputs, STEPS);
    assert_eq!(play(&mut saved, &inputs, STEPS), tail);
    assert_eq!([head, tail].concat(), sums_a);
    assert_eq!(views(&saved), views(&a));

    assert_ne!(
        Sabre::new(2, 1).checksum(),
        Sabre::new(2, 2).checksum(),
        "the seed is in the state"
    );
}

// Les entrées tirées font vraiment bouger les combattants : dashs, temps morts, combat.
#[test]
fn drawn_inputs_dash_and_rest() {
    let inputs = drawn_inputs(2026);
    let mut game = Sabre::new(2, 0x5eed_0003);
    let (mut dashes, mut rests) = (0, 0);
    for step in 1..=STEPS {
        game.advance(&inputs[step as usize - 1]);
        for slot in 0..2 {
            let p = game.player_view(slot);
            dashes += u32::from(p.pose == Pose::Dash && p.pose_since == step);
            rests += u32::from(game.fighter_view(slot).dash_rest_left > 0);
        }
    }
    assert_eq!(game.match_view().phase, MatchPhase::Fighting);
    assert!(dashes >= 20, "only {dashes} dashes");
    assert!(rests >= 100, "only {rests} steps of rest");
}
