//! État complet d'un joueur (privé à `sb_sim`) et état exposé à Godot (ADR 0006 section 3).

use crate::UNITS_PER_PIXEL;
use crate::checksum::Checksum;
use crate::geom::{Rect, Vec2};
use crate::input::{Direction, Horizontal};
use crate::movement::HANG_STEPS;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facing {
    Left = 0,
    Right = 1,
}

/// Numbers never change: a new pose takes the next number.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Idle = 0,
    Run = 1,
    Jump = 2,
    DoubleJump = 3,
    Fall = 4,
    Land = 5,
    Dash = 6,
    Slide = 7,
    WallSlide = 8,
    WallJump = 9,
    Ceiling = 10,
}

pub const BODY_WIDTH: i32 = 28 * UNITS_PER_PIXEL;
pub const BODY_HEIGHT: i32 = 96 * UNITS_PER_PIXEL;
pub const SLIDE_HEIGHT: i32 = 48 * UNITS_PER_PIXEL;
pub const DASH_COOLDOWN_STEPS: u8 = 90;

/// Everything Godot may read about a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerView {
    /// Units, position at the end of the previous step.
    pub prev_pos: Vec2,
    /// Units, middle of the feet.
    pub pos: Vec2,
    /// Units per second.
    pub vel: Vec2,
    /// Units, width and height.
    pub body_size: Vec2,
    pub facing: Facing,
    pub pose: Pose,
    /// Step at which the pose started.
    pub pose_since: u32,
    /// Step of the last landing, 0 = never.
    pub landed_at: u32,
    /// Direction of the last dash.
    pub dash_dir: Direction,
    /// Steps left, 0 = ready.
    pub dash_cooldown: u8,
    /// Step of the last dash refused for lack of room, 0 = never.
    pub dash_refused_at: u32,
    /// Step of the last dash pressed during the cooldown, 0 = never.
    pub dash_early_at: u32,
}

/// Full state of a player. Tasks 3 to 7b add fields here, never to `PlayerView`.
/// The checksum writes the fields in declaration order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerState {
    pub(crate) prev_pos: Vec2,
    pub(crate) pos: Vec2,
    pub(crate) vel: Vec2,
    pub(crate) pose_since: u32,
    pub(crate) landed_at: u32,
    pub(crate) dash_refused_at: u32,
    pub(crate) dash_early_at: u32,
    pub(crate) facing: Facing,
    pub(crate) pose: Pose,
    pub(crate) dash_dir: Direction,
    pub(crate) dash_cooldown: u8,
    /// Integration remainders, from 0 to 119 (ADR 0002). An imposed position resets the
    /// remainder of the moved axis.
    pub(crate) rem_x: u8,
    pub(crate) rem_y: u8,
    /// Contacts found at the end of the step and used by the next one (criterion 24): a solid
    /// touching the feet, the left side, the right side or the head, with a gap of 0.
    pub(crate) on_ground: bool,
    pub(crate) wall_left: bool,
    pub(crate) wall_right: bool,
    pub(crate) on_ceiling: bool,
    /// Coyote time (criterion 6): steps left during which a jump still counts as a jump from
    /// the ground, 5 when the ground is lost without a jump, 0 = closed.
    pub(crate) coyote_left: u8,
    /// Jump buffer (criterion 7): steps left during which a press kept in memory jumps as soon as
    /// the ground is detected, 6 at the press, 0 = empty.
    pub(crate) buffer_left: u8,
    /// Reduced gravity at the apex (criterion 8): steps left for the current jump, 6 at each
    /// jump, 0 once used up or once the button is let go.
    pub(crate) apex_left: u8,
    /// The double jump is available: recharged by a ground or wall contact (criterion 5).
    pub(crate) double_jump_ready: bool,
    /// Dash (criterion 10): steps of dash movement left, 9 at the start, 0 = not dashing. A
    /// dash-jump or the end of the 9th step brings it to 0. The bunnyhop window is read from
    /// `landed_at`.
    pub(crate) dash_left: u8,
    /// Ground slide in progress (criterion 18). It ends on letting go of Down, at a full stop,
    /// on a jump, on a dash or on leaving the ground (criterion 19), but never where the
    /// standing box does not fit, except on leaving the ground.
    pub(crate) sliding: bool,
    /// The box is 28 × 48 px (ADR 0003): from the start of a slide until the standing box fits
    /// again, checked exactly against the solids. Never back to standing without that check.
    pub(crate) low_box: bool,
    /// Steps of the slide during which its speed is still kept, 30 at the start, 0 = braking.
    pub(crate) slide_left: u8,
    /// The slide in progress is a real one (answer 93 of Hugo, spec 009 criterion 6): it did not
    /// start from Down held without a break since the step of the last landing (or before), so
    /// it was started while running, and is not the slide taken again at the landing of a jump
    /// with Down held. Only a jump from a real slide gets the + 15 % of the slide jump. Decided at
    /// the start of the slide from `down_since_landing`; false out of a slide.
    pub(crate) real_slide: bool,
    /// Down has been held at every step since the step of the last landing, that one included
    /// (spec 009 criterion 6): set at the end of a step that lands to "Down held at this step",
    /// then false at the end of the first step without Down. False at a spawn.
    pub(crate) down_since_landing: bool,
    /// Slide cooldown (criterion 19): 24 at the end of a slide, lowered by 1 at the end of each
    /// step, this one included; a new slide needs 0.
    pub(crate) slide_cooldown: u8,
    /// Wall jump (criterion 22): images left during which the horizontal directions are ignored,
    /// the outward speed kept and the facing fixed; 8 at the wall jump, lowered by 1 at the end of
    /// each step, this one included. A horizontal collision, a hang, a dash or another wall jump
    /// ends them; 0 = none.
    pub(crate) wall_jump_left: u8,
    /// Hanging from a ceiling during this step (criterion 23): the pose is `Ceiling` exactly then.
    pub(crate) hanging: bool,
    /// Images of hanging left (criterion 23), shared between all the hangs: 60 at the start,
    /// lowered by 1 at each hanging step, back to 60 on a ground or wall contact.
    pub(crate) hang_left: u8,
}

