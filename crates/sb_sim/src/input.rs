//! Entrées d'un pas (ADR 0006 section 2). `StepInput::default()` : rien n'est touché.

use crate::checksum::Checksum;

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Horizontal {
    #[default]
    None = 0,
    Left = 1,
    Right = 2,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Vertical {
    #[default]
    None = 0,
    Up = 1,
    Down = 2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Direction {
    pub horizontal: Horizontal,
    pub vertical: Vertical,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Button {
    /// At least one press since the previous step.
    pub pressed: bool,
    /// Down when the step reads the inputs.
    pub held: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StepInput {
    pub direction: Direction,
    pub jump: Button,
    pub action: Button,
    pub defense: Button,
}

impl Horizontal {
    pub(crate) fn write_to(&self, sum: &mut Checksum) {
        sum.write_u8(*self as u8);
    }
}

impl Vertical {
    pub(crate) fn write_to(&self, sum: &mut Checksum) {
        sum.write_u8(*self as u8);
    }
}

impl Direction {
    pub(crate) fn write_to(&self, sum: &mut Checksum) {
        let Direction {
            horizontal,
            vertical,
        } = self;
        horizontal.write_to(sum);
        vertical.write_to(sum);
    }
}
