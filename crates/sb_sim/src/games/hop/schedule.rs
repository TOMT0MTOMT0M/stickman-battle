//! Tirage des passages et angle des lasers de Hop (spec 017, « Le tirage et les lasers », ADR
//! 0026). Ce fichier ne connaît pas les joueurs.
//!
//! Socle (tâche 0) : les types et les signatures. La tâche 1 écrit le tirage, les écarts et les
//! angles, et complète l'état avec la mémoire des règles d'écart.

use super::tuning::QUEUE_LEN;
use crate::checksum::Checksum;
use crate::rng::Rng;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beam {
    /// To jump over.
    Low = 0,
    /// To pass under a low box.
    High = 1,
}

impl Beam {
    /// Number of beams: the size of an array indexed by `index`.
    pub(crate) const COUNT: usize = 2;

    pub(crate) fn index(self) -> usize {
        self as usize
    }
}

/// How a beam goes from its previous pass to the next one.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Path {
    /// From a quarter turn to the plane, before the first pass of the beam.
    Entry = 0,
    Steady = 1,
    Feint = 2,
    /// Turns back halfway: the direction of the beam is reversed.
    Return = 3,
}

/// One drawn pass: `beam` is in the plane at `step`, and gets there along `path`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pass {
    step: u32,
    beam: Beam,
    path: Path,
}

impl Pass {
    fn write_to(self, sum: &mut Checksum) {
        let Pass { step, beam, path } = self;
        sum.write_u32(step);
        sum.write_u8(beam as u8);
        sum.write_u8(path as u8);
    }
}

/// Where a beam was at its last pass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct BeamState {
    /// 0 = none yet.
    last_pass: u32,
    /// Angle at that pass: false for 0, true for half a turn.
    half_turn: bool,
    /// Direction after that pass: true when the angle goes down.
    reversed: bool,
}

impl BeamState {
    fn write_to(self, sum: &mut Checksum) {
        let BeamState {
            last_pass,
            half_turn,
            reversed,
        } = self;
        sum.write_u32(last_pass);
        sum.write_bool(half_turn);
        sum.write_bool(reversed);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Schedule {
    /// Sudden death only exists in versus.
    versus: bool,
    /// Indexed by `Beam::index`.
    beams: [BeamState; Beam::COUNT],
    /// Next passes, in increasing steps. `None` only in this skeleton.
    queue: [Option<Pass>; QUEUE_LEN],
}

impl Schedule {
    /// Skeleton: nothing is drawn yet.
    pub(crate) fn new(versus: bool, _rng: &mut Rng) -> Self {
        Self {
            versus,
            beams: [BeamState::default(); Beam::COUNT],
            queue: [None; QUEUE_LEN],
        }
    }

    /// The beam in the plane at `step` (never both), then refills the queue. To call once per
    /// step, in order. Skeleton: always `None`.
    pub(crate) fn advance(&mut self, _step: u32, _rng: &mut Rng) -> Option<Beam> {
        None
    }

    /// Angle in `ANGLE_TURN` units, in `[0, ANGLE_TURN[`, `None` when the beam is not in play.
    /// Skeleton: always `None`.
    pub(crate) fn angle(&self, _beam: Beam, _step: u32) -> Option<i32> {
        None
    }

    /// Step of the last pass of `beam`, 0 = none yet.
    pub(crate) fn last_pass(&self, beam: Beam) -> u32 {
        self.beams[beam.index()].last_pass
    }

    /// Step of the next pass of `beam`, 0 = not known.
    pub(crate) fn next_pass(&self, beam: Beam) -> u32 {
        self.queue
            .iter()
            .flatten()
            .find(|pass| pass.beam == beam)
            .map_or(0, |pass| pass.step)
    }

    pub(crate) fn write_to(&self, sum: &mut Checksum) {
        let Schedule {
            versus,
            beams,
            queue,
        } = self;
        sum.write_bool(*versus);
        for beam in beams {
            beam.write_to(sum);
        }
        for pass in queue {
            sum.write_bool(pass.is_some());
            if let Some(pass) = pass {
                pass.write_to(sum);
            }
        }
    }
}

#[cfg(test)]
mod tests;
