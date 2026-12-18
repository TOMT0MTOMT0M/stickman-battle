//! Kit de mouvement des tâches 5 et 6 (spec 001, critères 1 à 17) : course, contrôle en l'air,
//! saut, double saut, coyote time, buffer de saut et sa prévision, gravité réduite au sommet,
//! dash, dash-saut, vitesses au-dessus de 540 px/s et bunnyhop, et les poses qui en découlent
//! (ADR 0006 section 3).
//!
//! Un pas suit l'ordre du critère 24 : le dash, puis les sauts, puis la gravité et la vitesse,
//! puis les collisions horizontales et verticales, puis la détection des surfaces, qui sert au
//! pas suivant. La glissade (7a), les murs et le plafond (7b) s'y ajouteront.
//!
//! Compter les images (convention de la spec) : le contact détecté à la fin du pas N sert au
//! pas N + 1. Les compteurs de fenêtre (`coyote_left`, `buffer_left`) sont lus, puis baissés
//! de 1, au début des sauts : un compteur mis à k pendant le pas N est lu non nul aux pas
//! N + 1 à N + k. Coyote time : sol perdu à la fin du pas 100, saut du sol aux pas 101 à 105.
//! Buffer : appui au pas 195, saut au pas 196 à 201 si le sol est détecté à la fin du pas
//! précédent, donc au plus tard pour un atterrissage à la fin du pas 200. Dash : déclenché au
//! pas 300, il déplace le stickman aux pas 300 à 308 (`dash_left` vaut 9 au déclenchement et
//! baisse de 1 après chaque pas de dash). Bunnyhop : atterrissage détecté à la fin du pas 200,
//! `landed_at` = 200, fenêtre aux pas 201 à 205.

use crate::UNITS_PER_PIXEL;
use crate::collision::{Obstacles, move_and_collide};
use crate::geom::Vec2;
use crate::input::{Direction, Horizontal, StepInput, Vertical};
use crate::math::{accel_per_step, approach, percent};
use crate::player::{DASH_COOLDOWN_STEPS, PlayerState, Pose};
use crate::trig::{ANGLE_TURN, cos, project, sin};

const PX: i32 = UNITS_PER_PIXEL;

/// Running speed, 540 px/s (criterion 1).
pub(crate) const RUN_SPEED: i32 = 540 * PX;
/// Speed change per step on the ground, 180 px/s (criterion 1).
pub(crate) const GROUND_ACCEL: i32 = 180 * PX;
/// Speed change per step in the air, 135 px/s (criterion 2).
pub(crate) const AIR_ACCEL: i32 = 135 * PX;
/// Gravity, 3 200 px/s², i.e. 13 653 per step (criterion 3, ADR 0002).
pub(crate) const GRAVITY: i32 = accel_per_step(3200);
/// Fall speed cap, 1 500 px/s (criterion 3).
pub(crate) const MAX_FALL: i32 = 1500 * PX;
/// Jump take-off speed, 1 131 px/s (criterion 4).
pub(crate) const JUMP_SPEED: i32 = 1131 * PX;
/// Double jump take-off speed, 1 012 px/s (criterion 5).
pub(crate) const DOUBLE_JUMP_SPEED: i32 = 1012 * PX;
/// Coyote time, 5 images (criterion 6).
pub(crate) const COYOTE_STEPS: u8 = 5;
/// Jump buffer, 6 images (criterion 7).
pub(crate) const BUFFER_STEPS: u8 = 6;
/// Reduced gravity at the apex (H), 1 600 px/s², i.e. 6 827 per step (criterion 8).
pub(crate) const APEX_GRAVITY: i32 = accel_per_step(1600);
/// Reduced gravity lasts 6 images at most (criterion 8).
pub(crate) const APEX_STEPS: u8 = 6;
/// (H) Steps during which `Land` is shown when nothing else happens, then `Idle`. No source
/// gives it: 6 is the longest squash of the style guide (4 to 6 images), so the squash that
/// Godot draws from `landed_at` never outlasts the pose.
pub(crate) const LAND_POSE_STEPS: u32 = 6;

