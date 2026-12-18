//! Géométrie entière, en unités (1 px = 256 unités, ADR 0002). y vers le bas.

use crate::checksum::Checksum;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Vec2 {
    pub x: i32,
    pub y: i32,
}

impl Vec2 {
    pub(crate) fn write_to(&self, sum: &mut Checksum) {
        let Vec2 { x, y } = *self;
        sum.write_i32(x);
        sum.write_i32(y);
    }
}

/// min included, max excluded. y grows downwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub min: Vec2,
    pub max: Vec2,
}

impl Rect {
    /// Box of a body whose feet are at `pos` (middle of the feet), `size` = width, height.
    /// The width is even, so the box is centred exactly (ADR 0006 section 3).
    pub(crate) fn body(pos: Vec2, size: Vec2) -> Rect {
        Rect {
            min: Vec2 {
                x: pos.x - size.x / 2,
                y: pos.y - size.y,
            },
            max: Vec2 {
                x: pos.x + size.x / 2,
                y: pos.y,
            },
        }
    }

    /// At least one unit of area in common. Touching edges do not overlap.
    pub(crate) fn overlaps(&self, other: &Rect) -> bool {
        self.min.x < other.max.x
            && other.min.x < self.max.x
            && self.min.y < other.max.y
            && other.min.y < self.max.y
    }
}
