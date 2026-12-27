//! Les Corniches, l'arène à étages du Sabre, sous GGRS (spec 016, critère 17).
//!
//! Un match entier, joué par un pilote qui lit une partie jouée d'une traite recevant les entrées
//! avec le délai de la session :
//!
//! 1. chaque joueur monte sur sa corniche, puis sur la poutre, se suspend dessous, et revient
//!    sur sa corniche, sans jamais attaquer : les murs partent après 1 800 pas sans touche ;
//! 2. les murs se ferment jusqu'au bout. J1 est poussé de sa corniche debout ; J2 est poussé en
//!    glissade (Bas tenu), redescend, se suspend sous sa corniche et y est poussé encore ;
//! 3. ils se battent jusqu'à une manche neuve, puis jusqu'à une touche, attendent que les murs
//!    repartent (600 pas après la touche), et finissent le match.
//!
//! Le match passe sous une `SyncTestSession` (retours en arrière de 2 et de 7 images), puis entre
//! deux `DuelSession` en mémoire (retard, gigue, 5 % de perte). Les événements sont lus dans la
//! partie confirmée et comptés, et des rollbacks doivent rejouer des pas qui les contiennent.
//! Pendant les attentes, le pilote fait basculer « Haut », sans effet sur un stickman immobile :
//! les prédictions se trompent, et les rollbacks traversent aussi la fermeture des murs.

mod common;

use std::time::Duration;

use common::Draw;
use common::duel::{Behaviour, Duel, Logged, StepLog};
use common::sync::{SyncSettings, assert_not_idle, delayed, run_sync_test, straight_sums};
use sb_net::transport::memory::LinkSettings;
use sb_net::{INPUT_DELAY, MAX_PREDICTION};
use sb_replay::GameSetup;
use sb_sim::{
    Button, FighterAction, Horizontal, MatchPhase, MiniGame, Pose, Sabre, SabreArenaId, StepInput,
    Vertical,
};

const ARENA: SabreArenaId = SabreArenaId::Ledges;
const GAME_SEED: u64 = 0x5eed_0160;
const PILOT_SEED: u64 = 16;
const LINK_SEED: u64 = 0x0016_0017;
const PLAYERS: usize = Sabre::PLAYERS;
const MAX_STEPS: usize = 20_000;
const AFTER_OVER: usize = 60;
const DEADLINE: Duration = Duration::from_secs(300);
const SYNC_TOURS: usize = 200;

const PX: i32 = 256;
const FLOOR: i32 = 616 * PX;
const LEDGE: i32 = 440 * PX;
const BEAM: i32 = 280 * PX;
/// Feet of a stickman hanging under the beam: its underside (296 px) plus the body (96 px).
const UNDER_BEAM: i32 = 392 * PX;
/// Feet of a stickman hanging under a ledge: its underside (456 px) plus the body (96 px).
const UNDER_LEDGE: i32 = 552 * PX;
/// Slowest run from which Down starts a slide, 378 px/s.
const SLIDE_SPEED: i32 = 378 * PX;
/// Advance of the walls when they are closed, in steps.
const WALLS_CLOSED: u16 = 600;

const EVENTS: [&str; 14] = [
    "stands on the left ledge",
    "stands on the right ledge",
    "stands on the beam",
    "hangs under the beam",
    "walls advance",
    "a wall pushes a standing player on a ledge",
    "walls closed to the end",
    "touch",
    "round won",
    "match over",
    "a wall pushes a sliding player on a ledge",
    "a wall pushes a player hanging under a ledge",
    "new round after the walls moved",
    "walls advance again after a touch",
];

fn new_game() -> Sabre {
    Sabre::in_arena(PLAYERS, GAME_SEED, ARENA)
}

#[derive(Clone, Copy)]
enum Goal {
    /// Stand on the surface from `left` to `right`, of top `top`.
    Stand(i32, i32, i32),
    /// Hang under the beam.
    Hang,
}

fn route(slot: usize) -> [Goal; 4] {
    let ledge = if slot == 0 {
        Goal::Stand(16 * PX, 216 * PX, LEDGE)
    } else {
        Goal::Stand(1096 * PX, 1296 * PX, LEDGE)
    };
    [
        ledge,
        Goal::Stand(556 * PX, 756 * PX, BEAM),
        Goal::Hang,
        ledge,
    ]
}

