//! Partie Steam du transport, derrière la feature `steam` (ADR 0012, points 1 à 3). Seul code
//! du dépôt qui appelle Steam.
//!
//! - **Initialisation** (`SteamClient::init`) : `Client::init_app(480)`, sans fichier
//!   `steam_appid.txt`, puis la demande d'accès au relais (`init_relay_network_access`). Si
//!   Steam n'est pas lancé, elle rend une `SteamError` lisible, sans panique. Une fois par
//!   processus, tôt : `init_app` écrit les variables d'environnement `SteamAppId` et
//!   `SteamGameId` du processus (`std::env::set_var`, dans `steamworks`). Le premier client
//!   réussi est gardé jusqu'à la fin du processus (`KEPT`) et partagé par tous les appels
//!   suivants : `steamworks` appelle `SteamAPI_Shutdown` quand un client est relâché en
//!   entier, et un second `init_app` rendrait un client indépendant dont l'abandon couperait
//!   Steam aux autres. Un échec n'est pas retenu : l'appel suivant réessaie.
//! - **Langue** (`SteamClient::language`, spec 008, critère 39) : celle que Steam donne pour le
//!   jeu, traduite par `game_language` (`steam.rs`).
//! - **Transport** (`SteamPeerSocket`) : `ISteamNetworkingMessages`, envoi non fiable sans
//!   attente (`UNRELIABLE_NO_NAGLE`) avec relance d'une session cassée
//!   (`AUTO_RESTART_BROKEN_SESSION`), canal 0, de 1 à 7 pairs : un seul socket pour les N − 1
//!   autres joueurs d'un groupe (spec 006, tâche 9), car le rappel des demandes de session est
//!   unique. `run_callbacks` à chaque `receive_all_messages`, donc à chaque `poll` de GGRS :
//!   c'est là que les demandes de session arrivent. Seules celles des pairs de la liste sont
//!   acceptées ; toute autre est refusée et comptée (`SessionGate`). Format, limites, compteurs
//!   et filtrage par expéditeur : `wire::PeerSet`. À un seul pair, rien ne change depuis la
//!   spec 003.
//!
//! Rien ici n'est exécuté par la CI (ADR 0012, conséquences) : elle compile seulement, avec la
//! feature `steam`. La correspondance des erreurs et les drapeaux d'envoi ont des tests, lancés
//! en local seulement (`cargo test -p sb_net --features steam`). La décision sur les demandes
//! de session et la table des pairs sont testées sans Steam (`steam.rs`) ; leur branchement sur
//! Steam, dont le refus de la demande de session d'un tiers, se vérifie à la main
//! (`tests/steam_by_hand.rs`).
//!
//! Limites connues : le rappel des demandes de session est enregistré pour toute la vie du
//! client Steam (`steamworks` oublie sa poignée) ; un nouveau socket le remplace, et un socket
//! détruit le laisse en place, toujours limité aux anciens pairs. Un adversaire malveillant peut
//! faire tomber le jeu par le décodage des entrées de GGRS (ADR 0012, risque noté).

use std::fmt;
use std::sync::{Mutex, PoisonError};

use ggrs::{Message, NonBlockingSocket};
use steamworks::networking_messages::NetworkingMessages;
use steamworks::networking_types::{NetworkingIdentity, SendFlags};
use steamworks::{Client, SteamAPIInitError, SteamId};

use super::{
    STEAM_APP_ID, SessionGate, SocketPeersError, game_language, room_peer_ids, socket_peers,
};
use crate::PeerId;
use crate::transport::card::{FAREWELLS, MatchCard, MatchCheck};
use crate::transport::pairing::RoomPairing;
use crate::transport::wire::{MAX_PACKETS_PER_RECEIVE, PeerSet, TransportStats};

/// Steam channel of every message of a duel.
const CHANNEL: u32 = 0;

/// Unreliable, sent at once (GGRS sends again what is lost), and a broken session restarts by
/// itself instead of failing every send (ADR 0012, point 2).
const SEND_FLAGS: SendFlags =
    SendFlags::UNRELIABLE_NO_NAGLE.union(SendFlags::AUTO_RESTART_BROKEN_SESSION);

/// The one Steam client of the process, once an initialization succeeded. Never released: Steam
/// stays up until the process ends.
static KEPT: Mutex<Option<Client>> = Mutex::new(None);

/// A handle on the client of the process, initializing Steam if no call succeeded yet.
fn kept_client() -> Result<Client, SteamError> {
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(client) = kept.as_ref() {
        return Ok(client.clone());
    }
    let client = Client::init_app(STEAM_APP_ID)?;
    *kept = Some(client.clone());
    Ok(client)
}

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
/// The only way to Steam in the repository (`CLAUDE.md`). Every `SteamClient` of a process is a
/// handle on the same client, which stays up until the process ends (see the module).
pub struct SteamClient {
    client: Client,
}

impl SteamClient {
    /// Initializes Steam for `STEAM_APP_ID` and asks for the relay network. Errors: Steam not
    /// running, out of date, or refusing the initialization; never a panic. Steam is initialized
    /// once per process, by the first successful call: make it early, before other threads read
    /// the environment (see the module).
    pub fn init() -> Result<Self, SteamError> {
        let client = kept_client()?;
        client.networking_utils().init_relay_network_access();
        Ok(SteamClient { client })
    }

