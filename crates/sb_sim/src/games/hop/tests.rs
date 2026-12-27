//! Tests des règles de Hop (spec 017, critères 3 à 7, 13, 15, 16, 18 à 20, 22 et 23) : tâche 2.
//!
//! Presque partout, chaque test donne ses passages à `play` : le tirage et les angles ont leurs
//! tests dans `schedule/tests.rs`. La section « Avec le vrai tirage » passe par `advance`. Un numéro de pas est celui de la fin du pas : après
//! `play`, l'état est celui du pas `game.step()`.

extern crate std;

use alloc::vec;
use alloc::vec::Vec;
use core::mem::size_of;

use super::*;
use crate::input::{Direction, Horizontal, Vertical};
use crate::movement::{RUN_SPEED, SLIDE_COOLDOWN_STEPS, SLIDE_MIN_SPEED};
use crate::player::{BODY_HEIGHT, BODY_WIDTH, Pose, SLIDE_HEIGHT};
use crate::trig::ANGLE_TURN;

const N: Horizontal = Horizontal::None;
const L: Horizontal = Horizontal::Left;
const R: Horizontal = Horizontal::Right;
const PX: i32 = crate::UNITS_PER_PIXEL;
const LOW: Option<Beam> = Some(Beam::Low);
const HIGH: Option<Beam> = Some(Beam::High);
const PRESS: Button = Button {
    pressed: true,
    held: true,
};
const HOLD: Button = Button {
    pressed: false,
    held: true,
};
/// Ends of the track for the middle of the feet.
const LEFTMOST: i32 = tuning::FLOOR_LEFT + BODY_WIDTH / 2;
const RIGHTMOST: i32 = tuning::FLOOR_RIGHT - BODY_WIDTH / 2;

