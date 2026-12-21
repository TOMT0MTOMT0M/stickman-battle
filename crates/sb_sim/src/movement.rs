//! Kit de mouvement des tâches 5 à 7b (spec 001, critères 1 à 23) : course, contrôle en l'air,
//! saut, double saut, coyote time, buffer de saut et sa prévision, gravité réduite au sommet,
//! dash, dash-saut, vitesses au-dessus de 540 px/s, bunnyhop, glissade au sol, passage bas, dash
//! refusé faute de place, glissade murale, saut mural, accroche au plafond, et les poses qui en
//! découlent (ADR 0006 section 3), dont la pose de glissade gardée en l'air après un saut de
//! glissade, Bas tenu (demande de Tom du 18 décembre 2026, `choose_pose`).
//!
//! Un pas suit l'ordre du critère 24 : le dash, puis la glissade, puis les sauts (le saut mural
//! compris), puis l'accroche au plafond, la gravité et la vitesse, puis les collisions
//! horizontales et verticales, puis la détection des surfaces, qui sert au pas suivant.
//!
//! Saut mural : déclenché au pas W (image 1), `wall_jump_left` vaut 8 et baisse de 1 à la fin de
//! chaque pas, celui-ci compris. Les images 1 à 8 sont les pas W à W + 7 : vitesse vers
//! l'extérieur gardée, directions horizontales ignorées, regard figé. Au pas W + 8, les
//! directions reprennent. Accroche : `hang_left` vaut 60 et baisse de 1 à chaque pas accroché ;
//! accroche détectée à la fin du pas H - 1, images 1 à 60 aux pas H à H + 59, chute au pas H + 60.
//! Le sol recharge les 60 images ; un mur aussi, sauf au pas où l'on est accroché (réponse 94 de
//! Hugo, spec 009 tâche 3) : une accroche dans un coin mur-plafond s'épuise comme les autres.
//!
//! Glissade : elle commence au pas où Bas est tenu au sol à 378 px/s ou plus (image 1). Sa fin
//! se décide dans la phase de glissade, au début du pas, d'après les entrées du pas et l'état de
//! la fin du pas précédent : Bas relâché au pas E, elle finit au pas E ; arrêt complet ou sol
//! perdu à la fin du pas N, elle finit au pas N + 1. Un saut ou un dash la finit à son pas. La
//! recharge vaut 24 au pas de la fin et baisse de 1 à la fin de chaque pas, celui-ci compris :
//! fin au pas 400, glissade refusée au pas 423, acceptée au pas 424.
//!
//! Saut de glissade (réponse 93 de Hugo, spec 009 tâche 3) : seul le premier saut qui sort d'une
//! vraie glissade donne + 15 %. (P, question 4 de la spec 009) Une vraie glissade est déclenchée
//! en courant : toute glissade qui ne part pas d'un Bas tenu sans interruption depuis le pas de
//! l'atterrissage (ou avant). `down_since_landing` suit ce Bas tenu : vrai à la fin du pas qui
//! atterrit si Bas y est tenu, faux à la fin du premier pas sans Bas ; `real_slide` retient la
//! réponse au début de la glissade, jusqu'à sa fin. Une glissade reprise à l'atterrissage, Bas
//! tenu depuis (même après la recharge de 24 images), n'en est pas une : son saut prend le + 8 %
//! du bunnyhop dans la fenêtre, rien après. Plafond de 864 px/s inchangé dans les deux cas.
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
use crate::collision::{Obstacles, corner_clears, detect_surfaces, fits, move_and_collide};
use crate::geom::Vec2;
use crate::input::{Direction, Horizontal, StepInput, Vertical};
use crate::math::{accel_per_step, approach, integrate_axis, percent};
use crate::player::{DASH_COOLDOWN_STEPS, Facing, PlayerState, Pose};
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

/// A ground slide starts from 378 px/s, 70 % of 540 (criterion 18).
pub(crate) const SLIDE_MIN_SPEED: i32 = 378 * PX;
/// The speed of a slide is kept during its first 30 images (criterion 18), (H) an excess above
/// 540 px/s included...
pub(crate) const SLIDE_KEEP_STEPS: u8 = 30;
/// ...then braked by 2 000 px/s², i.e. 8 533 per step (criterion 18).
pub(crate) const SLIDE_DECEL: i32 = accel_per_step(2000);
/// (H) Slide cooldown, 24 images from the end of the slide (criterion 19).
pub(crate) const SLIDE_COOLDOWN_STEPS: u8 = 24;
/// Slide jump: speed + 15 % (criterion 20), percentage of criterion 25, from a real slide only
/// (answer 93).
pub(crate) const SLIDE_JUMP_PERCENT: u32 = 115;
/// (H) A slide jump never goes above 864 px/s through its bonus, and never loses speed
/// (spec, edge cases).
pub(crate) const SLIDE_JUMP_CAP: i32 = BUNNYHOP_CAP;
/// (H) Under a low obstacle, a slide never goes below 378 px/s, and restarts at 378 px/s when
/// the free direction is pressed after a wall stopped it (spec, edge cases).
pub(crate) const LOW_SLIDE_SPEED: i32 = SLIDE_MIN_SPEED;

