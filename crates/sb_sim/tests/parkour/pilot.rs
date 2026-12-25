//! Essais entiers du Parkour pour les tests (spec 007, tâche 11, ADR 0023 point 9) : un pilote qui
//! tire les entrées en lisant l'essai, jusqu'à l'arrivée du parcours de test.
//!
//! Comme `last_stand/round.rs`, un seul fichier pour plusieurs crates : `sb_sim` (essais longs
//! figés, `tests/parkour.rs`) et `sb_net` (test de synchronisation), qui l'inclut par `#[path]`. Il
//! ne passe que par l'interface publique de `sb_sim`. Il ne contient aucune règle : il lit les vues
//! et choisit des touches.
//!
//! **Pilote** (`Pilot`). Il se promène d'abord sur le parcours (`wander` pas) : allers, retours et
//! arrêts, sauts, doubles sauts, dashs, glissades, accroches, sauts de mur, avec un demi-tour avant
//! l'arrivée. Ensuite, il court vers elle. Il saute au bord de chaque trou et rattrape une chute
//! par le double saut, mais il peut mourir, ou passer l'arrivée sur son élan : les graines des
//! tests sont choisies pour ce que chacun demande.
//!
//! Les valeurs figées (`FROZEN_PARKOUR_RUN`) dépendent de ce fichier : le changer oblige à les
//! recopier, sans monter `SIM_VERSION`.

// Each test crate uses its own part of this file.
#![allow(dead_code)]

use sb_sim::{
    Button, CourseId, Horizontal, MiniGame, PARKOUR_SOLO_SEED, Parkour, PlayerView, Pose, Rect,
    RunStatus, StepInput, UNITS_PER_PIXEL, Vertical,
};

const PX: i32 = UNITS_PER_PIXEL;

/// Room to the end of the floor ahead under which the pilot jumps.
const EDGE: i32 = 20 * PX;

/// Room to the end of the floor ahead above which it dashes or slides.
const ROOM: i32 = 320 * PX;

/// Distance to the start of the course and to the finish line at which a walk turns back.
const TURN: i32 = 90 * PX;

/// Test-only draw, fixed seed: SplitMix64, as in the other tests of the workspace.
struct Draw(u64);

impl Draw {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Integer in `[0, n[`, from the high 32 bits of one draw (ADR 0002).
    fn below(&mut self, n: u32) -> u32 {
        u32::try_from(((self.next_u64() >> 32) * u64::from(n)) >> 32).unwrap()
    }

    /// True one time in `n`.
    fn one_in(&mut self, n: u32) -> bool {
        self.below(n) == 0
    }
}

/// Draws the inputs of a run while reading it (module doc).
pub struct Pilot {
    draw: Draw,
    /// Steps of the walk before the way to the finish.
    wander: u32,
    left: bool,
    /// Steps during which Jump and Down are still held.
    jump_left: u32,
    down_left: u32,
    /// Steps without a direction, in the air or not.
    stop_left: u32,
}

impl Pilot {
    pub fn new(seed: u64, wander: u32) -> Self {
        Pilot {
            draw: Draw(seed),
            wander,
            left: false,
            jump_left: 0,
            down_left: 0,
            stop_left: 0,
        }
    }