/// What the pilot remembers of one player.
#[derive(Clone, Copy, Default)]
struct Climber {
    goal: usize,
    /// Steps spent with the goal reached.
    held: u32,
    /// Steps before the next jump press: the pilot sees its own press two steps late.
    wait: u8,
    /// The second jump of this flight is used.
    doubled: bool,
}

fn toward(from: i32, to: i32) -> Horizontal {
    if (to - from).abs() <= 20 * PX {
        Horizontal::None
    } else if to > from {
        Horizontal::Right
    } else {
        Horizontal::Left
    }
}

fn press() -> Button {
    Button {
        pressed: true,
        held: true,
    }
}

fn hold() -> Button {
    Button {
        pressed: false,
        held: true,
    }
}

/// The input of one player towards its goal.
fn climb(game: &Sabre, slot: usize, climber: &mut Climber) -> StepInput {
    let p = game.player_view(slot);
    let (x, y) = (p.pos.x, p.pos.y);
    let grounded = p.vel.y == 0 && p.pose != Pose::Ceiling && [FLOOR, LEDGE, BEAM].contains(&y);
    let mut input = StepInput::default();
    climber.wait = climber.wait.saturating_sub(1);
    if grounded {
        climber.doubled = false;
    }
    let goal = route(slot)[climber.goal];
    let (reached, takeoff, top) = match goal {
        Goal::Stand(left, right, top) => {
            let reached = grounded && y == top && x > left && x < right;
            // A take-off beside the surface, on the side of the arena that has room.
            let sides = [left - 60 * PX, right + 60 * PX];
            let takeoff = sides
                .into_iter()
                .filter(|&at| at > 40 * PX && at < 1272 * PX)
                .min_by_key(|&at| (at - x).abs())
                .unwrap();
            // Steer onto the surface once above it.
            if reached || (!grounded && y < top - 4 * PX) {
                input.direction.horizontal = toward(x, (left + right) / 2);
            }
            (reached, takeoff, top)
        }
        Goal::Hang => {
            let reached = p.pose == Pose::Ceiling && y == UNDER_BEAM;
            // On the beam, leave it first; on the floor, jump from below its middle.
            let takeoff = if y < FLOOR { 456 * PX } else { 656 * PX };
            (reached, takeoff, BEAM)
        }
    };
    if reached {
        climber.held += 1;
        if matches!(goal, Goal::Hang) {
            input.jump = hold();
        }
        if climber.held > 30 && climber.goal + 1 < route(slot).len() {
            climber.goal += 1;
            climber.held = 0;
        }
    } else if grounded {
        input.direction.horizontal = toward(x, takeoff);
        let under_the_goal = matches!(goal, Goal::Hang) && y == FLOOR;
        let ready = (x - takeoff).abs() <= 30 * PX && (under_the_goal || y >= top);
        if ready && climber.wait == 0 {
            input.jump = press();
            climber.wait = 8;
        }
    } else {
        input.jump = hold();
        if !climber.doubled && climber.wait == 0 && p.vel.y >= 0 && y > top - 60 * PX {
            input.jump = press();
            climber.doubled = true;
            climber.wait = 8;
        }
    }
    input
}

/// What J2 does while the walls close.
#[derive(Clone, Copy)]
enum Pushed {
    /// Waits on the inner end of its ledge.
    Wait,
    /// Runs towards the wall.
    Run,
    /// Down held: slides into the advancing wall.
    Slide,
    /// Walks off the ledge.
    Leave,
    /// Goes under the ledge, close to the wall.
    Under,
    /// Jump held under the ledge.
    Hang,
}

