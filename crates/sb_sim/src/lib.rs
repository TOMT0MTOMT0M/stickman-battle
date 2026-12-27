//! Simulation déterministe de Stickman Battle, à pas fixe et en entiers (ADR 0002).
//! Interface : ADR 0006.
#![no_std]

extern crate alloc;

use alloc::vec::Vec;

mod arena;
mod checksum;
mod collision;
mod course;
mod games;
mod geom;
mod input;
mod math;
mod movement;
mod player;
mod rng;
mod sandbox;
mod trig;

pub use arena::{
    Arena, ArenaId, LAST_STAND_STAGES, LastStandArena, LastStandArenaId, SabreArena, SabreArenaId,
};
pub use course::text::{
    CourseError, CourseErrorKind, CourseText, MAX_GATES, TextGate, TextPoint, TextRect, TextSpikes,
    parse as parse_course, print as course_print,
};
pub use course::{Course, CourseId, Gate, Side, Spikes};
pub use games::hop::{Beam, BeamView, Hop, HopRoundView, HopperView, SOLO_SEED as HOP_SOLO_SEED};
pub use games::last_stand::{
    CHARGE_STEPS as LAST_STAND_CHARGE_STEPS, ContenderAction, ContenderView, LastStand, LedgeSide,
    PREPARATION_STEPS as LAST_STAND_PREPARATION_STEPS, PlatformView, RoundView, Strike,
};
pub use games::parkour::{
    COUNTDOWN_STEPS as PARKOUR_COUNTDOWN_STEPS, MAX_RUN_STEPS, Parkour, ParkourSolo,
    RESTART_STEPS as PARKOUR_RESTART_STEPS, RunStatus, RunView, SOLO_SEED as PARKOUR_SOLO_SEED,
    SoloPhase, SoloTick,
};
pub use games::sabre::{FighterAction, FighterView, MatchPhase, MatchView, Sabre, WallsView};
pub use geom::{Rect, Vec2};
pub use input::{Button, Direction, Horizontal, StepInput, Vertical};
pub use player::{
    BODY_HEIGHT, BODY_WIDTH, DASH_COOLDOWN_STEPS, Facing, PlayerState, PlayerView, Pose,
    SLIDE_HEIGHT,
};
pub use rng::Rng;
pub use sandbox::Sandbox;

/// Simulation steps per second.
pub const STEPS_PER_SECOND: i32 = 60;

/// Position units in one simulation pixel.
pub const UNITS_PER_PIXEL: i32 = 256;

pub const MAX_PLAYERS: usize = 8;