/// Dash speed, 1 600 px/s, along the dash direction (criterion 10).
pub(crate) const DASH_SPEED: i32 = 1600 * PX;
/// The dash moves the stickman during 9 images, 240 px (criterion 10).
pub(crate) const DASH_STEPS: u8 = 9;
/// (H) End of a dash without a jump: horizontal speed brought back to 540 px/s at most,
/// vertical speed to 0 (criterion 13, J3).
pub(crate) const DASH_END_SPEED: i32 = RUN_SPEED;
/// Excess above 540 px/s, direction held, on the ground: falls by 4 000 px/s², i.e. 17 067
/// per step (criterion 15).
pub(crate) const GROUND_EXCESS_DECEL: i32 = accel_per_step(4000);
/// (H) In the air, the excess only falls above 864 px/s (criterion 15, J1)...
pub(crate) const AIR_EXCESS_FROM: i32 = BUNNYHOP_CAP;
/// ...by 1 200 px/s², i.e. 5 120 per step (criterion 15).
pub(crate) const AIR_EXCESS_DECEL: i32 = accel_per_step(1200);
/// Bunnyhop window: a jump from the ground in the 5 images after the landing (criterion 16).
pub(crate) const BUNNYHOP_STEPS: u32 = 5;
/// Bunnyhop take-off: speed + 8 % (criterion 16), percentage of criterion 25.
pub(crate) const BUNNYHOP_PERCENT: u32 = 108;
/// Bunnyhop cap, 864 px/s (criterion 16).
pub(crate) const BUNNYHOP_CAP: i32 = 864 * PX;
/// (H) Missed bunnyhop, direction held: the excess starts falling on the ground at the end of
/// image 5 of the landing (criterion 17). Images 1 to 4 keep it.
pub(crate) const GROUND_EXCESS_FROM_IMAGE: u32 = 5;

/// What the jump phase of a step did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Jump {
    None,
    /// From the ground, during the coyote time or out of the buffer.
    Ground,
    Double,
}

/// Movement of one player for one step, from the dash to the pose (criterion 24). The caller
/// has already copied `pos` into `prev_pos` and updated `facing`; it then handles the cooldown
/// and the bounds.
pub(crate) fn step(player: &mut PlayerState, input: &StepInput, obstacles: &Obstacles, step: u32) {
    // Read before anything changes: contacts of the end of the previous step, and the vertical
    // speed the step begins with (criterion 8).
    let was_on_ground = player.on_ground;
    let start_vy = player.vel.y;

    // Dash: started, or pressed during the cooldown.
    let dash_started = dash(player, input, step);

    // Jumps. A jump during the dash is a dash-jump, which ends the dash (criterion 14). v0 is
    // the speed after them (ADR 0002).
    let jump = jumps(player, input, obstacles, step);
    if jump != Jump::None {
        player.dash_left = 0;
    }
    let dashing = player.dash_left > 0;
    let v0 = player.vel;

    // Gravity and speed: v1. The dash cuts gravity and keeps its speed (criterion 10).
    let v1 = if dashing {
        v0
    } else {
        Vec2 {
            x: horizontal_speed(player, input, jump, step),
            y: vertical_speed(player, input, start_vy, jump),
        }
    };

    // Collisions, horizontal then vertical, and the contacts for the next step. Against a
    // surface, the blocked component of the dash goes to 0 (spec, edge cases) and (H) stays
    // there, the obstacle passed included: the next steps of the dash move with `vel`.
    move_and_collide(player, obstacles, v0, v1);

    // End of the dash without a jump, after its 9th move (criterion 13).
    if dashing {
        player.dash_left -= 1;
        if player.dash_left == 0 {
            player.vel = Vec2 {
                x: player.vel.x.clamp(-DASH_END_SPEED, DASH_END_SPEED),
                y: 0,
            };
        }
    }

    // What the new contacts change. Read from the detected contacts, never from the speed: a
    // move that ends exactly in contact keeps its speed for one step (ADR 0002).
    if player.on_ground {
        player.coyote_left = 0;
        player.apex_left = 0;
    }
    if player.on_ground || player.wall_left || player.wall_right {
        player.double_jump_ready = true;
    }
    // No coyote time after a jump, nor after a dash upwards, diagonals included (criterion 6).
    // (H) A dash sideways or downwards off a ledge opens it, like a walk.
    let dash_up = dashing && player.dash_dir.vertical == Vertical::Up;
    if was_on_ground && !player.on_ground && jump == Jump::None && !dash_up {
        player.coyote_left = COYOTE_STEPS;
    }
    // (H) A landing during a dash counts too: the bunnyhop window opens, the pose stays Dash.
    let landed = !was_on_ground && player.on_ground;
    if landed {
        player.landed_at = step;
    }

    choose_pose(player, input, jump, dashing, dash_started, landed, step);
}

