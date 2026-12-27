//! Les Corniches entre deux sessions : la fermeture des murs, joueurs contre eux, et deux
//! redémarrages de manche avec les murs à mi-course.

use std::any::Any;
use std::time::Duration;

use super::common::Draw;
use super::common::duel::{Behaviour, Duel, Flags};
use super::common::sync::{delayed, straight_sums};
use super::{
    HOLD, PRESS, PX, Runner, Turn, add, assert_every_move, assert_sync, corrections, go, places,
    toward, truth_of, turn, wrong_moves,
};
use sb_net::transport::memory::LinkSettings;
use sb_net::{INPUT_DELAY, MAX_PREDICTION};
use sb_replay::GameSetup;
use sb_sim::{MatchPhase, MiniGame, Sabre, SabreArenaId, StepInput};

const ARENA: SabreArenaId = SabreArenaId::Ledges;
const GAME_SEED: u64 = 0x5eed_0164;
const PILOT_SEED: u64 = 164;
const LINK_SEED: u64 = 0x0016_0020;
/// Games played by two sessions for each test, each with other losses.
const LINKS: u64 = 12;
const PLAYERS: usize = Sabre::PLAYERS;
const MAX_STEPS: usize = 8_000;
const DEADLINE: Duration = Duration::from_secs(300);
const SYNC_TOURS: usize = 200;

const LEDGE: i32 = 440 * PX;
/// Inner end of the left ledge.
const LEDGE_END: i32 = 216 * PX;
/// Half the body.
const HALF: i32 = 14 * PX;
/// Advance of the walls when they are closed, in steps.
const WALLS_CLOSED: u16 = 600;
/// Advance of the walls that counts as halfway.
const HALFWAY: std::ops::RangeInclusive<Flags> = 100..=500;

/// Bits of a pass of the Sabre, above the places of the two players.
const WALLS: usize = 60;
const ROUND: usize = 70;
const PUSHED: usize = 80;

fn new_game() -> Sabre {
    Sabre::in_arena(PLAYERS, GAME_SEED, ARENA)
}

/// The places, the advance of the walls, the round, and who a moving wall touches.
fn probe(game: &dyn Any) -> Flags {
    let game: &Sabre = game.downcast_ref().expect("a Sabre");
    let walls = game.walls_view();
    let mut flags = places((0..PLAYERS).map(|slot| game.player_view(slot)));
    flags |= Flags::from(walls.advance_steps) << WALLS;
    flags |= Flags::from(game.match_view().round) << ROUND;
    for slot in 0..PLAYERS {
        let x = game.player_view(slot).pos.x;
        let against = x - HALF == walls.left || x + HALF == walls.right;
        let moving = walls.left != walls.prev_left;
        flags |= Flags::from(against && moving) << (PUSHED + slot);
    }
    flags
}

fn walls(flags: Flags) -> Flags {
    (flags >> WALLS) & 0x3ff
}

fn round(flags: Flags) -> Flags {
    (flags >> ROUND) & 0xff
}

fn pushed(flags: Flags, slot: usize) -> bool {
    flags & (1 << (PUSHED + slot)) != 0
}

/// `x` as J1 would see it: J2 plays the mirror image, on its own side.
fn mirrored(slot: usize, x: i32) -> i32 {
    if slot == 0 { x } else { 1312 * PX - x }
}

/// `input`, written for J1, for `slot`.
fn mirror(slot: usize, mut input: StepInput) -> StepInput {
    use sb_sim::Horizontal::{Left, None, Right};
    if slot == 1 {
        input.direction.horizontal = match input.direction.horizontal {
            Left => Right,
            None => None,
            Right => Left,
        };
    }
    input
}

