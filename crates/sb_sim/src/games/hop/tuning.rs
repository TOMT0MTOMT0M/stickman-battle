//! Réglages de Hop (spec 017, « Réglages ») : le seul fichier à modifier après avoir joué. Tout
//! est provisoire (P). Durées en pas (60 par seconde), longueurs en sous-pixels (1 px = 256).
//! L'écart visé, la colonne des écarts minimaux (normal ou mort subite) et les seuils se lisent au
//! pas du passage précédent, sauf `HIGH_FROM_STEP`, lu au pas du passage lui-même.
//! Changer une valeur change tous les motifs : `SIM_VERSION` monte (ADR 0026).

use crate::UNITS_PER_PIXEL;

const fn px(v: i32) -> i32 {
    v * UNITS_PER_PIXEL
}

// Pace.

/// Passes known in advance, enough to hold the next one of each beam.
pub(crate) const QUEUE_LEN: usize = 4;
/// Step of the first pass, a low one: stands for a countdown.
pub(crate) const FIRST_PASS_STEP: u32 = 240;
/// Target gap between two passes at the start.
pub(crate) const START_GAP: u32 = 96;
/// Target gap once the plateau is reached.
pub(crate) const PLATEAU_GAP: u32 = 40;
/// Step of the plateau: the target gap goes down to it in a straight line.
pub(crate) const PLATEAU_STEP: u32 = 5_400;
/// The target gap is drawn within plus or minus this percentage.
pub(crate) const GAP_VARIATION_PERCENT: u32 = 15;
/// At most this many passes of one beam in a row, once both beams are in play.
pub(crate) const MAX_SAME_IN_A_ROW: u8 = 2;

// Novelties: the step from which each one is allowed, and its share.

/// The first pass from this step on is a high one: read at the step of that pass itself.
pub(crate) const HIGH_FROM_STEP: u32 = 720;
/// Share of the high passes after that first one.
pub(crate) const HIGH_PERCENT: u32 = 50;
/// First step of the returns.
pub(crate) const RETURN_FROM_STEP: u32 = 1_200;
/// Share of the returns among the paths that allow one.
pub(crate) const RETURN_PERCENT: u32 = 15;
/// First step of the feints.
pub(crate) const FEINT_FROM_STEP: u32 = 1_800;
/// Share of the feints among the paths that allow one.
pub(crate) const FEINT_PERCENT: u32 = 20;
/// First step of the tight crossings (low and high at the minimum gap).
pub(crate) const TIGHT_FROM_STEP: u32 = 2_700;
/// Share of the tight crossings among the low/high pairs.
pub(crate) const TIGHT_PERCENT: u32 = 25;

// Paths of a beam from one pass to the next.

/// Notice: no change of speed nor of direction during this many steps before a pass. So it is
/// also the minimum gap between two passes of one beam, even with the other beam in between.
pub(crate) const NOTICE_STEPS: u32 = 24;
/// Length of the entry of a beam, before its first pass.
pub(crate) const ENTRY_STEPS: u32 = 120;
/// A feint or a return needs at least this many steps between two passes of its beam, before
/// a high one is put off (`STEPS_PER_LOW`).
pub(crate) const TRICK_MIN_STEPS: u32 = 72;
/// Part of the way to the notice that a feint covers in the first half of that time.
pub(crate) const FEINT_FAST_PERCENT: i32 = trial(option_env!("HOP_FAST"), 80).cast_signed();

// TRIAL ONLY, never to be merged: remedies against the feints that lie, set at build time.

const fn trial(value: Option<&str>, default: u32) -> u32 {
    match value {
        None => default,
        Some(text) => match u32::from_str_radix(text, 10) {
            Ok(value) => value,
            Err(_) => panic!("not a number"),
        },
    }
}
/// A: no low pass before this many steps after a tricked high one. 0 = no rule.
pub(crate) const TRICKED_HIGH_LOW_GAP: u32 = trial(option_env!("HOP_MIRROR"), 0);
/// A: 1 = only after a feint, not after a return.
pub(crate) const MIRROR_FEINTS_ONLY: bool = trial(option_env!("HOP_MIRROR_FEINTS"), 0) == 1;
/// B: notice of the feints alone.
pub(crate) const FEINT_NOTICE_STEPS: u32 = trial(option_env!("HOP_NOTICE"), 24);
/// D: 1 = no feint on a beam while the one of the other is not over.
pub(crate) const ONE_FEINT: bool = trial(option_env!("HOP_ONE"), 0) == 1;

