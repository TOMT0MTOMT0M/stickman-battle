//! Tirage à graine de la partie. SplitMix64 et ses fonctions arrivent à la tâche 3 (ADR 0002).

use crate::checksum::Checksum;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn from_seed(seed: u64) -> Self {
        Self { state: seed }
    }

    pub(crate) fn write_to(&self, sum: &mut Checksum) {
        let Rng { state } = self;
        sum.write_u64(*state);
    }
}
