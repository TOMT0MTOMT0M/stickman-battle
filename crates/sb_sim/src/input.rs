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
    /// Parry on its own control (spec 005, ADR 0013). Carried everywhere; the Sabre opens
    /// its parry on `pressed` only, never on `held` alone.
    pub parry: Button,
}

/// Bits 12 to 15 of the compact format, always 0.
const UNUSED_BITS: u16 = 0xf000;

impl StepInput {
    /// Compact format (ADR 0006 section 2), for the reference replay, ghosts and the network.
    /// Bits 0-1: horizontal; 2-3: vertical; 4: `jump.pressed`; 5: `jump.held`; 6-7: `action`;
    /// 8-9: `defense`; 10-11: `parry` (ADR 0013), in the same order. Bits 12 to 15 stay at 0.
    /// An input written before the parry has bits 10 and 11 at 0: it reads back with the parry
    /// released. Plain integer arithmetic: the value is the same on every platform, whatever its
    /// byte order.
    pub fn to_bits(self) -> u16 {
        let StepInput {
            direction,
            jump,
            action,
            defense,
            parry,
        } = self;
        let Direction {
            horizontal,
            vertical,
        } = direction;
        u16::from(horizontal as u8)
            | u16::from(vertical as u8) << 2
            | jump.to_bits() << 4
            | action.to_bits() << 6
            | defense.to_bits() << 8
            | parry.to_bits() << 10
    }

    /// Inverse of [`StepInput::to_bits`]. `None` if an axis is 3 or a bit 12 to 15 is set.
    pub fn from_bits(bits: u16) -> Option<Self> {
        if bits & UNUSED_BITS != 0 {
            return None;
        }
        let horizontal = match bits & 0b11 {
            0 => Horizontal::None,
            1 => Horizontal::Left,
            2 => Horizontal::Right,
            _ => return None,
        };
        let vertical = match (bits >> 2) & 0b11 {
            0 => Vertical::None,
            1 => Vertical::Up,
            2 => Vertical::Down,
            _ => return None,
        };
        Some(StepInput {
            direction: Direction {
                horizontal,
                vertical,
            },
            jump: Button::from_bits(bits >> 4),
            action: Button::from_bits(bits >> 6),
            defense: Button::from_bits(bits >> 8),
            parry: Button::from_bits(bits >> 10),
        })
    }
}

impl Button {
    /// Bit 0: `pressed`, bit 1: `held`.
    fn to_bits(self) -> u16 {
        let Button { pressed, held } = self;
        u16::from(pressed) | u16::from(held) << 1
    }

    /// Reads bits 0 and 1 of `bits`, ignores the others.
    fn from_bits(bits: u16) -> Self {
        Button {
            pressed: bits & 1 != 0,
            held: bits & 0b10 != 0,
        }
    }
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