/// Wall slide: pushing towards a wall in the air, the fall is limited to 260 px/s (criterion
/// 21). (H) The limit applies at once, as the fall cap does: no gradual braking.
pub(crate) const WALL_SLIDE_MAX_FALL: i32 = 260 * PX;
/// Wall jump: 600 px/s away from the wall (criterion 22)...
pub(crate) const WALL_JUMP_OUT_SPEED: i32 = 600 * PX;
/// ...and 1 050 px/s upwards (criterion 22).
pub(crate) const WALL_JUMP_SPEED: i32 = 1050 * PX;
/// The horizontal directions are ignored during 8 images of the wall jump, its step included,
/// and the outward speed stays at 600 px/s (criterion 22, spec edge cases).
pub(crate) const WALL_JUMP_STEPS: u8 = 8;
/// Hanging from a ceiling: run at 380 px/s, with the air accelerations (criterion 23). Arriving
/// faster, the stickman is brought back to 380 px/s (spec, edge cases).
pub(crate) const HANG_SPEED: i32 = 380 * PX;
/// (H) 60 images of hanging, shared between all the hangs until a ground or wall contact
/// recharges them, never a wall touched while hanging (criterion 23, J5, J17, answer 94).
pub(crate) const HANG_STEPS: u8 = 60;

/// Kit values set by each game (ADR 0009 point 3, criterion 1 of spec 003). The kit knows
/// nothing of the games: each one passes its values to `step`. They are constants of the game,
/// not part of the state, so the checksum does not read them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct KitTuning {
    /// Dash cooldown in steps, set at the step of a dash (criterion 12 of spec 001).
    pub(crate) dash_cooldown: u8,
    /// Percentage of the running speed that the input can reach, on the ground as in the air
    /// (spec 006 criterion 14, T1): the target of the accelerations is 540 px/s × this / 100,
    /// in units. The accelerations do not change; above that speed the body follows the rules
    /// of the kit above 540 px/s (`horizontal_speed`). 100 everywhere but during the charge of
    /// Last Stand (50). The jumps keep their height. At most 100.
    pub(crate) run_speed_percent: u32,
    /// In the air, a speed above the running speed is kept (criterion 15 of spec 001): direction
    /// held, up to 864 px/s, and during the 8 images of a wall jump. Cut during the charge of Last
    /// Stand (spec 006 criterion 14, choice left to us by Tom, 21/12): in the air, any speed
    /// above `top_speed` is braked down to it by 135 px/s per step, a wall jump included. True
    /// everywhere else.
    pub(crate) air_excess_kept: bool,
    /// Ground slide (criterion 18 of spec 001). Cut during the charge of Last Stand (spec 006
    /// criterion 14): none starts, and (H) the one in progress ends as if Down had been let go.
    /// True everywhere else.
    pub(crate) ground_slide: bool,
    /// Bunnyhop (criteria 16 and 17 of spec 001): the + 8 % of a jump in the 5 images after a
    /// landing, and the landing window where the excess above the running speed is kept on the
    /// ground. Cut at Last Stand (spec 006 criterion 3, T1). The slide jump (+ 15 %, spec 009
    /// criterion 20) is not a bunnyhop and stays.
    pub(crate) bunnyhop: bool,
    /// Hanging from a ceiling (criterion 23 of spec 001). Cut at Last Stand (spec 006
    /// criterion 3, ADR 0015 point 7): the underside of a solid is then an ordinary ceiling,
    /// the reduced gravity at the apex and the held jump work as without a hang.
    pub(crate) ceiling_hang: bool,
    /// Air control (criterion 2 of spec 001): in the air, the horizontal speed follows the
    /// input by 135 px/s per step, and is braked by as much without a direction. Cut at Last
    /// Stand during the 18 steps of loss of control after a hit (spec 006 criterion 12, H): the
    /// horizontal speed is then kept as it is in the air, whatever the input; on the ground the
    /// kit brakes as usual. True everywhere else.
    pub(crate) air_control: bool,
}

/// The values of the prototype sheets, those of the sandbox: a dash cooldown of 90 images
/// (1.5 s), the full running speed, the bunnyhop and the ceiling hang.
pub(crate) const SHEET_TUNING: KitTuning = KitTuning {
    dash_cooldown: DASH_COOLDOWN_STEPS,
    run_speed_percent: 100,
    air_excess_kept: true,
    ground_slide: true,
    bunnyhop: true,
    ceiling_hang: true,
    air_control: true,
};

