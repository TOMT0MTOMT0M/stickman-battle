//! Le bot de Last Stand (spec 013, choix 4), qui reprend le stickman d'un joueur parti.
//!
//! Il survit d'abord (règles 1 à 4, tâche 12), il attaque ensuite (règles 5 et 6, tâche 13).
//! Première règle vraie, première appliquée :
//! 1. éliminé, manche finie, sans contrôle ou en parade ratée : rien ;
//! 2. accroché au rebord : sauter vers la plateforme après 12 pas ;
//! 3. hors de la plateforme : aller vers elle, sauter, puis double saut, en retombant ;
//! 4. trop près du bord, bande annoncée comprise : revenir vers le centre ;
//! 5. un adversaire à portée devant lui, et 30 pas sans attaque : un coup normal, jamais chargé ;
//! 6. sinon, approcher l'adversaire en jeu le plus proche, sans quitter la zone sûre.
//!
//! Dans une arène à étages (spec 016), le niveau d'un joueur est l'étage sous ses pieds, qu'un saut
//! sur place ne change pas. La règle 6 vise d'abord un adversaire du même niveau ; et debout sur un
//! étage, si sa cible est d'un niveau plus bas, le bot en descend en courant vers l'extérieur.
//! Il ne sait pas monter : seul sous un joueur perché, il l'attend. Une arène dont la plateforme
//! principale n'est pas plate (Les Marches) lui est encore interdite.
//!
//! Il ne presse Action qu'un pas et ne presse jamais Parade. Une charge commencée par l'humain
//! qu'il remplace part donc à son premier pas : il ne la tient pas.
//!
//! Ce qu'il a le droit de lire est ce que contient [`Sight`], et rien d'autre : `decide` ne reçoit
//! qu'elle. Ni le tirage, ni les entrées des autres, ni un rétrécissement pas encore annoncé.
//!
//! Aucune mémoire : l'entrée du pas 101 se lit dans l'état de la fin du pas 100. Un saut ne se
//! répète pas, car l'état dit qu'il vient d'avoir lieu : il n'est pressé qu'en retombant, et un
//! saut fait monter ; accroché, il fait lâcher le rebord. Un coup non plus : l'état dit depuis
//! quand le bot n'attaque plus.

use super::{
    ContenderAction, LEDGE_ABOVE, LEDGE_REACH, LastStand, LedgeSide, PARRY_MISSED_STEPS,
    PARRY_STEPS, PX, PlatformView, STRIKE_REACH,
};
use crate::collision::CORNER_TOLERANCE;
use crate::geom::{Rect, Vec2};
use crate::input::{Button, Direction, Horizontal, StepInput, Vertical};
use crate::math::{approach, integrate_axis};
use crate::movement::{
    AIR_ACCEL, APEX_GRAVITY, APEX_STEPS, COYOTE_STEPS, DOUBLE_JUMP_SPEED, GRAVITY, GROUND_ACCEL,
    RUN_SPEED,
};
use crate::player::{BODY_HEIGHT, BODY_WIDTH, Facing};
use crate::{MAX_PLAYERS, STEPS_PER_SECOND};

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

/// Steps without a strike before the next one, 30 (H, spec 013 choice 4, rule 5). Read as 30 whole
/// steps between the last step of a strike and the next press, also when a hit cancelled it: a
/// strike pressed at step 100 ends at step 121, the next one is pressed at step 153.
const STRIKE_WAIT_STEPS: u32 = 30;

/// A strike touches a standing opponent whose middle is less than this in front of the middle of
/// the bot: its 90 px, then half a body.
const TOUCH_REACH: i32 = STRIKE_REACH + BODY_WIDTH / 2;

/// Everything the bot may read: what a player sees, and its own double jump. Built by
/// [`Sight::of`] only, from the state at the end of the last step.
struct Sight {
    me: Me,
    /// The opponents in play, by slot; `None` for the bot, the eliminated ones and past the
    /// player count.
    opponents: [Option<Opponent>; MAX_PLAYERS],
    /// Its `next_left`, `next_right` and `change_at` only tell a change already announced.
    platform: PlatformView,
}

