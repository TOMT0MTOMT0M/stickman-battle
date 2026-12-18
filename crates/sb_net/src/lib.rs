//! Rollback de Stickman Battle : GGRS branché sur le contrat `MiniGame` de `sb_sim` (ADR 0007,
//! spec 002). Le transport Steam arrive au jalon 3 : cette crate sera la seule à initialiser
//! Steam, et n'en dépend pas encore.
//!
//! - `input` : l'entrée envoyée par GGRS (`NetInput`) et son prédicteur (`HeldPredictor`).
//! - `rollback` : la configuration de GGRS (`SbConfig`) et la seule fonction qui exécute ses
//!   requêtes sur un jeu (`apply_requests`).

mod input;
mod rollback;

pub use input::{HeldPredictor, NetInput};
pub use rollback::{PeerId, Request, RollbackError, SbConfig, apply_requests};

use sb_sim::MiniGame;

/// Frames GGRS may predict before it waits for the other players (ADR 0007): its default.
pub const MAX_PREDICTION: usize = 8;

/// GGRS frame of a game: frame `f` is the state after `f` steps (ADR 0007). Panics past
/// 2^31 steps: `apply_requests` does not use it, and returns an error instead.
pub fn frame_of<G: MiniGame>(game: &G) -> ggrs::Frame {
    ggrs::Frame::try_from(game.step()).expect("a game never reaches 2^31 steps")
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_sim::{ArenaId, Sandbox, StepInput};

    #[test]
    fn the_frame_of_a_game_is_its_step_count() {
        let mut game = Sandbox::new(2, 1, ArenaId::TestArena);
        assert_eq!(frame_of(&game), 0);
        assert!(ggrs::NULL_FRAME < frame_of(&game));
        game.advance(&[StepInput::default(); 2]);
        game.advance(&[StepInput::default(); 2]);
        assert_eq!(frame_of(&game), 2);
    }
}
