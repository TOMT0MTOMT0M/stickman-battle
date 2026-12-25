//! Le bot de Last Stand (spec 013, choix 4), qui reprend le stickman d'un joueur parti.
//!
//! Tâche 12 : il survit (règles 1 à 4). Première règle vraie, première appliquée :
//! 1. éliminé, manche finie, sans contrôle ou en parade ratée : rien ;
//! 2. accroché au rebord : sauter vers la plateforme après 12 pas ;
//! 3. hors de la plateforme : aller vers elle, sauter, puis double saut, en retombant ;
//! 4. trop près du bord, bande annoncée comprise : revenir vers le centre.
//!
//! Les règles 5 (un coup sur un adversaire à portée) et 6 (approcher le plus proche) viennent en
//! tâche 13 : d'ici là, sinon, il ne fait rien.
//!
//! Ce qu'il a le droit de lire est ce que contient [`Sight`], et rien d'autre : `decide` ne reçoit
//! qu'elle. Ni le tirage, ni les entrées des autres, ni un rétrécissement pas encore annoncé.
//!
//! Aucune mémoire : l'entrée du pas 101 se lit dans l'état de la fin du pas 100. Un saut ne se
//! répète pas, car l'état dit qu'il vient d'avoir lieu : il n'est pressé qu'en retombant, et un
//! saut fait monter ; accroché, il fait lâcher le rebord.

use super::{
    ContenderAction, LEDGE_ABOVE, LEDGE_REACH, LastStand, LedgeSide, PARRY_MISSED_STEPS,
    PARRY_STEPS, PX, PlatformView,
};
use crate::STEPS_PER_SECOND;
use crate::collision::CORNER_TOLERANCE;
use crate::geom::{Rect, Vec2};
use crate::input::{Button, Direction, Horizontal, StepInput, Vertical};
use crate::math::{approach, integrate_axis};
use crate::movement::{
    AIR_ACCEL, APEX_GRAVITY, APEX_STEPS, COYOTE_STEPS, DOUBLE_JUMP_SPEED, GRAVITY, RUN_SPEED,
};
use crate::player::BODY_HEIGHT;

/// Steps hanging before the climb, 12 (H, spec 013 choice 4, rule 2): grabbed at step 100, the
/// jump is pressed at step 112.
const LEDGE_WAIT_STEPS: u32 = 12;

/// (H, not in the spec) "Too close to the edge": the middle of the body less than 60 px inside
/// the edge, the one that the announced change will leave. Two bodies wide, and three times the
/// 18 px that the kit needs to stop from 540 px/s; 180 px stay free on the last platform.
const EDGE_MARGIN: i32 = 60 * PX;

/// (H, not in the spec) Off the platform, the double jump goes once the feet are 80 px under its
/// top, the top of the zone of the ledge grab: a bot near enough has just grabbed it instead.
/// Neither too early nor too late:
/// - the flight back is the longest when the fall is cut half-way between its start and the lowest
///   place from which the 160 px of the double jump still reach the ledge (feet 144 px under the
///   top): about 150 px for a fall from the top, less from higher. 80 px is nearly as good;
/// - from there it also lands on the platform without the ledge, which refuses a player hit less
///   than 30 steps ago or who has already used it;
/// - the head only goes under the platform 32 px lower, more than the 25 px of the fastest step:
///   the jump always goes before that.
const DOUBLE_JUMP_DEPTH: i32 = BODY_HEIGHT - LEDGE_ABOVE;

/// (H, not in the spec) With the head under the platform, the bot aims at 12 px beside the flank:
/// half-way in the 24 px of the ledge grab (`LEDGE_REACH`), never under the platform.
const FLANK_GAP: i32 = LEDGE_REACH / 2;

/// The jump is held until this fall speed: the one at the end of the reduced gravity of the apex
/// (spec 001 criterion 8), which needs the button held.
const HOLD_UNTIL: i32 = APEX_GRAVITY * APEX_STEPS as i32;