impl Facing {
    pub(crate) fn horizontal(self) -> Horizontal {
        match self {
            Facing::Left => Horizontal::Left,
            Facing::Right => Horizontal::Right,
        }
    }

    pub(crate) fn write_to(&self, sum: &mut Checksum) {
        sum.write_u8(*self as u8);
    }
}

impl Pose {
    pub(crate) fn write_to(&self, sum: &mut Checksum) {
        sum.write_u8(*self as u8);
    }
}

impl PlayerState {
    /// Player standing still at `spawn`, at creation (`step` = 0) or at a respawn, as at the
    /// first step: dash ready, double jump and hanging recharged, coyote time and buffer empty.
    /// `prev_pos` equals `pos`: there is nothing to interpolate. No contact yet: the caller
    /// detects the surfaces of its arena (`collision::detect_surfaces`).
    pub(crate) fn spawned(spawn: Vec2, step: u32) -> Self {
        Self {
            prev_pos: spawn,
            pos: spawn,
            vel: Vec2::default(),
            pose_since: step,
            landed_at: 0,
            dash_refused_at: 0,
            dash_early_at: 0,
            facing: Facing::Right,
            pose: Pose::Idle,
            dash_dir: Direction::default(),
            dash_cooldown: 0,
            rem_x: 0,
            rem_y: 0,
            on_ground: false,
            wall_left: false,
            wall_right: false,
            on_ceiling: false,
            coyote_left: 0,
            buffer_left: 0,
            apex_left: 0,
            double_jump_ready: true,
            dash_left: 0,
            sliding: false,
            low_box: false,
            slide_left: 0,
            real_slide: false,
            down_since_landing: false,
            slide_cooldown: 0,
            wall_jump_left: 0,
            hanging: false,
            hang_left: HANG_STEPS,
        }
    }

    /// Imposed position on x: the x remainder goes back to 0, speeds are kept.
    pub(crate) fn place_x(&mut self, x: i32) {
        self.pos.x = x;
        self.rem_x = 0;
    }

    /// Imposed position on y: the y remainder goes back to 0, speeds are kept.
    pub(crate) fn place_y(&mut self, y: i32) {
        self.pos.y = y;
        self.rem_y = 0;
    }

    /// 28 × 48 px while the box is low (slide), 28 × 96 px otherwise. A low box always shows
    /// `Slide`; the standing box shows it only when kept in the air after a slide jump, Down
    /// held (`movement::choose_pose`).
    pub(crate) fn body_size(&self) -> Vec2 {
        let height = if self.low_box {
            SLIDE_HEIGHT
        } else {
            BODY_HEIGHT
        };
        Vec2 {
            x: BODY_WIDTH,
            y: height,
        }
    }

    /// Collision box, from the position and the current body size.
    pub(crate) fn body_box(&self) -> Rect {
        Rect::body(self.pos, self.body_size())
    }

    /// The standing box, 28 × 96 px, at the current position, whatever the current size.
    pub(crate) fn standing_box(&self) -> Rect {
        Rect::body(
            self.pos,
            Vec2 {
                x: BODY_WIDTH,
                y: BODY_HEIGHT,
            },
        )
    }

    pub(crate) fn view(&self) -> PlayerView {
        PlayerView {
            prev_pos: self.prev_pos,
            pos: self.pos,
            vel: self.vel,
            body_size: self.body_size(),
            facing: self.facing,
            pose: self.pose,
            pose_since: self.pose_since,
            landed_at: self.landed_at,
            dash_dir: self.dash_dir,
            dash_cooldown: self.dash_cooldown,
            dash_refused_at: self.dash_refused_at,
            dash_early_at: self.dash_early_at,
        }
    }