/// Onto its ledge, then back and forth against its wall, which swallows the ledge; then the same on
/// the floor.
fn beside_the_wall(game: &Sabre, slot: usize, runner: &mut Runner, draw: &mut Draw) -> StepInput {
    let p = game.player_view(slot);
    let wall = game.walls_view().left;
    let (x, y) = (mirrored(slot, p.pos.x), p.pos.y);
    let input = if wall > 16 * PX || y == LEDGE {
        // On its feet before an edge: a jump there must be the one of `turned`.
        let step = game.step();
        let near_an_edge = [FIRST_MOVE, SWALLOWED, LAST_MOVE]
            .iter()
            .any(|&edge| step < edge && step + 60 > edge);
        let odds = if near_an_edge { 0 } else { 90 };
        runner.run(draw, x, [wall, (wall + 90 * PX).min(500 * PX)], odds)
    } else if p.vel.y == 0 {
        // The pilot sees its own press two steps late: one press every 7 steps.
        let takeoff = LEDGE_END + 60 * PX;
        let mut input = go(toward(x, takeoff, 15 * PX));
        if (x - takeoff).abs() <= 30 * PX {
            input.jump = [PRESS, HOLD][usize::from(!game.step().is_multiple_of(7))];
        }
        input
    } else {
        let mut input = StepInput::default();
        if y < LEDGE - 4 * PX {
            input = go(toward(x, LEDGE_END / 2, 15 * PX));
        }
        input.jump = HOLD;
        input
    };
    mirror(slot, input)
}

/// Before an edge: J1 turns left, J2 turns right in a jump.
fn turned(slot: usize, before: i32) -> Option<StepInput> {
    turn([Turn::Left, Turn::RightJump][slot], before)
}

/// Plays the inputs of `next`, with the input delay of the sessions, until it gives none.
fn pilot(mut next: impl FnMut(&Sabre, &mut Draw) -> Option<Vec<StepInput>>) -> Vec<Vec<StepInput>> {
    let mut draw = Draw(PILOT_SEED);
    let mut game = new_game();
    let mut inputs: Vec<Vec<StepInput>> = Vec::new();
    while let Some(step_inputs) = next(&game, &mut draw) {
        assert!(inputs.len() < MAX_STEPS, "the pilot never ends");
        inputs.push(step_inputs);
        let received = inputs.len().checked_sub(INPUT_DELAY + 1).map_or_else(
            || vec![StepInput::default(); PLAYERS],
            |i| inputs[i].clone(),
        );
        game.advance(&received);
    }
    inputs
}

/// Plays `inputs` between two sessions, `LINKS` times, checks each game against the one played
/// straight through, and gives each log to `read`.
fn two_sessions(
    inputs: &[Vec<StepInput>],
    name: &str,
    mut read: impl FnMut(&super::common::duel::StepLog),
) {
    let checked = inputs.len() - MAX_PREDICTION - 1;
    let expected = delayed(inputs, INPUT_DELAY);
    let sums = straight_sums(&mut new_game(), &expected);
    let quiet = LinkSettings {
        delay_tours: 5,
        jitter_tours: 2,
        loss_percent: 0,
    };
    for seed in 0..LINKS {
        let context = format!("{name}, link {seed}");
        let mut duel = Duel::new(new_game(), inputs.to_vec(), quiet, LINK_SEED + seed);
        for side in &duel.sides {
            side.log.borrow_mut().probe = Some(probe);
        }
        duel.synchronize(SYNC_TOURS);
        duel.link.set_settings(LinkSettings {
            loss_percent: 5,
            ..quiet
        });
        let target = (checked + MAX_PREDICTION) as u32;
        duel.play_until(target, DEADLINE, |_| [Behaviour::Play; 2]);
        duel.assert_confirmed_steps(&expected[..checked], &sums[..checked], &context);
        duel.assert_confirmed_replays(
            GameSetup::Sabre { arena: ARENA },
            GAME_SEED,
            (&expected, &sums),
            checked,
            true,
            &context,
        );
        assert!(duel.link.stats().lost > 0, "{context}: no message lost");
        for (slot, side) in duel.sides.iter().enumerate() {
            assert!(side.stats.rollbacks > 0, "{context}: side {slot}");
            println!("{context}, side {slot}: {:?}", side.stats);
            read(&side.log.borrow());
        }
    }
}

