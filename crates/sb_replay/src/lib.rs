//! Replays de Stickman Battle : le tirage et les entrées d'une partie, que la simulation
//! déterministe rejoue à l'identique (ADR 0008, spec 002). Les fantômes arrivent au jalon 5.
//! Dépend de `sb_sim` seulement.

/// Version of the replay file format (ADR 0008).
pub const FORMAT_VERSION: u16 = 1;

/// A replay only plays back with the rules it was recorded with (ADR 0002, ADR 0008).
pub fn same_rules(recorded_sim_version: u32) -> bool {
    recorded_sim_version == sb_sim::SIM_VERSION
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_current_simulation_version_plays_back() {
        assert!(same_rules(sb_sim::SIM_VERSION));
        assert!(!same_rules(sb_sim::SIM_VERSION + 1));
        assert!(!same_rules(0));
    }
}