/// The rules need nothing else of an opponent; they may also read its facing, its action and its
/// age, and nothing more.
#[derive(Clone, Copy)]
struct Opponent {
    /// Its feet.
    pos: Vec2,
    /// See `level_of`.
    level: i32,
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
    /// See `level_of`.
    level: i32,
    vel: Vec2,
    facing: Facing,
    /// Steps since its last action ended, 0 during an action. Also counts a parry of the replaced
    /// player, which only makes the bot wait a little more.
    neutral_for: u32,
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
        // After a successful parry, `action_since` is one more than the current step. A hit only
        // changes it when it cancels an action, which ends there.
        let neutral_for = match c.action {
            ContenderAction::Neutral => game.step.saturating_sub(c.action_since),
            _ => 0,
        };
        let mut opponents = [None; MAX_PLAYERS];
        for (other, (seen, c)) in opponents.iter_mut().zip(&game.players).enumerate() {
            if other != slot && c.eliminated_at == 0 {
                *seen = Some(Opponent {
                    pos: c.body.pos,
                    level: level_of(game, &c.body.body_box()),
                });
            }
        }
        Self {
            opponents,
            me: Me {
                out: c.eliminated_at != 0 || game.over_at != 0,
                knocked: c.knocked_left > 0,
                missed_parry,
                body: c.body.body_box(),
                pos: c.body.pos,
                level: level_of(game, &c.body.body_box()),
                vel: c.body.vel,
                facing: c.body.facing,
                neutral_for,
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

/// The level of a player whose box is `body` (spec 013 choice 4): the top of the highest floor
/// plumb under it, its feet on it or above; else the one of the platform, also beside it. A jump
/// on the spot does not change it. Without an upper floor, everyone has the same.
fn level_of(game: &LastStand, body: &Rect) -> i32 {
    (0..)
        .map_while(|index| game.upper_floor_view(index))
        .filter(|floor| {
            body.max.y <= floor.top && body.max.x > floor.left && body.min.x < floor.right
        })
        .map(|floor| floor.top)
        .fold(game.platform_view().top, i32::min)
}

/// The input of the bot in `slot` for the next step (`MiniGame::bot_input`).
pub(super) fn input(game: &LastStand, slot: usize) -> StepInput {
    decide(&Sight::of(game, slot))
}

/// The rules of the choice 4, the first true one applies.
fn decide(sight: &Sight) -> StepInput {
    let Sight {
        me,
        opponents,
        platform,
    } = sight;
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
    // Rule 5.
    let in_play = || opponents.iter().flatten().copied();
    if me.neutral_for >= STRIKE_WAIT_STEPS && in_play().any(|them| me.touches(them.pos)) {
        return StepInput {
            action: Button {
                pressed: true,
                held: true,
            },
            ..StepInput::default()
        };
    }
    // Rule 6. Those of its level first: a nearer one on another floor may be out of reach. Then the
    // first of the nearest ones: the smallest slot.
    let target =
        in_play().min_by_key(|them| (them.level != me.level, distance_squared(me.pos, them.pos)));
    match target {
        None => StepInput::default(),
        // Downwards, y grows.
        Some(them) if me.on_ground && them.level > me.level => come_down(me, platform),
        Some(them) => approach_opponent(me, them.pos, platform),
    }
}

impl Me {
    /// `x` is in front of the bot, close enough for a strike, whatever the height. A body that
    /// overlaps the middle of the bot is in front of it on both sides.
    fn has_in_front(&self, x: i32) -> bool {
        let ahead = match self.facing {
            Facing::Right => x - self.pos.x,
            Facing::Left => self.pos.x - x,
        };
        ahead > -BODY_WIDTH / 2 && ahead < TOUCH_REACH
    }

    /// A normal strike would touch now the opponent whose feet are at `them`, seen as a standing
    /// body.
    fn touches(&self, them: Vec2) -> bool {
        self.has_in_front(them.x)
            && them.y > self.body.min.y
            && them.y - BODY_HEIGHT < self.body.max.y
    }
}

fn distance_squared(a: Vec2, b: Vec2) -> i64 {
    let (dx, dy) = (
        i64::from(b.x) - i64::from(a.x),
        i64::from(b.y) - i64::from(a.y),
    );
    dx * dx + dy * dy
}

/// Rule 6: towards the opponent whose feet are at `them`, until a strike reaches it, or until the
/// edge: out of the reach of rule 4, or the two rules would take turns and the bot would tremble.
///
/// - In front and in reach: still.
/// - Out of reach: it runs only where it could still stop at full speed before the margin. This
///   does not depend on a slower speed, so that a bot that has stopped there does not start again
///   by small steps. It then stands at most 87 px inside the edge, and still reaches an opponent
///   with a pixel on it (101 px, for a reach of 104).
/// - In reach but behind: one step is enough to turn. Without the few px that it takes before the
///   margin, first one towards the middle.
fn approach_opponent(me: &Me, them: Vec2, platform: &PlatformView) -> StepInput {
    if me.has_in_front(them.x) {
        return StepInput::default();
    }
    // Room before the margin of rule 4, and speed, on the side of the opponent.
    let (room, speed, towards, away) = if them.x > me.pos.x {
        (
            platform.next_right - EDGE_MARGIN - me.pos.x,
            me.vel.x,
            Horizontal::Right,
            Horizontal::Left,
        )
    } else {
        (
            me.pos.x - platform.next_left - EDGE_MARGIN,
            -me.vel.x,
            Horizontal::Left,
            Horizontal::Right,
        )
    };
    let room = i64::from(room);
    let near = i64::from(them.x - me.pos.x).abs() < i64::from(TOUCH_REACH);
    if near {
        steer(if room >= one_more_step(speed) {
            towards
        } else {
            away
        })
    } else if room >= one_more_step(speed.max(RUN_SPEED)) {
        steer(towards)
    } else {
        StepInput::default()
    }
}

/// Rule 6, from an upper floor towards an opponent of a lower level: off it by the outside, on the
/// side of the middle of the platform where the bot is, the exact middle to the right. Running that
/// way does not change the side; a bot taken over while it runs across the middle turns once, when
/// it has passed it braking. The fall ends on the platform: past the floor, rules 4 and 6 steer
/// again.
fn come_down(me: &Me, platform: &PlatformView) -> StepInput {
    let middle = platform.left + (platform.right - platform.left) / 2;
    steer(if me.pos.x < middle {
        Horizontal::Left
    } else {
        Horizontal::Right
    })
}

/// At most, units covered by one more step steered, from `speed` units per second in that
/// direction, then the braking: 27 px at full speed, 5 px from rest.
fn one_more_step(speed: i32) -> i64 {
    let next = speed.max((speed + GROUND_ACCEL).min(RUN_SPEED)).max(0);
    i64::from(next / STEPS_PER_SECOND) + braking_distance(next)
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