/// First step at which the truth is `wanted`.
fn first(truth: &[Flags], wanted: impl Fn(Flags) -> bool) -> u32 {
    let index = truth.iter().position(|&flags| wanted(flags));
    u32::try_from(index.expect("it happens") + 1).unwrap()
}

/// Steps at which nobody was ever touched: the walls start after 24 neutral steps and 1 800 of
/// fight, then move for 600 steps. The left ledge is swallowed 273 steps later (200 px of 440).
const FIRST_MOVE: u32 = 1825;
const SWALLOWED: u32 = FIRST_MOVE + 272;
const LAST_MOVE: u32 = FIRST_MOVE + 599;

#[test]
fn wrong_places_are_put_right_while_the_walls_close_on_the_ledges() {
    let name = "Ledges, walls closing";
    let edges = [FIRST_MOVE, SWALLOWED, LAST_MOVE];
    let mut runners = [Runner::default(); PLAYERS];
    let inputs = pilot(|game, draw| {
        let step = game.step() + 1 + INPUT_DELAY as u32;
        let inputs = (0..PLAYERS).map(|slot| {
            edges
                .iter()
                .find_map(|&edge| turned(slot, edge as i32 - step as i32))
                .unwrap_or_else(|| beside_the_wall(game, slot, &mut runners[slot], draw))
        });
        (step < LAST_MOVE + 80).then(|| inputs.collect())
    });
    let truth = truth_of(new_game(), &delayed(&inputs, INPUT_DELAY), probe);
    assert_eq!(first(&truth, |f| walls(f) == 1), FIRST_MOVE);
    assert_eq!(
        first(&truth, |f| walls(f) == Flags::from(WALLS_CLOSED)),
        LAST_MOVE
    );
    let on_a_ledge = |flags: Flags| {
        let y = Flags::from((LEDGE / PX - super::ORIGIN).unsigned_abs());
        // On it, or above it in a jump: `beside_the_wall` never goes past its end.
        (0..PLAYERS).all(|slot| super::place(flags, slot).1 <= y)
    };
    let before = truth[FIRST_MOVE as usize - 2];
    assert!(on_a_ledge(before), "both wait on their ledge");

    assert_sync(&new_game(), &inputs, &edges, probe, name);

    let mut moves = [[0; 3]; 3];
    // Pushes that the shown state had wrong, missing or made up, and that a rollback put right.
    let mut pushes = [0; 2];
    let mut everywhere = [0; 3];
    two_sessions(&inputs, name, |log| {
        for (total, edge) in moves.iter_mut().zip(edges) {
            add(total, wrong_moves(log, &truth, edge, PLAYERS, false));
        }
        for step in (FIRST_MOVE..=LAST_MOVE).step_by(10) {
            add(
                &mut everywhere,
                wrong_moves(log, &truth, step, PLAYERS, false),
            );
            let real = truth[step as usize - 1];
            for correction in corrections(log, step) {
                for slot in 0..PLAYERS {
                    let shown = pushed(correction.shown[1], slot);
                    if shown != pushed(real, slot)
                        && pushed(correction.replayed[1], slot) == pushed(real, slot)
                    {
                        pushes[usize::from(shown)] += 1;
                    }
                }
            }
        }
    });
    for (edge, moves) in edges.iter().zip(moves) {
        assert_every_move(moves, &format!("{name}, step {edge}"));
    }
    assert_every_move(everywhere, &format!("{name}, one step in 10"));
    println!("{name}: pushes by a wall missed and made up, then put right: {pushes:?}");
    assert!(pushes.iter().all(|&count| count > 0), "{name}: {pushes:?}");
}

/// Where the pilot of the two restarts is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Nobody attacks.
    Calm,
    /// J1 goes to J2 and strikes until this many touches.
    Strike(u8),
}

