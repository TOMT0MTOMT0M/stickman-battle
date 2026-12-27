//! Le Toit suspendu entre 3 et 5 sessions, une manche entière : trois joueurs vivent sur le toit
//! jusqu'à ce qu'il disparaisse sous eux (pas 3 000), les autres courent et sautent dessous, puis
//! tout le monde se bat. Bords exigés : le premier rétrécissement (pas 600) et la disparition.

use std::any::Any;
use std::time::Duration;

use super::common::Draw;
use super::common::duel::Flags;
use super::common::group::Group;
use super::common::sync::{delayed, straight_sums};
use super::{
    HOLD, PRESS, PX, Runner, Turn, add, assert_every_move, assert_sync, corrections, go, places,
    toward, truth_of, turn, wrong_moves,
};
use sb_net::transport::memory::LinkSettings;
use sb_net::{INPUT_DELAY, MAX_PREDICTION};
use sb_replay::GameSetup;
use sb_sim::{Horizontal, LastStand, LastStandArenaId, MiniGame, StepInput, Vertical};

const ARENA: LastStandArenaId = LastStandArenaId::HangingRoof;
const GAME_SEED: u64 = 0x5eed_0163;
const PILOT_SEED: u64 = 163;
const MESH_SEED: u64 = 0x0016_0019;
const MAX_STEPS: usize = 12_000;
const AFTER_OVER: usize = 60;
const DEADLINE: Duration = Duration::from_secs(600);
const SYNC_TOURS: usize = 400;

const FLOOR: i32 = 560 * PX;
const ROOF: i32 = 380 * PX;
const MIDDLE: i32 = 838 * PX;
/// Players who live on the roof, slots 0 to 2.
const ON_THE_ROOF: usize = 3;
/// The steps at which the roof shrinks, then the one at which it is gone.
const STAGES: [u32; 5] = [600, 1200, 1800, 2400, 3000];
/// The edges before which everyone turns or jumps.
const EDGES: [u32; 2] = [600, 3000];
const GONE: u32 = 3000;
/// The roof players stop jumping, to be on it at the edge.
const CALM: u32 = 200;
const BRAWL_FROM: u32 = 3060;

fn new_game(players: usize) -> LastStand {
    LastStand::in_arena(players, GAME_SEED, ARENA)
}

fn probe(game: &dyn Any) -> Flags {
    let game: &LastStand = game.downcast_ref().expect("a Last Stand");
    places((0..game.player_count()).map(|slot| game.player_view(slot)))
}

/// Onto the roof, then back and forth on it.
fn roof_player(game: &LastStand, slot: usize, runner: &mut Runner, draw: &mut Draw) -> StepInput {
    let p = game.player_view(slot);
    let (x, y) = (p.pos.x, p.pos.y);
    let Some(roof) = game.upper_floor_view(0) else {
        return runner.run(draw, x, [MIDDLE - 80 * PX, MIDDLE + 80 * PX], 0);
    };
    let grounded = p.vel.y == 0 && (y == FLOOR || y == ROOF);
    let step = game.step();
    if y <= ROOF {
        // On it, or above it in a jump.
        let near_an_edge = EDGES.iter().any(|&e| step < e && step + CALM > e);
        let half = (roof.right - roof.left) / 2 - 50 * PX;
        return if near_an_edge || half < 20 * PX {
            // Slots 0 and 1 will run across the middle (`turn`): each starts on its side of it.
            let start = MIDDLE + [-5, 5, 0][slot] * PX;
            go(toward(x, start, 4 * PX))
        } else {
            runner.run(draw, x, [MIDDLE - half, MIDDLE + half], 60)
        };
    }
    let takeoff = if x < MIDDLE {
        roof.left - 55 * PX
    } else {
        roof.right + 55 * PX
    };
    if grounded {
        let mut input = go(toward(x, takeoff, 15 * PX));
        // The pilot sees its own press two steps late: one press every 7 steps.
        if (x - takeoff).abs() <= 30 * PX {
            input.jump = [PRESS, HOLD][usize::from(!step.is_multiple_of(7))];
        }
        return input;
    }
    // On the way up beside the roof: away from its underside.
    let mut input = go(toward(x, takeoff, 15 * PX));
    input.jump = HOLD;
    input
}

