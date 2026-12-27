//! Arenas of Last Stand (spec 016, ADR 0025): constant data, read by the game.
//!
//! An arena gives, for each stage of the shrinking, the list of its floors, the main platform
//! always first. A floor keeps its rank, and only the last ones of the list go away. The ends of
//! the floors, above the void, are those of the flat platform at every stage (`platform_at` in the
//! game). The main platform is that flat platform too, but in the Stairs, where it is the top.

use super::{Arena, LAST_STAND_ARENA, px_rect};
use crate::geom::Rect;

/// Stages of a round: the start, then one per shrink.
pub const LAST_STAND_STAGES: usize = 6;

numbered_arenas! {
    /// Number of a Last Stand arena. Frozen, never reused: it goes in replay headers. From 0 to 14
    /// only, 15 is "at random" in the match card (ADR 0025).
    pub enum LastStandArenaId -> LastStandArena {
        Flat = 0 => FLAT,
        /// "Le Toit suspendu".
        HangingRoof = 1 => HANGING_ROOF,
        /// "Les Gradins".
        Bleachers = 2 => BLEACHERS,
        /// "Les Marches".
        Stairs = 3 => STAIRS,
    }
}

#[derive(Debug)]
pub struct LastStandArena {
    /// Frame, without any solid (`ArenaId::LastStand`).
    pub arena: &'static Arena,
    /// Floors of each stage, 0 at the start; the main platform first.
    pub floors: [&'static [Rect]; LAST_STAND_STAGES],
    /// How many of the first floors of the start one starts on: each player stands on the highest
    /// of them under its body.
    pub start_floors: usize,
}

/// Main platform of each stage: top at y = 560, 16 px thick, centred on x = 838.
const MAIN: [Rect; LAST_STAND_STAGES] = [
    px_rect(138, 560, 1538, 576),
    px_rect(243, 560, 1433, 576),
    px_rect(348, 560, 1328, 576),
    px_rect(453, 560, 1223, 576),
    px_rect(558, 560, 1118, 576),
    px_rect(688, 560, 988, 576),
];

static FLAT: LastStandArena = LastStandArena {
    arena: &LAST_STAND_ARENA,
    floors: [
        &[MAIN[0]],
        &[MAIN[1]],
        &[MAIN[2]],
        &[MAIN[3]],
        &[MAIN[4]],
        &[MAIN[5]],
    ],
    start_floors: 1,
};

/// The flat platform and a roof 180 px above it, which shrinks with it and is gone at the last
/// stage.
static HANGING_ROOF: LastStandArena = LastStandArena {
    arena: &LAST_STAND_ARENA,
    floors: [
        &[MAIN[0], px_rect(628, 380, 1048, 396)],
        &[MAIN[1], px_rect(670, 380, 1006, 396)],
        &[MAIN[2], px_rect(712, 380, 964, 396)],
        &[MAIN[3], px_rect(754, 380, 922, 396)],
        &[MAIN[4], px_rect(796, 380, 880, 396)],
        &[MAIN[5]],
    ],
    start_floors: 1,
};

/// The flat platform and two stands 160 px above it, which lose their outer end and are gone at
/// stage 3.
static BLEACHERS: LastStandArena = LastStandArena {
    arena: &LAST_STAND_ARENA,
    floors: [
        &[
            MAIN[0],
            px_rect(278, 400, 578, 416),
            px_rect(1098, 400, 1398, 416),
        ],
        &[
            MAIN[1],
            px_rect(383, 400, 578, 416),
            px_rect(1098, 400, 1293, 416),
        ],
        &[
            MAIN[2],
            px_rect(488, 400, 578, 416),
            px_rect(1098, 400, 1188, 416),
        ],
        &[MAIN[3]],
        &[MAIN[4]],
        &[MAIN[5]],
    ],
    start_floors: 1,
};

/// Top of the Stairs, 100 px above the flat platform: whole up to stage 4, then 300 px wide.
const TOP: Rect = px_rect(558, 460, 1118, 476);
/// Risers under the ends of the top, down to the middle steps. With those under the middle steps, no
/// gap opens towards the inside.
const HIGH_RISERS: [Rect; 2] = [px_rect(558, 476, 574, 576), px_rect(1102, 476, 1118, 576)];
const LOW_RISERS: [Rect; 2] = [px_rect(348, 576, 364, 676), px_rect(1312, 576, 1328, 676)];
/// Middle steps, 100 px under the top: whole, then halved at stage 3.
const MIDDLE_STEPS: [Rect; 2] = [px_rect(348, 560, 558, 576), px_rect(1118, 560, 1328, 576)];
/// Low steps, 200 px under the top: whole, then halved at stage 1.
const LOW_STEPS: [Rect; 2] = [px_rect(138, 660, 348, 676), px_rect(1328, 660, 1538, 676)];

/// A top and two steps on each side. The steps go one by one, from the outside. The order (top,
/// middle steps, high risers, low steps, low risers) lets the last floors go first.
static STAIRS: LastStandArena = LastStandArena {
    arena: &LAST_STAND_ARENA,
    floors: [
        &[
            TOP,
            MIDDLE_STEPS[0],
            MIDDLE_STEPS[1],
            HIGH_RISERS[0],
            HIGH_RISERS[1],
            LOW_STEPS[0],
            LOW_STEPS[1],
            LOW_RISERS[0],
            LOW_RISERS[1],
        ],
        &[
            TOP,
            MIDDLE_STEPS[0],
            MIDDLE_STEPS[1],
            HIGH_RISERS[0],
            HIGH_RISERS[1],
            px_rect(243, 660, 348, 676),
            px_rect(1328, 660, 1433, 676),
            LOW_RISERS[0],
            LOW_RISERS[1],
        ],
        &[
            TOP,
            MIDDLE_STEPS[0],
            MIDDLE_STEPS[1],
            HIGH_RISERS[0],
            HIGH_RISERS[1],
        ],
        &[
            TOP,
            px_rect(453, 560, 558, 576),
            px_rect(1118, 560, 1223, 576),
            HIGH_RISERS[0],
            HIGH_RISERS[1],
        ],
        &[TOP],
        &[px_rect(688, 460, 988, 476)],
    ],
    start_floors: 9,
};

#[cfg(test)]
mod tests;