// Minimum gaps between passes, normal then in sudden death. `NOTICE_STEPS` is one more.

/// Low then high.
pub(crate) const LOW_HIGH_GAP: u32 = 20;
/// Low then high, in sudden death.
pub(crate) const SUDDEN_LOW_HIGH_GAP: u32 = 12;
/// High then low.
pub(crate) const HIGH_LOW_GAP: u32 = 16;
/// High then low, in sudden death.
pub(crate) const SUDDEN_HIGH_LOW_GAP: u32 = 8;
/// Low then low.
pub(crate) const LOW_LOW_GAP: u32 = 52;
/// Low then low, in sudden death.
pub(crate) const SUDDEN_LOW_LOW_GAP: u32 = 50;
/// High then high.
pub(crate) const HIGH_HIGH_GAP: u32 = 24;
/// High then high, in sudden death.
pub(crate) const SUDDEN_HIGH_HIGH_GAP: u32 = 24;
/// Low then high or high then low, outside a tight crossing.
pub(crate) const LOOSE_CROSS_GAP: u32 = 32;
/// Steps kept for each low pass to jump, in every rule that counts them: two highs around k
/// lows, a tricked low then the next high, a low then a tricked high (put off to this gap).
pub(crate) const STEPS_PER_LOW: u32 = 46;
/// Two highs around k lows: k × `STEPS_PER_LOW` + this.
pub(crate) const HIGHS_AROUND_LOWS_EXTRA: u32 = 16;
/// Two highs around k lows, in sudden death.
pub(crate) const SUDDEN_HIGHS_AROUND_LOWS_EXTRA: u32 = 16;

// End of a round, versus only.

/// First step of the sudden death.
pub(crate) const SUDDEN_DEATH_STEP: u32 = 7_200;
/// Target gap at the end of the ramp of the sudden death; it starts from `PLATEAU_GAP`.
pub(crate) const SUDDEN_DEATH_GAP: u32 = 30;
/// Length of that ramp.
pub(crate) const SUDDEN_DEATH_RAMP_STEPS: u32 = 1_800;
/// Safety end: the round is over at this step, the survivors are all first.
pub(crate) const SAFETY_END_STEP: u32 = 10_800;
/// Closing: steps between the end decided (step E) and the round over.
pub(crate) const CLOSING_STEPS: u32 = 30;

// Killing bands of the beams, (bottom, top) above the ground.

/// The single line of the low beam.
pub(crate) const LOW_BANDS: [(i32, i32); 1] = [(px(14), px(26))];
/// The three lines of the high beam. The empty bands between them are smaller than a body.
pub(crate) const HIGH_BANDS: [(i32, i32); 3] =
    [(px(66), px(78)), (px(154), px(166)), (px(242), px(254))];

// The track. A beam reaches from the post to both ends of the floor.

/// Width of the frame (ADR 0003).
pub(crate) const FRAME_WIDTH: i32 = px(1_417);
/// Height of the frame (ADR 0003).
pub(crate) const FRAME_HEIGHT: i32 = px(797);
/// Left end of the floor: no body box goes past it.
pub(crate) const FLOOR_LEFT: i32 = px(58);
/// Right end of the floor.
pub(crate) const FLOOR_RIGHT: i32 = px(1_358);
/// Top of the floor.
pub(crate) const FLOOR_TOP: i32 = px(600);
/// Thickness of the floor.
pub(crate) const FLOOR_THICKNESS: i32 = px(16);
/// The post, in the middle of the floor.
pub(crate) const POST_X: i32 = i32::midpoint(FLOOR_LEFT, FLOOR_RIGHT);