/// Everything the bot may read: what a player sees, and its own double jump. Built by
/// [`Sight::of`] only, from the state at the end of the last step. Task 13 adds the opponents
/// here (position, facing, action and its age).
struct Sight {
    me: Me,
    /// Its `next_left`, `next_right` and `change_at` only tell a change already announced.
    platform: PlatformView,
}

/// The stickman that the bot plays.
struct Me {
    /// Eliminated, or the round is over: its inputs do not count any more.
    out: bool,
    /// Loss of control after a hit.
    knocked: bool,
    /// The next step is one of a missed parry, whose input the game does not read.
    missed_parry: bool,
    body: Rect,
    pos: Vec2,
    vel: Vec2,
    on_ground: bool,
    /// Steps since it last left the platform, 0 at the end of that very step.
    /// `None` = never left it.
    off_for: Option<u32>,
    ledge_side: LedgeSide,
    /// Steps spent hanging, the step of the grab included, 0 = not hanging.
    hanging_for: u32,
    double_jump_ready: bool,
}

impl Sight {
    /// The only place that reads the game. Panics if `slot` is not below the player count.
    fn of(game: &LastStand, slot: usize) -> Self {
        let c = &game.players[slot];
        // Steps of the action, the next one included. The step after the window starts the missed
        // parry; the step after the missed parry already moves.
        let next_of_action = (game.step + 1).saturating_sub(c.action_since);
        let missed_parry = match c.action {
            ContenderAction::Parry => next_of_action >= PARRY_STEPS,
            ContenderAction::ParryMissed => next_of_action < PARRY_MISSED_STEPS,
            _ => false,
        };
        let hanging_for = match c.ledge_since {
            0 => 0,
            since => game.step - since + 1,
        };
        Self {
            me: Me {
                out: c.eliminated_at != 0 || game.over_at != 0,
                knocked: c.knocked_left > 0,
                missed_parry,
                body: c.body.body_box(),
                pos: c.body.pos,
                vel: c.body.vel,
                on_ground: c.body.on_ground,
                off_for: (c.left_platform_at != 0).then(|| game.step - c.left_platform_at),
                ledge_side: c.ledge_side(),
                hanging_for,
                double_jump_ready: c.body.double_jump_ready,
            },
            platform: game.platform_view(),
        }
    }
}

/// The input of the bot in `slot` for the next step (`MiniGame::bot_input`).
pub(super) fn input(game: &LastStand, slot: usize) -> StepInput {
    decide(&Sight::of(game, slot))
}

/// The rules of the choice 4, the first true one applies.
fn decide(Sight { me, platform }: &Sight) -> StepInput {
    // Rule 1.
    if me.out || me.knocked || me.missed_parry {
        return StepInput::default();
    }
    // Rule 2.
    if me.hanging_for > 0 {
        return if me.hanging_for < LEDGE_WAIT_STEPS {
            StepInput::default()
        } else {
            climb(me.ledge_side)
        };
    }
    // Rule 3. In the air above the platform, it lands by itself: rule 4 is enough.
    let above = me.body.max.y <= platform.top
        && me.body.max.x > platform.left
        && me.body.min.x < platform.right;
    if !me.on_ground && !above {
        return come_back(me, platform);
    }
    // Rule 4.
    if me.pos.x < platform.next_left + EDGE_MARGIN {
        return steer(Horizontal::Right);
    }
    if me.pos.x > platform.next_right - EDGE_MARGIN {
        return steer(Horizontal::Left);
    }
    // Rules 5 and 6: task 13.
    StepInput::default()
}

/// Rule 2: the jump that climbs, towards the platform.
fn climb(side: LedgeSide) -> StepInput {
    StepInput {
        jump: Button {
            pressed: true,
            held: true,
        },
        ..steer(match side {
            LedgeSide::Left => Horizontal::Right,
            LedgeSide::Right => Horizontal::Left,
            LedgeSide::None => Horizontal::None,
        })
    }
}