/// Round 1: one touch before the walls move, then nobody attacks. The walls start again 600 steps
/// later and are halfway, moving, when the clock ends the round, won by J1. Round 2: nobody attacks
/// until the walls are at a third, then J1 wins it with three touches: the walls, stopped by the
/// first one, are still there at the end.
fn two_restarts() -> Vec<Vec<StepInput>> {
    let mut runners = [Runner::default(); PLAYERS];
    let mut phase = Phase::Calm;
    let mut after = 0;
    pilot(move |game, draw| {
        let view = game.match_view();
        let advance = game.walls_view().advance_steps;
        let touches = 3 - game.fighter_view(1).touches_left;
        phase = match (view.round, phase) {
            (1, Phase::Calm) if touches == 0 && view.round_steps_left < 1050 => Phase::Strike(1),
            (2, Phase::Calm) if advance >= 200 => Phase::Strike(3),
            (_, Phase::Strike(wanted)) if touches >= wanted => Phase::Calm,
            (3, _) => {
                after += 1;
                Phase::Calm
            }
            (_, same) => same,
        };
        if after > 80 {
            return None;
        }
        let clock = i32::from(view.round_steps_left) - INPUT_DELAY as i32;
        let x = [0, 1].map(|slot| game.player_view(slot).pos.x);
        let inputs = (0..PLAYERS).map(|slot| {
            // The clock is read after a step of fight: `clock` steps later, it ends the round.
            if view.round == 1
                && view.phase == MatchPhase::Fighting
                && let Some(input) = turned(slot, clock)
            {
                return input;
            }
            if slot == 0 && phase != Phase::Calm {
                let mut input = go(toward(x[0], x[1], 0));
                if (x[1] - x[0]).abs() < 90 * PX {
                    input.action.pressed = game.step().is_multiple_of(30);
                }
                return input;
            }
            let zone = [[420 * PX, 500 * PX], [820 * PX, 900 * PX]][slot];
            let odds = if phase == Phase::Calm { 90 } else { 0 };
            runners[slot].run(draw, x[slot], zone, odds)
        });
        Some(inputs.collect())
    })
}

#[test]
fn a_rollback_crosses_the_restart_of_a_round_with_the_walls_halfway() {
    let name = "Ledges, restarts";
    let inputs = two_restarts();
    let truth = truth_of(new_game(), &delayed(&inputs, INPUT_DELAY), probe);
    let restarts = [2, 3].map(|wanted| first(&truth, |flags| round(flags) == wanted));
    let before = |step: u32| [truth[step as usize - 3], truth[step as usize - 2]];
    for restart in restarts {
        let [_, last] = before(restart);
        assert!(HALFWAY.contains(&walls(last)), "{name}: {}", walls(last));
        assert_eq!(walls(truth[restart as usize - 1]), 0, "{name}");
    }
    let [one, two] = before(restarts[0]).map(walls);
    assert_eq!(two, one + 1, "{name}: the walls move until the clock ends");
    println!(
        "{name}: at steps {restarts:?}, walls at {:?} of {WALLS_CLOSED}",
        restarts.map(|restart| walls(before(restart)[1]))
    );

    assert_sync(&new_game(), &inputs, &restarts, probe, name);

    let mut across = [0; 2];
    let mut moves = [0; 3];
    two_sessions(&inputs, name, |log| {
        for (total, restart) in across.iter_mut().zip(restarts) {
            // The loaded state has the walls halfway; the replay brings them back to their starts.
            *total += corrections(log, restart)
                .iter()
                .filter(|c| HALFWAY.contains(&walls(c.replayed[0])) && walls(c.replayed[1]) == 0)
                .count();
        }
        add(
            &mut moves,
            wrong_moves(log, &truth, restarts[0], PLAYERS, true),
        );
    });
    println!("{name}: rollbacks across each restart: {across:?}");
    assert!(across.iter().all(|&count| count > 0), "{name}: {across:?}");
    assert_every_move(moves, &format!("{name}, step {}", restarts[0]));
}
