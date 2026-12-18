//! Kit de mouvement de la tâche 5 (spec 001, critères 1 à 8) : course, contrôle en l'air,
//! saut, double saut, coyote time, buffer de saut et sa prévision, gravité réduite au sommet,
//! et les poses qui en découlent (ADR 0006 section 3).
//!
//! Un pas suit l'ordre du critère 24 : les sauts, puis la gravité et la vitesse, puis les
//! collisions horizontales et verticales, puis la détection des surfaces, qui sert au pas
//! suivant. Le dash (tâche 6), la glissade (7a), les murs et le plafond (7b) s'y ajouteront.
//!
//! Compter les images (convention de la spec) : le contact détecté à la fin du pas N sert au
//! pas N + 1. Les compteurs de fenêtre (`coyote_left`, `buffer_left`) sont lus, puis baissés
//! de 1, au début des sauts : un compteur mis à k pendant le pas N est lu non nul aux pas
//! N + 1 à N + k. Coyote time : sol perdu à la fin du pas 100, saut du sol aux pas 101 à 105.
//! Buffer : appui au pas 195, saut au pas 196 à 201 si le sol est détecté à la fin du pas
//! précédent, donc au plus tard pour un atterrissage à la fin du pas 200.

use crate::UNITS_PER_PIXEL;
use crate::collision::{Obstacles, move_and_collide};
use crate::geom::Vec2;
use crate::input::{Horizontal, StepInput};
use crate::math::{accel_per_step, approach};
use crate::player::{PlayerState, Pose};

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

/// What the jump phase of a step did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Jump {
    None,
    /// From the ground, during the coyote time or out of the buffer.
    Ground,
    Double,
}

/// Movement of one player for one step, from the jumps to the pose (criterion 24). The caller
/// has already copied `pos` into `prev_pos`, updated `facing` and handled the dash; it then
/// handles the cooldown and the bounds.
pub(crate) fn step(player: &mut PlayerState, input: &StepInput, obstacles: &Obstacles, step: u32) {
    // Read before anything changes: contacts of the end of the previous step, and the vertical
    // speed the step begins with (criterion 8).
    let was_on_ground = player.on_ground;
    let start_vy = player.vel.y;

    // Jumps. v0 is the speed after them (ADR 0002).
    let jump = jumps(player, input, obstacles);
    let v0 = player.vel;

    // Gravity and speed: v1.
    let v1 = Vec2 {
        x: horizontal_speed(player, input),
        y: vertical_speed(player, input, start_vy, jump),
    };

    // Collisions, horizontal then vertical, and the contacts for the next step.
    move_and_collide(player, obstacles, v0, v1);

    // What the new contacts change. Read from the detected contacts, never from the speed: a
    // move that ends exactly in contact keeps its speed for one step (ADR 0002).
    if player.on_ground {
        player.coyote_left = 0;
        player.apex_left = 0;
    }
    if player.on_ground || player.wall_left || player.wall_right {
        player.double_jump_ready = true;
    }
    if was_on_ground && !player.on_ground && jump == Jump::None {
        player.coyote_left = COYOTE_STEPS;
    }
    let landed = !was_on_ground && player.on_ground;
    if landed {
        player.landed_at = step;
    }

    choose_pose(player, input, jump, landed, step);
}

/// Jump phase. Priority (spec, edge cases): ground or coyote time, then wall (task 7b), then
/// the buffer if the ground is coming, then the double jump. Jumps start on `pressed`.
fn jumps(player: &mut PlayerState, input: &StepInput, obstacles: &Obstacles) -> Jump {
    let pressed = input.jump.pressed;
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
        if player.vel.y > 0 && ground_within_buffer(player, obstacles) {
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
        Jump::Ground => player.vel.y = -JUMP_SPEED,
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

/// Horizontal speed after the accelerations (criteria 1 and 2): towards ±540 px/s with a
/// direction, towards 0 without, by 180 px/s per step on the ground and 135 in the air.
/// "On the ground" is the contact detected at the end of the previous step, the step of a
/// jump from the ground included (H).
fn horizontal_speed(player: &PlayerState, input: &StepInput) -> i32 {
    let target = match input.direction.horizontal {
        Horizontal::None => 0,
        Horizontal::Left => -RUN_SPEED,
        Horizontal::Right => RUN_SPEED,
    };
    let accel = if player.on_ground {
        GROUND_ACCEL
    } else {
        AIR_ACCEL
    };
    approach(player.vel.x, target, accel)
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

/// Pose at the end of the step, after the contacts (ADR 0006 section 3), for the poses of
/// task 5. `pose_since` starts again on a new pose and on every jump.
fn choose_pose(player: &mut PlayerState, input: &StepInput, jump: Jump, landed: bool, step: u32) {
    // (H) Run follows the held direction, not the speed: the pose changes at the press.
    let running = input.direction.horizontal != Horizontal::None;
    let pose = match jump {
        Jump::Ground => Pose::Jump,
        Jump::Double => Pose::DoubleJump,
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
    if pose != player.pose || jump != Jump::None || landed {
        player.pose_since = step;
    }
    player.pose = pose;
}

#[cfg(test)]
mod tests;