/// Rule 3: off the platform, in the air.
///
/// Steering: towards the platform; but with the head under its underside, only up to its flank,
/// and out of there when already under it, since a jump would only meet the underside.
///
/// Jumping, only while falling and never where the head would meet the underside: at once just
/// after walking off (or when the ground has just gone), which the coyote time makes a jump from
/// the ground, the double jump kept; then the double jump, `DOUBLE_JUMP_DEPTH` under the top.
/// Touching the flank recharges it, and the same press is then a wall jump.
fn come_back(me: &Me, platform: &PlatformView) -> StepInput {
    let on_the_left = me.pos.x < platform.left + (platform.right - platform.left) / 2;
    // From the flank of its side to the body, negative under or above the platform; its speed
    // towards the platform.
    let (gap, speed, towards, away) = if on_the_left {
        (
            platform.left - me.body.max.x,
            me.vel.x,
            Horizontal::Right,
            Horizontal::Left,
        )
    } else {
        (
            me.body.min.x - platform.right,
            -me.vel.x,
            Horizontal::Left,
            Horizontal::Right,
        )
    };
    // The gap left once it has braked.
    let rest = i64::from(gap) - braking_distance(speed.max(0));
    let head_under = me.body.min.y >= platform.bottom;
    let horizontal = if !head_under || rest > i64::from(FLANK_GAP) {
        towards
    } else if rest >= 0 {
        Horizontal::None
    } else {
        away
    };
    let clear = if head_under {
        rest >= 0 || jump_clears(gap, speed, me.body.min.y - platform.bottom)
    } else {
        gap >= 0
    };
    let just_left = me
        .off_for
        .is_some_and(|steps| steps < u32::from(COYOTE_STEPS));
    let low = me.body.max.y >= platform.top + DOUBLE_JUMP_DEPTH;
    let pressed = me.vel.y > 0 && clear && (just_left || (low && me.double_jump_ready));
    StepInput {
        jump: Button {
            pressed,
            held: pressed || me.vel.y <= HOLD_UNTIL,
        },
        ..steer(horizontal)
    }
}

/// Units covered until a full stop, from `speed` units per second, braked by the kit in the air
/// (`AIR_ACCEL` per step, spec 001 criterion 2): 18 px from 540 px/s, 112 from 1 350.
fn braking_distance(speed: i32) -> i64 {
    let speed = i64::from(speed);
    speed * speed / (2 * i64::from(AIR_ACCEL) * i64::from(STEPS_PER_SECOND))
}

/// Too fast to stop before the flank: whether a double jump now still passes, steering away. True
/// if the head, `depth` units under the underside, never comes up to it; or if the body is then
/// beside the platform, but for the overlap that the corner correction of the kit clears. Moved as
/// the kit does (`integrate_axis`), but for the remainders of the body, under one unit, which
/// start at 0.
fn jump_clears(mut gap: i32, speed: i32, mut depth: i32) -> bool {
    // The speed away from the platform makes the gap grow.
    let (mut out, mut vy) = (-speed, -DOUBLE_JUMP_SPEED);
    let (mut rem_x, mut rem_y) = (0, 0);
    while vy < 0 && depth >= 0 {
        let v0 = (out, vy);
        out = approach(out, RUN_SPEED, AIR_ACCEL);
        vy += GRAVITY;
        (gap, rem_x) = integrate_axis(gap, rem_x, v0.0, out);
        (depth, rem_y) = integrate_axis(depth, rem_y, v0.1, vy);
    }
    depth >= 0 || gap >= -CORNER_TOLERANCE
}

fn steer(horizontal: Horizontal) -> StepInput {
    StepInput {
        direction: Direction {
            horizontal,
            vertical: Vertical::None,
        },
        ..StepInput::default()
    }
}