impl KitTuning {
    /// Horizontal speed that the input can reach (`run_speed_percent`): 540 px/s at 100, exact
    /// in units, 270 px/s at 50. The other speeds of the kit do not follow the percentage: a
    /// ground slide still needs 378 px/s to start, a wall jump still leaves at 600 px/s
    /// (`ground_slide` and `air_excess_kept` say what a game cuts besides).
    pub(crate) fn top_speed(self) -> i32 {
        debug_assert!(
            (1..=100).contains(&self.run_speed_percent),
            "run_speed_percent out of 1..=100: {}",
            self.run_speed_percent
        );
        percent(RUN_SPEED, self.run_speed_percent)
    }
}

/// What the jump phase of a step did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Jump {
    None,
    /// From the ground, during the coyote time or out of the buffer.
    Ground,
    /// Off a wall touched with a gap of 0 (criterion 22).
    Wall,
    Double,
}

/// Facing follows the last horizontal direction received (spec, edge cases), except during the
/// 8 images of a wall jump, when it stays turned away from the wall.
pub(crate) fn face(player: &mut PlayerState, input: &StepInput) {
    match input.direction.horizontal {
        Horizontal::None => {}
        Horizontal::Left => player.facing = Facing::Left,
        Horizontal::Right => player.facing = Facing::Right,
    }
}

/// Horizontal direction that the movement obeys: none during the 8 images of a wall jump
/// (criterion 22), the one received otherwise.
fn steering(player: &PlayerState, input: &StepInput) -> Horizontal {
    if player.wall_jump_left > 0 {
        Horizontal::None
    } else {
        input.direction.horizontal
    }
}

/// The stickman pushes towards a wall that it touches (gap of 0): contacts as they stand in
/// `player`, direction as `steering` gives it.
fn pushes_against_wall(player: &PlayerState, input: &StepInput) -> bool {
    match steering(player, input) {
        Horizontal::None => false,
        Horizontal::Left => player.wall_left,
        Horizontal::Right => player.wall_right,
    }
}

/// Wall slide (criterion 21): in the air, standing box, pushing towards a wall it touches. The
/// low box never starts one (a slide off a ledge stands up first).
fn wall_sliding(player: &PlayerState, input: &StepInput) -> bool {
    !player.on_ground && !player.low_box && pushes_against_wall(player, input)
}

