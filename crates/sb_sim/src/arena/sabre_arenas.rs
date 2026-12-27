//! Arenas of the sabre duel (spec 016, ADR 0025): constant data, read by the game.
//!
//! An arena is the four sides (which move during a match) plus inner solids (which do not).
//! A narrower arena points to another `Arena` for its frame and sides (the Well).

use super::{Arena, SABRE_ARENA, SABRE_FLOOR_TOP_PX, SABRE_HEIGHT_PX, THICKNESS_PX, px, px_rect};
use crate::geom::{Rect, Vec2};

/// Number of a sabre arena. Frozen, never reused: it goes in replay headers. From 0 to 14 only,
/// 15 is "at random" in the match card (ADR 0025).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SabreArenaId {
    Flat = 0,
    /// "Les Corniches".
    Ledges = 1,
    /// "Le Dojo".
    Dojo = 2,
    /// "Le Puits".
    Well = 3,
}

#[derive(Debug)]
pub struct SabreArena {
    /// Frame, death limits and the four sides: left wall, right wall, ceiling, floor, in this
    /// order (`ArenaId::Sabre`, or the narrower frame of the Well).
    pub arena: &'static Arena,
    /// Solids inside the four sides. They never move.
    pub inner: &'static [Rect],
    /// x of the two starting places, in units, feet on the floor, left one first.
    pub start_x: [i32; 2],
}

static FLAT: SabreArena = SabreArena {
    arena: &SABRE_ARENA,
    inner: &[],
    start_x: [px(456), px(856)],
};

/// Two ledges against the walls and a beam in the middle.
static LEDGES_INNER: [Rect; 3] = [
    px_rect(16, 440, 216, 456),
    px_rect(1096, 440, 1296, 456),
    px_rect(556, 280, 756, 296),
];

static LEDGES: SabreArena = SabreArena {
    arena: &SABRE_ARENA,
    inner: &LEDGES_INNER,
    start_x: [px(456), px(856)],
};

/// A low beam in the middle of the duel and two high galleries against the walls.
static DOJO_INNER: [Rect; 3] = [
    px_rect(556, 432, 756, 448),
    px_rect(16, 272, 256, 288),
    px_rect(1056, 272, 1296, 288),
];

static DOJO: SabreArena = SabreArena {
    arena: &SABRE_ARENA,
    inner: &DOJO_INNER,
    start_x: [px(456), px(856)],
};

/// Frame of the Well: the box of the duel, 832 px wide instead of 1 312, an inside of 800 ×
/// 600 px. Not an `ArenaId`: only `Well` below points to it.
const WELL_WIDTH_PX: i32 = 832;

static WELL_SIDES: [Rect; 4] = [
    px_rect(0, 0, THICKNESS_PX, SABRE_HEIGHT_PX),
    px_rect(
        WELL_WIDTH_PX - THICKNESS_PX,
        0,
        WELL_WIDTH_PX,
        SABRE_HEIGHT_PX,
    ),
    px_rect(0, 0, WELL_WIDTH_PX, THICKNESS_PX),
    px_rect(0, SABRE_FLOOR_TOP_PX, WELL_WIDTH_PX, SABRE_HEIGHT_PX),
];

static WELL_ARENA: Arena = Arena {
    frame: px_rect(0, 0, WELL_WIDTH_PX, SABRE_HEIGHT_PX),
    solids: &WELL_SIDES,
    spawn: Vec2 {
        x: px(WELL_WIDTH_PX / 2),
        y: px(SABRE_FLOOR_TOP_PX),
    },
    bounds: px_rect(0, 0, WELL_WIDTH_PX, SABRE_HEIGHT_PX),
};

/// Two beams one above the other, between two corridors of 300 px.
static WELL_INNER: [Rect; 2] = [px_rect(316, 432, 516, 448), px_rect(316, 248, 516, 264)];

static WELL: SabreArena = SabreArena {
    arena: &WELL_ARENA,
    inner: &WELL_INNER,
    start_x: [px(216), px(616)],
};

impl SabreArenaId {
    /// Every arena, by number.
    pub const ALL: [Self; 4] = [Self::Flat, Self::Ledges, Self::Dojo, Self::Well];

    /// `None` for an unknown number.
    pub fn from_u8(number: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|&id| id as u8 == number)
    }

    pub fn data(self) -> &'static SabreArena {
        match self {
            Self::Flat => &FLAT,
            Self::Ledges => &LEDGES,
            Self::Dojo => &DOJO,
            Self::Well => &WELL,
        }
    }
}

#[cfg(test)]
mod tests;
