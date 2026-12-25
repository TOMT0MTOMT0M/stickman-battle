//! Rollback de Stickman Battle : GGRS branché sur le contrat `MiniGame` de `sb_sim` (ADR 0007,
//! spec 002), et session pair à pair (ADR 0010, spec 003). Seule crate qui initialise Steam
//! (ADR 0012), et seulement avec sa feature `steam` : sans elle, rien de Steam n'est compilé.
//!
//! - `input` : l'entrée envoyée par GGRS (`NetInput`) et son prédicteur (`HeldPredictor`).
//! - `rollback` : la configuration de GGRS (`SbConfig`) et les seules fonctions qui exécutent
//!   ses requêtes sur un jeu (`apply_requests` et sa variante observée
//!   `apply_requests_observed`, sur la même fonction interne).
//! - `session` : `Session`, le jeu sous une session P2P de GGRS de 1 à 8 joueurs, sans type de
//!   GGRS dans son API ; `DuelSession` en est l'alias pour le duel (ADR 0014). Ses lectures par
//!   pair (`SyncProgress`, `PeerView`) et ses compteurs (`counters` : `SessionCounters` et
//!   leur relevé en texte), le filtre des mesures fausses d'un pair (`filter`, spec 014) et les
//!   garde-fous de ses messages d'entrées (`input_guard`, spec 013).
//! - `transport` : les `NonBlockingSocket<PeerId>` donnés à une session (en mémoire, en UDP
//!   et, avec la feature `steam`, par le relais Steam).

mod counters;
mod filter;
mod input;
mod input_guard;
mod rollback;
mod session;
pub mod transport;

pub use counters::{PeerCounters, SessionCounters};
pub use input::{HeldPredictor, NetInput};
pub use rollback::{
    PeerId, Request, RollbackError, SbConfig, apply_requests, apply_requests_observed,
};
pub use session::{
    Advance, ConfirmedStep, DESYNC_INTERVAL, DuelSession, DuelSettings, FPS, GROUP_SYNC_TIMEOUT,
    INPUT_DELAY, NetError, PeerLink, PeerView, SYNC_ROUNDTRIPS, Session, SessionClock,
    SessionSettings, SessionStatus, SyncProgress,
};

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