fn slide_and_hang(game: &Sabre, state: &mut Pushed) -> StepInput {
    let p = game.player_view(1);
    let walls = game.walls_view();
    let x = p.pos.x;
    let mut input = StepInput::default();
    match *state {
        Pushed::Wait => {
            input.direction.horizontal = toward(x, 1120 * PX);
            if walls.advance_steps >= 60 {
                *state = Pushed::Run;
            }
        }
        Pushed::Run => {
            input.direction.horizontal = Horizontal::Right;
            if p.vel.x >= SLIDE_SPEED {
                input.direction.vertical = Vertical::Down;
                *state = Pushed::Slide;
            }
        }
        Pushed::Slide => {
            input.direction.horizontal = Horizontal::Right;
            input.direction.vertical = Vertical::Down;
            if walls.advance_steps >= 110 {
                *state = Pushed::Leave;
            }
        }
        Pushed::Leave => {
            input.direction.horizontal = Horizontal::Left;
            if p.pos.y == FLOOR {
                *state = Pushed::Under;
            }
        }
        Pushed::Under => {
            input.direction.horizontal = toward(x, walls.right - 40 * PX);
            if input.direction.horizontal == Horizontal::None && x > 1100 * PX {
                input.jump = press();
                *state = Pushed::Hang;
            }
        }
        Pushed::Hang => input.jump = hold(),
    }
    input
}

/// Where the pilot is in the match.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Climbs, then the walls close.
    Climb,
    /// Fight until a new round.
    NewRound,
    /// Fight until a touch in this new round.
    Touch,
    /// Nobody attacks until the walls move again.
    Calm,
    Finish,
}

/// The inputs of the fight: chase, attack within reach, parry now and then.
fn fence(draw: &mut Draw, game: &Sabre, slot: usize) -> StepInput {
    let me = game.player_view(slot).pos;
    let other = game.player_view(1 - slot).pos;
    let direction = if other.x > me.x {
        Horizontal::Right
    } else {
        Horizontal::Left
    };
    let mut input = StepInput::default();
    if (other.x - me.x).abs() > 100 * PX {
        input.direction.horizontal = direction;
    } else {
        if draw.below(3) == 0 {
            input.direction.horizontal = direction;
        }
        input.action.pressed = draw.below(6) == 0;
    }
    // Back on the floor, or up to the other one: a jump now and then.
    if (other.y - me.y).abs() > 40 * PX && draw.below(20) == 0 {
        input.jump = press();
    }
    if game.fighter_view(1 - slot).action == FighterAction::Preparation && draw.below(12) == 0 {
        input.direction.horizontal = direction;
        input.action.pressed = false;
        input.parry = press();
    }
    input
}

/// The inputs of a whole match, `inputs[i][slot]`, and the step at which it is over.
fn pilot() -> (Vec<Vec<StepInput>>, usize) {
    let mut draw = Draw(PILOT_SEED);
    let mut game = new_game();
    let mut climbers = [Climber::default(); PLAYERS];
    let mut up = [false; PLAYERS];
    let mut phase = Phase::Climb;
    let mut pushed = Pushed::Wait;
    let mut inputs: Vec<Vec<StepInput>> = Vec::new();
    let mut over_at = None;
    while over_at.is_none_or(|over| inputs.len() < over + AFTER_OVER + MAX_PREDICTION + 1) {
        assert!(inputs.len() < MAX_STEPS, "the match is not over");
        let walls = game.walls_view().advance_steps;
        let touched = (0..PLAYERS).any(|s| game.fighter_view(s).touches_left < 3);
        phase = match phase {
            Phase::Climb if walls == WALLS_CLOSED => Phase::NewRound,
            Phase::NewRound if game.match_view().round > 1 && walls == 0 => Phase::Touch,
            Phase::Touch if touched => Phase::Calm,
            Phase::Calm if walls >= 60 => Phase::Finish,
            other => other,
        };
        let step_inputs: Vec<StepInput> = (0..PLAYERS)
            .map(|slot| {
                let mut input = match phase {
                    // Once the walls move, J1 stays on its ledge and J2 follows its script.
                    Phase::Climb if walls == 0 => climb(&game, slot, &mut climbers[slot]),
                    Phase::Climb if slot == 1 => slide_and_hang(&game, &mut pushed),
                    Phase::Climb | Phase::Calm => StepInput::default(),
                    _ => return fence(&mut draw, &game, slot),
                };
                // Often: a push in a slide lasts a step or two, which rollbacks must reach.
                if draw.below(2) == 0 {
                    up[slot] = !up[slot];
                }
                if up[slot] && input.direction.vertical == Vertical::None {
                    input.direction.vertical = Vertical::Up;
                }
                input
            })
            .collect();
        inputs.push(step_inputs);
        let received = inputs.len().checked_sub(INPUT_DELAY + 1).map_or_else(
            || vec![StepInput::default(); PLAYERS],
            |i| inputs[i].clone(),
        );
        game.advance(&received);
        if over_at.is_none() && game.match_view().phase == MatchPhase::Over {
            over_at = Some(game.step() as usize);
        }
    }
    (inputs, over_at.unwrap())
}

