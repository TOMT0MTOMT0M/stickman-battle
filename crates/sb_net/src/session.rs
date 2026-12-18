//! Session pair à pair d'un mini-jeu (ADR 0010, point 2 ; spec 003, critères 30 à 33).
//! `DuelSession` possède le jeu et la session P2P de GGRS. Le pont ne manipule aucun type de
//! GGRS : seul le socket donné à `new` doit suivre un trait de GGRS (`NonBlockingSocket`), et le
//! pont le reçoit tout fait de `sb_net::transport`. Toutes les requêtes passent par
//! `apply_requests` (ADR 0007).
//!
//! Lu dans le code de `ggrs` 0.13.0 (`src/sessions/p2p_session.rs`, `src/input_queue.rs`) :
//!
//! - `advance_frame` lit d'abord le réseau (`poll_remote_clients`), puis rend `NotSynchronized`
//!   tant que la poignée de main n'est pas finie ; l'entrée locale n'est alors pas prise ;
//! - une fois en jeu, chaque appel commence par un éventuel rollback (chargement, puis rejeu
//!   avec une sauvegarde avant chaque pas sauf le premier), sauvegarde l'image courante, prend
//!   l'entrée locale, puis avance d'une image seulement si l'image courante a moins de
//!   `max_prediction` images d'avance sur la dernière image confirmée. Fenêtre pleine : pas
//!   d'erreur (la doc de `advance_frame` annonce `PredictionThreshold`, le code ne la rend pas),
//!   seulement des requêtes sans nouvelle avance ;
//! - l'entrée locale est datée de l'image courante. La file d'entrées n'accepte qu'une entrée
//!   par image, la première : tant que l'image est bloquée, les entrées données ensuite sont
//!   jetées sans erreur. L'entrée locale est donc prise au premier appel en jeu pour une image,
//!   et à lui seul. Avec un délai d'entrée de `d`, l'entrée prise à l'image `f` joue à l'image
//!   `f + d` ; les `d` premières images reçoivent l'entrée vide.

use std::fmt;
use std::time::Duration;

use ggrs::{
    Frame, GgrsError, GgrsRequest, NonBlockingSocket, P2PSession, PlayerType, SessionBuilder,
    SessionState,
};
use sb_sim::{MAX_PLAYERS, MiniGame, StepInput};

use crate::MAX_PREDICTION;
use crate::input::NetInput;
use crate::rollback::{PeerId, RollbackError, SbConfig, apply_requests};

/// Frames by which local inputs are delayed (ADR 0010, point 3; fiche du Sabre).
pub const INPUT_DELAY: usize = 2;

/// Simulation steps per second (ADR 0002): GGRS uses it to estimate the frame advantage.
pub const FPS: usize = 60;

/// Real time without any message from a peer after which GGRS declares it disconnected
/// (ADR 0010, point 3; fiche du Sabre).
pub const DISCONNECT_TIMEOUT: Duration = Duration::from_secs(60);

/// Real time without any message from a peer after which GGRS signals an interruption
/// (ADR 0010, point 3).
pub const DISCONNECT_NOTIFY_DELAY: Duration = Duration::from_secs(1);

/// Settings of a duel session. `Default` gives those of ADR 0010: input delay of 2 frames,
/// 8 frames of prediction, 60 frames per second, disconnection after 60 s of silence with an
/// interruption signalled after 1 s. The events of GGRS (interruption, disconnection) are read
/// at task 7b; the desync detection settings come with them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DuelSettings {
    pub input_delay: usize,
    pub max_prediction: usize,
    pub fps: usize,
    pub disconnect_timeout: Duration,
    pub disconnect_notify_delay: Duration,
}

impl Default for DuelSettings {
    fn default() -> Self {
        DuelSettings {
            input_delay: INPUT_DELAY,
            max_prediction: MAX_PREDICTION,
            fps: FPS,
            disconnect_timeout: DISCONNECT_TIMEOUT,
            disconnect_notify_delay: DISCONNECT_NOTIFY_DELAY,
        }
    }
}

/// Where a duel session stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionStatus {
    /// Handshake with the other machines: nothing advances, no local input is taken.
    Synchronizing,
    /// Synchronized: the game advances.
    Running,
    /// Stopped for good by an error, which `advance` gives back: nothing advances any more,
    /// nothing is received or sent.
    Failed,
}

