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