/// Version of the simulation rules (ADR 0002): changing a rule or a value of the kit, a
/// rounding, the order of a step, the draw or the checksum makes the replays and ghosts of the
/// previous version invalid. Bump it with any such change, record the reference replay again
/// (`crates/sb_sim/tests/reference_replay.rs`), which stores the version it was recorded
/// with, copy the new frozen values of the long runs (`FROZEN_LONG_RUN`,
/// `crates/sb_sim/tests/determinism.rs`, `FROZEN_SABRE_RUN`, `crates/sb_sim/tests/sabre.rs`,
/// `FROZEN_LAST_STAND_RUN`, `crates/sb_sim/tests/last_stand.rs`, `FROZEN_PARKOUR_RUN`,
/// `crates/sb_sim/tests/parkour.rs`, and `FROZEN_HOP_RUN`, `crates/sb_sim/tests/hop.rs`, which
/// their failure messages print), copy the sums of the routes of the Parkour if they changed
/// (`FROZEN_ROUTE_SUMS`, `crates/sb_sim/tests/parkour_routes.rs`, printed too), copy the new prints of
/// the courses only if a course changed (`FROZEN_COURSE_PRINTS`, `crates/sb_sim/src/course.rs`,
/// ADR 0022 point 4), then record the frozen replays of `sb_replay` again
/// (`SB_REPLAY_RECORD=1 cargo test -p sb_replay --test frozen_replays`): those of the sandbox
/// from the new reference replay, that of the sabre duel (`sabre.sbr`) from its script, and those of
/// Last Stand (`last_stand.sbr`), of the Parkour (`parkour-test.sbr`) and of Hop (`hop.sbr`,
/// `hop-solo.sbr`) from their pilots; then copy the verified times (`FROZEN_PARKOUR_TIMES` and
/// `FROZEN_HOP_TIME`, in the same test).
/// Recording without bumping it still passes the tests: the review has to see it. Since the
/// frozen replay of the sabre duel (spec 003, task 5), this holds for its rules too (ADR 0009
/// point 9), and since that of Last Stand (spec 006, task 21), for the rules of Last Stand (ADR
/// 0015 point 11). For the Parkour (ADR 0023 point 9), it covers its state, its checksum, the order
/// of its step, the crossing of a line, the time and the spikes, not `ParkourSolo`, which stays out
/// of the replays. For Hop (ADR 0026), it covers every setting of `games/hop/tuning.rs` and the order
/// of the draw. 3 since spec 005, task 3 (the parry on its own button, the stun of 30 steps); 4 since
/// spec 009, task 1 (the frozen stun, the invincibility lost by attacking, the clash slide); 5
/// since spec 009, task 3 (+ 15 % only for the jump out of a real slide, no hang recharge by a
/// wall while hanging), which also changes the sums of the sandbox; 6 since spec 009, task 6
/// (the missed parry is immobile); 7 since spec 009, task 2 (the walls of the sabre duel close
/// in); 8 since the walls start again after 600 fighting steps without a touch, not 1 800 (Hugo,
/// 21/12, question 8); 9 since spec 006, task 11 (the rules of Last Stand, decided by Tom on 21/12:
/// no checksum of the sandbox nor of the sabre duel changes, the frozen files only carry the new
/// version); 10 since spec 007, task 11 (the rules of the Parkour, ADR 0023: no checksum of the
/// sandbox, of the sabre duel nor of Last Stand changes, the frozen files only carry the new
/// version); 11 since the parry window lasts 14 steps, not 7, in the sabre duel and in Last Stand
/// (decided by Tom on 25/12/2026, provisional until Hugo confirms it, the alternative is 9; spec 005
/// criterion 5, spec 006 criterion 15: no checksum of the sandbox nor of the Parkour changes, their
/// frozen files only carry the new version); 12 since the sabre duel and Last Stand have arenas
/// (spec 016, ADR 0025: the arena is part of the state and, outside the flat one, of the checksum;
/// no checksum of the flat arenas, of the sandbox nor of the Parkour changes, the frozen files only
/// carry the new version); 13 is the third arena of the sabre duel, on its own branch (spec 016,
/// task 7); 14 since Hop is in the replays (spec 017, task 4, ADR 0026: no checksum of another game
/// changes, their frozen files only carry the new version).
pub const SIM_VERSION: u32 = 14;

/// Common contract of the mini-games. Creation stays outside the trait:
/// `new(players, seed, …game options)`, which panics on a wrong player count.
///
/// `bot_input` and `is_active` have default values (spec 013, choice 1), and a missing one is not
/// an error: a type that wraps a game has to forward both, or the bot of that game never plays
/// and its eliminated players are never seen.
pub trait MiniGame: Clone {
    /// One simulation step. `inputs[slot]` ; panics if the length is not the player count.
    fn advance(&mut self, inputs: &[StepInput]);
    /// Number of steps already simulated. 0 before the first one.
    fn step(&self) -> u32;
    fn checksum(&self) -> u64;
    /// `ranking()[slot]` = place, 1 is first, ties share a place. Empty until the game is over.
    /// A run of the parkour that ends without reaching the finish line is over and stays
    /// without a ranking (ADR 0023, point 6).
    fn ranking(&self) -> Vec<u8>;
    /// The input a bot would play in `slot` at the next step, from the current state only: same
    /// state, same input, and calling it changes nothing. The caller gives it to `advance` in
    /// place of the input of the player who left; the game does not know which slots are bots.
    /// By default, the empty input, whatever `slot` is.
    fn bot_input(&self, _slot: usize) -> StepInput {
        StepInput::default()
    }
    /// False once the inputs of `slot` change nothing any more, for ever: it never becomes true
    /// again along one sequence of inputs. Inputs ignored only for a while leave it true. Under
    /// rollback, a predicted state may answer false, then true once corrected: only keep the
    /// answer of a confirmed state. By default, always true, whatever `slot` is.
    fn is_active(&self, _slot: usize) -> bool {
        true
    }
}