/// Dash phase (criteria 10 and 12, spec edge cases). Defense pressed with the cooldown at 0
/// starts a dash towards the held direction, or where the stickman faces without one. Pressed
/// during the cooldown, it is refused and `dash_early_at` takes the step (J19). Returns true
/// when a dash starts. The refusal for lack of room arrives at task 7a.
fn dash(player: &mut PlayerState, input: &StepInput, step: u32) -> bool {
    if !input.defense.pressed {
        return false;
    }
    if player.dash_cooldown != 0 {
        player.dash_early_at = step;
        return false;
    }
    let dir = if input.direction == Direction::default() {
        Direction {
            horizontal: player.facing.horizontal(),
            vertical: Vertical::None,
        }
    } else {
        input.direction
    };
    player.dash_dir = dir;
    player.dash_cooldown = DASH_COOLDOWN_STEPS;
    player.dash_left = DASH_STEPS;
    // The speed of the dash replaces the previous one, an excess above 540 px/s included (J15).
    player.vel = dash_velocity(dir);
    // No reduced gravity after a dash alone (criterion 8).
    player.apex_left = 0;
    // (H) A dash upwards, diagonals included, closes a coyote time already open, as a jump
    // does: it never gives one more jump than the same dash from the ground (criterion 6).
    if dir.vertical == Vertical::Up {
        player.coyote_left = 0;
    }
    // (H) A jump kept in memory is dropped: a jump during the dash is always a dash-jump, never
    // kept in memory (spec, edge cases).
    player.buffer_left = 0;
    true
}

/// Speed of a dash towards `dir`, one of the 8 directions: 1 600 px/s along it, projected on
/// each axis with the integer sine (ADR 0002). y grows downwards.
pub(crate) fn dash_velocity(dir: Direction) -> Vec2 {
    let eighth = match (dir.horizontal, dir.vertical) {
        (Horizontal::Right, Vertical::None) => 0,
        (Horizontal::Right, Vertical::Down) => 1,
        (Horizontal::None, Vertical::Down) => 2,
        (Horizontal::Left, Vertical::Down) => 3,
        (Horizontal::Left, Vertical::None) => 4,
        (Horizontal::Left, Vertical::Up) => 5,
        (Horizontal::None, Vertical::Up) => 6,
        (Horizontal::Right, Vertical::Up) => 7,
        (Horizontal::None, Vertical::None) => unreachable!("a dash always has a direction"),
    };
    let angle = eighth * ANGLE_TURN / 8;
    Vec2 {
        x: project(DASH_SPEED, cos(angle)),
        y: project(DASH_SPEED, sin(angle)),
    }
}

/// The landing was detected at the end of one of the `images` steps before `step`. Tests 0
/// first: `landed_at` = 0 means never (ADR 0006 section 3).
fn landed_within(player: &PlayerState, step: u32, images: u32) -> bool {
    player.landed_at != 0 && step - player.landed_at <= images
}

