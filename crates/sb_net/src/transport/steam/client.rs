//! Partie Steam du transport, derrière la feature `steam` (ADR 0012, points 1 à 3). Seul code
//! du dépôt qui appelle Steam.
//!
//! - **Initialisation** (`SteamClient::init`) : `Client::init_app(480)`, sans fichier
//!   `steam_appid.txt`, puis la demande d'accès au relais (`init_relay_network_access`). Si
//!   Steam n'est pas lancé, elle rend une `SteamError` lisible, sans panique. Une fois par
//!   processus, tôt : `init_app` écrit les variables d'environnement `SteamAppId` et
//!   `SteamGameId` du processus (`std::env::set_var`, dans `steamworks`).
//! - **Transport** (`SteamPeerSocket`) : `ISteamNetworkingMessages`, envoi non fiable sans
//!   attente (`UNRELIABLE_NO_NAGLE`) avec relance d'une session cassée
//!   (`AUTO_RESTART_BROKEN_SESSION`), canal 0, un seul pair. `run_callbacks` à chaque
//!   `receive_all_messages`, donc à chaque `poll` de GGRS : c'est là que les demandes de session
//!   arrivent. Seule celle du pair attendu est acceptée ; toute autre est refusée et comptée.
//!   Format, limites, compteurs et filtrage par expéditeur : `wire::PeerSet`, ici réduit à un
//!   seul pair (un socket pour N − 1 pairs : spec 006, tâche 9).
//!
//! Rien ici n'est exécuté par la CI (ADR 0012, conséquences) : elle compile seulement, avec la
//! feature `steam`. La correspondance des erreurs et les drapeaux d'envoi ont des tests, lancés
//! en local seulement (`cargo test -p sb_net --features steam`). Le reste, dont le refus de la
//! demande de session d'un tiers, se vérifie à la main (`tests/steam_by_hand.rs`).
//!
//! Limites connues : le rappel des demandes de session est enregistré pour toute la vie du
//! client Steam (`steamworks` oublie sa poignée) ; un nouveau socket le remplace, et un socket
//! détruit le laisse en place, toujours limité à l'ancien pair. Un adversaire malveillant peut
//! faire tomber le jeu par le décodage des entrées de GGRS (ADR 0012, risque noté).

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ggrs::{Message, NonBlockingSocket};
use steamworks::networking_messages::NetworkingMessages;
use steamworks::networking_types::{NetworkingIdentity, SendFlags};
use steamworks::{Client, SteamAPIInitError, SteamId};

use super::{STEAM_APP_ID, accepts_session};
use crate::PeerId;
use crate::transport::wire::{MAX_PACKETS_PER_RECEIVE, PeerSet, TransportStats};

/// Steam channel of every message of a duel.
const CHANNEL: u32 = 0;

/// Unreliable, sent at once (GGRS sends again what is lost), and a broken session restarts by
/// itself instead of failing every send (ADR 0012, point 2).
const SEND_FLAGS: SendFlags =
    SendFlags::UNRELIABLE_NO_NAGLE.union(SendFlags::AUTO_RESTART_BROKEN_SESSION);

/// Why Steam could not be used. `Display` is a sentence for the player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SteamError {
    /// Steam is not running, or cannot be reached by this process. What Steam said, if
    /// anything.
    NotRunning(String),
    /// The Steam client is too old for the Steam library of the game.
    OutdatedClient(String),
    /// Any other failure of the initialization, with what Steam said.
    InitFailed(String),
    /// The peer given is the local player.
    SelfAsPeer(PeerId),
}

impl From<SteamAPIInitError> for SteamError {
    fn from(error: SteamAPIInitError) -> Self {
        match error {
            SteamAPIInitError::NoSteamClient(detail) => SteamError::NotRunning(detail),
            SteamAPIInitError::VersionMismatch(detail) => SteamError::OutdatedClient(detail),
            SteamAPIInitError::FailedGeneric(detail) => SteamError::InitFailed(detail),
        }
    }
}

impl fmt::Display for SteamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (sentence, detail) = match self {
            SteamError::NotRunning(detail) => (
                "Steam is not running: start Steam, log in, then launch the game again",
                detail,
            ),
            SteamError::OutdatedClient(detail) => (
                "the Steam client is out of date: update Steam, then launch the game again",
                detail,
            ),
            SteamError::InitFailed(detail) => ("Steam could not be initialized", detail),
            SteamError::SelfAsPeer(peer) => {
                return write!(
                    f,
                    "the peer {} is the local player: give the Steam identifier of the other player",
                    peer.0
                );
            }
        };
        match detail.trim() {
            "" => f.write_str(sentence),
            detail => write!(f, "{sentence} (Steam: {detail})"),
        }
    }
}

impl std::error::Error for SteamError {}

/// Steam, initialized for the application `STEAM_APP_ID`, with the relay network requested.
/// The only way to Steam in the repository (`CLAUDE.md`). Steam shuts down when it and every
/// socket made from it are dropped.
pub struct SteamClient {
    client: Client,
}

impl SteamClient {
    /// Initializes Steam for `STEAM_APP_ID` and asks for the relay network. Errors: Steam not
    /// running, out of date, or refusing the initialization; never a panic. Once per process,
    /// before other threads read the environment (see the module).
    pub fn init() -> Result<Self, SteamError> {
        let client = Client::init_app(STEAM_APP_ID)?;
        client.networking_utils().init_relay_network_access();
        Ok(SteamClient { client })
    }

