//! Pont gdext : expose la simulation à Godot. Aucune règle de jeu ici (ADR 0001).

mod duel;
mod game_loop;
mod host;
mod input;
mod input_reader;
mod online_loop;
mod online_texts;
mod recording;
mod replaying;
mod smoothing;

use godot::prelude::*;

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