/// Take-off speed of a bunnyhop (criterion 16): + 8 %, capped at 864 px/s. Above the cap,
/// neither gain nor loss (spec, edge cases).
fn bunnyhop(v: i32) -> i32 {
    if v.abs() >= BUNNYHOP_CAP {
        v
    } else {
        percent(v, BUNNYHOP_PERCENT).clamp(-BUNNYHOP_CAP, BUNNYHOP_CAP)
    }
}

/// Jump phase. Priority (spec, edge cases): ground or coyote time, then wall (task 7b), then
/// the buffer if the ground is coming, then the double jump. Jumps start on `pressed`. During
/// a dash, a press is a dash-jump: from the ground or the coyote time, otherwise with the
/// double jump, never kept in memory (the dash has emptied the buffer). It keeps the speed of
/// the dash on x (criterion 14).
fn jumps(player: &mut PlayerState, input: &StepInput, obstacles: &Obstacles, step: u32) -> Jump {
    let pressed = input.jump.pressed;
    let dashing = player.dash_left > 0;
    // A press means the button was let go since the previous step: the reduced gravity of the
    // current jump stops for good (ADR 0006 section 2). A new jump below arms its own.
    if pressed {
        player.apex_left = 0;
    }
    let coyote = player.coyote_left > 0;
    player.coyote_left = player.coyote_left.saturating_sub(1);
    let buffered = player.buffer_left > 0;
    player.buffer_left = player.buffer_left.saturating_sub(1);

    let jump = if (player.on_ground && (pressed || buffered)) || (pressed && coyote) {
        Jump::Ground
    } else if pressed {
        // (H) "En descente" read strictly: a vertical speed of 0 is not a descent.
        if !dashing && player.vel.y > 0 && ground_within_buffer(player, obstacles) {
            player.buffer_left = BUFFER_STEPS;
            Jump::None
        } else if player.double_jump_ready {
            Jump::Double
        } else {
            Jump::None
        }
    } else if buffered && player.buffer_left == 0 && player.double_jump_ready {
        // The ground was foreseen but not reached: the double jump kept in reserve goes at the
        // step after the 6 images.
        Jump::Double
    } else {
        Jump::None
    };

    match jump {
        Jump::None => return Jump::None,
        Jump::Ground => {
            player.vel.y = -JUMP_SPEED;
            // Bunnyhop: a jump from the ground in the 5 images after the landing, the buffer
            // included (criterion 16). (H) The bonus applies to the speed of the moment, not
            // to the landing speed: below 540 px/s, the run may have sped up since the landing.
            if landed_within(player, step, BUNNYHOP_STEPS) {
                player.vel.x = bunnyhop(player.vel.x);
            }
        }
        Jump::Double => {
            player.vel.y = -DOUBLE_JUMP_SPEED;
            player.double_jump_ready = false;
        }
    }
    player.coyote_left = 0;
    player.buffer_left = 0;
    player.apex_left = APEX_STEPS;
    jump
}

/// Buffer forecast (spec, edge cases): the step of the press and the 5 next ones, with a
/// constant horizontal speed, plain gravity, the fall cap and the same collisions. True if
/// the ground is detected at the end of one of them.
fn ground_within_buffer(player: &PlayerState, obstacles: &Obstacles) -> bool {
    let mut ghost = player.clone();
    let vx = player.vel.x;
    for _ in 0..BUFFER_STEPS {
        let v0 = Vec2 {
            x: vx,
            y: ghost.vel.y,
        };
        let v1 = Vec2 {
            x: vx,
            y: (ghost.vel.y + GRAVITY).min(MAX_FALL),
        };
        move_and_collide(&mut ghost, obstacles, v0, v1);
        if ghost.on_ground {
            return true;
        }
    }
    false
}