/// Field name and the edit that changes only this field.
type Change<T> = (&'static str, fn(&mut T));

fn idle() -> StepInput {
    StepInput::default()
}

fn go(horizontal: Horizontal) -> StepInput {
    StepInput {
        direction: Direction {
            horizontal,
            vertical: Vertical::None,
        },
        ..idle()
    }
}

fn down(horizontal: Horizontal) -> StepInput {
    StepInput {
        direction: Direction {
            horizontal,
            vertical: Vertical::Down,
        },
        ..idle()
    }
}

fn with_jump(jump: Button, input: StepInput) -> StepInput {
    StepInput { jump, ..input }
}

/// Jump pressed at step `at`, then held to the end when `held`, over `input`.
fn jump_at(at: u32, held: bool, step: u32, input: StepInput) -> StepInput {
    if step == at {
        with_jump(PRESS, input)
    } else if held && step > at {
        with_jump(HOLD, input)
    } else {
        input
    }
}

/// Plays up to the end of step `to`: `keys(step, slot)` and `beam(step)`.
fn script(
    game: &mut Hop,
    to: u32,
    keys: impl Fn(u32, usize) -> StepInput,
    beam: impl Fn(u32) -> Option<Beam>,
) {
    while game.step() < to {
        let step = game.step() + 1;
        let inputs: Vec<_> = (0..game.player_count())
            .map(|slot| keys(step, slot))
            .collect();
        game.play(&inputs, beam(step));
    }
}

/// Plays `steps` steps of a solo game with one input and no pass.
fn solo_steps(game: &mut Hop, steps: u32, input: StepInput) {
    for _ in 0..steps {
        game.play(&[input], None);
    }
}

/// One step of a solo game; true if the player is still in play.
fn survives(game: &Hop, input: StepInput, beam: Option<Beam>) -> bool {
    let mut game = game.clone();
    game.play(&[input], beam);
    game.hoppers[0].eliminated_at == 0
}

fn body(game: &Hop, slot: usize) -> &PlayerState {
    &game.hoppers[slot].body
}

/// Feet above the floor.
fn height(game: &Hop, slot: usize) -> i32 {
    tuning::FLOOR_TOP - body(game, slot).pos.y
}

fn is_low(game: &Hop, slot: usize) -> bool {
    let view = game.player_view(slot);
    assert_eq!(view.body_size.x, BODY_WIDTH);
    assert!([SLIDE_HEIGHT, BODY_HEIGHT].contains(&view.body_size.y));
    view.body_size.y == SLIDE_HEIGHT
}

/// Random keys of one player: each choice lasts 1 to 40 steps, so that the player runs, slides,
/// jumps and reaches the ends of the track. Every button is used.
struct Keys {
    rng: Rng,
    left: u32,
    input: StepInput,
}

impl Keys {
    fn new(seed: u64) -> Self {
        Self {
            rng: Rng::from_seed(seed),
            left: 0,
            input: idle(),
        }
    }

    fn next(&mut self) -> StepInput {
        let old = self.input;
        if self.left == 0 {
            self.left = 1 + self.rng.below(40);
            self.input.direction = Direction {
                horizontal: [N, L, R, R, L][self.rng.below(5) as usize],
                vertical: [Vertical::None, Vertical::Up, Vertical::Down, Vertical::Down]
                    [self.rng.below(4) as usize],
            };
        }
        self.left -= 1;
        let mut press = |old: Button| {
            let held = if self.rng.below(8) == 0 {
                !old.held
            } else {
                old.held
            };
            Button {
                pressed: held && !old.held,
                held,
            }
        };
        self.input.jump = press(old.jump);
        self.input.action = press(old.action);
        self.input.defense = press(old.defense);
        self.input.parry = press(old.parry);
        self.input
    }
}

fn keys_of(players: u64, seed: u64) -> Vec<Keys> {
    (0..players).map(|i| Keys::new(seed * 100 + i)).collect()
}

fn next_inputs(keys: &mut [Keys]) -> Vec<StepInput> {
    keys.iter_mut().map(Keys::next).collect()
}

/// A pass every 60 steps, low and high in turn.
fn every_60(step: u32) -> Option<Beam> {
    match step % 120 {
        0 => HIGH,
        60 => LOW,
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// Création, vues, arène.

#[test]
fn creation_from_1_to_8_players_follows_the_contract() {
    for players in 1..=8 {
        let game = Hop::new(players, 3);
        assert_eq!(game.player_count(), players);
        assert_eq!(game.step(), 0);
        assert!(game.ranking().is_empty());
        assert_eq!(
            game.round_view(),
            HopRoundView {
                decided_at: 0,
                over_at: 0,
                sudden_death: false,
                survivors: u8::try_from(players).unwrap(),
            }
        );
        let parts = i32::try_from(players + 1).unwrap();
        for (slot, border) in (0..players).zip(1..) {
            assert!(game.is_active(slot));
            assert_eq!(
                game.hopper_view(slot),
                HopperView {
                    eliminated_at: 0,
                    place: 0
                }
            );
            let view = game.player_view(slot);
            assert_eq!(view.pos.x, (58 * PX) + border * 1300 * PX / parts);
            assert_eq!(view.pos.y, 600 * PX);
            assert!(body(&game, slot).on_ground);
        }
    }
}

#[test]
#[should_panic(expected = "one input per player")]
fn a_missing_input_panics() {
    Hop::new(2, 0).advance(&[idle()]);
}

/// The count is checked before anything moves, the draw included.
#[test]
fn a_missing_input_leaves_the_game_untouched() {
    let mut game = Hop::new(2, 0);
    turn_until(&mut game, tuning::FIRST_PASS_STEP - 1);
    let before = game.clone();
    let call = std::panic::AssertUnwindSafe(|| game.advance(&[idle()]));
    assert!(std::panic::catch_unwind(call).is_err());
    assert_eq!(game, before);
}

// ---------------------------------------------------------------------------------------------
// Critère 3 : le tableau « Saut », tapé et tenu.

/// First and last steps with the feet at 26 px or more, then the first step back on the ground.
/// Step 1 is the step of the press.
fn jump_steps(mut game: Hop, held: bool, input: StepInput) -> (u32, u32, u32) {
    let start = game.step();
    let (mut first, mut last) = (0, 0);
    loop {
        let step = game.step() + 1 - start;
        game.play(&[jump_at(1, held, step, input)], None);
        if height(&game, 0) >= 26 * PX {
            assert!(last == 0 || last == step - 1, "above 26 px without a break");
            last = step;
            if first == 0 {
                first = step;
            }
        }
        if body(&game, 0).on_ground {
            assert_eq!(height(&game, 0), 0);
            return (first, last, step);
        }
    }
}

#[test]
fn jump_steps_are_those_of_the_table() {
    // Standing, running, crouched, sliding: the vertical move is the same.
    let mut starts = vec![(Hop::new(1, 0), idle())];
    let mut running = Hop::new(1, 0);
    solo_steps(&mut running, 20, go(R));
    let mut crouched = Hop::new(1, 0);
    solo_steps(&mut crouched, 5, down(N));
    let mut sliding = running.clone();
    solo_steps(&mut sliding, 5, down(R));
    assert!(body(&sliding, 0).sliding);
    starts.extend([
        (running, go(R)),
        (crouched, down(N)),
        (sliding.clone(), down(R)),
        (sliding, go(L)),
    ]);
    for (i, (game, input)) in starts.into_iter().enumerate() {
        assert_eq!(
            jump_steps(game.clone(), false, input),
            (2, 40, 43),
            "tapped, start {i}"
        );
        assert_eq!(
            jump_steps(game, true, input),
            (2, 43, 46),
            "held, start {i}"
        );
    }
}

#[test]
fn a_low_beam_is_passed_exactly_at_the_steps_of_the_table() {
    for (held, last) in [(false, 40), (true, 43)] {
        let mut game = Hop::new(1, 0);
        for step in 1..=60 {
            let input = jump_at(1, held, step, idle());
            assert_eq!(
                survives(&game, input, LOW),
                (2..=last).contains(&step),
                "held {held}, step {step}"
            );
            game.play(&[input], None);
        }
    }
}

// Spec, « Le calcul » : les appuis qui survivent à chaque suite serrée, essayés un par un. Bas
// reste tenu tout du long, donc le joueur est baissé dès qu'il est au sol.

/// Base step of the sequences below: far enough for a press 60 steps earlier.
const BASE: i32 = 100;

/// Survives `passes` with a jump pressed at each step of `jumps`, all relative to `BASE`.
fn passes_with(passes: &[(i32, Beam)], jumps: &[i32], held: bool) -> bool {
    let mut game = Hop::new(1, 0);
    let last = passes.last().unwrap().0 + BASE;
    let at = |step: u32| i32::try_from(step).unwrap() - BASE;
    script(
        &mut game,
        u32::try_from(last).unwrap(),
        |step, _| {
            if jumps.contains(&at(step)) {
                with_jump(PRESS, down(N))
            } else if held && jumps.iter().any(|&j| j < at(step)) {
                // Let go just before the next press.
                let hold = !jumps.contains(&(at(step) + 1));
                with_jump(if hold { HOLD } else { Button::default() }, down(N))
            } else {
                down(N)
            }
        },
        |step| passes.iter().find(|p| p.0 == at(step)).map(|p| p.1),
    );
    game.hoppers[0].eliminated_at == 0
}

#[test]
fn tight_sequences_leave_the_margins_of_the_spec() {
    use Beam::{High, Low};
    // One jump: the presses that survive, held and tapped. The table of the spec keeps those that
    // pass whatever the length of the press: a held jump comes down 3 steps later than a tapped
    // one, so it leaves 3 more steps before a low beam and 3 fewer before the next high one.
    type Presses = core::ops::RangeInclusive<i32>;
    type Case = (&'static [(i32, Beam)], Presses, Presses, Presses);
    let cases: [Case; 5] = [
        (&[(0, High), (16, Low), (62, High)], 1..=15, 1..=15, 1..=15),
        (&[(0, Low), (20, High)], -42..=-25, -39..=-22, -39..=-25),
        (&[(0, High), (8, Low), (62, High)], 1..=7, 1..=7, 1..=7),
        (&[(0, Low), (12, High)], -42..=-33, -39..=-30, -39..=-33),
        (&[(0, High), (38, Low), (62, High)], 1..=17, 1..=20, 1..=17),
    ];
    for (passes, held, tapped, both) in cases {
        for j in -60..=70 {
            let (h, t) = (
                passes_with(passes, &[j], true),
                passes_with(passes, &[j], false),
            );
            assert_eq!(h, held.contains(&j), "{passes:?}: held at {j}");
            assert_eq!(t, tapped.contains(&j), "{passes:?}: tapped at {j}");
            assert_eq!(h && t, both.contains(&j), "{passes:?}: press at {j}");
        }
    }
    // Two jumps: the second press comes back on the ground, 46 steps later at the earliest.
    for (lows, next_high, last_first, last_second) in
        [((16, 68), 108, 15, 63), ((8, 58), 108, 7, 57)]
    {
        let passes = [(0, High), (lows.0, Low), (lows.1, Low), (next_high, High)];
        for j1 in -5..=20 {
            for j2 in j1 + 46..=70 {
                assert_eq!(
                    passes_with(&passes, &[j1, j2], true),
                    (1..=last_first).contains(&j1) && j2 <= last_second,
                    "{lows:?}: presses {j1} and {j2}"
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 4 : Bas tenu au sol = baissé, au pas même.

#[test]
fn down_at_rest_crouches_at_once_and_stands_up_at_once() {
    let mut game = Hop::new(1, 0);
    solo_steps(&mut game, 9, idle());
    // The direction is dropped: no step sideways, no turn.
    for step in 10..80 {
        game.play(&[down(L)], None);
        let view = game.player_view(0);
        assert!(is_low(&game, 0), "step {step}");
        assert_eq!((view.pose, view.pose_since), (Pose::Slide, 10));
        assert_eq!((view.pos.x, view.vel.x), (708 * PX, 0));
        assert_eq!(view.facing, crate::Facing::Right);
        assert!(!body(&game, 0).sliding);
    }
    game.play(&[idle()], None);
    assert!(!is_low(&game, 0));
    assert_eq!(game.player_view(0).pose, Pose::Idle);
}

#[test]
fn down_below_the_slide_speed_brakes_on_the_spot() {
    let mut game = Hop::new(1, 0);
    solo_steps(&mut game, 2, go(R));
    let speed = body(&game, 0).vel.x;
    assert_eq!(speed, 360 * PX);
    assert!(speed < SLIDE_MIN_SPEED);
    game.play(&[down(R)], None);
    assert!(is_low(&game, 0) && !body(&game, 0).sliding);
    assert_eq!(body(&game, 0).vel.x, 180 * PX);
    game.play(&[down(R)], None);
    assert_eq!(body(&game, 0).vel.x, 0);
}

#[test]
fn the_slide_is_the_one_of_the_kit_then_the_player_stays_low() {
    let mut game = Hop::new(1, 0);
    solo_steps(&mut game, 3, go(R));
    assert_eq!(body(&game, 0).vel.x, RUN_SPEED);
    let mut kit = body(&game, 0).clone();
    let obstacles = Obstacles { solids: &GROUND };
    let mut slid = 0;
    let mut end = 0;
    for step in 4..200 {
        game.play(&[down(R)], None);
        assert!(is_low(&game, 0), "step {step}");
        // One single pose, from the start of the slide on.
        let view = game.player_view(0);
        assert_eq!((view.pose, view.pose_since), (Pose::Slide, 4));
        if body(&game, 0).sliding {
            assert_eq!(end, 0, "one slide only");
            move_player(&mut kit, &down(R), step, &obstacles, HOP_TUNING);
            kit.double_jump_ready = false;
            assert_eq!(*body(&game, 0), kit, "step {step}");
            slid += 1;
        } else if end == 0 {
            end = step;
        }
    }
    assert!(slid > 30, "slid {slid} steps");
    assert_eq!(body(&game, 0).vel.x, 0);
}

#[test]
fn down_during_the_cooldown_of_the_slide_crouches_at_once() {
    let mut game = Hop::new(1, 0);
    solo_steps(&mut game, 3, go(R));
    solo_steps(&mut game, 5, down(N));
    game.play(&[go(R)], None);
    assert!(!is_low(&game, 0), "Down let go ends the slide");
    assert_eq!(body(&game, 0).slide_cooldown, SLIDE_COOLDOWN_STEPS - 1);
    assert!(body(&game, 0).vel.x >= SLIDE_MIN_SPEED);
    // At each step of the cooldown, at full speed.
    while body(&game, 0).slide_cooldown > 0 {
        let mut ducked = game.clone();
        ducked.play(&[down(R)], None);
        assert!(is_low(&ducked, 0) && !body(&ducked, 0).sliding);
        assert!(survives(&game, down(R), HIGH));
        game.play(&[go(R)], None);
    }
    game.play(&[down(R)], None);
    assert!(body(&game, 0).sliding, "cooldown over: the slide again");
}

#[test]
fn down_at_the_end_of_the_track_keeps_the_player_low() {
    for (side, edge) in [(L, LEFTMOST), (R, RIGHTMOST)] {
        let mut game = Hop::new(1, 0);
        // Slides into the end, then stays there.
        solo_steps(&mut game, 60, go(side));
        let mut at_edge = 0;
        for _ in 0..90 {
            game.play(&[down(side)], None);
            assert!(is_low(&game, 0));
            if body(&game, 0).pos.x == edge {
                at_edge += 1;
            }
        }
        assert!(at_edge > 40, "{side:?}: {at_edge} steps at the end");
        // Standing against the end, then Down.
        solo_steps(&mut game, 10, go(side));
        assert_eq!(body(&game, 0).pos.x, edge);
        assert!(!is_low(&game, 0));
        assert!(survives(&game, down(side), HIGH));
        assert!(!survives(&game, go(side), HIGH));
    }
}

#[test]
fn down_held_in_the_air_crouches_at_the_step_of_the_landing() {
    for (held, landing) in [(false, 43), (true, 46)] {
        for side in [N, R] {
            let mut game = Hop::new(1, 0);
            for step in 1..landing {
                let input = jump_at(1, held, step, down(side));
                assert!(!survives(&game, input, HIGH), "step {step}");
                game.play(&[input], None);
                assert!(!is_low(&game, 0), "standing in the air, step {step}");
            }
            let input = jump_at(1, held, landing, down(side));
            assert!(survives(&game, input, HIGH));
            game.play(&[input], None);
            let view = game.player_view(0);
            assert!(is_low(&game, 0));
            assert_eq!(view.landed_at, landing);
            assert_eq!((view.pose, view.pose_since), (Pose::Slide, landing));
        }
    }
}

#[test]
fn down_held_in_the_air_does_not_stop_the_direction() {
    let mut game = Hop::new(1, 0);
    game.play(&[with_jump(PRESS, idle())], None);
    let mut without = game.clone();
    for step in 2..43 {
        game.play(&[down(L)], None);
        without.play(&[go(L)], None);
        let (a, b) = (body(&game, 0), body(&without, 0));
        assert_eq!((a.pos, a.vel), (b.pos, b.vel), "step {step}");
    }
    assert_eq!(body(&game, 0).vel.x, -RUN_SPEED);
}

// Cas limite : un saut gardé en mémoire relève le joueur au pas du passage haut.
#[test]
fn a_buffered_jump_stands_the_player_up_under_a_high_beam() {
    let mut game = Hop::new(1, 0);
    for step in 1..=43 {
        let button = if step == 1 || step == 40 {
            PRESS
        } else {
            Button::default()
        };
        game.play(&[with_jump(button, down(N))], None);
    }
    assert!(is_low(&game, 0), "landed at step 43");
    assert!(!survives(&game, down(N), HIGH), "jumps at step 44");
    game.play(&[down(N)], None);
    assert!(height(&game, 0) > 0);
}

// Critères 4 et 22 ensemble, sur des entrées au hasard : la boîte et la pose ne mentent jamais.
#[test]
fn the_box_and_the_pose_follow_down_and_the_ground_at_every_step() {
    let (mut crouched, mut slid, mut air_down) = (0, 0, 0);
    for seed in 0..10 {
        let mut game = Hop::new(8, seed);
        let mut keys = keys_of(8, seed);
        for step in 1..=2_000 {
            let inputs = next_inputs(&mut keys);
            game.play(&inputs, None);
            for (slot, input) in inputs.iter().enumerate() {
                let holds_down = input.direction.vertical == Vertical::Down;
                let b = body(&game, slot);
                let low = b.on_ground && holds_down;
                assert_eq!(is_low(&game, slot), low, "seed {seed} step {step} {slot}");
                assert_eq!(b.pose == Pose::Slide, low, "seed {seed} step {step} {slot}");
                assert!(b.pose_since <= step);
                crouched += u32::from(low && !b.sliding);
                slid += u32::from(b.sliding);
                air_down += u32::from(!b.on_ground && holds_down);
            }
        }
    }
    assert!(crouched > 1_000 && slid > 1_000 && air_down > 1_000);
}

// ---------------------------------------------------------------------------------------------
// Critère 22 : glissade sautée avec Bas tenu.

#[test]
fn a_slide_jump_with_down_held_shows_jump_then_fall() {
    let mut game = Hop::new(1, 0);
    solo_steps(&mut game, 5, go(L));
    solo_steps(&mut game, 5, down(L));
    assert!(body(&game, 0).sliding);
    let mut poses = Vec::new();
    for step in 11..=11 + 45 {
        game.play(&[jump_at(11, true, step, down(L))], None);
        let view = game.player_view(0);
        if body(&game, 0).on_ground {
            assert_eq!(step, 11 + 45);
            assert_eq!((view.pose, view.pose_since), (Pose::Slide, step));
        } else {
            let expected = if view.vel.y < 0 {
                Pose::Jump
            } else {
                Pose::Fall
            };
            assert_eq!(view.pose, expected, "step {step}");
            if poses.last() != Some(&(view.pose, view.pose_since)) {
                assert_eq!(view.pose_since, step);
                poses.push((view.pose, view.pose_since));
            }
        }
    }
    assert_eq!(poses.len(), 2, "{poses:?}");
}

// ---------------------------------------------------------------------------------------------
// Critère 5 : le verdict ne dépend pas de x, ni du numéro du joueur.

#[test]
fn the_verdict_is_the_same_everywhere_on_the_track() {
    let xs: Vec<i32> = (LEFTMOST..RIGHTMOST)
        .step_by(usize::try_from(13 * PX + 7).unwrap())
        .chain([RIGHTMOST])
        .collect();
    let (mut passed, mut hit) = (0, 0);
    for (held, base) in [(false, idle()), (true, idle()), (false, down(N))] {
        let mut game = Hop::new(1, 0);
        for step in 1..=60 {
            let input = jump_at(5, held, step, base);
            for beam in [LOW, HIGH] {
                let expected = survives(&game, input, beam);
                if expected {
                    passed += 1;
                } else {
                    hit += 1;
                }
                for &x in &xs {
                    for (speed, side) in [(0, N), (RUN_SPEED, R), (-RUN_SPEED, L)] {
                        let mut moved = game.clone();
                        moved.hoppers[0].body.place_x(x);
                        moved.hoppers[0].body.vel.x = speed;
                        let mut input = input;
                        input.direction.horizontal = side;
                        assert_eq!(
                            survives(&moved, input, beam),
                            expected,
                            "{beam:?} at step {step}, x {x}, speed {speed}"
                        );
                    }
                }
            }
            game.play(&[input], None);
        }
    }
    assert!(passed > 50 && hit > 50, "{passed} passed, {hit} hit");
}

#[test]
fn swapping_the_slots_only_swaps_the_places() {
    const PLAYERS: usize = 6;
    let mut spread = 0;
    for seed in 0..40 {
        for swap in [
            [5, 4, 3, 2, 1, 0],
            [1, 2, 3, 4, 5, 0],
            [3, 0, 4, 1, 5, 2_usize],
        ] {
            let mut game = Hop::new(PLAYERS, seed);
            let mut swapped = game.clone();
            let mut keys = keys_of(6, seed);
            for step in 1..=1_200 {
                let inputs = next_inputs(&mut keys);
                let moved: Vec<_> = swap.iter().map(|&slot| inputs[slot]).collect();
                game.play(&inputs, every_60(step));
                swapped.play(&moved, every_60(step));
                assert_eq!(game.round_view(), swapped.round_view());
                for (new, &old) in swap.iter().enumerate() {
                    assert_eq!(
                        swapped.hopper_view(new),
                        game.hopper_view(old),
                        "seed {seed} step {step}: slot {old} played in {new}"
                    );
                }
            }
            assert_ne!(game.over_at, 0, "seed {seed}");
            let mut places = game.ranking();
            places.sort_unstable();
            places.dedup();
            spread += usize::from(places.len() > 1);
        }
    }
    assert!(spread > 60, "{spread} rounds with several places");
}

// ---------------------------------------------------------------------------------------------
// Critère 6 : la herse, et les bandes au contact strict.

#[test]
fn no_jump_height_passes_the_high_beam_standing() {
    let mut b = PlayerState::spawned(HOP_ARENA.spawn, 0);
    // Every height of the jump (199.85 px, `math.rs`), unit by unit.
    for h in 0..=51_163 {
        b.place_y(tuning::FLOOR_TOP - h);
        assert!(touches(&b, Beam::High), "feet at {h}");
        assert_eq!(touches(&b, Beam::Low), h < 26 * PX, "feet at {h}");
    }
}

#[test]
fn low_on_the_ground_the_high_beam_always_passes_over() {
    let mut b = PlayerState::spawned(HOP_ARENA.spawn, 0);
    b.low_box = true;
    assert!(!touches(&b, Beam::High));
    assert!(touches(&b, Beam::Low));
    // Touching by the edge does not kill: the box ends at 48 px, the first line starts at 66.
    b.place_y(tuning::FLOOR_TOP - 18 * PX);
    assert!(!touches(&b, Beam::High));
    b.place_y(tuning::FLOOR_TOP - 18 * PX - 1);
    assert!(touches(&b, Beam::High));
}

#[test]
fn down_held_all_the_time_passes_the_highs_and_falls_at_the_first_low() {
    let mut game = Hop::new(1, 0);
    let beam = |step| match step {
        40 | 80 | 120 => HIGH,
        200 => LOW,
        _ => None,
    };
    script(&mut game, 250, |_, _| down(R), beam);
    assert_eq!(game.hopper_view(0).eliminated_at, 200);
    assert_eq!(game.passes, 4);
}

// ---------------------------------------------------------------------------------------------
// Critères 7 et 23 : élimination, places, égalités, clôture.

#[test]
fn eliminated_at_the_same_step_share_a_place_and_the_last_ones_are_all_first() {
    let mut game = Hop::new(5, 0);
    // Slots 0, 2 and 4 jump over the first pass, nobody over the second one.
    let keys = |step, slot| {
        if slot % 2 == 0 {
            jump_at(90, false, step, idle())
        } else {
            idle()
        }
    };
    let beam = |step| if step % 100 == 0 { LOW } else { None };
    script(&mut game, 100, keys, beam);
    for slot in 0..5 {
        let out = slot % 2 == 1;
        assert_eq!(
            game.hopper_view(slot),
            HopperView {
                eliminated_at: if out { 100 } else { 0 },
                place: if out { 4 } else { 0 },
            }
        );
        assert_eq!(game.is_active(slot), !out);
    }
    assert_eq!(game.round_view().survivors, 3);
    script(&mut game, 229, keys, beam);
    assert_eq!((game.decided_at, game.over_at), (200, 0));
    assert!(game.ranking().is_empty());
    script(&mut game, 230, keys, beam);
    assert_eq!(game.over_at, 230);
    assert_eq!(game.ranking(), [1, 4, 1, 4, 1]);
}

#[test]
fn everyone_out_at_the_first_pass_is_first() {
    let mut game = Hop::new(8, 0);
    let beam = |step| if step == 240 { LOW } else { None };
    script(&mut game, 269, |_, _| idle(), beam);
    assert_eq!(game.round_view().survivors, 0);
    assert!(game.ranking().is_empty());
    script(&mut game, 270, |_, _| idle(), beam);
    assert_eq!((game.decided_at, game.over_at), (240, 270));
    assert_eq!(game.ranking(), [1; 8]);
}

#[test]
fn an_eliminated_player_is_frozen_and_its_inputs_change_nothing() {
    let mut game = Hop::new(3, 0);
    let mut keys = Keys::new(7);
    let run = |step: u32, slot| {
        if slot == 0 {
            go(R)
        } else {
            jump_at(20, false, step, idle())
        }
    };
    script(&mut game, 30, run, |s| if s == 30 { LOW } else { None });
    assert_eq!(game.hoppers[0].eliminated_at, 30);
    let out = game.player_view(0);
    assert_ne!(out.prev_pos, out.pos, "the last move is still drawn");
    let mut other = game.clone();
    for _ in 0..200 {
        game.play(&[idle(); 3], None);
        other.play(&[keys.next(), idle(), idle()], None);
        assert_eq!(game, other);
        let view = game.player_view(0);
        assert_eq!((view.prev_pos, view.pos), (out.pos, out.pos));
        assert_eq!((view.pose, view.pose_since), (out.pose, out.pose_since));
    }
    // And it is not hit again.
    game.play(&[idle(); 3], LOW);
    assert_eq!(game.hoppers[0].eliminated_at, 30);
    assert_eq!(game.hoppers[0].place, 3);
}

#[test]
fn the_closing_lasts_30_steps_and_the_survivor_stays_first() {
    let keys = |step, slot| {
        if slot == 2 && step >= 90 {
            jump_at(90, false, step, go(L))
        } else {
            idle()
        }
    };
    // The last survivor falls during the closing, at its last step, or not at all.
    for falls_at in [None, Some(101), Some(135), Some(130)] {
        let mut game = Hop::new(3, 0);
        let beam = |step| {
            if step == 100 || Some(step) == falls_at {
                HIGH_OR_LOW[usize::from(step == 100)]
            } else {
                None
            }
        };
        script(&mut game, 100, keys, beam);
        assert_eq!((game.decided_at, game.over_at), (100, 0));
        let x = game.player_view(2).pos.x;
        while game.step() < 129 {
            let next = game.step() + 1;
            script(&mut game, next, keys, beam);
            assert!(game.ranking().is_empty());
            assert_eq!((game.decided_at, game.over_at), (100, 0));
            assert_eq!(game.is_active(2), game.hoppers[2].eliminated_at == 0);
        }
        if falls_at != Some(101) {
            assert!(game.player_view(2).pos.x < x, "the survivor still moves");
        }
        script(&mut game, 130, keys, beam);
        assert_eq!((game.decided_at, game.over_at), (100, 130));
        assert_eq!(game.ranking(), [2, 2, 1]);
        script(&mut game, 200, keys, beam);
        let out = falls_at.filter(|&at| at <= 130).unwrap_or(0);
        assert_eq!(game.hoppers[2].eliminated_at, out, "{falls_at:?}");
        assert_eq!(game.ranking(), [2, 2, 1]);
    }
}

/// A standing or jumping player never passes a high beam; the low one is for step 100.
const HIGH_OR_LOW: [Option<Beam>; 2] = [HIGH, LOW];

#[test]
fn solo_ends_at_the_step_of_the_elimination() {
    let mut game = Hop::new(1, 0);
    let beam = |step| if step == 240 { LOW } else { None };
    script(&mut game, 239, |_, _| idle(), beam);
    assert_eq!((game.decided_at, game.over_at), (0, 0));
    assert!(game.ranking().is_empty() && game.is_active(0));
    script(&mut game, 240, |_, _| idle(), beam);
    assert_eq!((game.decided_at, game.over_at), (240, 240));
    assert_eq!(game.ranking(), [1]);
    assert_eq!(
        game.hopper_view(0),
        HopperView {
            eliminated_at: 240,
            place: 1
        }
    );
    assert!(!game.is_active(0));
}

// ---------------------------------------------------------------------------------------------
// Critère 19 : fin de sûreté, et ce que dit la vue de la mort subite.

#[test]
fn versus_ends_at_step_10_800_without_a_pass() {
    let mut game = Hop::new(3, 0);
    script(&mut game, 10_799, |_, _| idle(), |_| None);
    assert!(game.ranking().is_empty() && game.is_active(0));
    script(&mut game, 10_800, |_, _| idle(), |_| None);
    // Nobody won: no step E.
    assert_eq!((game.decided_at, game.over_at), (0, 10_800));
    assert_eq!(game.round_view().survivors, 3);
    assert_eq!(game.ranking(), [1, 1, 1]);
}

/// A game that has reached the end of step `step` with nobody eliminated.
fn at_step(players: usize, step: u32) -> Hop {
    let mut game = Hop::new(players, 0);
    game.step = step;
    game
}

#[test]
fn a_pass_at_step_10_800_counts_before_the_end() {
    let beam = |step| if step == 10_800 { LOW } else { None };
    for (jumpers, ranking, decided) in [
        (2, [1, 1, 3, 3], 0),
        (1, [1, 2, 2, 2], 10_800),
        (0, [1, 1, 1, 1], 10_800),
    ] {
        let mut game = at_step(4, 10_700);
        let keys = |step, slot| {
            if slot < jumpers {
                jump_at(10_790, false, step, idle())
            } else {
                idle()
            }
        };
        script(&mut game, 10_800, keys, beam);
        assert_eq!((game.decided_at, game.over_at), (decided, 10_800));
        assert_eq!(game.ranking(), ranking);
    }
}

#[test]
fn the_safety_end_cuts_the_closing() {
    for (decided, over) in [
        (10_769, 10_799),
        (10_770, 10_800),
        (10_771, 10_800),
        (10_799, 10_800),
    ] {
        let mut game = at_step(2, 10_700);
        let beam = |step| if step == decided { LOW } else { None };
        script(&mut game, over - 1, |_, _| idle(), beam);
        assert_eq!(game.over_at, 0, "decided at {decided}");
        script(&mut game, 10_900, |_, _| idle(), beam);
        assert_eq!((game.decided_at, game.over_at), (decided, over));
    }
}

#[test]
fn solo_never_ends_by_itself() {
    let mut game = Hop::new(1, 0);
    script(&mut game, 12_000, |_, _| idle(), |_| None);
    assert_eq!(game.over_at, 0);
    assert!(!game.round_view().sudden_death);
    assert!(game.is_active(0) && game.ranking().is_empty());
}

#[test]
fn sudden_death_shows_from_step_7_200_in_versus() {
    let mut game = at_step(2, 7_198);
    for (step, shown) in [(7_199, false), (7_200, true), (7_201, true)] {
        script(&mut game, step, |_, _| idle(), |_| None);
        assert_eq!(game.round_view().sudden_death, shown, "step {step}");
    }
    // A round over before stays as it was.
    let mut game = at_step(2, 7_100);
    script(
        &mut game,
        7_300,
        |_, _| idle(),
        |s| {
            if s == 7_150 { LOW } else { None }
        },
    );
    assert_eq!(game.over_at, 7_180);
    assert!(!game.round_view().sudden_death);
}

// ---------------------------------------------------------------------------------------------
// Critère 20 : après la fin, seul le pas change.

#[test]
fn after_the_end_only_the_step_goes_on() {
    for players in [1, 4] {
        let mut game = Hop::new(players, 5);
        let keys = |step, slot| {
            if slot == 0 && players > 1 {
                jump_at(90, false, step, go(R))
            } else {
                go(R)
            }
        };
        script(&mut game, 100, keys, |s| if s == 100 { LOW } else { None });
        while game.over_at == 0 {
            game.play(&vec![go(R); players], None);
        }
        game.beams = [
            Some(BeamAngles { prev: -7, now: 9 }),
            Some(BeamAngles { prev: 30, now: 20 }),
        ];
        // First step after the end: the last move is over, for the bodies and the beams.
        let mut still = game.clone();
        still.beams = [9, 20].map(|now| Some(BeamAngles { prev: now, now }));
        for h in &mut still.hoppers {
            h.body.prev_pos = h.body.pos;
        }
        let mut keys = keys_of(8, 1);
        for _ in 0..300 {
            let inputs = next_inputs(&mut keys[..players]);
            game.advance(&inputs);
            still.step += 1;
            assert_eq!(game, still);
            assert!((0..players).all(|slot| !game.is_active(slot)));
            let beam = game.beam_view(Beam::High).unwrap();
            assert_eq!((beam.angle, beam.prev_angle), (20, 20));
        }
        // Even with a beam in the plane.
        game.play(&vec![idle(); players], LOW);
        still.step += 1;
        assert_eq!(game, still);
    }
}

// ---------------------------------------------------------------------------------------------
// Angles gardés : `now` dans un tour, `prev` à la distance vraiment parcourue.

#[test]
fn the_previous_angle_is_the_way_really_covered() {
    let first = BeamAngles::after(None, 1_024);
    assert_eq!((first.prev, first.now), (1_024, 1_024));
    // Every start, in both directions, below a quarter of a turn per step.
    for before in 0..ANGLE_TURN {
        for way in [-1_023, -200, -1, 0, 1, 85, 1_023] {
            let now = (before + way).rem_euclid(ANGLE_TURN);
            // The way of the step before does not count.
            for prev in [before, before - ANGLE_TURN, before + 40] {
                let angles = BeamAngles::after(Some(BeamAngles { prev, now: before }), now);
                assert_eq!(angles.now, now);
                assert_eq!(angles.now - angles.prev, way, "from {before} by {way}");
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Avec le vrai tirage : premier passage, fin au pas 10 800 (critère 19), angles (critère 21).

/// Turns the beams up to the end of step `to` without the players: nobody is moved nor tested.
fn turn_until(game: &mut Hop, to: u32) {
    while game.step < to {
        game.turn_beams();
        game.step += 1;
    }
}

#[test]
fn the_first_pass_is_a_low_one_at_step_240_and_ends_the_round_of_idle_players() {
    for players in [1, 2, 8] {
        for seed in 0..20 {
            let mut game = Hop::new(players, seed);
            let inputs = vec![idle(); players];
            for step in 1..=239 {
                game.advance(&inputs);
                assert_eq!(game.round_view().survivors as usize, players);
                assert_eq!(game.beam_view(Beam::High), None);
                // The entry starts 120 steps before the pass, a quarter of a turn away.
                let low = game.beam_view(Beam::Low);
                assert_eq!(low.is_some(), step >= 120, "step {step}");
                if step == 120 {
                    let quarter = ANGLE_TURN / 4;
                    assert_eq!(
                        low,
                        Some(BeamView {
                            angle: quarter,
                            prev_angle: quarter,
                            last_pass: 0,
                            next_pass: 240,
                        })
                    );
                }
            }
            game.advance(&inputs);
            assert_eq!((game.passes, game.decided_at), (1, 240));
            assert_eq!(game.round_view().survivors, 0);
            let low = game.beam_view(Beam::Low).unwrap();
            assert_eq!((low.angle, low.last_pass), (ANGLE_TURN / 2, 240));
            let over_at = if players == 1 { 240 } else { 270 };
            while game.step < over_at {
                assert!(game.ranking().is_empty());
                game.advance(&inputs);
            }
            assert_eq!(game.over_at, over_at);
            assert_eq!(game.ranking(), vec![1; players]);

            // Over: the draw stops too, however many passes would have come.
            let end = game.clone();
            for _ in 0..1_000 {
                game.advance(&inputs);
            }
            assert_eq!(game.step, over_at + 1_000);
            assert_eq!((&game.schedule, &game.rng), (&end.schedule, &end.rng));
            assert_eq!(game.round_view(), end.round_view());
            let (now, then) = (game.beam_view(Beam::Low), end.beam_view(Beam::Low));
            let (now, then) = (now.unwrap(), then.unwrap());
            assert_eq!((now.angle, now.prev_angle), (then.angle, then.angle));
        }
    }
}

/// First seed whose versus draw gives `wanted` at step 10 800, and its last pass before it.
fn seed_with(wanted: Option<Beam>) -> (u64, u32) {
    (0..2_000)
        .find_map(|seed| {
            let mut rng = Rng::from_seed(seed);
            let mut schedule = Schedule::new(true, &mut rng);
            let mut last = 0;
            for step in 1..tuning::SAFETY_END_STEP {
                if schedule.advance(step, &mut rng).is_some() {
                    last = step;
                }
            }
            (schedule.advance(tuning::SAFETY_END_STEP, &mut rng) == wanted).then_some((seed, last))
        })
        .expect("a seed among 2 000")
}

#[test]
fn versus_ends_at_step_10_800_with_the_real_draw() {
    for wanted in [None, LOW, HIGH] {
        let (seed, last_pass) = seed_with(wanted);
        let mut game = Hop::new(3, seed);
        // The players come in after the last pass before the end.
        turn_until(&mut game, last_pass);
        let passes = [Beam::Low, Beam::High].map(|beam| game.schedule.next_pass(beam));
        assert_eq!(passes.contains(&10_800), wanted.is_some());
        while game.step < 10_800 {
            assert!(game.ranking().is_empty());
            // Slots 0 and 1 answer the pass, slot 2 does nothing.
            let answer = match wanted {
                Some(Beam::Low) => jump_at(10_799, true, game.step + 1, idle()),
                Some(Beam::High) => down(N),
                None => idle(),
            };
            game.advance(&[answer, answer, idle()]);
        }
        assert_eq!((game.decided_at, game.over_at), (0, 10_800), "{wanted:?}");
        let third = if wanted.is_some() { 3 } else { 1 };
        assert_eq!(game.ranking(), [1, 1, third], "{wanted:?}");
        assert!(game.round_view().sudden_death);
        game.advance(&[idle(); 3]);
        assert_eq!((game.over_at, game.ranking()), (10_800, vec![1, 1, third]));
    }
}

#[test]
fn a_beam_turns_less_than_a_quarter_of_a_turn_per_step() {
    let (mut turned_back, mut widest) = (0, 0);
    for players in [1, 2] {
        for seed in 0..60 {
            let mut game = Hop::new(players, seed);
            // View of the previous step and way of the last move, for each beam.
            let mut before = [(None::<BeamView>, 0); Beam::COUNT];
            while game.step < 12_000 {
                let step = game.step + 1;
                turn_until(&mut game, step);
                for beam in [Beam::Low, Beam::High] {
                    let (last, last_way) = &mut before[beam.index()];
                    let Some(view) = game.beam_view(beam) else {
                        assert_eq!(*last, None, "a beam in play stays in play");
                        continue;
                    };
                    assert!((0..ANGLE_TURN).contains(&view.angle));
                    let way = view.angle - view.prev_angle;
                    if let Some(last) = last {
                        assert_eq!(view.prev_angle.rem_euclid(ANGLE_TURN), last.angle);
                    } else {
                        assert_eq!(way, 0);
                    }
                    assert!(way.abs() < ANGLE_TURN / 4, "seed {seed} step {step}: {way}");
                    widest = widest.max(way.abs());
                    if way != 0 {
                        turned_back += u32::from(way.signum() == -*last_way);
                        *last_way = way.signum();
                    }
                    *last = Some(view);
                }
            }
        }
    }
    std::println!("widest step {widest} of {ANGLE_TURN}, {turned_back} turns back");
    assert!(turned_back > 100, "{turned_back} turns back");
}

// ---------------------------------------------------------------------------------------------
// Critère 15 : ce qui est coupé ne laisse aucune trace.

#[test]
fn a_second_press_in_the_air_does_not_jump_again() {
    for held in [false, true] {
        for second in 2..=42 {
            let mut game = Hop::new(1, 0);
            let mut alone = Hop::new(1, 0);
            for step in 1..=43 {
                // The first press is let go for one step before the second one.
                let first = jump_at(1, held && step + 1 < second, step, idle());
                let input = if step == second {
                    with_jump(PRESS, idle())
                } else {
                    first
                };
                alone.play(&[first], None);
                game.play(&[input], None);
                assert_eq!(body(&game, 0).pos, body(&alone, 0).pos, "{second}");
                assert_eq!(body(&game, 0).vel, body(&alone, 0).vel, "{second}");
                // Too early to be kept in memory until the ground: no trace at all.
                if second <= 36 {
                    assert_eq!(game.checksum(), alone.checksum(), "{second}");
                }
            }
        }
    }
}

#[test]
fn defense_action_and_parry_change_nothing() {
    for seed in 0..5 {
        let mut game = Hop::new(4, seed);
        let mut without = game.clone();
        let mut keys = keys_of(4, seed);
        let mut pressed = 0;
        for step in 1..=1_500 {
            let inputs = next_inputs(&mut keys);
            pressed += inputs.iter().filter(|i| i.defense.pressed).count();
            let cut: Vec<_> = inputs
                .iter()
                .map(|input| StepInput {
                    direction: input.direction,
                    jump: input.jump,
                    ..idle()
                })
                .collect();
            game.play(&inputs, None);
            without.play(&cut, None);
            assert_eq!(game, without, "seed {seed} step {step}");
            assert_eq!(game.checksum(), without.checksum());
            for h in &game.hoppers {
                let b = &h.body;
                assert!(!b.double_jump_ready, "step {step}");
                assert_eq!((b.dash_left, b.dash_cooldown), (0, 0));
                assert_eq!((b.dash_early_at, b.dash_refused_at), (0, 0));
                assert_eq!(b.dash_dir, Direction::default());
                assert!(!matches!(
                    b.pose,
                    Pose::Dash | Pose::DoubleJump | Pose::WallJump | Pose::WallSlide
                ));
            }
        }
        assert!(pressed > 100);
    }
}

#[test]
fn no_double_jump_is_in_reserve_at_the_start() {
    let game = Hop::new(8, 0);
    assert!(game.hoppers.iter().all(|h| !h.body.double_jump_ready));
}

// ---------------------------------------------------------------------------------------------
// Critère 16 : la boîte reste sur la piste.

#[test]
fn the_body_box_never_leaves_the_track() {
    let (mut left, mut right, mut fastest) = (0, 0, 0);
    for seed in 0..20 {
        let mut game = Hop::new(8, seed);
        let mut keys = keys_of(8, seed + 50);
        for step in 1..=3_000 {
            game.play(&next_inputs(&mut keys), None);
            for h in &game.hoppers {
                let b = h.body.body_box();
                assert!(
                    b.min.x >= 58 * PX && b.max.x <= 1_358 * PX && b.max.y <= 600 * PX,
                    "seed {seed} step {step}: {b:?}"
                );
                assert_eq!(h.body.on_ground, b.max.y == 600 * PX);
                left += u32::from(b.min.x == 58 * PX);
                right += u32::from(b.max.x == 1_358 * PX);
                fastest = fastest.max(h.body.vel.x.abs());
            }
        }
    }
    assert!(left > 1_000 && right > 1_000, "{left} left, {right} right");
    assert_eq!(fastest, RUN_SPEED, "full speed reached");
}

#[test]
fn the_end_of_the_track_stops_the_player() {
    for (side, edge) in [(L, LEFTMOST), (R, RIGHTMOST)] {
        for jumps in [false, true] {
            let mut game = Hop::new(1, 0);
            let keys = |step, _| {
                if jumps {
                    jump_at(65, true, step, go(side))
                } else {
                    go(side)
                }
            };
            let mut stopped = 0;
            for step in 1..=100 {
                script(&mut game, step, keys, |_| None);
                let b = body(&game, 0);
                if b.pos.x == edge {
                    stopped += 1;
                    if stopped > 1 {
                        assert_eq!((b.vel.x, b.rem_x), (0, 0), "{side:?} step {step}");
                    }
                }
            }
            assert!(stopped > 20);
            // No wall there: a press in the air is not a wall jump.
            assert!(!body(&game, 0).wall_left && !body(&game, 0).wall_right);
            // And the player leaves at once.
            let back = if side == L { R } else { L };
            solo_steps(&mut game, 1, go(back));
            assert_ne!(body(&game, 0).pos.x, edge);
        }
    }
}

/// A press at the end of a jump is kept until the landing, as in the middle: the forecast of the
/// kit does not know the ends of the track (`GROUND_MARGIN`).
#[test]
fn a_press_before_the_landing_is_kept_at_the_ends_as_in_the_middle() {
    for (held, landing) in [(false, 43), (true, 46)] {
        for press in landing - 8..=landing {
            for side in [L, R] {
                // Vertical state at each step, from a start at `x`.
                let run = |x: i32| -> Vec<_> {
                    let mut game = Hop::new(1, 0);
                    solo_steps(&mut game, 20, go(side));
                    game.hoppers[0].body.place_x(x);
                    (1..=landing + 5)
                        .map(|step| {
                            let input = if step == press {
                                with_jump(PRESS, go(side))
                            } else {
                                // Let go for one step before the second press.
                                jump_at(1, held && step + 1 < press, step, go(side))
                            };
                            game.play(&[input], None);
                            let b = body(&game, 0);
                            (b.pos.y, b.vel.y, b.on_ground, b.buffer_left, b.pose)
                        })
                        .collect()
                };
                let middle = run(708 * PX);
                let jumps_again = !middle[landing as usize].2;
                assert_eq!(
                    jumps_again,
                    press > landing - 6,
                    "held {held}, press {press}"
                );
                for back in (0..=500).step_by(4) {
                    let x = if side == L {
                        LEFTMOST + back * PX
                    } else {
                        RIGHTMOST - back * PX
                    };
                    assert_eq!(
                        run(x),
                        middle,
                        "held {held}, press {press}, {side:?} {back}"
                    );
                }
            }
        }
    }
}

/// The ground longer than the floor drawn changes nothing else: at every step, from the same
/// state, both give the same body, but for a press kept in memory near an end.
#[test]
fn the_longer_ground_only_changes_the_presses_kept_near_the_ends() {
    let drawn = Obstacles {
        solids: Hop::new(1, 0).arena().solids,
    };
    let floor = drawn.solids[0];
    assert_eq!((floor.min.x, floor.max.x), (58 * PX, 1_358 * PX));
    let mut kept = 0;
    for seed in 0..10 {
        let mut game = Hop::new(8, seed);
        let mut keys = keys_of(8, seed + 90);
        for step in 1..=3_000 {
            let inputs = next_inputs(&mut keys);
            let mut other = game.hoppers.clone();
            game.play(&inputs, None);
            for ((h, other), input) in game.hoppers.iter().zip(&mut other).zip(&inputs) {
                other.advance(input, step, &drawn);
                if h == other {
                    continue;
                }
                kept += 1;
                let from_end = (h.body.pos.x - LEFTMOST).min(RIGHTMOST - h.body.pos.x);
                assert!(input.jump.pressed && !h.body.on_ground);
                assert!(from_end < GROUND_MARGIN, "{from_end} from the end");
                other.body.buffer_left = h.body.buffer_left;
                assert_eq!(h, other, "seed {seed} step {step}");
            }
        }
    }
    std::println!("{kept} presses kept near an end");
    assert!(kept > 0);
}

// ---------------------------------------------------------------------------------------------
// Critère 18 : `ranking` et `is_active` d'une manche à quatre.

#[test]
fn ranking_and_activity_of_a_whole_round() {
    let mut game = Hop::new(4, 0);
    // Slot k jumps over the first k passes.
    let keys = |step: u32, slot: usize| {
        let pass = step.div_ceil(100);
        if pass as usize <= slot {
            jump_at(pass * 100 - 10, false, step, idle())
        } else {
            idle()
        }
    };
    for step in 1..=400 {
        script(
            &mut game,
            step,
            keys,
            |s| {
                if s % 100 == 0 { LOW } else { None }
            },
        );
        let over = step >= 330;
        for slot in 0..4 {
            let falls_at = u32::try_from(slot + 1).unwrap() * 100;
            assert_eq!(game.is_active(slot), !over && step < falls_at);
        }
        let ranking = game.ranking();
        if over {
            assert_eq!(ranking, [4, 3, 2, 1]);
        } else {
            assert!(ranking.is_empty(), "step {step}");
        }
    }
    assert_eq!((game.decided_at, game.over_at), (300, 330));
}

// ---------------------------------------------------------------------------------------------
// Déterminisme, somme et taille de l'état.

#[test]
fn same_seed_and_inputs_give_the_same_sums_and_a_clone_resumes() {
    let run = |game: &mut Hop, keys: &mut [Keys], steps: u32| -> Vec<u64> {
        (0..steps)
            .map(|_| {
                let beam = every_60(game.step() + 1);
                game.play(&next_inputs(keys), beam);
                game.checksum()
            })
            .collect()
    };
    let (mut a, mut b) = (Hop::new(8, 9), Hop::new(8, 9));
    let (mut keys_a, mut keys_b) = (keys_of(8, 4), keys_of(8, 4));
    assert_eq!(run(&mut a, &mut keys_a, 70), run(&mut b, &mut keys_b, 70));
    assert!(a.over_at == 0 && a.round_view().survivors < 8);
    let mut saved = a.clone();
    assert_eq!(
        run(&mut a, &mut keys_a, 900),
        run(&mut saved, &mut keys_b, 900)
    );
    assert_eq!(a, saved);
    assert_ne!(a.over_at, 0);
    let other = run(&mut Hop::new(8, 9), &mut keys_of(8, 5), 70);
    assert_ne!(
        other.last(),
        run(&mut Hop::new(8, 9), &mut keys_of(8, 4), 70).last()
    );
    assert_ne!(Hop::new(8, 9).checksum(), Hop::new(8, 10).checksum());
}

/// The same through `advance`, with the draw of the game.
#[test]
fn advance_is_deterministic() {
    let run = |seed| -> Vec<u64> {
        let mut game = Hop::new(8, seed);
        let mut keys = keys_of(8, 4);
        (0..1_000)
            .map(|_| {
                game.advance(&next_inputs(&mut keys));
                game.checksum()
            })
            .collect()
    };
    assert_eq!(run(9), run(9));
    assert_ne!(run(9), run(10));
}

#[test]
fn state_fits_the_budget_with_eight_players() {
    let game = Hop::new(MAX_PLAYERS, 1);
    assert_eq!(game.hoppers.capacity(), MAX_PLAYERS);
    let size = size_of::<Hop>() + game.hoppers.capacity() * size_of::<Hopper>();
    std::println!(
        "Hop {} bytes + 8 x Hopper {} bytes = {size} bytes",
        size_of::<Hop>(),
        size_of::<Hopper>()
    );
    assert!(size <= 4_096, "state is {size} bytes");
}

#[test]
fn every_field_changes_the_checksum() {
    let mut game = Hop::new(2, 1);
    game.beams = [Some(BeamAngles { prev: 1, now: 2 }), None];
    let changes: [Change<Hop>; 13] = [
        ("step", |g| g.step += 1),
        ("rng", |g| g.rng = Rng::from_seed(77)),
        ("hoppers", |g| {
            g.hoppers.pop();
        }),
        ("body", |g| g.hoppers[1].body.pos.x += 1),
        ("eliminated_at", |g| g.hoppers[1].eliminated_at = 1),
        ("place", |g| g.hoppers[0].place = 1),
        ("schedule", |g| {
            g.schedule = Schedule::new(false, &mut Rng::from_seed(1));
        }),
        ("prev", |g| {
            g.beams[0] = Some(BeamAngles { prev: 3, now: 2 })
        }),
        ("now", |g| g.beams[0] = Some(BeamAngles { prev: 1, now: 3 })),
        ("other beam", |g| g.beams.swap(0, 1)),
        ("passes", |g| g.passes = 1),
        ("decided_at", |g| g.decided_at = 1),
        ("over_at", |g| g.over_at = 1),
    ];
    let sum = game.checksum();
    for (name, change) in changes {
        let mut changed = game.clone();
        change(&mut changed);
        assert_ne!(changed.checksum(), sum, "{name}");
    }
}
