//! Arenas of Last Stand (spec 016, ADR 0025): constant data, read by the game.
//!
//! An arena gives, for each stage of the shrinking, the list of its floors, the main platform
//! always first. The main platform is the one that the game computes today (`platform_at`).

use super::{Arena, LAST_STAND_ARENA, px_rect};
use crate::geom::Rect;

/// Stages of a round: the start, then one per shrink.
pub const LAST_STAND_STAGES: usize = 6;

/// Number of a Last Stand arena. Frozen, never reused: it goes in replay headers. From 0 to 14
/// only, 15 is "at random" in the match card (ADR 0025).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LastStandArenaId {
    Flat = 0,
    /// "Le Toit suspendu".
    HangingRoof = 1,
    /// "Les Gradins".
    Bleachers = 2,
}

#[derive(Debug)]
pub struct LastStandArena {
    /// Frame, without any solid (`ArenaId::LastStand`).
    pub arena: &'static Arena,
    /// Floors of each stage, 0 at the start; the main platform first.
    pub floors: [&'static [Rect]; LAST_STAND_STAGES],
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
};

impl LastStandArenaId {
    /// Every arena, by number.
    pub const ALL: [Self; 3] = [Self::Flat, Self::HangingRoof, Self::Bleachers];

    /// `None` for an unknown number.
    pub fn from_u8(number: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|&id| id as u8 == number)
    }

    pub fn data(self) -> &'static LastStandArena {
        match self {
            Self::Flat => &FLAT,
            Self::HangingRoof => &HANGING_ROOF,
            Self::Bleachers => &BLEACHERS,
        }
    }
}

#[cfg(test)]
mod tests;