/// Horizontal speed after the accelerations. Up to 540 px/s (criteria 1 and 2): towards
/// ±540 px/s with a direction, towards 0 without, by 180 px/s per step on the ground and 135
/// in the air. "On the ground" is the contact detected at the end of the previous step, the
/// step of a jump from the ground included (H).
///
/// Above 540 px/s (criterion 15 and spec edge cases):
/// - direction held: on the ground, the excess falls by 4 000 px/s², from the end of image 5
///   of the landing (criterion 17); in the air, by 1 200 px/s², above 864 px/s only. (H) The
///   step of a jump counts as the air here, so that a jump leaves at its take-off speed;
/// - no direction: the normal braking, but none on the ground during the bunnyhop window
///   (H: above 540 px/s only, as the edge case says);
/// - opposite direction: the normal braking, the bunnyhop window included.
fn horizontal_speed(player: &PlayerState, input: &StepInput, jump: Jump, step: u32) -> i32 {
    let v = player.vel.x;
    let sign = match input.direction.horizontal {
        Horizontal::None => 0,
        Horizontal::Left => -1,
        Horizontal::Right => 1,
    };
    let ground = player.on_ground;
    if sign != 0 && v * sign > RUN_SPEED {
        if ground && jump == Jump::None {
            if landed_within(player, step, GROUND_EXCESS_FROM_IMAGE - 1) {
                v
            } else {
                approach(v, sign * RUN_SPEED, GROUND_EXCESS_DECEL)
            }
        } else if v * sign > AIR_EXCESS_FROM {
            approach(v, sign * AIR_EXCESS_FROM, AIR_EXCESS_DECEL)
        } else {
            v
        }
    } else if sign == 0
        && ground
        && v.abs() > RUN_SPEED
        && landed_within(player, step, BUNNYHOP_STEPS)
    {
        v
    } else {
        let accel = if ground { GROUND_ACCEL } else { AIR_ACCEL };
        approach(v, sign * RUN_SPEED, accel)
    }
}

/// Vertical speed after gravity (criteria 3 and 8). The reduced gravity needs the button held,
/// a step that begins with a vertical speed of 0 or downwards, and no jump in this step.
fn vertical_speed(player: &mut PlayerState, input: &StepInput, start_vy: i32, jump: Jump) -> i32 {
    if !input.jump.held {
        player.apex_left = 0;
    }
    let gravity = if jump == Jump::None && player.apex_left > 0 && start_vy >= 0 {
        player.apex_left -= 1;
        APEX_GRAVITY
    } else {
        GRAVITY
    };
    (player.vel.y + gravity).min(MAX_FALL)
}

/// Pose at the end of the step, after the contacts (ADR 0006 section 3). `pose_since` starts
/// again on a new pose, on every jump and on every dash.
fn choose_pose(
    player: &mut PlayerState,
    input: &StepInput,
    jump: Jump,
    dashed: bool,
    dash_started: bool,
    landed: bool,
    step: u32,
) {
    // (H) Run follows the held direction, not the speed: the pose changes at the press.
    let running = input.direction.horizontal != Horizontal::None;
    let pose = match jump {
        Jump::Ground => Pose::Jump,
        // A dash-jump in the air uses the double jump and shows its pose (J21).
        Jump::Double => Pose::DoubleJump,
        // (H) Every step that the dash moves, the 9th included, whose end already brings the
        // speed back to 540 px/s.
        Jump::None if dashed => Pose::Dash,
        Jump::None if player.on_ground => {
            if running {
                // J20: with a direction, Run at once, the squash is drawn from `landed_at`.
                Pose::Run
            } else if landed
                || (player.pose == Pose::Land && step - player.pose_since < LAND_POSE_STEPS)
            {
                Pose::Land
            } else {
                Pose::Idle
            }
        }
        // Jump and DoubleJump last until the apex (J21), then Fall.
        Jump::None if player.vel.y < 0 && matches!(player.pose, Pose::Jump | Pose::DoubleJump) => {
            player.pose
        }
        Jump::None => Pose::Fall,
    };
    if pose != player.pose || jump != Jump::None || dash_started {
        player.pose_since = step;
    }
    player.pose = pose;
}

#[cfg(test)]
mod tests;
