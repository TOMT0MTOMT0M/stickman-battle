//! Pont gdext : expose la simulation à Godot. Aucune règle de jeu ici (ADR 0001).

mod arena_choice;
mod duel;
// Sans la feature `steam`, le cœur du lancement par Steam ne sert qu'aux tests (transport en
// mémoire) : le binaire refuse `--duel=steam` avant lui.
#[cfg_attr(not(feature = "steam"), allow(dead_code))]
mod duel_steam;
mod flow_display;
mod game_loop;
mod host;
mod input;
mod input_reader;
mod last_stand_display;
mod last_stand_poses;
mod last_stand_script;
mod local_player;
mod match_end;
mod online_loop;
mod online_texts;
mod parkour_display;
mod parkour_ghost;
mod parkour_host;
// Le pilote des essais de `sb_sim`, une seule fois pour tous les tests de cette crate.
#[cfg(test)]
#[path = "../../sb_sim/tests/parkour/pilot.rs"]
mod parkour_pilot;
mod parkour_record;
mod parkour_splits;
mod recording;
mod replaying;
mod report;
// Même règle que `duel_steam` : sans la feature `steam`, le lancement par Steam ne sert qu'aux
// tests.
#[cfg_attr(not(feature = "steam"), allow(dead_code))]
mod room;
mod smoothing;

use godot::prelude::*;

mod anim_kit;
mod display;
mod sabre_display;
mod skeleton;
mod view;

struct StickmanBattleExtension;

#[gdextension]
unsafe impl ExtensionLibrary for StickmanBattleExtension {}

/// Entry point to the simulation for Godot scripts.
#[derive(GodotClass)]
#[class(init, base = RefCounted)]
struct SimBridge {}

#[godot_api]
impl SimBridge {
    #[func]
    fn steps_per_second() -> i32 {
        sb_sim::STEPS_PER_SECOND
    }
}
