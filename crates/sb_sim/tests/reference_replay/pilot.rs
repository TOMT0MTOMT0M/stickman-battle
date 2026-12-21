//! Pilote du replay de référence : il joue le kit de mouvement en regardant l'état (boucle
//! fermée), et ce qu'il a joué devient une suite d'entrées fixe, enregistrée au format compact.
//! Il ne sert qu'à réenregistrer le replay ; le test rejoue les entrées enregistrées sans lui.
//!
//! Le pilote vise des positions plutôt que des numéros de pas : après un réglage des valeurs
//! (tâche 13), il refait le même parcours et le test vérifie de nouveau que tout le kit y passe.
//! Il connaît la géométrie des arènes (`arena.rs`, provisoire) : si elle change, ses cibles en
//! px sont à revoir. Il panique, avec l'état du joueur, quand une étape n'aboutit pas.

use sb_sim::{
    ArenaId, Button, Direction, Horizontal, MiniGame, PlayerView, Pose, Sandbox, StepInput,
    UNITS_PER_PIXEL, Vec2, Vertical,
};

/// What the pilot played: inputs of slot 0, step by step, and a note on each part.
pub struct Recording {
    pub inputs: Vec<StepInput>,
    /// `(index of the first step of the part, what it does)`.
    pub notes: Vec<(usize, String)>,
}

/// Plays the tour of `arena` with one player.
pub fn record(arena: ArenaId, seed: u64) -> Recording {
    let mut pilot = Pilot {
        game: Sandbox::new(1, seed, arena),
        recording: Recording {
            inputs: Vec::new(),
            notes: Vec::new(),
        },
    };
    match arena {
        ArenaId::TestArena => arena_tour(&mut pilot),
        ArenaId::TestTrack => track_tour(&mut pilot),
        // The reference replay tours the two test arenas only (spec 002).
        ArenaId::Sabre | ArenaId::LastStand => {
            unreachable!("no reference tour in the arena of a game")
        }
    }
    pilot.recording
}

const fn px(v: i32) -> i32 {
    v * UNITS_PER_PIXEL
}

// Geometry of `arena.rs`, in px (provisional, task 4).
/// Top of the floor in both arenas: feet of a standing player.
const FLOOR_TOP: i32 = 781;
/// Low slab: x 420 to 580, top 88 px above the floor.
const SLAB: (i32, i32) = (420, 580);
const SLAB_TOP: i32 = FLOOR_TOP - 88;
/// Ceiling to hang from: x 660 to 1000.
const CEILING_MIDDLE: i32 = 830;
/// Small platform whose lower corners catch the head: left edge at x 1060.
const CORNER_LEFT: i32 = 1060;
/// Lone wall from x 1180, top 320 px above the floor.
const LONE_WALL_TOP: i32 = FLOOR_TOP - 320;
const LONE_WALL_RIGHT: i32 = 1196;
/// Middle of the void, between x 1260 and 1340.
const VOID_MIDDLE: i32 = 1300;
/// Half the width of the box, 14 px.
const HALF_WIDTH: i32 = 14;

// Values of the kit the pilot uses to steer (spec 001, criteria 1 and 2). Only for aiming:
// a wrong value here makes the pilot less precise, never the replay wrong.
const GROUND_ACCEL: i32 = 180 * UNITS_PER_PIXEL;
const AIR_ACCEL: i32 = 135 * UNITS_PER_PIXEL;
const RUN_SPEED: i32 = 540 * UNITS_PER_PIXEL;

const OFF: Button = Button {
    pressed: false,
    held: false,
};
/// New press, still down.
const PRESS: Button = Button {
    pressed: true,
    held: true,
};
/// Kept down.
const HOLD: Button = Button {
    pressed: false,
    held: true,
};
/// Pressed and let go between two steps.
const TAP: Button = Button {
    pressed: true,
    held: false,
};

use Horizontal as H;
use Vertical as V;

fn go(horizontal: Horizontal, vertical: Vertical) -> StepInput {
    StepInput {
        direction: Direction {
            horizontal,
            vertical,
        },
        ..StepInput::default()
    }
}

fn idle() -> StepInput {
    StepInput::default()
}

fn with_jump(mut input: StepInput, jump: Button) -> StepInput {
    input.jump = jump;
    input
}

fn with_dash(mut input: StepInput) -> StepInput {
    input.defense = PRESS;
    input
}

fn toward(from: i32, to: i32) -> Horizontal {
    if to > from { H::Right } else { H::Left }
}

/// Distance covered while braking from `speed` to 0 by `decel` per step (units, ADR 0002
/// integration: the mean of two speeds, divided by 60).
fn braking_distance(speed: i32, decel: i32) -> i32 {
    let (mut v, mut d) = (speed.abs(), 0);
    while v > 0 {
        let next = (v - decel).max(0);
        d += (v + next) / 120;
        v = next;
    }
    d
}