/// The final fight: everyone walks to the nearest one, stays off the edges and strikes.
fn brawler(game: &LastStand, slot: usize, draw: &mut Draw) -> StepInput {
    let platform = game.platform_view();
    let x = game.player_view(slot).pos.x;
    let nearest = (0..game.player_count())
        .filter(|&s| s != slot && game.contender_view(s).eliminated_at == 0)
        .map(|s| game.player_view(s).pos.x - x)
        .min_by_key(|gap| gap.abs())
        .unwrap_or(0);
    let mut input = go(if x < platform.left + 60 * PX {
        Horizontal::Right
    } else if x > platform.right - 60 * PX || nearest < 0 {
        Horizontal::Left
    } else {
        Horizontal::Right
    });
    if nearest.abs() < 80 * PX && draw.below(20) == 0 {
        input.action = PRESS;
    }
    if draw.below(90) == 0 {
        input.jump = PRESS;
    } else if draw.below(3) == 0 {
        // An input that changes often: rollbacks go on until the last step of the round.
        input.jump = HOLD;
    }
    input
}

/// The inputs of a whole round, `inputs[i][slot]`, and the step at which it is over.
fn pilot(players: usize) -> (Vec<Vec<StepInput>>, usize) {
    let mut draw = Draw(PILOT_SEED);
    let mut game = new_game(players);
    let mut runners = vec![Runner::default(); players];
    let mut inputs: Vec<Vec<StepInput>> = Vec::new();
    let mut over_at = None;
    while over_at.is_none_or(|over| inputs.len() < over + AFTER_OVER + MAX_PREDICTION + 1) {
        assert!(inputs.len() < MAX_STEPS, "the round is not over");
        // The step that will receive the inputs drawn here.
        let step = game.step() + 1 + INPUT_DELAY as u32;
        // At the three other stages, "up" pressed one step in two: it moves no one, but the others
        // cannot guess it, so a rollback crosses the stage whatever the timing.
        let up = step.is_multiple_of(2)
            && STAGES
                .iter()
                .any(|&stage| !EDGES.contains(&stage) && step.abs_diff(stage) <= 8);
        let step_inputs = runners
            .iter_mut()
            .enumerate()
            .map(|(slot, runner)| {
                let turned = EDGES.iter().find_map(|&edge| {
                    let kind = [Turn::Left, Turn::Right, Turn::Jump][slot % 3];
                    turn(kind, edge as i32 - step as i32)
                });
                let mut input = if let Some(input) = turned {
                    input
                } else if game.step() >= BRAWL_FROM {
                    brawler(&game, slot, &mut draw)
                } else if slot < ON_THE_ROOF {
                    roof_player(&game, slot, runner, &mut draw)
                } else {
                    let x = game.player_view(slot).pos.x;
                    runner.run(&mut draw, x, [MIDDLE - 110 * PX, MIDDLE + 110 * PX], 40)
                };
                if up {
                    input.direction.vertical = Vertical::Up;
                }
                input
            })
            .collect();
        inputs.push(step_inputs);
        let received = inputs.len().checked_sub(INPUT_DELAY + 1).map_or_else(
            || vec![StepInput::default(); players],
            |i| inputs[i].clone(),
        );
        game.advance(&received);
        if over_at.is_none() && game.round_view().over_at != 0 {
            over_at = Some(game.step() as usize);
        }
    }
    (inputs, over_at.unwrap())
}

