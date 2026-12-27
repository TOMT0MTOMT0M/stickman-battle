//! Arenas of the sabre duel (spec 016, ADR 0025): constant data, read by the game.
//!
//! An arena is the four sides (which move during a match) plus inner solids (which do not).
//! A narrower arena would point to another `Arena` for its frame and sides.

use super::{Arena, SABRE_ARENA, px, px_rect};
use crate::geom::Rect;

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
}

#[derive(Debug)]
pub struct SabreArena {
    /// Frame, death limits and the four sides: left wall, right wall, ceiling, floor, in this
    /// order (`ArenaId::Sabre`).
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

impl SabreArenaId {
    /// Every arena, by number.
    pub const ALL: [Self; 3] = [Self::Flat, Self::Ledges, Self::Dojo];

    /// `None` for an unknown number.
    pub fn from_u8(number: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|&id| id as u8 == number)
    }

    pub fn data(self) -> &'static SabreArena {
        match self {
            Self::Flat => &FLAT,
            Self::Ledges => &LEDGES,
            Self::Dojo => &DOJO,
        }
    }
}

#[cfg(test)]
mod tests;