/// Direction that brings `view` to `target_x` and stops it there, for an acceleration of
/// `accel` per step: push while the target is beyond the braking distance, brake otherwise.
fn steer(view: &PlayerView, target_x: i32, accel: i32) -> Horizontal {
    let error = target_x - view.pos.x;
    let speed = view.vel.x;
    let moving_toward = speed != 0 && (speed > 0) == (error > 0);
    let faster = (speed.abs() + accel).min(RUN_SPEED);
    let reach = braking_distance(faster, accel) + (speed.abs() + faster) / 120;
    if speed == 0 {
        if error.abs() <= px(4) {
            H::None
        } else {
            toward(0, error)
        }
    } else if !moving_toward && speed != 0 {
        toward(speed, 0)
    } else if error.abs() > reach {
        toward(0, error)
    } else {
        H::None
    }
}

fn on_ground(view: &PlayerView) -> bool {
    matches!(view.pose, Pose::Idle | Pose::Run | Pose::Land | Pose::Slide) && view.vel.y == 0
}

struct Pilot {
    game: Sandbox,
    recording: Recording,
}

impl Pilot {
    fn view(&self) -> PlayerView {
        self.game.view(0)
    }

    fn note(&mut self, text: &str) {
        let at = self.recording.inputs.len();
        self.recording.notes.push((at, text.to_string()));
    }

    fn step(&mut self, input: StepInput) {
        self.game.advance(&[input]);
        self.recording.inputs.push(input);
    }

    fn repeat(&mut self, steps: u32, input: StepInput) {
        for _ in 0..steps {
            self.step(input);
        }
    }

    /// Plays the input `next` returns until it returns `None`; panics after `limit` steps.
    fn until(
        &mut self,
        what: &str,
        limit: u32,
        mut next: impl FnMut(&PlayerView, u32) -> Option<StepInput>,
    ) {
        for _ in 0..limit {
            let view = self.view();
            match next(&view, self.game.step()) {
                Some(input) => self.step(input),
                None => return,
            }
        }
        panic!(
            "pilot: {what} not done after {limit} steps, at step {}: {:?}",
            self.game.step(),
            self.view()
        );
    }

    /// No input until the player stands still in `Idle`.
    fn settle(&mut self) {
        self.until("settle", 300, |v, _| {
            (!(v.pose == Pose::Idle && v.vel == Vec2::default())).then(idle)
        });
    }

    /// No input until the dash is ready.
    fn wait_dash_ready(&mut self) {
        self.until("dash ready", 120, |v, _| (v.dash_cooldown > 0).then(idle));
        self.settle();
    }

    /// Walks to `x_px` on the ground and stops there, within 4 px.
    fn walk_to(&mut self, x_px: i32) {
        let target = px(x_px);
        self.until("walk", 600, |v, _| {
            let h = steer(v, target, GROUND_ACCEL);
            let arrived = h == H::None && v.vel.x == 0;
            (!arrived).then(|| go(h, V::None))
        });
        self.settle();
    }

    /// Short taps on the ground until `lo <= x <= hi` (units).
    fn nudge_into(&mut self, lo: i32, hi: i32) {
        for _ in 0..40 {
            let x = self.view().pos.x;
            if (lo..=hi).contains(&x) {
                return;
            }
            self.step(go(if x < lo { H::Right } else { H::Left }, V::None));
            self.until("tap", 20, |v, _| (v.vel.x != 0).then(idle));
        }
        panic!("pilot: cannot nudge into {lo}..={hi}: {:?}", self.view());
    }

    /// No input (but `held` jump) until the vertical speed is no longer upwards.
    fn rise(&mut self, jump: Button) {
        self.until("apex", 120, |v, _| {
            (v.vel.y < 0).then(|| with_jump(idle(), jump))
        });
    }

    /// Jump straight up, dash in `direction` at the apex, then settle.
    fn air_dash(&mut self, direction: Direction) {
        self.step(with_jump(idle(), PRESS));
        self.rise(OFF);
        self.step(with_dash(go(direction.horizontal, direction.vertical)));
        self.settle();
    }

    /// Right after a dash is triggered: jump while the pose is still `Dash`, at dash speed,
    /// keeping `input` (a dash-jump, criterion 14).
    fn jump_while_dashing(&mut self, input: StepInput) {
        let v = self.view();
        assert!(
            v.pose == Pose::Dash && v.vel.x.abs() > RUN_SPEED,
            "pilot: no dash to jump from: {v:?}"
        );
        self.step(with_jump(input, TAP));
    }