    pub(crate) fn write_to(&self, sum: &mut Checksum) {
        let PlayerState {
            prev_pos,
            pos,
            vel,
            pose_since,
            landed_at,
            dash_refused_at,
            dash_early_at,
            facing,
            pose,
            dash_dir,
            dash_cooldown,
            rem_x,
            rem_y,
            on_ground,
            wall_left,
            wall_right,
            on_ceiling,
            coyote_left,
            buffer_left,
            apex_left,
            double_jump_ready,
            dash_left,
            sliding,
            low_box,
            slide_left,
            real_slide,
            down_since_landing,
            slide_cooldown,
            wall_jump_left,
            hanging,
            hang_left,
        } = self;
        prev_pos.write_to(sum);
        pos.write_to(sum);
        vel.write_to(sum);
        sum.write_u32(*pose_since);
        sum.write_u32(*landed_at);
        sum.write_u32(*dash_refused_at);
        sum.write_u32(*dash_early_at);
        facing.write_to(sum);
        pose.write_to(sum);
        dash_dir.write_to(sum);
        sum.write_u8(*dash_cooldown);
        sum.write_u8(*rem_x);
        sum.write_u8(*rem_y);
        sum.write_bool(*on_ground);
        sum.write_bool(*wall_left);
        sum.write_bool(*wall_right);
        sum.write_bool(*on_ceiling);
        sum.write_u8(*coyote_left);
        sum.write_u8(*buffer_left);
        sum.write_u8(*apex_left);
        sum.write_bool(*double_jump_ready);
        sum.write_u8(*dash_left);
        sum.write_bool(*sliding);
        sum.write_bool(*low_box);
        sum.write_u8(*slide_left);
        sum.write_bool(*real_slide);
        sum.write_bool(*down_since_landing);
        sum.write_u8(*slide_cooldown);
        sum.write_u8(*wall_jump_left);
        sum.write_bool(*hanging);
        sum.write_u8(*hang_left);
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::*;
    use crate::collision::{Obstacles, move_and_collide};
    use crate::rng::Rng;

    /// Integrates one player with speeds drawn from `seed`, both signs, and returns the
    /// checksum of the player after each step.
    fn run(player: &mut PlayerState, rng: &mut Rng, steps: u32) -> Vec<u64> {
        let mut sums = Vec::new();
        for _ in 0..steps {
            let draw = |rng: &mut Rng| i32::try_from(rng.below(2 * 409_600 + 1)).unwrap() - 409_600;
            let v0 = Vec2 {
                x: draw(rng),
                y: draw(rng),
            };
            let v1 = Vec2 {
                x: v0.x + draw(rng) / 32,
                y: v0.y + 13_653,
            };
            let nothing = Obstacles { solids: &[] };
            move_and_collide(player, &nothing, v0, v1);
            let mut sum = Checksum::new();
            player.write_to(&mut sum);
            sums.push(sum.finish());
        }
        sums
    }

    // Déterminisme : même graine, mêmes vitesses, même somme à chaque pas ; un clone
    // pris au milieu reprend à l'identique.
    #[test]
    fn integration_is_deterministic() {
        let start = PlayerState::spawned(Vec2 { x: 0, y: 0 }, 0);
        let (mut a, mut rng_a) = (start.clone(), Rng::from_seed(2026));
        let (mut b, mut rng_b) = (start.clone(), Rng::from_seed(2026));
        let first_a = run(&mut a, &mut rng_a, 300);
        let first_b = run(&mut b, &mut rng_b, 300);
        assert_eq!(first_a, first_b);
        assert!(a.rem_x != 0 || a.rem_y != 0, "remainders are exercised");

        let (mut saved, mut saved_rng) = (a.clone(), rng_a.clone());
        let tail_a = run(&mut a, &mut rng_a, 300);
        let tail_saved = run(&mut saved, &mut saved_rng, 300);
        assert_eq!(tail_a, tail_saved);
        assert_eq!(a, saved);

        let mut other = start.clone();
        let other_sums = run(&mut other, &mut Rng::from_seed(2027), 300);
        assert_ne!(other_sums, first_a);
    }

    #[test]
    fn placing_resets_only_its_axis() {
        let mut p = PlayerState::spawned(Vec2 { x: 5, y: 6 }, 0);
        p.rem_x = 10;
        p.rem_y = 20;
        p.vel = Vec2 { x: -7, y: 8 };
        p.place_x(-100);
        assert_eq!((p.pos, p.rem_x, p.rem_y), (Vec2 { x: -100, y: 6 }, 0, 20));
        p.place_y(-200);
        assert_eq!((p.pos, p.rem_x, p.rem_y), (Vec2 { x: -100, y: -200 }, 0, 0));
        assert_eq!(p.vel, Vec2 { x: -7, y: 8 });
    }
}
