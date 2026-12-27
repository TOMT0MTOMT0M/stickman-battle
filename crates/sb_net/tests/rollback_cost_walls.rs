//! Coût d'un rollback de 8 images au Sabre pendant que les murs se ferment (spec 016, critère 17),
//! sur le modèle de `rollback_cost.rs` : un chargement, 9 pas, avec une sauvegarde avant chacun sauf
//! le premier. `rollback_cost_arenas.rs` mesure le combat, murs immobiles. Médiane sur 1 000
//! répétitions, sous 2 ms en release ; en debug, le test mesure sans limite.
//!
//! État mesuré, sur chaque arène : les murs avancent à chacun des 9 pas, le mur de gauche pousse J1 à
//! chacun d'eux (sur Les Corniches, debout sur sa corniche), et J2, au milieu, tient une attaque.
//!
//! Seul ce test est dans ce fichier, pour qu'aucun autre ne tourne pendant la mesure.

mod common;

use std::time::Instant;

use common::{advance, load, save};
use ggrs::{Frame, GameStateCell};
use sb_net::{MAX_PREDICTION, Request, apply_requests};
use sb_sim::{
    Button, FighterAction, Horizontal, MatchPhase, MiniGame, Sabre, SabreArenaId, StepInput,
};

const GAME_SEED: u64 = 0x5eed_0165;
const REPETITIONS: usize = 1000;
const MAX_MEDIAN_NANOS: u128 = 2_000_000;
const PX: i32 = 256;
const LEDGE: i32 = 440 * PX;
/// Advance of the walls at the first replayed step, about a sixth of their way: J1 still has its
/// ledge under it.
const ADVANCE: u16 = 100;
const MAX_STEPS: u32 = 4_000;

fn frame(step: u32) -> Frame {
    Frame::try_from(step).unwrap()
}

/// J1 on its ledge if there is one, then running into the wall; J2 still.
fn wait_for_the_walls(game: &Sabre, arena: SabreArenaId) -> Vec<StepInput> {
    let p = game.player_view(0);
    let mut input = StepInput::default();
    let up = arena == SabreArenaId::Flat || p.pos.y <= LEDGE;
    if up {
        input.direction.horizontal = Horizontal::Left;
    } else {
        let gap = 270 * PX - p.pos.x;
        if gap.abs() > 20 * PX {
            input.direction.horizontal = if gap > 0 {
                Horizontal::Right
            } else {
                Horizontal::Left
            };
        }
        input.jump = Button {
            pressed: gap.abs() <= 20 * PX && p.vel.y == 0 && game.step().is_multiple_of(8),
            held: true,
        };
    }
    vec![input, StepInput::default()]
}

/// The inputs of the 9 replayed steps: J1 still, J2 strikes at the first one.
fn replayed_inputs() -> Vec<Vec<StepInput>> {
    (0..=MAX_PREDICTION)
        .map(|step| {
            let action = Button {
                pressed: step == 0,
                held: true,
            };
            let second = StepInput {
                action,
                ..StepInput::default()
            };
            vec![StepInput::default(), second]
        })
        .collect()
}

/// The game at the start of the rollback, checked over the 9 steps it replays.
fn warm(arena: SabreArenaId, inputs: &[Vec<StepInput>]) -> Sabre {
    let mut game = Sabre::in_arena(Sabre::PLAYERS, GAME_SEED, arena);
    while game.walls_view().advance_steps < ADVANCE {
        assert!(game.step() < MAX_STEPS, "{arena:?}: the walls never move");
        let step = wait_for_the_walls(&game, arena);
        game.advance(&step);
    }
    let mut played = game.clone();
    for (index, step) in inputs.iter().enumerate() {
        played.advance(step);
        let (walls, p) = (played.walls_view(), played.player_view(0));
        let advanced = ADVANCE + u16::try_from(index + 1).unwrap();
        assert_eq!(walls.advance_steps, advanced, "{arena:?}: walls in motion");
        assert_eq!(p.pos.x - 14 * PX, walls.left, "{arena:?}: J1 is pushed");
        assert_eq!(p.pos.y == LEDGE, arena == SabreArenaId::Ledges, "{p:?}");
        assert_eq!(played.match_view().phase, MatchPhase::Fighting);
        assert_ne!(played.fighter_view(1).action, FighterAction::Neutral);
    }
    game
}

/// Median of a rollback, in nanoseconds, with its 10th and 90th percentiles.
fn measure(warm: &Sabre, inputs: &[Vec<StepInput>]) -> [u128; 3] {
    let mut reference = warm.clone();
    for step in inputs {
        reference.advance(step);
    }
    let from = warm.step();
    let mut game = warm.clone();
    let cells: Vec<GameStateCell<Sabre>> =
        inputs.iter().map(|_| GameStateCell::default()).collect();
    let first = vec![save(&cells[0], frame(from))];
    apply_requests(&mut game, Sabre::PLAYERS, first).unwrap();

    let mut durations: Vec<u128> = (0..REPETITIONS)
        .map(|_| {
            let mut requests: Vec<Request<Sabre>> = vec![load(&cells[0], frame(from))];
            for (index, (cell, step)) in (0u32..).zip(cells.iter().zip(inputs)) {
                if index > 0 {
                    requests.push(save(cell, frame(from + index)));
                }
                requests.push(advance(step));
            }
            assert_eq!(requests.len(), 1 + MAX_PREDICTION + MAX_PREDICTION + 1);
            let start = Instant::now();
            apply_requests(&mut game, Sabre::PLAYERS, requests).unwrap();
            start.elapsed().as_nanos()
        })
        .collect();
    assert_eq!(game, reference, "the rollback replays the game");
    durations.sort_unstable();
    [1, 5, 9].map(|tenths| durations[REPETITIONS * tenths / 10])
}

#[test]
fn a_rollback_of_8_frames_with_the_walls_moving_costs_less_than_2_ms() {
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let inputs = replayed_inputs();
    for arena in SabreArenaId::ALL {
        let [low, median, high] = measure(&warm(arena, &inputs), &inputs);
        println!(
            "rollback-cost: Sabre {arena:?}, walls moving, {profile}, median of {REPETITIONS}: \
             rollback (1 load, 8 saves, 9 steps) {median} ns (10th to 90th percentile {low} to \
             {high} ns)"
        );
        if !cfg!(debug_assertions) {
            assert!(median < MAX_MEDIAN_NANOS, "{arena:?}: median {median} ns");
        }
    }
}