/// Movement of one player for one step, from the dash to the pose (criterion 24). The caller
/// has already copied `pos` into `prev_pos` and updated `facing` (unless the 8 images of a wall
/// jump froze it); it then handles the cooldowns, the 8 images and the bounds. `tuning` holds
/// the values that the game sets (ADR 0009 point 3).
pub(crate) fn step(
    player: &mut PlayerState,
    input: &StepInput,
    obstacles: &Obstacles,
    step: u32,
    tuning: KitTuning,
) {
    // Read before anything changes: contacts of the end of the previous step, and the vertical
    // speed the step begins with (criterion 8).
    let was_on_ground = player.on_ground;
    let was_low = player.low_box;
    let start_vy = player.vel.y;
    // Slide pose kept after a slide jump, Down held since (`choose_pose`): the pose is `Slide`
    // with the standing box, a pair that nothing else gives (a low box always shows `Slide`).
    let slide_pose_kept = player.pose == Pose::Slide && !was_low;
    // The standing box fits where the stickman is: always when it already stands, otherwise
    // by the exact check. The position does not change before the collisions, so this holds
    // for the dash, the slide and the jumps.
    let room = !player.low_box || fits(obstacles, &player.standing_box());

    // Dash: started, pressed during the cooldown, or refused for lack of room. It ends the 8
    // images of a wall jump and, below, the hang and the wall slide.
    let dash_started = dash(player, input, room, step, tuning);

    // Ground slide: ends, standing up, start, and its speed under a low obstacle.
    let cramped = slide(player, input, room, tuning);

    // The box has just stood up (dash, or end of a slide): the contacts read so far were those
    // of the low box. Those of the standing box, at the same place, take over, so that the wall
    // jump, the hang and the wall slide never rely on the low box.
    if was_low && !player.low_box {
        detect_surfaces(player, obstacles);
    }

    // Jumps, the wall jump included. A jump during the dash is a dash-jump, which ends the dash
    // (criterion 14). A jump from the ground while sliding is a slide jump (criterion 20).
    let was_sliding = player.sliding;
    let jump = jumps(player, input, obstacles, room, step, tuning);
    let slide_jump = jump == Jump::Ground && was_sliding;
    if jump != Jump::None {
        player.dash_left = 0;
    }
    let dashing = player.dash_left > 0;

    // Hanging from the ceiling (criterion 23): gravity cut, speed brought back to 380 px/s.
    hang(player, input, obstacles, jump, dashing, tuning);
    // v0 is the speed after the dash, the jumps and the hang (ADR 0002).
    let v0 = player.vel;

    // Gravity and speed: v1. The dash cuts gravity and keeps its speed (criterion 10). The
    // slide has its own horizontal speed, where the direction has no effect (criterion 18).
    let v1 = if dashing {
        v0
    } else if player.hanging {
        // Run at 380 px/s with the air accelerations, no gravity (criterion 23).
        player.hang_left -= 1;
        let target = match input.direction.horizontal {
            Horizontal::None => 0,
            Horizontal::Left => -HANG_SPEED,
            Horizontal::Right => HANG_SPEED,
        };
        Vec2 {
            x: approach(v0.x, target, AIR_ACCEL),
            y: 0,
        }
    } else {
        let x = if player.sliding {
            slide_speed(player, cramped)
        } else {
            horizontal_speed(player, input, jump, step, tuning)
        };
        // Wall slide: the contacts of the end of the previous step, the direction of this one.
        let cap = if wall_sliding(player, input) {
            WALL_SLIDE_MAX_FALL
        } else {
            MAX_FALL
        };
        Vec2 {
            x,
            y: vertical_speed(player, input, start_vy, jump, cap),
        }
    };

    // Collisions, horizontal then vertical, and the contacts for the next step. Against a
    // surface, the blocked component of the dash goes to 0 (spec, edge cases) and (H) stays
    // there, the obstacle passed included: the next steps of the dash move with `vel`.
    let x_blocked = move_and_collide(player, obstacles, v0, v1);

    // A horizontal collision ends the 8 images of a wall jump (spec, edge cases): the x move
    // blocked during this step, even when the rise then passes the top of a short wall and no
    // contact is left at the end of the step; or a contact detected on the outward side, where
    // the stickman faces, which also covers a move that ends exactly in contact and keeps its
    // speed for one step (ADR 0002). Never deduced from the speed.
    if player.wall_jump_left > 0 {
        let outward = match player.facing {
            Facing::Left => player.wall_left,
            Facing::Right => player.wall_right,
        };
        if x_blocked || outward {
            player.wall_jump_left = 0;
        }
    }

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
    // A ground or wall contact recharges the double jump (criterion 5) and the 60 images of
    // hanging (criterion 23, J5). A wall touched while hanging during this step does not
    // recharge the hanging (answer 94 of Hugo): a hang in a corner lasts 60 images.
    let on_wall = player.wall_left || player.wall_right;
    if player.on_ground || on_wall {
        player.double_jump_ready = true;
    }
    if player.on_ground || (on_wall && !player.hanging) {
        player.hang_left = HANG_STEPS;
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
    // Down held without a break since the landing (spec 009 criterion 6): from the step that
    // lands, that one included.
    let down = input.direction.vertical == Vertical::Down;
    player.down_since_landing = down && (landed || player.down_since_landing);

    let events = StepEvents {
        jump,
        dashed: dashing,
        dash_started,
        landed,
        slide_jump,
        slide_pose_kept,
    };
    choose_pose(player, input, &events, step, tuning);
}

/// Dash phase (criteria 10 and 12, spec edge cases). Defense pressed with the cooldown at 0
/// starts a dash towards the held direction, or where the stickman faces without one. Pressed
/// during the cooldown, it is refused and `dash_early_at` takes the step (J19). Where the
/// standing box does not fit (`room` false), it is refused, the cooldown is not used and
/// `dash_refused_at` takes the step; (H) the cooldown is checked first. An accepted dash ends
/// the slide and stands the box up (criterion 11). The cooldown comes from `tuning`. Returns
/// true when a dash starts.
fn dash(
    player: &mut PlayerState,
    input: &StepInput,
    room: bool,
    step: u32,
    tuning: KitTuning,
) -> bool {
    if !input.defense.pressed {
        return false;
    }
    if player.dash_cooldown != 0 {
        player.dash_early_at = step;
        return false;
    }
    if !room {
        player.dash_refused_at = step;
        return false;
    }
    if player.sliding {
        end_slide(player);
    }
    // The dash ends the 8 images of a wall jump (spec, edge cases): (H) the facing follows the
    // direction of this step at once. It also ends a hang and a wall slide: `hang` and
    // `wall_sliding` are not reached while dashing.
    if player.wall_jump_left > 0 {
        player.wall_jump_left = 0;
        face(player, input);
    }
    // The standing box fits: checked by `room`.
    player.low_box = false;
    let dir = if input.direction == Direction::default() {
        Direction {
            horizontal: player.facing.horizontal(),
            vertical: Vertical::None,
        }
    } else {
        input.direction
    };
    player.dash_dir = dir;
    player.dash_cooldown = tuning.dash_cooldown;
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

/// End of a slide (criterion 19), its cooldown starting at this step. The box stays low: only
/// the caller knows whether the standing box fits.
fn end_slide(player: &mut PlayerState) {
    player.sliding = false;
    player.slide_left = 0;
    player.real_slide = false;
    player.slide_cooldown = SLIDE_COOLDOWN_STEPS;
}

/// Slide phase, after the dash and before the jumps (criterion 24). Returns true when the slide
/// goes on where the standing box does not fit (`room` false).
///
/// - End (criterion 19): on leaving the ground (seen at the end of the previous step), or,
///   where the standing box fits, on letting go of Down or at a full stop (speed of 0 at the
///   end of the previous step). The jump and the dash end it in their own phases.
/// - Standing up: a low box that no slide holds stands up as soon as the standing box fits,
///   in the air too, keeping its speed (spec, edge cases).
/// - Start (criterion 18): Down held on the ground at 378 px/s or more, cooldown over, not
///   during a dash. The direction does not matter. The slide is a real one (`real_slide`,
///   answer 93) unless Down has been held without a break since the landing
///   (`down_since_landing`).
/// - Under a low obstacle (spec, edge cases): at least 378 px/s; the opposite direction turns
///   the slide round at once, keeping its speed; stopped by a wall, it restarts at 378 px/s
///   when a direction is pressed ((H) towards the wall, the collision stops it again).
/// - Slide cut (`tuning.ground_slide` false, spec 006): as if Down were let go.
fn slide(player: &mut PlayerState, input: &StepInput, room: bool, tuning: KitTuning) -> bool {
    let down = tuning.ground_slide && input.direction.vertical == Vertical::Down;
    if player.sliding && (!player.on_ground || (room && (!down || player.vel.x == 0))) {
        end_slide(player);
    }
    if !player.sliding && player.low_box && room {
        player.low_box = false;
    }
    if slide_can_start(player, down, player.slide_cooldown) {
        player.sliding = true;
        player.low_box = true;
        player.slide_left = SLIDE_KEEP_STEPS;
        // A real slide is started while running (answer 93, P of spec 009 question 4): not
        // from Down held without a break since the landing, as the slide taken again at the
        // landing of a jump, Down held, is.
        player.real_slide = !player.down_since_landing;
    }
    let cramped = player.sliding && !room;
    if cramped {
        let v = player.vel.x;
        let towards = match input.direction.horizontal {
            Horizontal::None => v.signum(),
            Horizontal::Left => -1,
            Horizontal::Right => 1,
        };
        if towards != 0 {
            player.vel.x = towards * v.abs().max(LOW_SLIDE_SPEED);
        }
    }
    cramped
}

/// A ground slide starts (criterion 18): not sliding yet, not dashing, on the ground, Down held,
/// at 378 px/s or more, with `cooldown` (the slide cooldown) over.
fn slide_can_start(player: &PlayerState, down: bool, cooldown: u8) -> bool {
    !player.sliding
        && player.dash_left == 0
        && player.on_ground
        && down
        && player.vel.x.abs() >= SLIDE_MIN_SPEED
        && cooldown == 0
}

/// Horizontal speed of a slide (criterion 18): kept during the first 30 images, then braked
/// by 2 000 px/s², down to 0, or down to 378 px/s under a low obstacle (`cramped`).
fn slide_speed(player: &mut PlayerState, cramped: bool) -> i32 {
    let v = player.vel.x;
    if player.slide_left > 0 {
        player.slide_left -= 1;
        return v;
    }
    let floor = if cramped { LOW_SLIDE_SPEED } else { 0 };
    if v.abs() <= floor {
        v
    } else {
        approach(v, v.signum() * floor, SLIDE_DECEL)
    }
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

/// `v` + a bonus of `percent_of_v` (criterion 25), capped at `cap`. At or above the cap,
/// neither gain nor loss (spec, edge cases).
fn boosted(v: i32, percent_of_v: u32, cap: i32) -> i32 {
    if v.abs() >= cap {
        v
    } else {
        percent(v, percent_of_v).clamp(-cap, cap)
    }
}

/// Take-off speed of a bunnyhop (criterion 16): + 8 %, capped at 864 px/s.
fn bunnyhop(v: i32) -> i32 {
    boosted(v, BUNNYHOP_PERCENT, BUNNYHOP_CAP)
}

/// Take-off speed of a slide jump (criterion 20): + 15 %, (H) capped at 864 px/s without ever
/// losing speed.
fn slide_jump(v: i32) -> i32 {
    boosted(v, SLIDE_JUMP_PERCENT, SLIDE_JUMP_CAP)
}

/// Jump phase. Priority (spec, edge cases): ground or coyote time, then wall, then the buffer
/// if the ground is coming, then the double jump. Jumps start on `pressed`. During a dash, a
/// press is always a dash-jump (criterion 14, spec edge cases): from the ground or the coyote
/// time, otherwise with the double jump, never kept in memory (the dash has emptied the
/// buffer), and never a wall jump: the rule of the dash comes before the priority of the wall.
/// It keeps the speed of the dash on x.
///
/// Wall jump (criterion 22): a wall touched with a gap of 0, without pushing. 600 px/s away
/// from it, 1 050 px/s upwards, the double jump recharged, the facing turned away from the
/// wall, and 8 images during which the horizontal directions are ignored. (H) Touching a wall
/// on each side (a shaft exactly 28 px wide), it leaves towards the right.
///
/// Where the standing box does not fit (`room` false), no jump at all: the press is dropped,
/// not kept in memory (spec, edge cases). A jump from a slide ends it and stands the box up; from
/// a real slide (`real_slide`), it gives + 15 % instead of the bunnyhop bonus (criterion 20, (H)
/// no stacking), otherwise the bunnyhop bonus if any (answer 93) and if `tuning` allows it. A
/// real slide jump is not a bunnyhop: it keeps its + 15 % with the bunnyhop cut (T1 of spec
/// 006, the ground slide is kept at Last Stand).
fn jumps(
    player: &mut PlayerState,
    input: &StepInput,
    obstacles: &Obstacles,
    room: bool,
    step: u32,
    tuning: KitTuning,
) -> Jump {
    let pressed = input.jump.pressed && room;
    let dashing = player.dash_left > 0;
    // A press means the button was let go since the previous step: the reduced gravity of the
    // current jump stops for good (ADR 0006 section 2). A new jump below arms its own.
    if pressed {
        player.apex_left = 0;
    }
    let coyote = player.coyote_left > 0;
    player.coyote_left = player.coyote_left.saturating_sub(1);
    // Guard only: a buffer is filled standing and the box only gets low on the ground, so a
    // buffered jump never meets a low box today. No jump stands the box up unchecked.
    let buffered = player.buffer_left > 0 && room;
    player.buffer_left = player.buffer_left.saturating_sub(1);

    let jump = if (player.on_ground && (pressed || buffered)) || (pressed && coyote) {
        Jump::Ground
    } else if pressed && !dashing && (player.wall_left || player.wall_right) {
        Jump::Wall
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
            // Only the first jump out of a real slide gets + 15 % (criterion 20, answer 93 of
            // Hugo): the jumps that follow in a bunnyhop, Down held, leave from a slide taken
            // again at their landing, and get the + 8 % of the bunnyhop as any other jump.
            let real_slide = player.sliding && player.real_slide;
            if player.sliding {
                end_slide(player);
            }
            if real_slide {
                // Slide jump (criterion 20); (H) the bunnyhop bonus does not stack.
                player.vel.x = slide_jump(player.vel.x);
            } else if tuning.bunnyhop && landed_within(player, step, BUNNYHOP_STEPS) {
                // Bunnyhop: a jump from the ground in the 5 images after the landing, the
                // buffer included (criterion 16). (H) The bonus applies to the speed of the
                // moment, not to the landing speed: below 540 px/s, the run may have sped up
                // since the landing.
                player.vel.x = bunnyhop(player.vel.x);
            }
        }
        Jump::Wall => {
            let (out, facing) = if player.wall_left {
                (WALL_JUMP_OUT_SPEED, Facing::Right)
            } else {
                (-WALL_JUMP_OUT_SPEED, Facing::Left)
            };
            player.vel = Vec2 {
                x: out,
                y: -WALL_JUMP_SPEED,
            };
            player.facing = facing;
            player.wall_jump_left = WALL_JUMP_STEPS;
            player.double_jump_ready = true;
        }
        Jump::Double => {
            player.vel.y = -DOUBLE_JUMP_SPEED;
            player.double_jump_ready = false;
        }
    }
    // The standing box fits: checked by `room`.
    player.low_box = false;
    player.coyote_left = 0;
    player.buffer_left = 0;
    player.apex_left = APEX_STEPS;
    jump
}

/// Hang phase, after the jumps (criterion 23). The stickman hangs during this step when the
/// jump is held against a ceiling (contact detected at the end of the previous step, standing
/// box, in the air), with images left, no jump in this step and no dash. A press always ends a
/// hang: it means the button was let go (ADR 0006 section 2); it is then an ordinary jump.
///
/// - Corner first (spec, edge cases): when the move of this step would rise (`rises_without_hanging`),
///   with a head that touches only a corner which the correction clears (a rise that ended
///   exactly in contact), the stickman does not hang: the rise goes on and the corner
///   correction shifts it. A step that would not rise hangs, as with a speed of 0.
/// - Each hanging step: vertical speed at 0, horizontal speed brought back to 380 px/s at most
///   (spec, edge cases), no reduced gravity afterwards (criterion 8), and the 8 images of a wall
///   jump are over (spec, edge cases).
/// - (H) Letting go keeps the horizontal speed as it is (criterion 23): the air rules apply
///   from that step on, as after any jump (towards 540 px/s with a direction, braking
///   without).
///
/// With the hang cut (`tuning.ceiling_hang` false, spec 006), the stickman never hangs: the
/// head stops against the ceiling as against any surface, and nothing else changes, the
/// reduced gravity at the apex and the held jump included (ADR 0015 point 7). (H) The 380 px/s
/// of the hang do not follow `run_speed_percent`: no game cuts the speed with the hang on.
fn hang(
    player: &mut PlayerState,
    input: &StepInput,
    obstacles: &Obstacles,
    jump: Jump,
    dashing: bool,
    tuning: KitTuning,
) {
    player.hanging = tuning.ceiling_hang
        && jump == Jump::None
        && !dashing
        && input.jump.held
        && player.on_ceiling
        && !player.on_ground
        && !player.low_box
        && player.hang_left > 0
        && !(rises_without_hanging(player) && corner_clears(obstacles, &player.body_box()));
    if player.hanging {
        player.vel = Vec2 {
            x: player.vel.x.clamp(-HANG_SPEED, HANG_SPEED),
            y: 0,
        };
        player.apex_left = 0;
        // (H) As for the dash, the facing follows the direction of this step at once.
        if player.wall_jump_left > 0 {
            player.wall_jump_left = 0;
            face(player, input);
        }
    }
}

/// (H) The vertical move of this step, if the stickman did not hang, goes up by one unit at
/// least: the real move, not the sign of the speed (a speed of -5 000 with gravity moves down).
/// Called only when no jump and no dash happen in this step, so the speed is the one the step
/// began with: if it rises, the plain gravity applies (the reduced one needs a speed of 0 or
/// downwards), and the fall caps only limit a descent.
fn rises_without_hanging(player: &PlayerState) -> bool {
    let v0 = player.vel.y;
    let (y, _) = integrate_axis(player.pos.y, player.rem_y, v0, v0 + GRAVITY);
    y < player.pos.y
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
///
/// During the 8 images of a wall jump, the speed is kept: 600 px/s away from the wall (spec,
/// edge cases), a double jump included.
///
/// Reduced running speed (`tuning.run_speed_percent`, spec 006 criterion 14): the 540 px/s
/// above become `tuning.top_speed()`, everywhere, the accelerations unchanged. Above it, the
/// rules above 540 px/s apply as they are: on the ground, direction held, the excess falls by
/// 4 000 px/s² down to the reduced speed. (H) In the air, the threshold of 864 px/s is the cap
/// of the bunnyhop, not the running speed, and does not change: direction held, a speed
/// between the reduced speed and 864 px/s is kept until the landing, without a direction it
/// is braked by 135 px/s per step.
///
/// Excess in the air not kept (`tuning.air_excess_kept` false, spec 006 criterion 14): direction
/// held, a speed above `tuning.top_speed()` is braked down to it by 135 px/s per step, however
/// high it is. The 8 images of a wall jump still ignore the directions, but the speed away from
/// the wall is braked in the same way.
///
/// Bunnyhop cut (`tuning.bunnyhop` false, spec 006 criterion 3): no landing window, the excess
/// falls on the ground from the first step after the landing, direction held, and the normal
/// braking applies without a direction.
///
/// Air control cut (`tuning.air_control` false, spec 006 criterion 12): in the air, the speed
/// is kept, neither braked nor steered; the excess above 864 px/s does not fall either.
fn horizontal_speed(
    player: &PlayerState,
    input: &StepInput,
    jump: Jump,
    step: u32,
    tuning: KitTuning,
) -> i32 {
    let v = player.vel.x;
    let top = tuning.top_speed();
    if !tuning.air_control && !player.on_ground {
        return v;
    }
    if player.wall_jump_left > 0 {
        return if tuning.air_excess_kept || v.abs() <= top {
            v
        } else {
            approach(v, v.signum() * top, AIR_ACCEL)
        };
    }
    let sign = match input.direction.horizontal {
        Horizontal::None => 0,
        Horizontal::Left => -1,
        Horizontal::Right => 1,
    };
    let ground = player.on_ground;
    let window = |images| tuning.bunnyhop && landed_within(player, step, images);
    if sign != 0 && v * sign > top {
        if ground && jump == Jump::None {
            if window(GROUND_EXCESS_FROM_IMAGE - 1) {
                v
            } else {
                approach(v, sign * top, GROUND_EXCESS_DECEL)
            }
        } else if !tuning.air_excess_kept {
            approach(v, sign * top, AIR_ACCEL)
        } else if v * sign > AIR_EXCESS_FROM {
            approach(v, sign * AIR_EXCESS_FROM, AIR_EXCESS_DECEL)
        } else {
            v
        }
    } else if sign == 0 && ground && v.abs() > top && window(BUNNYHOP_STEPS) {
        v
    } else {
        let accel = if ground { GROUND_ACCEL } else { AIR_ACCEL };
        approach(v, sign * top, accel)
    }
}

/// Vertical speed after gravity (criteria 3 and 8), the fall limited to `cap`: 1 500 px/s, or
/// 260 px/s in a wall slide (criterion 21). The reduced gravity needs the button held, a step
/// that begins with a vertical speed of 0 or downwards, and no jump in this step.
fn vertical_speed(
    player: &mut PlayerState,
    input: &StepInput,
    start_vy: i32,
    jump: Jump,
    cap: i32,
) -> i32 {
    if !input.jump.held {
        player.apex_left = 0;
    }
    let gravity = if jump == Jump::None && player.apex_left > 0 && start_vy >= 0 {
        player.apex_left -= 1;
        APEX_GRAVITY
    } else {
        GRAVITY
    };
    (player.vel.y + gravity).min(cap)
}

/// What happened during a step, for the pose.
struct StepEvents {
    jump: Jump,
    /// The dash moved the stickman during this step.
    dashed: bool,
    /// A dash started at this step.
    dash_started: bool,
    /// Ground lost at the end of the previous step, found at the end of this one.
    landed: bool,
    /// The jump of this step left from a ground slide (criterion 20).
    slide_jump: bool,
    /// At the start of this step, the slide pose was kept after a slide jump.
    slide_pose_kept: bool,
}

/// Pose at the end of the step, after the contacts (ADR 0006 section 3). `pose_since` starts
/// again on a new pose, on every jump and on every dash.
///
/// (H, asked by Tom on 18 December 2026) Slide pose kept in the air: a slide jump shows `Slide`
/// instead of `Jump`, and the next steps show `Slide` instead of `Jump` or `Fall` as long as
/// Down stays held. Letting go of Down, or any other pose (double jump, dash, wall slide, wall
/// jump, ceiling), ends it until the next ground slide. On landing with Down held, `Slide` stays
/// if the ground slide starts again at the next step (Down still held), so that no image of
/// `Land` or `Run` comes in between; otherwise the landing shows its normal pose. Only the pose
/// changes: the box stays standing in the air.
/// None starts again while `tuning` cuts it.
fn choose_pose(
    player: &mut PlayerState,
    input: &StepInput,
    events: &StepEvents,
    step: u32,
    tuning: KitTuning,
) {
    let StepEvents {
        jump,
        dashed,
        dash_started,
        landed,
        slide_jump,
        slide_pose_kept,
    } = *events;
    let down = input.direction.vertical == Vertical::Down;
    // (H) Run follows the held direction, not the speed: the pose changes at the press. The
    // directions ignored after a wall jump do not count.
    let running = steering(player, input) != Horizontal::None;
    // The kept slide pose stands for the jump that it replaces: let go while rising, the pose
    // goes back to `Jump`, as if it had been `Jump` all along.
    let previous = if slide_pose_kept {
        Pose::Jump
    } else {
        player.pose
    };
    let pose = match jump {
        Jump::Ground if slide_jump && down => Pose::Slide,
        Jump::Ground => Pose::Jump,
        Jump::Wall => Pose::WallJump,
        // A dash-jump in the air uses the double jump and shows its pose (J21).
        Jump::Double => Pose::DoubleJump,
        // (H) Every step that the dash moves, the 9th included, whose end already brings the
        // speed back to 540 px/s.
        Jump::None if dashed => Pose::Dash,
        // (H) Slide as long as the box is low, in the air too (ADR 0006). The standing box shows
        // Slide only when kept after a slide jump, below.
        Jump::None if player.low_box => Pose::Slide,
        Jump::None if player.hanging => Pose::Ceiling,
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
        // Jump and DoubleJump last until the apex (J21), then Fall. (H) WallJump too, the
        // simplest answer to the question left open by ADR 0006.
        Jump::None
            if player.vel.y < 0
                && matches!(previous, Pose::Jump | Pose::DoubleJump | Pose::WallJump) =>
        {
            previous
        }
        // Pushing against a wall touched at the end of this step, in the air, not rising in a
        // jump pose: the stickman faces the wall.
        Jump::None if pushes_against_wall(player, input) => Pose::WallSlide,
        Jump::None => Pose::Fall,
    };
    // The kept slide pose replaces only `Jump` and `Fall` in the air, and the normal pose of a
    // landing after which the ground slide starts again (cooldown as the next step sees it).
    let keep_slide = jump == Jump::None
        && slide_pose_kept
        && down
        && match pose {
            Pose::Jump | Pose::Fall => true,
            Pose::Land | Pose::Run => {
                landed
                    && tuning.ground_slide
                    && slide_can_start(player, down, player.slide_cooldown.saturating_sub(1))
            }
            _ => false,
        };
    let pose = if keep_slide { Pose::Slide } else { pose };
    // Down let go while rising: the `Jump` that the slide pose stood for goes on, with the age
    // of the jump (its stretch is not drawn a second time).
    let same = pose == player.pose || (slide_pose_kept && pose == Pose::Jump);
    if !same || jump != Jump::None || dash_started {
        player.pose_since = step;
    }
    player.pose = pose;
}

#[cfg(test)]
mod tests;