/// What one call to `DuelSession::advance` did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Advance {
    /// A step beyond every step simulated before was simulated.
    pub new_step: bool,
    /// Steps simulated again after a load, with corrected inputs. Can be above 0 without a new
    /// step.
    pub replayed: usize,
    /// GGRS took the local input given to this call. While it is false (handshake not done,
    /// prediction window full), the caller keeps its presses pending and gives them again, so
    /// that no `pressed` is lost or doubled.
    pub input_taken: bool,
}

/// Why a duel session cannot go on. The messages come from GGRS, its types stay inside `sb_net`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetError {
    /// Players or settings refused at creation.
    Setup(String),
    /// GGRS refused a call during the game.
    Session(String),
    /// The requests of GGRS do not fit the game (ADR 0007): the game stops, as for a panic of
    /// the simulation (ADR 0002).
    Rollback(RollbackError),
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Setup(info) => write!(f, "session refused: {info}"),
            Self::Session(info) => write!(f, "session error: {info}"),
            Self::Rollback(error) => write!(f, "rollback error: {error}"),
        }
    }
}

impl std::error::Error for NetError {}

impl From<RollbackError> for NetError {
    fn from(error: RollbackError) -> Self {
        Self::Rollback(error)
    }
}

/// A mini-game `G` played peer to peer under GGRS. The caller gives one local input per call
/// to `advance`, at the rate of the game (60 per second), and reads the game with `game`.
pub struct DuelSession<G: MiniGame + 'static> {
    game: G,
    players: usize,
    local: usize,
    session: P2PSession<SbConfig<G>>,
    /// GGRS frame of the last call that ran while synchronized: GGRS took the local input of
    /// that call if it was the first one for its frame.
    offered_frame: Option<Frame>,
    /// The error that stopped the session: every later `advance` gives it back.
    failure: Option<NetError>,
}

impl<G: MiniGame + 'static> DuelSession<G> {
    /// A session over `game` for `players` players, the local one in slot `local`, every other
    /// slot `slot` played from the machine `peer` given as `(slot, peer)` in `peers`. `game`
    /// has never advanced; `players` is its player count (the `MiniGame` trait does not expose
    /// it, ADR 0007). The handshake starts at the first `poll` or `advance`.
    pub fn new<S>(
        game: G,
        players: usize,
        local: usize,
        peers: &[(usize, PeerId)],
        socket: S,
        settings: DuelSettings,
    ) -> Result<Self, NetError>
    where
        S: NonBlockingSocket<PeerId> + 'static,
    {
        check_players(players, local, peers)?;
        if game.step() != 0 {
            return Err(NetError::Setup(format!(
                "the game has already simulated {} steps",
                game.step()
            )));
        }
        let setup = |error: GgrsError| NetError::Setup(error.to_string());
        let mut builder = SessionBuilder::<SbConfig<G>>::new()
            .with_num_players(players)
            .map_err(setup)?
            .with_input_delay(settings.input_delay)
            .with_max_prediction_window(settings.max_prediction)
            .with_disconnect_timeout(settings.disconnect_timeout)
            .with_disconnect_notify_delay(settings.disconnect_notify_delay)
            .with_fps(settings.fps)
            .map_err(setup)?
            .add_player(PlayerType::Local, local)
            .map_err(setup)?;
        for &(slot, peer) in peers {
            builder = builder
                .add_player(PlayerType::Remote(peer), slot)
                .map_err(setup)?;
        }
        let session = builder.start_p2p_session(socket).map_err(setup)?;
        Ok(DuelSession {
            game,
            players,
            local,
            session,
            offered_frame: None,
            failure: None,
        })
    }

    /// Receives and handles the messages of the other machines, and sends the pending ones.
    /// `advance` does it too; `poll` serves while the game does not advance. Does nothing once
    /// the session has failed.
    pub fn poll(&mut self) {
        if self.failure.is_none() {
            self.session.poll_remote_clients();
        }
    }

    /// Gives the local input of the current frame and runs what GGRS asks: rollback, replay,
    /// new step. Not synchronized yet, or prediction window full: `Ok`, without a new step.
    /// An error stops the session for good: the game stays as it was before the call, and every
    /// later call gives the same error.
    pub fn advance(&mut self, local: StepInput) -> Result<Advance, NetError> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        let frame = self.session.current_frame();
        let requests = match self
            .session
            .add_local_input(self.local, NetInput::from(local))
            .and_then(|()| self.session.advance_frame())
        {
            Ok(requests) => requests,
            Err(GgrsError::NotSynchronized) => return Ok(Advance::default()),
            Err(error) => return Err(self.fail(NetError::Session(error.to_string()))),
        };
        let input_taken = self.offered_frame != Some(frame);
        self.offered_frame = Some(frame);
        let new_step = self.session.current_frame() > frame;
        let advances = requests
            .iter()
            .filter(|request| matches!(request, GgrsRequest::AdvanceFrame { .. }))
            .count();
        apply_requests(&mut self.game, self.players, requests)
            .map_err(|error| self.fail(error.into()))?;
        Ok(Advance {
            new_step,
            replayed: advances - usize::from(new_step),
            input_taken,
        })
    }

    /// The game, after the last step simulated (predicted inputs included).
    pub fn game(&self) -> &G {
        &self.game
    }

    pub fn status(&self) -> SessionStatus {
        if self.failure.is_some() {
            return SessionStatus::Failed;
        }
        match self.session.current_state() {
            SessionState::Synchronizing => SessionStatus::Synchronizing,
            SessionState::Running => SessionStatus::Running,
        }
    }

    /// Slot of the local player.
    pub fn local_slot(&self) -> usize {
        self.local
    }

    fn fail(&mut self, error: NetError) -> NetError {
        self.failure = Some(error.clone());
        error
    }
}

