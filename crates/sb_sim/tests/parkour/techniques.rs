//! Compteur des techniques avancées de la fiche (p. 4) pendant une course (spec 007, tâche 13).
//!
//! Il ne regarde jamais l'appui sur Sauter : un saut gardé en mémoire part sans appui au pas même.
//! Il lit la pose et le pas où elle commence, que la simulation remet à jour à chaque saut.

use sb_sim::{
    BODY_HEIGHT, DASH_COOLDOWN_STEPS, PlayerView, Pose, StepInput, UNITS_PER_PIXEL, Vertical,
};

/// Values of the kit (movement.rs).
const RUN_SPEED: i32 = 540 * UNITS_PER_PIXEL;
const DASH_STEPS: u8 = 9;
const BUNNYHOP_STEPS: u32 = 5;
const BUNNYHOP_PERCENT: i32 = 108;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Techniques {
    pub ceilings: u32,
    /// Jumps during a dash, the step that starts it included.
    pub dash_jumps: u32,
    /// Jumps whose + 8 % goes above the running speed. Below it, the run gives as much.
    pub bunnyhops: u32,
    pub wall_jumps: u32,
    /// First jump out of a real slide: + 15 % (answer 93 of Hugo).
    pub slide_jumps: u32,
    /// Every jump out of a slide with Down held, the slides taken up again at a landing
    /// included: a safe route has none, whatever its bonus.
    pub jumps_off_slides: u32,
}

/// Watches a run from its first step.
#[derive(Default)]
pub struct Watch {
    pub used: Techniques,
    /// Down held without a break since the step of the last landing, that one included. A slide
    /// that starts then is taken up again: not a real one.
    down_since_landing: bool,
    /// The slide in progress is a real one.
    real_slide: bool,
}

impl Watch {
    /// One step: the player `before` it, the input, and the player after it (`me`, at `step`).
    pub fn see(&mut self, before: &PlayerView, input: &StepInput, me: &PlayerView, step: u32) {
        let is_low = |view: &PlayerView| view.body_size.y < BODY_HEIGHT;
        // The pose starts again at every jump, and at nothing else for these poses. A jump out of
        // a slide, Down held, shows the slide pose with the standing box.
        let pose_starts = me.pose_since == step;
        let off_slide = pose_starts && me.pose == Pose::Slide && !is_low(me);
        let from_ground = off_slide || (pose_starts && me.pose == Pose::Jump);
        let double = pose_starts && me.pose == Pose::DoubleJump;

        // A slide may start and be jumped out of on the same step: the box is then never low.
        if !is_low(before) && (is_low(me) || off_slide) {
            self.real_slide = !self.down_since_landing;
        }
        let slide_jump = off_slide && self.real_slide;

        // The cooldown is lowered at the end of the step that starts the dash too.
        let dash_starts = before.dash_cooldown == 0 && me.dash_cooldown > 0;
        let dash_goes_on =
            before.pose == Pose::Dash && before.dash_cooldown > DASH_COOLDOWN_STEPS - DASH_STEPS;
        let dash_jump = (from_ground || double) && (dash_starts || dash_goes_on);

        let bunnyhop = from_ground
            && !slide_jump
            && !dash_jump
            && before.landed_at > 0
            && step - before.landed_at <= BUNNYHOP_STEPS
            && before.vel.x.abs() * BUNNYHOP_PERCENT > RUN_SPEED * 100;

        let used = &mut self.used;
        used.ceilings += u32::from(me.pose == Pose::Ceiling && before.pose != Pose::Ceiling);
        used.dash_jumps += u32::from(dash_jump);
        used.bunnyhops += u32::from(bunnyhop);
        used.wall_jumps += u32::from(pose_starts && me.pose == Pose::WallJump);
        used.slide_jumps += u32::from(slide_jump);
        used.jumps_off_slides += u32::from(off_slide);

        let down = input.direction.vertical == Vertical::Down;
        self.down_since_landing = down && (me.landed_at == step || self.down_since_landing);
    }
}
