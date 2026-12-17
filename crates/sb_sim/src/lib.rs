//! Simulation déterministe de Stickman Battle, à pas fixe et en entiers (ADR 0002).
#![no_std]

/// Simulation steps per second.
pub const STEPS_PER_SECOND: i32 = 60;

/// Position units in one simulation pixel.
pub const UNITS_PER_PIXEL: i32 = 256;