    fn wait_respawn(&mut self, mut input: impl FnMut(&PlayerView) -> StepInput) {
        let spawn = self.game.arena().spawn;
        let mut away = false;
        self.until("respawn", 600, |v, _| {
            let back = away && v.pos == spawn && v.prev_pos == spawn;
            away |= v.pos != spawn;
            (!back).then(|| input(v))
        });
    }
}

fn dir(horizontal: Horizontal, vertical: Vertical) -> Direction {
    Direction {
        horizontal,
        vertical,
    }
}

/// Test arena: everything but the bunnyhop to 864 px/s, which needs the track.
fn arena_tour(p: &mut Pilot) {
    p.note("stand still");
    p.repeat(10, idle());

    p.note("jump in place, held past the apex (reduced gravity), fall");
    p.step(with_jump(idle(), PRESS));
    p.rise(HOLD);
    p.repeat(10, with_jump(idle(), HOLD));
    p.note("jump pressed just before landing: buffered, it leaves on landing; land");
    p.until("near the floor", 120, |v, _| {
        (v.pos.y < px(FLOOR_TOP - 40)).then(idle)
    });
    p.step(with_jump(idle(), TAP));
    p.until("buffered jump", 20, |v, step| {
        (!(v.pose == Pose::Jump && v.pose_since == step)).then(idle)
    });
    p.settle();

    p.note("double jump at the apex, land");
    p.step(with_jump(idle(), PRESS));
    p.rise(OFF);
    p.step(with_jump(idle(), PRESS));
    p.settle();

    p.note("dash up from the ground, dash pressed again during the cooldown");
    p.step(with_dash(go(H::None, V::Up)));
    p.repeat(15, idle());
    p.step(with_dash(idle()));
    p.settle();

    p.note("jump onto the low slab");
    p.walk_to(SLAB.0 - 40);
    p.step(with_jump(idle(), PRESS));
    p.until("above the slab", 60, |v, _| {
        (v.pos.y > px(SLAB_TOP - 12)).then(|| with_jump(idle(), HOLD))
    });
    let middle = px((SLAB.0 + SLAB.1) / 2);
    p.until("on the slab", 120, |v, _| {
        let landed = on_ground(v) && v.pos.y == px(SLAB_TOP) && v.vel.x == 0;
        (!landed).then(|| go(steer(v, middle, AIR_ACCEL), V::None))
    });
    p.settle();
    p.note("walk off the left edge, jump two steps later: coyote time");
    p.until("off the slab", 60, |v, _| {
        (v.pose != Pose::Fall).then(|| go(H::Left, V::None))
    });
    p.step(go(H::Left, V::None));
    p.step(with_jump(go(H::Left, V::None), TAP));
    let spawn_x = p.game.arena().spawn.x;
    p.until("landed after the coyote jump", 120, |v, _| {
        (!on_ground(v)).then(|| go(steer(v, spawn_x, AIR_ACCEL), V::None))
    });
    p.settle();

    p.note("dash left under the inner wall, into the gap between the close walls");
    p.wait_dash_ready();
    p.walk_to(300);
    p.step(with_dash(go(H::Left, V::None)));
    p.repeat(20, go(H::Left, V::None));
    p.settle();
    p.note("jump against the outer wall, wall slide, wall jump");
    p.step(with_jump(go(H::Left, V::None), PRESS));
    p.rise(HOLD);
    let mut slides = 0;
    p.until("wall slide on the outer wall", 120, |v, _| {
        slides += u32::from(v.pose == Pose::WallSlide);
        (slides < 8).then(|| go(H::Left, V::None))
    });
    p.step(with_jump(go(H::Left, V::None), PRESS));
    p.repeat(8, with_jump(go(H::Left, V::None), HOLD));
    p.note("push against the inner wall, wall slide, wall jump back");
    let mut slides = 0;
    p.until("wall slide on the inner wall", 120, |v, _| {
        slides += u32::from(v.pose == Pose::WallSlide);
        (slides < 8).then(|| go(H::Right, V::None))
    });
    p.step(with_jump(go(H::Right, V::None), PRESS));
    p.repeat(8, with_jump(go(H::Right, V::None), HOLD));
    p.settle();

    p.note("slide under the low slab, dash refused under it, slide jump past it");
    p.wait_dash_ready();
    p.walk_to(300);
    p.until("slide", 30, |v, _| {
        let fast = v.vel.x >= px(378) && v.pos.x >= px(340);
        (v.pose != Pose::Slide).then(|| go(H::Right, if fast { V::Down } else { V::None }))
    });
    let under = |v: &PlayerView| v.pos.x + px(HALF_WIDTH) > px(SLAB.0) + px(8);
    p.until("under the slab", 60, |v, _| {
        (!under(v)).then(|| go(H::Right, V::Down))
    });
    p.step(with_dash(go(H::Right, V::Down)));
    p.until("past the slab", 60, |v, _| {
        (v.pos.x - px(HALF_WIDTH) < px(SLAB.1) + px(8)).then(|| go(H::Right, V::Down))
    });
    p.step(with_jump(go(H::Right, V::Down), TAP));
    p.settle();

    p.note("hang from the ceiling for 20 steps, let go, double jump back to it");
    p.walk_to(CEILING_MIDDLE);
    p.step(with_jump(idle(), PRESS));
    p.until("hanging", 60, |v, _| {
        (v.pose != Pose::Ceiling).then(|| with_jump(idle(), HOLD))
    });
    p.repeat(19, with_jump(idle(), HOLD));
    p.repeat(4, idle());
    p.note("hang until the 60 steps shared by both hangs run out, jump still held");
    p.step(with_jump(idle(), PRESS));
    p.until("hanging again", 60, |v, _| {
        (v.pose != Pose::Ceiling).then(|| with_jump(idle(), HOLD))
    });
    p.until("hang worn out", 80, |v, _| {
        (v.pose == Pose::Ceiling).then(|| with_jump(idle(), HOLD))
    });
    p.until("landed after the hang", 120, |v, _| {
        (!on_ground(v)).then(|| with_jump(idle(), HOLD))
    });
    p.settle();

    p.note("jump with the head 2 px under the corner: corner correction");
    p.walk_to(CORNER_LEFT - HALF_WIDTH - 4);
    let corner = px(CORNER_LEFT - HALF_WIDTH);
    p.nudge_into(corner + 1, corner + px(4));
    p.step(with_jump(idle(), PRESS));
    p.rise(HOLD);
    p.settle();

    p.note("jump and double jump over the lone wall, fall into the void, respawn");
    p.walk_to(1145);
    p.step(with_jump(idle(), PRESS));
    p.rise(HOLD);
    p.step(with_jump(idle(), PRESS));
    p.until("above the lone wall", 60, |v, _| {
        (v.pos.y > px(LONE_WALL_TOP - 4)).then(|| with_jump(idle(), HOLD))
    });
    let mut past = false;
    p.wait_respawn(|v| {
        past |= v.pos.x - px(HALF_WIDTH) > px(LONE_WALL_RIGHT + 4);
        let h = if past {
            steer(v, px(VOID_MIDDLE), AIR_ACCEL)
        } else {
            H::Right
        };
        go(h, V::None)
    });

    p.note("stand still");
    p.repeat(10, idle());
}