    /// 64-bit Steam identifier of the player logged in: what the other player gives at launch.
    pub fn local_id(&self) -> PeerId {
        PeerId(self.client.user().steam_id().raw())
    }

    /// A socket to `peer` (its 64-bit Steam identifier) for a `DuelSession`, accepting session
    /// requests from it only. Replaces the session request handling of any earlier socket.
    pub fn socket(&self, peer: PeerId) -> Result<SteamPeerSocket, SteamError> {
        if peer == self.local_id() {
            return Err(SteamError::SelfAsPeer(peer));
        }
        let messages = self.client.networking_messages();
        let refused = Arc::new(AtomicU64::new(0));
        let refused_in_callback = Arc::clone(&refused);
        messages.session_request_callback(move |request| {
            let remote = request.remote().steam_id().map(|id| PeerId(id.raw()));
            if accepts_session(peer, remote) {
                request.accept();
            } else {
                refused_in_callback.fetch_add(1, Ordering::Relaxed);
                request.reject();
            }
        });
        Ok(SteamPeerSocket {
            client: self.client.clone(),
            identity: NetworkingIdentity::new_steam_id(SteamId::from_raw(peer.0)),
            messages,
            link: PeerSet::one(peer),
            refused,
        })
    }
}

/// What a Steam socket did since it was created.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SteamStats {
    /// The counters shared by every transport (`receive_failed` stays at 0).
    pub traffic: TransportStats,
    /// Session requests from someone else than the peer: refused.
    pub refused_sessions: u64,
}

/// A `NonBlockingSocket<PeerId>` over the Steam relay to one peer, given to a `DuelSession`.
pub struct SteamPeerSocket {
    client: Client,
    messages: NetworkingMessages,
    identity: NetworkingIdentity,
    /// Always one peer: `identity` is the only one sent to.
    link: PeerSet,
    /// Written by the session request callback, during `run_callbacks`.
    refused: Arc<AtomicU64>,
}

impl SteamPeerSocket {
    /// The peer, by its 64-bit Steam identifier.
    pub fn peer(&self) -> PeerId {
        self.link.peers()[0]
    }

    pub fn stats(&self) -> SteamStats {
        SteamStats {
            traffic: self.link.stats(),
            refused_sessions: self.refused.load(Ordering::Relaxed),
        }
    }
}

impl NonBlockingSocket<PeerId> for SteamPeerSocket {
    fn send_to(&mut self, msg: &Message, addr: &PeerId) {
        let Some(bytes) = self.link.outgoing(msg, *addr) else {
            return;
        };
        let accepted = self
            .messages
            .send_message_to_user(self.identity.clone(), SEND_FLAGS, bytes, CHANNEL)
            .is_ok();
        self.link.sent(accepted);
    }

    fn receive_all_messages(&mut self) -> Vec<(PeerId, Message)> {
        self.client.run_callbacks();
        self.messages
            .receive_messages_on_channel(CHANNEL, MAX_PACKETS_PER_RECEIVE)
            .iter()
            .filter_map(|message| {
                let from = message
                    .identity_peer()
                    .steam_id()
                    .map(|id| PeerId(id.raw()));
                self.link.incoming(from, message.data())
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Ces tests n'appellent pas Steam : ils construisent les erreurs de `steamworks` et lisent
    // des constantes. Ils demandent la feature, donc la bibliothèque Steam au chargement (Cargo
    // la trouve dans le dossier de build de `steamworks-sys`).

    // Steam non lancé (critère 54) : une erreur à part, et un message qui dit quoi faire.
    #[test]
    fn steam_not_running_reads_as_such() {
        let error = SteamError::from(SteamAPIInitError::NoSteamClient(
            "Cannot create IPC pipe to Steam client process.  Steam is probably not running."
                .to_owned(),
        ));
        assert!(matches!(error, SteamError::NotRunning(_)));
        let text = error.to_string();
        assert!(
            text.starts_with("Steam is not running: start Steam"),
            "{text}"
        );
        assert!(text.contains("(Steam: Cannot create IPC pipe"), "{text}");
    }

    #[test]
    fn every_init_error_has_its_sentence() {
        let cases = [
            (
                SteamAPIInitError::NoSteamClient(String::new()),
                "Steam is not running: start Steam, log in, then launch the game again",
            ),
            (
                SteamAPIInitError::VersionMismatch("  ".to_owned()),
                "the Steam client is out of date: update Steam, then launch the game again",
            ),
            (
                SteamAPIInitError::FailedGeneric("no license".to_owned()),
                "Steam could not be initialized (Steam: no license)",
            ),
        ];
        for (error, text) in cases {
            assert_eq!(SteamError::from(error).to_string(), text);
        }
        let own = SteamError::SelfAsPeer(PeerId(5));
        assert!(
            own.to_string()
                .starts_with("the peer 5 is the local player")
        );
    }

    // Envoi non fiable (critère 54 ; ADR 0012, point 2) : jamais fiable, sans attente, avec
    // relance d'une session cassée.
    #[test]
    fn messages_are_sent_unreliable_at_once() {
        assert!(SEND_FLAGS.contains(SendFlags::UNRELIABLE_NO_NAGLE));
        assert!(SEND_FLAGS.contains(SendFlags::AUTO_RESTART_BROKEN_SESSION));
        assert!(!SEND_FLAGS.contains(SendFlags::RELIABLE));
        assert_eq!(CHANNEL, 0);
    }
}
