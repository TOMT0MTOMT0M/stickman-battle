//! Arènes : données constantes hors de l'état, qui n'en garde que le numéro (ADR 0006 section 4).
//! Arènes factices de la tâche 2, remplacées à la tâche 4.

use crate::UNITS_PER_PIXEL;
use crate::checksum::Checksum;
use crate::geom::{Rect, Vec2};

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArenaId {
    TestArena = 0,
    TestTrack = 1,
}

#[derive(Debug)]
pub struct Arena {
    /// Zone the camera may show.
    pub frame: Rect,
    /// Solid on every side.
    pub solids: &'static [Rect],
    /// Middle of the feet, shared by all players.
    pub spawn: Vec2,
}

impl ArenaId {
    pub fn data(self) -> &'static Arena {
        match self {
            ArenaId::TestArena => &TEST_ARENA,
            ArenaId::TestTrack => &TEST_TRACK,
        }
    }

    pub(crate) fn write_to(&self, sum: &mut Checksum) {
        sum.write_u8(*self as u8);
    }
}

const fn px(v: i32) -> i32 {
    v * UNITS_PER_PIXEL
}

const fn px_rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
    Rect {
        min: Vec2 {
            x: px(x0),
            y: px(y0),
        },
        max: Vec2 {
            x: px(x1),
            y: px(y1),
        },
    }
}

const HEIGHT_PX: i32 = 797;
const GROUND_TOP_PX: i32 = HEIGHT_PX - 40;
const SPAWN: Vec2 = Vec2 {
    x: px(200),
    y: px(GROUND_TOP_PX),
};

static TEST_ARENA: Arena = Arena {
    frame: px_rect(0, 0, 1417, HEIGHT_PX),
    solids: &[
        px_rect(0, GROUND_TOP_PX, 1417, HEIGHT_PX),
        px_rect(600, GROUND_TOP_PX - 200, 900, GROUND_TOP_PX - 180),
    ],
    spawn: SPAWN,
};

static TEST_TRACK: Arena = Arena {
    frame: px_rect(0, 0, 4000, HEIGHT_PX),
    solids: &[
        px_rect(0, GROUND_TOP_PX, 4000, HEIGHT_PX),
        px_rect(1800, GROUND_TOP_PX - 200, 2200, GROUND_TOP_PX - 180),
    ],
    spawn: SPAWN,
};
