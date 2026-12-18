//! Session pair à pair d'un mini-jeu (ADR 0010, point 2 ; spec 003, critères 30 à 34).
//! `DuelSession` possède le jeu et la session P2P de GGRS. Le pont ne manipule aucun type de
//! GGRS : seul le socket donné à `new` doit suivre un trait de GGRS (`NonBlockingSocket`), et le
//! pont le reçoit tout fait de `sb_net::transport`. Toutes les requêtes passent par
//! `apply_requests_observed` (ADR 0007), dont l'observateur tient le journal de `take_confirmed`.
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
//!   `f + d` ; les `d` premières images reçoivent l'entrée vide ;
//! - l'avance de l'image `f` à `f + 1` (`AdvanceFrame`) joue les entrées de l'image `f`
//!   (`synchronized_inputs` à l'image courante, puis `advance_frame` de la couche de
//!   synchronisation) : c'est le pas `f + 1` du jeu ;
//! - `confirmed_frame()` est le minimum, sur les joueurs non déconnectés, de la dernière image
//!   dont on a l'entrée (`local_connect_status[..].last_frame`). Pour un joueur distant, elle
//!   n'avance qu'à la réception (`poll_remote_clients`, appelé aussi au début d'`advance_frame`),
//!   image par image et dans l'ordre (GGRS le vérifie) ; pour le joueur local, à la prise de son
//!   entrée, datée de l'image courante plus le délai, après le rollback du même appel. Chaque
//!   entrée reçue est comparée à sa prédiction dès sa réception, mais le chargement et le rejeu
//!   qu'elle demande n'ont lieu qu'au prochain `advance_frame`. Lue juste après les requêtes
//!   d'un `advance`, l'image confirmée `c` dit donc que les pas 1 à `c + 1` déjà simulés l'ont
//!   été avec les entrées de tous les joueurs. Lue après un `poll`, elle peut couvrir des pas
//!   simulés avec une prédiction que la réception vient de démentir, et pas encore rejoués ;
//! - après chaque appel en jeu, l'image courante a au plus `max_prediction` images d'avance sur
//!   l'image confirmée, exactement `max_prediction` quand la fenêtre est pleine. Exception :
//!   tant qu'aucune entrée distante n'est arrivée (image confirmée `NULL_FRAME`, soit -1), GGRS
//!   compte l'avance depuis l'image 0.

use std::fmt;
use std::time::Duration;

use ggrs::{
    Frame, GgrsError, GgrsRequest, NonBlockingSocket, P2PSession, PlayerType, SessionBuilder,
    SessionState,
};
use sb_sim::{MAX_PLAYERS, MiniGame, StepInput};

use crate::MAX_PREDICTION;
use crate::input::NetInput;
use crate::rollback::{PeerId, RollbackError, SbConfig, apply_requests_observed};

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