/// `players` from 1 to `MAX_PLAYERS`, `local` among them, one peer for every other slot.
fn check_players(players: usize, local: usize, peers: &[(usize, PeerId)]) -> Result<(), NetError> {
    let refuse = |info: String| Err(NetError::Setup(info));
    if players == 0 || players > MAX_PLAYERS {
        return refuse(format!("{players} players, expected 1 to {MAX_PLAYERS}"));
    }
    if local >= players {
        return refuse(format!("local slot {local} for {players} players"));
    }
    let mut seen = [false; MAX_PLAYERS];
    seen[local] = true;
    for &(slot, peer) in peers {
        if slot >= players || seen[slot] {
            return refuse(format!("slot {slot} of {peer:?} is out of range or taken"));
        }
        seen[slot] = true;
    }
    if let Some(slot) = seen[..players].iter().position(|&taken| !taken) {
        return refuse(format!("no peer for slot {slot}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::memory::{LinkSettings, MemoryLink};
    use sb_sim::{ArenaId, Sandbox};

    fn sockets() -> (
        MemoryLink,
        crate::transport::memory::MemorySocket,
        crate::transport::memory::MemorySocket,
    ) {
        MemoryLink::new([PeerId(0), PeerId(1)], LinkSettings::default(), 1)
    }

    fn sandbox() -> Sandbox {
        Sandbox::new(2, 5, ArenaId::TestArena)
    }

    #[test]
    fn the_default_settings_are_those_of_adr_0010() {
        assert_eq!(
            DuelSettings::default(),
            DuelSettings {
                input_delay: 2,
                max_prediction: 8,
                fps: 60,
                disconnect_timeout: Duration::from_secs(60),
                disconnect_notify_delay: Duration::from_secs(1),
            }
        );
    }

    /// A faulty game: its step count stops at `STUCK_AT`, so GGRS soon asks to save a frame the
    /// game has not reached, and `apply_requests` refuses. Counts every call to `advance`.
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Stuck {
        step: u32,
        advances: u32,
    }

    const STUCK_AT: u32 = 3;

    impl MiniGame for Stuck {
        fn advance(&mut self, inputs: &[StepInput]) {
            assert_eq!(inputs.len(), 2);
            self.advances += 1;
            self.step = (self.step + 1).min(STUCK_AT);
        }

        fn step(&self) -> u32 {
            self.step
        }

        fn checksum(&self) -> u64 {
            u64::from(self.step)
        }

        fn ranking(&self) -> Vec<u8> {
            Vec::new()
        }
    }

    // Échec définitif : la première erreur de `apply_requests` arrête la session. Le jeu reste
    // celui d'avant l'appel fautif, chaque appel suivant rend la même erreur, l'état passe à
    // `Failed`, `poll` ne fait plus rien et le jeu n'avance plus.
    #[test]
    fn a_rollback_error_stops_the_session_for_good() {
        let (link, socket_0, socket_1) = sockets();
        let stuck = Stuck {
            step: 0,
            advances: 0,
        };
        let new = |slot: usize, socket| {
            let peer = (1 - slot, PeerId(1 - slot as u64));
            DuelSession::new(
                stuck.clone(),
                2,
                slot,
                &[peer],
                socket,
                DuelSettings::default(),
            )
            .unwrap()
        };
        let mut sessions = [new(0, socket_0), new(1, socket_1)];
        let mut error = None;
        for _ in 0..200 {
            let before = sessions[0].game().clone();
            match sessions[0].advance(StepInput::default()) {
                Ok(_) => {}
                Err(failure) => {
                    assert_eq!(sessions[0].game(), &before, "game put back");
                    error = Some(failure);
                    break;
                }
            }
            let _ = sessions[1].advance(StepInput::default());
            link.next_tour();
        }
        let error = error.expect("the faulty game fails");
        assert_eq!(
            error,
            NetError::Rollback(RollbackError::SaveFrame {
                frame: Frame::try_from(STUCK_AT).unwrap() + 1,
                step: STUCK_AT
            })
        );
        assert_eq!(sessions[0].status(), SessionStatus::Failed);
        assert_eq!(sessions[1].status(), SessionStatus::Running);

        let game = sessions[0].game().clone();
        for _ in 0..20 {
            sessions[0].poll();
            assert_eq!(
                sessions[0].advance(StepInput::default()),
                Err(error.clone())
            );
            assert_eq!(sessions[0].status(), SessionStatus::Failed);
            assert_eq!(sessions[0].game(), &game, "nothing advances any more");
            let _ = sessions[1].advance(StepInput::default());
            link.next_tour();
        }
    }

    /// `(slot, peer)` of every remote player.
    type Peers = Vec<(usize, PeerId)>;

    #[test]
    fn wrong_players_are_refused() {
        let peer = PeerId(1);
        let cases: [(usize, usize, Peers); 7] = [
            (0, 0, vec![]),
            (MAX_PLAYERS + 1, 0, vec![]),
            (2, 2, vec![(0, peer)]),
            (2, 0, vec![]),
            (2, 0, vec![(0, peer)]),
            (2, 0, vec![(1, peer), (1, peer)]),
            (2, 0, vec![(2, peer)]),
        ];
        for (players, local, peers) in cases {
            let (_link, socket, _) = sockets();
            let result = DuelSession::new(
                sandbox(),
                players,
                local,
                &peers,
                socket,
                DuelSettings::default(),
            );
            assert!(
                matches!(result, Err(NetError::Setup(_))),
                "{players} players, local {local}, peers {peers:?}"
            );
        }
    }

    #[test]
    fn a_game_that_already_advanced_is_refused() {
        let mut game = sandbox();
        game.advance(&[StepInput::default(); 2]);
        let (_link, socket, _) = sockets();
        let result = DuelSession::new(
            game,
            2,
            0,
            &[(1, PeerId(1))],
            socket,
            DuelSettings::default(),
        );
        assert!(matches!(result, Err(NetError::Setup(_))));
    }

    #[test]
    fn settings_refused_by_ggrs_are_a_setup_error() {
        let (_link, socket, _) = sockets();
        let settings = DuelSettings {
            fps: 0,
            ..DuelSettings::default()
        };
        let result = DuelSession::new(sandbox(), 2, 0, &[(1, PeerId(1))], socket, settings);
        assert!(matches!(result, Err(NetError::Setup(_))));
    }

    // Sans l'autre bout, la session reste en synchronisation : rien n'avance, aucune entrée
    // n'est prise, aucune erreur.
    #[test]
    fn alone_the_session_keeps_synchronizing() {
        let (link, socket, _other) = sockets();
        let mut session = DuelSession::new(
            sandbox(),
            2,
            0,
            &[(1, PeerId(1))],
            socket,
            DuelSettings::default(),
        )
        .unwrap();
        assert_eq!(session.local_slot(), 0);
        for _ in 0..20 {
            session.poll();
            assert_eq!(
                session.advance(StepInput::default()),
                Ok(Advance::default())
            );
            assert_eq!(session.status(), SessionStatus::Synchronizing);
            link.next_tour();
        }
        assert_eq!(session.game().step(), 0);
    }
}