/// The steps at which the arena or the round changes: the stages of the roof, each elimination, the
/// end. Checks that the round is the one wanted: three players on the roof when it shrinks for the
/// first time and when it vanishes, one of them in a jump, then back on the platform.
fn turning_points(players: usize, received: &[Vec<StepInput>]) -> Vec<u32> {
    let mut game = new_game(players);
    let mut points = STAGES.to_vec();
    let mut landed = 0;
    for inputs in received {
        let before: Vec<_> = (0..players).map(|s| game.player_view(s)).collect();
        let roof = game.upper_floor_view(0);
        let over = game.round_view().over_at;
        game.advance(inputs);
        let step = game.step();
        if EDGES.contains(&step) {
            let roof = roof.expect("the roof is still there before an edge");
            let above = |v: &&sb_sim::PlayerView| {
                v.pos.y <= ROOF && v.pos.x + 14 * PX > roof.left && v.pos.x - 14 * PX < roof.right
            };
            let on: Vec<_> = before[..ON_THE_ROOF].iter().filter(above).collect();
            assert_eq!(on.len(), ON_THE_ROOF, "step {step}: {before:?}");
            let standing = on.iter().filter(|v| v.pos.y == ROOF).count();
            assert_eq!(standing, ON_THE_ROOF - 1, "step {step}: one jumps");
            assert_eq!(game.upper_floor_view(0).is_none(), step == GONE);
        }
        if (GONE..BRAWL_FROM).contains(&step) {
            landed += (0..ON_THE_ROOF)
                .filter(|&s| before[s].pos.y < FLOOR && game.player_view(s).pos.y == FLOOR)
                .count();
        }
        for slot in 0..players {
            if game.contender_view(slot).eliminated_at == step {
                points.push(step);
            }
        }
        if over == 0 && game.round_view().over_at != 0 {
            points.push(step);
        }
    }
    assert!(landed >= ON_THE_ROOF, "{landed} players landed");
    assert!(
        points.len() >= STAGES.len() + players,
        "{} eliminations and the end: {points:?}",
        players - 1
    );
    points
}

fn a_whole_round(players: usize, meshes: u64) {
    let name = format!("Hanging roof, {players} players");
    let (inputs, over_at) = pilot(players);
    let checked = over_at + AFTER_OVER;
    let target = checked + MAX_PREDICTION;
    let expected = delayed(&inputs, INPUT_DELAY);
    let mut end = new_game(players);
    let sums = straight_sums(&mut end, &expected);
    assert_eq!(end.ranking().len(), players);
    let truth = truth_of(new_game(players), &expected, probe);
    let points = turning_points(players, &expected[..checked]);
    println!("{name}: over at {over_at}, turning points {points:?}");

    assert_sync(
        &new_game(players),
        &inputs[..checked],
        &points,
        probe,
        &name,
    );

    let link = LinkSettings {
        delay_tours: 5,
        jitter_tours: 2,
        loss_percent: 5,
    };
    let mut across = vec![0; points.len()];
    let mut moves = [[0; 3]; EDGES.len()];
    for mesh in 0..meshes {
        let context = format!("{name}, mesh {mesh}");
        let quiet = LinkSettings {
            loss_percent: 0,
            ..link
        };
        let mut group = Group::new(
            new_game(players),
            players,
            inputs.clone(),
            quiet,
            MESH_SEED + mesh,
        );
        for side in &group.sides {
            side.log.borrow_mut().probe = Some(probe);
        }
        group.synchronize(SYNC_TOURS);
        group.mesh.set_defaults(link).unwrap();
        group.play_until(target as u32, DEADLINE);
        group.assert_confirmed(
            GameSetup::LastStand { arena: ARENA },
            GAME_SEED,
            (&expected, &sums),
            checked,
            &context,
        );
        assert!(group.link_totals().lost > 0, "{context}: no message lost");
        for (slot, side) in group.sides.iter().enumerate() {
            assert!(side.stats.rollbacks > 0, "{context}: side {slot}");
            assert_eq!(side.session.game().game.ranking(), end.ranking());
            println!("{context}, side {slot}: {:?}", side.stats);
            let log = side.log.borrow();
            for (total, &point) in across.iter_mut().zip(&points) {
                *total += corrections(&log, point).len();
            }
            for (total, edge) in moves.iter_mut().zip(EDGES) {
                add(total, wrong_moves(&log, &truth, edge, players, false));
            }
        }
    }
    println!("{name}: rollbacks across {points:?}: {across:?}");
    for (point, across) in points.iter().zip(across) {
        assert!(across > 0, "{name}: nothing across step {point}");
    }
    for (edge, moves) in EDGES.iter().zip(moves) {
        assert_every_move(moves, &format!("{name}, step {edge}"));
    }
}

#[test]
fn three_sessions_play_a_whole_round_under_the_hanging_roof() {
    // 6 ways between machines against 20 at 5 players: more rounds, not to leave it to luck.
    a_whole_round(3, 6);
}

#[test]
fn five_sessions_play_a_whole_round_under_the_hanging_roof() {
    a_whole_round(5, 3);
}