    /// The input of the next step of `game`.
    pub fn input(&mut self, game: &Parkour) -> StepInput {
        let me = game.player_view();
        let wanders = game.step() < self.wander;
        self.jump_left = self.jump_left.saturating_sub(1);
        self.down_left = self.down_left.saturating_sub(1);
        self.stop_left = self.stop_left.saturating_sub(1);
        if wanders && self.draw.one_in(200) {
            self.stop_left = 10 + self.draw.below(40);
        }
        self.turn(game, &me, wanders);

        let mut input = StepInput::default();
        input.direction.horizontal = match (self.stop_left > 0, self.left) {
            (true, _) => Horizontal::None,
            (false, true) => Horizontal::Left,
            (false, false) => Horizontal::Right,
        };
        let (mut jump, mut dash) = (false, false);
        match me.pose {
            Pose::Idle | Pose::Run | Pose::Land | Pose::Slide => {
                let room = self.room_ahead(game.course().arena.solids, &me);
                if room < EDGE {
                    jump = true;
                } else if wanders {
                    jump = self.draw.one_in(40);
                    dash = room > ROOM && self.draw.one_in(60);
                    if room > ROOM && self.draw.one_in(60) {
                        self.down_left = 10 + self.draw.below(40);
                    }
                }
            }
            Pose::WallSlide => jump = self.draw.one_in(4),
            // Against the ceiling, Jump stays held; let go now and then.
            Pose::Ceiling => {
                if self.draw.one_in(40) {
                    self.jump_left = 0;
                }
            }
            Pose::Jump | Pose::Fall | Pose::WallJump => {
                let low = me.vel.y > 0 && me.pos.y > 700 * PX;
                jump = me.vel.y > 0 && self.draw.one_in(if low { 5 } else { 60 });
                dash = wanders && self.draw.one_in(80);
            }
            Pose::DoubleJump | Pose::Dash => {}
        }
        if jump {
            self.jump_left = 1 + self.draw.below(50);
            self.down_left = 0;
        }
        input.jump = Button {
            pressed: jump,
            held: self.jump_left > 0,
        };
        input.defense = Button {
            pressed: dash,
            held: dash,
        };
        if self.down_left > 0 {
            input.direction.vertical = Vertical::Down;
        }
        input
    }

    /// Chooses the side of the next step.
    fn turn(&mut self, game: &Parkour, me: &PlayerView, wanders: bool) {
        if !wanders || me.pos.x < game.course().arena.bounds.min.x + TURN {
            self.left = false;
        } else if me.pos.x > game.course().finish.x - TURN {
            self.left = true;
        } else if self.draw.one_in(150) {
            self.left = !self.left;
        }
    }

    /// Distance to the end of the floor under the feet, on the side of the pilot.
    fn room_ahead(&self, solids: &[Rect], me: &PlayerView) -> i32 {
        solids
            .iter()
            .filter(|solid| {
                solid.min.y == me.pos.y && (solid.min.x..solid.max.x).contains(&me.pos.x)
            })
            .map(|solid| {
                if self.left {
                    me.pos.x - solid.min.x
                } else {
                    solid.max.x - me.pos.x
                }
            })
            .max()
            .unwrap_or(0)
    }
}

/// Every pose of the kit.
pub const POSES: [Pose; 11] = [
    Pose::Idle,
    Pose::Run,
    Pose::Jump,
    Pose::DoubleJump,
    Pose::Fall,
    Pose::Land,
    Pose::Dash,
    Pose::Slide,
    Pose::WallSlide,
    Pose::WallJump,
    Pose::Ceiling,
];

/// A new run on the test course.
pub fn new_run() -> Parkour {
    Parkour::new(Parkour::PLAYERS, PARKOUR_SOLO_SEED, CourseId::Test)
}

/// The inputs of a run on the test course, drawn from `draw_seed` while reading a run that
/// receives them `delay` steps later (0, or the input delay of a session under GGRS, the empty
/// input before).
///
/// Drawn until `after_over` steps after the end of the run. Also returns the step at which the
/// run ended and how.
pub fn run_inputs(
    draw_seed: u64,
    wander: u32,
    delay: usize,
    after_over: u32,
) -> (Vec<StepInput>, u32, RunStatus) {
    let mut pilot = Pilot::new(draw_seed, wander);
    let mut game = new_run();
    let mut inputs: Vec<StepInput> = Vec::new();
    let mut over_at = None;
    while over_at.is_none_or(|over_at| game.step() < over_at + after_over) {
        inputs.push(pilot.input(&game));
        let received = (inputs.len() - 1)
            .checked_sub(delay)
            .map_or_else(StepInput::default, |index| inputs[index]);
        game.advance(&[received]);
        if over_at.is_none() && game.run_view().status != RunStatus::Running {
            over_at = Some(game.step());
        }
    }
    let over_at = over_at.expect("the loop only stops after the end");
    (inputs, over_at, game.run_view().status)
}