/// Test track: bunnyhop from a standstill to 864 px/s, dashes in the other directions,
/// dash-jumps on the ground and in the air.
fn track_tour(p: &mut Pilot) {
    p.note("stand still");
    p.repeat(5, idle());

    p.note("run, then bunnyhop: each jump the step after landing, until 864 px/s");
    p.until("full speed", 10, |v, _| {
        (v.vel.x < RUN_SPEED).then(|| go(H::Right, V::None))
    });
    p.step(with_jump(go(H::Right, V::None), TAP));
    p.until("864 px/s", 600, |v, step| {
        if v.vel.x >= px(864) {
            return None;
        }
        let just_landed = v.landed_at == step && v.landed_at != 0;
        Some(with_jump(
            go(H::Right, V::None),
            if just_landed { TAP } else { OFF },
        ))
    });
    p.note("run off the end of the track, respawn");
    p.wait_respawn(|_| go(H::Right, V::None));
    p.settle();

    p.note("dash right on the ground, jump during the dash: dash-jump");
    p.step(with_dash(go(H::Right, V::None)));
    p.jump_while_dashing(go(H::Right, V::None));
    p.settle();

    p.note("air dash down-right");
    p.wait_dash_ready();
    p.air_dash(dir(H::Right, V::Down));

    p.note("dash up-right from the ground, jump during the dash: dash-jump in the air");
    p.wait_dash_ready();
    p.step(with_dash(go(H::Right, V::Up)));
    p.jump_while_dashing(go(H::Right, V::Up));
    p.settle();

    p.note("air dash down");
    p.wait_dash_ready();
    p.air_dash(dir(H::None, V::Down));

    p.note("air dash down-left");
    p.wait_dash_ready();
    p.air_dash(dir(H::Left, V::Down));

    p.note("dash left on the ground");
    p.wait_dash_ready();
    p.step(with_dash(go(H::Left, V::None)));
    p.settle();

    p.note("dash up-left from the ground");
    p.wait_dash_ready();
    p.step(with_dash(go(H::Left, V::Up)));
    p.settle();

    p.note("stand still");
    p.repeat(10, idle());
}