/// The events of each step of the match played straight through, one bit per name of `EVENTS`.
fn events(received: &[Vec<StepInput>]) -> Vec<u32> {
    let mut game = new_game();
    received
        .iter()
        .map(|inputs| {
            let before: Vec<_> = (0..PLAYERS).map(|s| game.player_view(s)).collect();
            let advance = game.walls_view().advance_steps;
            let phase = game.match_view().phase;
            game.advance(inputs);
            let t = game.step();
            let walls = game.walls_view();
            let mut bits = 0;
            let mut set = |event: usize, on: bool| bits |= u32::from(on) << event;
            for (slot, before) in before.iter().enumerate() {
                let p = game.player_view(slot);
                let f = game.fighter_view(slot);
                let stands = |top: i32| p.pos.y == top && p.vel.y == 0 && p.pose != Pose::Ceiling;
                set(0, stands(LEDGE) && p.pos.x < 230 * PX);
                set(1, stands(LEDGE) && p.pos.x > 1082 * PX);
                set(2, stands(BEAM));
                set(3, p.pose == Pose::Ceiling && p.pos.y == UNDER_BEAM);
                let against_a_wall =
                    p.pos.x - 14 * PX == walls.left || p.pos.x + 14 * PX == walls.right;
                let pushed =
                    walls.advance_steps > advance && before.pos.x != p.pos.x && against_a_wall;
                let on_ledge = before.pos.y == LEDGE && p.pos.y == LEDGE;
                set(5, pushed && on_ledge && p.pose != Pose::Slide);
                set(10, pushed && on_ledge && p.pose == Pose::Slide);
                set(
                    11,
                    pushed && p.pose == Pose::Ceiling && p.pos.y == UNDER_LEDGE,
                );
                set(7, f.hit_at == t);
            }
            set(4, walls.advance_steps > advance);
            set(12, advance > 0 && walls.advance_steps == 0);
            let touched = (0..PLAYERS).any(|s| game.fighter_view(s).touches_left < 3);
            set(13, walls.advance_steps > advance && touched);
            set(
                6,
                walls.advance_steps == WALLS_CLOSED && advance < WALLS_CLOSED,
            );
            let now = game.match_view().phase;
            set(
                8,
                game.match_view().round > 1 && phase != now && now == MatchPhase::Neutral,
            );
            set(9, now == MatchPhase::Over && phase != MatchPhase::Over);
            bits
        })
        .collect()
}

fn count(truth: &[u32]) -> [usize; EVENTS.len()] {
    std::array::from_fn(|event| {
        truth
            .iter()
            .filter(|&&bits| bits & (1 << event) != 0)
            .count()
    })
}

/// For each event, the rollbacks of `log` that replayed a step where it happens.
fn crossed(log: &StepLog, truth: &[u32]) -> [usize; EVENTS.len()] {
    let mut crossed = [0; EVENTS.len()];
    for rollback in log.rollbacks() {
        let from = rollback.from as usize - 1;
        let steps = truth.iter().skip(from).take(rollback.flags.len());
        let seen = steps.fold(0, |seen, bits| seen | bits);
        for (event, total) in crossed.iter_mut().enumerate() {
            *total += usize::from(seen & (1 << event) != 0);
        }
    }
    crossed
}