/// A step whose inputs every machine has: what `DuelSession::take_confirmed` gives, what an
/// online replay records (ADR 0008).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfirmedStep {
    /// Step number, from 1.
    pub step: u32,
    /// Inputs of this step, one per player, as the game received them.
    pub inputs: Vec<StepInput>,
    /// Checksum of the state after this step.
    pub checksum: u64,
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
    /// Step `step` was simulated again although steps up to `confirmed` were confirmed: a step
    /// given or to be given by `take_confirmed` would not be the one played. The game stops
    /// (ADR 0002).
    ConfirmedStepReplayed { step: u32, confirmed: u32 },
    /// Step `step` was simulated right after a step that leaves `expected` as the next one: the
    /// journal of `take_confirmed` would have a gap. The game stops (ADR 0002).
    StepSkipped { step: u32, expected: u32 },
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Setup(info) => write!(f, "session refused: {info}"),
            Self::Session(info) => write!(f, "session error: {info}"),
            Self::Rollback(error) => write!(f, "rollback error: {error}"),
            Self::ConfirmedStepReplayed { step, confirmed } => write!(
                f,
                "step {step} simulated again, steps up to {confirmed} were confirmed"
            ),
            Self::StepSkipped { step, expected } => {
                write!(f, "step {step} simulated, step {expected} expected")
            }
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
    /// Steps simulated after the last one `take_confirmed` gave, in order and without a gap,
    /// each as last simulated: a replay after a load replaces the steps it replays.
    journal: Vec<ConfirmedStep>,
    /// Last step given by `take_confirmed`, 0 before the first.
    taken: u32,
    /// Last confirmed step, read right after the requests of the last successful `advance`.
    confirmed: u32,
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
            journal: Vec::new(),
            taken: 0,
            confirmed: 0,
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
    /// An error stops the session for good, and every later call gives the same error. The game
    /// stays as it was before the call, except after `ConfirmedStepReplayed` or `StepSkipped`:
    /// those are seen once the requests have run, and the game stays as the call simulated it.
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
        let (taken, confirmed) = (self.taken, self.confirmed);
        let journal = &mut self.journal;
        let mut refused = None;
        let applied = apply_requests_observed(
            &mut self.game,
            self.players,
            requests,
            |step, inputs, checksum| {
                if refused.is_none() {
                    let noted = note_step(journal, taken, confirmed, step, inputs, checksum);
                    refused = noted.err();
                }
            },
        );
        applied.map_err(|error| self.fail(error.into()))?;
        if let Some(error) = refused {
            return Err(self.fail(error));
        }
        // Image confirmée lue juste après les requêtes, sans réception entre les deux : chaque
        // entrée reçue a été vérifiée, et rejouée si elle démentait une prédiction. Les entrées
        // de l'image `c` font le pas `c + 1`.
        // task 7b: a disconnected player leaves `confirmed_frame()`, and a desync is not read
        // yet (see `take_confirmed`).
        let through = u32::try_from(self.session.confirmed_frame().saturating_add(1)).unwrap_or(0);
        self.confirmed = self.confirmed.max(through.min(self.game.step()));
        Ok(Advance {
            new_step,
            replayed: advances - usize::from(new_step),
            input_taken,
        })
    }

    /// The steps confirmed since the last call, each with its inputs and the checksum after it:
    /// every confirmed step comes out once, in order, without a gap, from step 1 on. A step is
    /// confirmed when GGRS had the inputs of every player for it at the end of an `advance`
    /// (never at a `poll`). The steps simulated beyond wait for a later call, as last
    /// simulated. The only source of an online replay (ADR 0008, ADR 0010).
    ///
    /// Call it after each `advance`, even without a recording: the steps not taken stay in
    /// memory, one entry per step. After a failure, it still gives the steps confirmed before
    /// it. A step confirmed and then simulated again, or a gap in the steps simulated, stops the
    /// session (`ConfirmedStepReplayed`, `StepSkipped`): the steps confirmed are never changed.
    ///
    /// Not guaranteed yet (task 7b, which reads the events of GGRS):
    ///
    /// - after a disconnection, `confirmed_frame()` leaves out the disconnected player: the
    ///   steps given would hold its empty input from a frame that depends on the real-time
    ///   clock of each machine, so the two ends would give different steps;
    /// - after a desync, steps given before its detection may already differ between the
    ///   machines.
    pub fn take_confirmed(&mut self) -> Vec<ConfirmedStep> {
        let count = usize::try_from(self.confirmed.saturating_sub(self.taken))
            .unwrap_or(usize::MAX)
            .min(self.journal.len());
        let steps: Vec<ConfirmedStep> = self.journal.drain(..count).collect();
        if let Some(last) = steps.last() {
            self.taken = last.step;
        }
        steps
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

/// Writes step `step` into `journal`, which holds the steps after `taken`: a new step goes at
/// the end, a replayed step replaces its entry and drops the ones after it, which the replay
/// simulates again.
///
/// Refused, without changing `journal`: a step at or before `confirmed`, and a step beyond the
/// one after the end of `journal`. With 2 players, GGRS 0.13.0 does neither: a received input
/// that contradicts a prediction is beyond the confirmed frame, and steps follow each other.
/// With 3 players or more, a peer can report a disconnection older than the one this machine
/// saw (`update_player_disconnects`), and GGRS then replays from that older frame, possibly
/// before the confirmed one. Never resume on a doubtful state (ADR 0002): the session stops.
fn note_step(
    journal: &mut Vec<ConfirmedStep>,
    taken: u32,
    confirmed: u32,
    step: u32,
    inputs: &[StepInput],
    checksum: u64,
) -> Result<(), NetError> {
    if step <= confirmed.max(taken) {
        return Err(NetError::ConfirmedStepReplayed {
            step,
            confirmed: confirmed.max(taken),
        });
    }
    let next = u32::try_from(journal.len())
        .ok()
        .and_then(|len| taken.checked_add(len)?.checked_add(1));
    let index = usize::try_from(step - taken - 1).ok();
    match (next, index) {
        (Some(next), Some(index)) if step <= next => journal.truncate(index),
        (next, _) => {
            return Err(NetError::StepSkipped {
                step,
                expected: next.unwrap_or(u32::MAX),
            });
        }
    }
    journal.push(ConfirmedStep {
        step,
        inputs: inputs.to_vec(),
        checksum,
    });
    Ok(())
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
    // `Failed`, `poll` ne fait plus rien et le jeu n'avance plus. `take_confirmed` rend encore
    // les pas confirmés avant l'échec, une fois chacun, puis plus rien.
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
        let mut confirmed = Vec::new();
        for _ in 0..200 {
            let before = sessions[0].game().clone();
            match sessions[0].advance(StepInput::default()) {
                Ok(_) => confirmed.extend(sessions[0].take_confirmed()),
                Err(failure) => {
                    assert_eq!(sessions[0].game(), &before, "game put back");
                    error = Some(failure);
                    break;
                }
            }
            // Le bout 1 se synchronise mais ne donne aucune entrée : rien n'est confirmé au
            // bout 0, dont le journal accepte le pas 3 simulé de nouveau. Sinon, le pas 3 une
            // fois confirmé, c'est le journal qui arrêterait la session
            // (`a_confirmed_step_simulated_again_stops_the_session`).
            sessions[1].poll();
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
        confirmed.extend(sessions[0].take_confirmed());
        let steps: Vec<u32> = confirmed.iter().map(|confirmed| confirmed.step).collect();
        assert!(
            steps.iter().copied().eq(1..=steps.len() as u32),
            "confirmed steps {steps:?}"
        );
        assert!(
            steps.len() <= STUCK_AT as usize,
            "confirmed steps {steps:?}"
        );

        let game = sessions[0].game().clone();
        for _ in 0..20 {
            sessions[0].poll();
            assert_eq!(
                sessions[0].advance(StepInput::default()),
                Err(error.clone())
            );
            assert_eq!(sessions[0].status(), SessionStatus::Failed);
            assert_eq!(sessions[0].game(), &game, "nothing advances any more");
            assert_eq!(sessions[0].take_confirmed(), Vec::new());
            let _ = sessions[1].advance(StepInput::default());
            link.next_tour();
        }
    }

    /// A faulty game whose step count jumps from `from - 1` to `to` instead of `from`: forward,
    /// a gap in the steps; backward, a step simulated again.
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Erratic {
        step: u32,
        from: u32,
        to: u32,
    }

    impl MiniGame for Erratic {
        fn advance(&mut self, inputs: &[StepInput]) {
            assert_eq!(inputs.len(), 2);
            self.step += 1;
            if self.step == self.from {
                self.step = self.to;
            }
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

    /// Plays two sessions over `game` until side 0 fails, taking its confirmed steps after
    /// each call. Returns the error, the steps taken before it and the step confirmed then.
    fn play_until_failure(game: Erratic) -> (NetError, Vec<ConfirmedStep>, u32) {
        let (link, socket_0, socket_1) = sockets();
        let new = |slot: usize, socket| {
            let peer = (1 - slot, PeerId(1 - slot as u64));
            DuelSession::new(
                game.clone(),
                2,
                slot,
                &[peer],
                socket,
                DuelSettings::default(),
            )
            .unwrap()
        };
        let mut sessions = [new(0, socket_0), new(1, socket_1)];
        let mut taken = Vec::new();
        for _ in 0..200 {
            let confirmed = sessions[0].confirmed;
            match sessions[0].advance(StepInput::default()) {
                Ok(_) => taken.extend(sessions[0].take_confirmed()),
                Err(error) => {
                    assert_eq!(sessions[0].status(), SessionStatus::Failed);
                    assert_eq!(sessions[0].confirmed, confirmed, "nothing more confirmed");
                    // Les pas confirmés avant l'échec sortent encore, inchangés.
                    taken.extend(sessions[0].take_confirmed());
                    assert_eq!(taken.len() as u32, confirmed);
                    for (index, step) in taken.iter().enumerate() {
                        assert_eq!(step.step as usize, index + 1);
                        assert_eq!(step.checksum, u64::from(step.step));
                    }
                    for _ in 0..5 {
                        sessions[0].poll();
                        assert_eq!(
                            sessions[0].advance(StepInput::default()),
                            Err(error.clone())
                        );
                        assert_eq!(sessions[0].take_confirmed(), Vec::new());
                    }
                    return (error, taken, confirmed);
                }
            }
            let _ = sessions[1].advance(StepInput::default());
            link.next_tour();
        }
        panic!("the erratic game never failed");
    }

    // Revue de la tâche 7a : un trou dans les pas simulés arrête la session, au lieu d'être
    // ignoré par le journal.
    #[test]
    fn a_gap_in_the_steps_stops_the_session() {
        let (error, _, _) = play_until_failure(Erratic {
            step: 0,
            from: 6,
            to: 8,
        });
        assert_eq!(
            error,
            NetError::StepSkipped {
                step: 8,
                expected: 6
            }
        );
    }

    // Revue de la tâche 7a : un pas confirmé simulé de nouveau (possible à 3 joueurs ou plus,
    // voir `note_step`) arrête la session, au lieu d'être ignoré par le journal.
    #[test]
    fn a_confirmed_step_simulated_again_stops_the_session() {
        let (error, taken, confirmed) = play_until_failure(Erratic {
            step: 0,
            from: 30,
            to: 2,
        });
        assert!(confirmed >= 2, "{confirmed} steps confirmed");
        assert_eq!(
            error,
            NetError::ConfirmedStepReplayed { step: 2, confirmed }
        );
        assert!(!taken.is_empty());
    }

    // Le journal ne grossit pas sans borne : appelé après chaque `advance`, `take_confirmed`
    // n'y laisse que les pas au-delà de l'image confirmée, jamais plus de `MAX_PREDICTION`,
    // y compris quand l'autre bout se fige (fenêtre pleine) et pendant un rattrapage. Retard de
    // 3 tours, pour que des pas soient prédits puis rejoués.
    #[test]
    fn the_journal_stays_within_the_prediction_window() {
        let settings = LinkSettings {
            delay_tours: 3,
            ..LinkSettings::default()
        };
        let (link, socket_0, socket_1) = MemoryLink::new([PeerId(0), PeerId(1)], settings, 7);
        let new = |slot: usize, socket| {
            let peer = (1 - slot, PeerId(1 - slot as u64));
            DuelSession::new(sandbox(), 2, slot, &[peer], socket, DuelSettings::default()).unwrap()
        };
        let mut sessions = [new(0, socket_0), new(1, socket_1)];
        let mut taken = [0_u32; 2];
        let mut longest = 0;
        let mut replayed = [0; 2];
        for tour in 0..600 {
            let frozen = (200..260).contains(&tour);
            for (slot, session) in sessions.iter_mut().enumerate() {
                if slot == 1 && frozen {
                    continue;
                }
                // Un saut tous les 7 tours : la prédiction (appuis remis à 0) se trompe.
                let mut input = StepInput::default();
                input.jump.pressed = tour % 7 == slot;
                input.jump.held = input.jump.pressed;
                replayed[slot] += session.advance(input).unwrap().replayed;
                for step in session.take_confirmed() {
                    taken[slot] += 1;
                    assert_eq!(step.step, taken[slot], "side {slot}");
                }
                assert!(
                    session.journal.len() <= MAX_PREDICTION,
                    "side {slot}, tour {tour}: {} steps in the journal",
                    session.journal.len()
                );
                assert_eq!(
                    session.journal.len(),
                    (session.game().step() - taken[slot]) as usize
                );
                longest = longest.max(session.journal.len());
            }
            link.next_tour();
        }
        assert!(sessions.iter().all(|s| s.game().step() > 400));
        assert!(
            replayed.iter().all(|&count| count > 0),
            "replays {replayed:?}"
        );
        assert_eq!(
            longest,
            MAX_PREDICTION - 1,
            "the window filled during the freeze"
        );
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