    /// The language of the player according to Steam, as a code of the game (`game_language`):
    /// the one chosen for the game, else the one of the Steam interface.
    pub fn language(&self) -> Option<&'static str> {
        game_language(&self.client.apps().current_game_language())
    }

    /// 64-bit Steam identifier of the player logged in: what the other player gives at launch.
    pub fn local_id(&self) -> PeerId {
        PeerId(self.client.user().steam_id().raw())
    }

    /// A socket to `peer` (its 64-bit Steam identifier) for a `DuelSession`, accepting session
    /// requests from it only. Replaces the session request handling of any earlier socket.
    pub fn socket(&self, peer: PeerId) -> Result<SteamPeerSocket, SteamError> {
        self.socket_to(&[peer])
    }

    /// One socket to the other players of `room` (1 to 7 peers, spec 006, task 9), for a
    /// session of `room.players()` players: session requests are accepted from them only, and
    /// packets from anyone else are dropped and counted. Replaces the session request handling
    /// of any earlier socket. Error: `room` was computed for another player than the one logged
    /// in (`SelfAsPeer`, with the local identifier).
    ///
    /// # Panics
    ///
    /// If `room.peers` is not 1 to 7 distinct identifiers, which `RoomPairing::new` never gives.
    pub fn room_socket(&self, room: &RoomPairing) -> Result<SteamPeerSocket, SteamError> {
        self.socket_to(&room_peer_ids(room))
    }

    /// The socket to `peers`, in any order. Steam is called only once the list is checked.
    fn socket_to(&self, peers: &[PeerId]) -> Result<SteamPeerSocket, SteamError> {
        let link = match socket_peers(self.local_id(), peers) {
            Ok(link) => link,
            Err(SocketPeersError::Local(local)) => return Err(SteamError::SelfAsPeer(local)),
            Err(SocketPeersError::Invalid(error)) => {
                panic!("not a list of 1 to 7 distinct peers: {error:?}")
            }
        };
        let identities = link
            .peers()
            .iter()
            .map(|peer| NetworkingIdentity::new_steam_id(SteamId::from_raw(peer.0)))
            .collect();
        let gate = SessionGate::new(link.peers());
        let in_callback = gate.clone();
        let messages = self.client.networking_messages();
        messages.session_request_callback(move |request| {
            let remote = request.remote().steam_id().map(|id| PeerId(id.raw()));
            if in_callback.admit(remote) {
                request.accept();
            } else {
                request.reject();
            }
        });
        Ok(SteamPeerSocket {
            client: self.client.clone(),
            messages,
            identities,
            link,
            gate,
        })
    }
}

/// What a Steam socket did since it was created.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SteamStats {
    /// The counters shared by every transport (`receive_failed` stays at 0).
    pub traffic: TransportStats,
    /// Session requests from someone else than the peers: refused.
    pub refused_sessions: u64,
}

/// A `NonBlockingSocket<PeerId>` over the Steam relay to 1 to 7 peers, given to a session: one
/// peer for a duel, the other players of a group (spec 006, task 9).
pub struct SteamPeerSocket {
    client: Client,
    messages: NetworkingMessages,
    /// The Steam identity of each peer, in the order of `link.peers()`.
    identities: Vec<NetworkingIdentity>,
    /// The peers, the only ones sent to and read from.
    link: PeerSet,
    /// Shares its count with the session request callback, which writes it during
    /// `run_callbacks`.
    gate: SessionGate,
}

impl SteamPeerSocket {
    /// The peer of a duel, by its 64-bit Steam identifier; in a group, the smallest peer.
    pub fn peer(&self) -> PeerId {
        self.link.peers()[0]
    }

    /// The peers, by their 64-bit Steam identifier, sorted.
    pub fn peers(&self) -> &[PeerId] {
        self.link.peers()
    }

    /// Plays only with peers of the match `card` (`transport::card`). Give what it returns to
    /// `Session::watch_match`. Never called for a duel, whose packets do not change.
    pub fn require_card(&mut self, card: MatchCard) -> MatchCheck {
        self.link.require_card(card)
    }

    pub fn stats(&self) -> SteamStats {
        SteamStats {
            traffic: self.link.stats(),
            refused_sessions: self.gate.refused(),
        }
    }
}

impl NonBlockingSocket<PeerId> for SteamPeerSocket {
    fn send_to(&mut self, msg: &Message, addr: &PeerId) {
        // `outgoing` est toujours appelé : c'est lui qui compte un pair inconnu. Il ne rend des
        // octets que pour un pair de l'ensemble, qui a donc un rang.
        let (Some(rank), Some(bytes)) = (self.link.position(*addr), self.link.outgoing(msg, *addr))
        else {
            return;
        };
        let identity = self.identities[rank].clone();
        let accepted = self
            .messages
            .send_message_to_user(identity, SEND_FLAGS, bytes, CHANNEL)
            .is_ok();
        self.link.sent(accepted);
    }

    fn receive_all_messages(&mut self) -> Vec<(PeerId, Message)> {
        self.client.run_callbacks();
        let received = self
            .messages
            .receive_messages_on_channel(CHANNEL, MAX_PACKETS_PER_RECEIVE)
            .iter()
            .filter_map(|message| {
                let from = message
                    .identity_peer()
                    .steam_id()
                    .map(|id| PeerId(id.raw()));
                self.link.incoming(from, message.data())
            })
            .collect();
        let (refused, farewell) = self.link.take_farewells();
        for rank in refused {
            for _ in 0..FAREWELLS {
                // Une erreur vaut un paquet perdu : l'autre bout a son échéance.
                let _ = self.messages.send_message_to_user(
                    self.identities[rank].clone(),
                    SEND_FLAGS,
                    &farewell,
                    CHANNEL,
                );
            }
        }
        received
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