fn named(counts: [usize; EVENTS.len()]) -> String {
    EVENTS
        .iter()
        .zip(counts)
        .map(|(name, count)| format!("{name}: {count}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A wall pushes a standing player on a ledge (J1, then maybe J2 too), and a sliding one.
const PUSHED_STANDING: usize = 5;
const PUSHED_SLIDING: usize = 10;
/// Enough steps of standing push to be sure that the ledge of J1 was swallowed under it.
const SWALLOWED_STEPS: usize = 100;

fn assert_all(counts: [usize; EVENTS.len()], context: &str) {
    assert_all_but(counts, None, context);
}

/// Every event happened, `left_out` aside.
fn assert_all_but(counts: [usize; EVENTS.len()], left_out: Option<usize>, context: &str) {
    for (event, (name, count)) in EVENTS.iter().zip(counts).enumerate() {
        if Some(event) == left_out {
            continue;
        }
        assert!(count > 0, "{context}: never \"{name}\" ({})", named(counts));
    }
}

#[test]
fn sync_test_passes_on_a_whole_match_on_the_ledges() {
    let (mut inputs, over_at) = pilot();
    inputs.truncate(over_at + AFTER_OVER);
    let received = delayed(&inputs, INPUT_DELAY);
    let mut end = new_game();
    let sums = straight_sums(&mut end, &received);
    assert_eq!(end.match_view().phase, MatchPhase::Over);
    let truth = events(&received);
    println!(
        "Ledges, {} steps, over at {over_at}, steps with each event: {}",
        inputs.len(),
        named(count(&truth))
    );
    assert_all(count(&truth), "Ledges");
    assert!(
        count(&truth)[PUSHED_STANDING] >= SWALLOWED_STEPS,
        "Ledges: {}",
        named(count(&truth))
    );

    for check_distance in [2, 7] {
        let settings = SyncSettings {
            players: PLAYERS,
            check_distance,
            input_delay: INPUT_DELAY,
        };
        let context = format!("Ledges, {settings:?}");
        let (mut game, log) = Logged::new(new_game());
        let run = run_sync_test(&mut game, settings, &inputs)
            .unwrap_or_else(|failure| panic!("{context}: {failure:?}"));
        assert_not_idle(&run, settings, inputs.len(), &context);
        assert!(run.inputs == received, "{context}: inputs received");
        let wrong = run.sums.iter().zip(&sums).position(|(a, b)| a != b);
        assert_eq!(wrong, None, "{context}: first step with another sum");
        assert_eq!(run.sums.len(), inputs.len(), "{context}");
        assert_eq!(game.game, end, "{context}");
        assert_all(crossed(&log.borrow(), &truth), &context);
    }
}

#[test]
fn two_sessions_stay_synchronized_over_a_whole_match_on_the_ledges() {
    let context = "Ledges, delay 5, jitter 2, loss 5 %";
    let (mut inputs, over_at) = pilot();
    let checked = over_at + AFTER_OVER;
    let target = checked + MAX_PREDICTION;
    inputs.truncate(target + 1);
    let expected = delayed(&inputs, INPUT_DELAY);
    let sums = straight_sums(&mut new_game(), &expected);
    let truth = events(&expected[..checked]);

    let link = LinkSettings {
        // Well over the input delay of 2 frames: rollbacks of several steps.
        delay_tours: 5,
        jitter_tours: 2,
        loss_percent: 0,
    };
    let mut duel = Duel::new(new_game(), inputs, link, LINK_SEED);
    duel.synchronize(SYNC_TOURS);
    duel.link.set_settings(LinkSettings {
        loss_percent: 5,
        ..link
    });
    duel.play_until(target as u32, DEADLINE, |_| [Behaviour::Play; 2]);

    duel.assert_confirmed_steps(&expected[..checked], &sums[..checked], context);
    duel.assert_confirmed_replays(
        GameSetup::Sabre { arena: ARENA },
        GAME_SEED,
        (&expected, &sums),
        checked,
        true,
        context,
    );
    let mut totals = [0; EVENTS.len()];
    for (slot, side) in duel.sides.iter().enumerate() {
        assert!(side.stats.rollbacks > 0, "{context}: side {slot}");
        assert!(duel.divergent_steps(slot, &sums[..checked]) > 0);
        let crossed = crossed(&side.log.borrow(), &truth);
        for (total, count) in totals.iter_mut().zip(crossed) {
            *total += count;
        }
        println!("{context}, side {slot}: {:?}", side.stats);
    }
    assert!(duel.link.stats().lost > 0, "{context}: no message lost");
    println!(
        "{context}: {checked} steps checked, {:?}; rollbacks through each event: {}",
        duel.link.stats(),
        named(totals)
    );
    // The push in a slide lasts a single step: whether a rollback reaches it here is chance. It
    // is only printed; the played game and the sync test require it.
    assert_all_but(totals, Some(PUSHED_SLIDING), context);
}
