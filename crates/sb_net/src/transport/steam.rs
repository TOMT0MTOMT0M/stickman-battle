//! Transport Steam (spec 003, critères 52 à 54 ; ADR 0012). Deux parties :
//!
//! - **Sans Steam**, toujours compilée et testée : l'identifiant d'application (480, Spacewar,
//!   `STEAM_APP_ID`), la mise en relation sans lobby (`SteamPairing` : emplacement d'après les
//!   deux identifiants Steam, graine du match), le choix des demandes de session acceptées
//!   (`accepts_session`, et `SessionGate` qui compte les refus) et la table des pairs d'un
//!   socket (`socket_peers` : 1 à 7 pairs, jamais le joueur local), la langue des menus d'après
//!   le nom que donne Steam (`game_language`). Le format, les limites, les
//!   compteurs et le filtrage par pair sont ceux du module `wire`, communs avec l'UDP.
//! - **Avec Steam**, derrière la feature `steam` seulement (`SteamClient`, `SteamPeerSocket`,
//!   `SteamError`) : l'initialisation de Steam et un `NonBlockingSocket<PeerId>` au-dessus de
//!   `ISteamNetworkingMessages`, pour un duel (`SteamClient::socket`) ou pour les N − 1 autres
//!   joueurs d'un groupe (`SteamClient::room_socket`, spec 006, tâche 9). Sans la feature, rien
//!   de Steam n'est compilé ni lié.
//!
//! `PeerId` y est l'identifiant Steam 64 bits du joueur.
//!
//! Mise en relation (ADR 0012, point 4, provisoire jusqu'au lobby du jalon 6) : chaque joueur
//! lance le jeu avec l'identifiant Steam de l'autre. L'emplacement 0 va au plus petit des deux
//! identifiants ; la graine est l'empreinte FNV-1a 64 bits des 16 octets des deux identifiants,
//! le plus petit d'abord, chacun en petit-boutiste. Les deux machines calculent la même chose
//! sans rien échanger. C'est la mise en relation à N de `pairing` (`RoomPairing`) à 2 joueurs.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use crate::PeerId;
use crate::transport::pairing::RoomPairing;
#[cfg(test)]
use crate::transport::pairing::fnv1a_64;
use crate::transport::wire::{PeerSet, PeerSetError};

#[cfg(feature = "steam")]
mod client;

#[cfg(feature = "steam")]
pub use client::{SteamClient, SteamError, SteamPeerSocket, SteamStats};

/// Steam application identifier: Valve's public test application (Spacewar), the only one used
/// until the demo (ADR 0012, point 3).
pub const STEAM_APP_ID: u32 = 480;

/// The code of the game ("fr", "en" or "es") for a language name of the Steam API (spec 008,
/// criterion 39): any other language reads as English, an empty name as no language at all.
pub fn game_language(steam_name: &str) -> Option<&'static str> {
    match steam_name {
        "" => None,
        "french" => Some("fr"),
        "spanish" | "latam" => Some("es"),
        _ => Some("en"),
    }
}

/// A language code of the game, noted for later reading: no Steam handle, only the code.
struct LanguageNote(Mutex<Option<&'static str>>);

impl LanguageNote {
    const fn new() -> Self {
        LanguageNote(Mutex::new(None))
    }

    /// Notes `code`; the last one wins, and `None` (nothing read) keeps what was noted.
    // Sans la feature `steam`, seuls les tests s'en servent.
    #[cfg_attr(not(feature = "steam"), allow(dead_code))]
    fn note(&self, code: Option<&'static str>) {
        if let Some(code) = code {
            *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(code);
        }
    }

    fn read(&self) -> Option<&'static str> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The note of the process, written by each successful `SteamClient::init`.
static LANGUAGE: LanguageNote = LanguageNote::new();

/// The language of the player as read the last time Steam was opened; `None` if it never was,
/// and always without the `steam` feature. Never calls Steam.
pub fn noted_language() -> Option<&'static str> {
    LANGUAGE.read()
}

/// A duel between the local player and one peer, both known by their 64-bit Steam identifier,
/// as both machines compute it without exchanging anything (ADR 0012, point 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SteamPairing {
    /// Slot of the local player: 0 if its identifier is the smaller one, else 1.
    pub local_slot: usize,
    /// The peer and its slot, as `DuelSession::new` takes them.
    pub peer: (usize, PeerId),
    /// Seed of the match, the same on both machines.
    pub seed: u64,
}

impl SteamPairing {
    /// The duel of `local` against `peer`; `None` if they are the same identifier (a player
    /// cannot play against itself, and both machines would take slot 0).
    pub fn new(local: PeerId, peer: PeerId) -> Option<Self> {
        // La mise en relation à N (`RoomPairing`) à 2 identifiants : même emplacement, même
        // graine (16 octets, le plus petit identifiant d'abord).
        let room = RoomPairing::new(local, &[local, peer]).ok()?;
        Some(SteamPairing {
            local_slot: room.local_slot,
            peer: room.peers[0],
            seed: room.seed,
        })
    }
}

/// Whether a session request from `remote` (`None`: not a Steam identifier) is accepted when
/// `expected` lists the awaited peers, in any order: from one of them only (ADR 0012, point 2;
/// ADR 0014, point 5). With one peer, the rule of the duel of spec 003.
pub fn accepts_session(expected: &[PeerId], remote: Option<PeerId>) -> bool {
    remote.is_some_and(|remote| expected.contains(&remote))
}

/// The decision on the session requests of one Steam socket, taken in the Steam callback:
/// `accepts_session` over its peers, each refusal counted. Its clones share the count: the
/// callback holds one, the socket another, to read it (`SteamStats::refused_sessions`).
// Sans la feature `steam`, seuls les tests s'en servent.
#[cfg_attr(not(feature = "steam"), allow(dead_code))]
#[derive(Clone, Debug)]
pub(crate) struct SessionGate {
    peers: Vec<PeerId>,
    refused: Arc<AtomicU64>,
}

#[cfg_attr(not(feature = "steam"), allow(dead_code))]
impl SessionGate {
    pub(crate) fn new(peers: &[PeerId]) -> Self {
        SessionGate {
            peers: peers.to_vec(),
            refused: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Whether the session request from `remote` is accepted; a refusal is counted.
    pub(crate) fn admit(&self, remote: Option<PeerId>) -> bool {
        let accepted = accepts_session(&self.peers, remote);
        if !accepted {
            self.refused.fetch_add(1, Ordering::Relaxed);
        }
        accepted
    }

    /// Session requests refused so far, by this gate and its clones.
    pub(crate) fn refused(&self) -> u64 {
        self.refused.load(Ordering::Relaxed)
    }
}

/// Why a Steam socket cannot serve a list of peers.
#[cfg_attr(not(feature = "steam"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SocketPeersError {
    /// The local player is in the list (`SteamError::SelfAsPeer`): the list was given for
    /// someone else, or a duel against oneself.
    Local(PeerId),
    /// The list is not a set of peers: empty, more than `MAX_PEERS`, or a repetition.
    Invalid(PeerSetError),
}

/// The peers the Steam socket of the player `local` exchanges with: `peers`, in any order, 1
/// to `MAX_PEERS` of them, without `local` (spec 006, task 9).
#[cfg_attr(not(feature = "steam"), allow(dead_code))]
pub(crate) fn socket_peers(local: PeerId, peers: &[PeerId]) -> Result<PeerSet, SocketPeersError> {
    if peers.contains(&local) {
        return Err(SocketPeersError::Local(local));
    }
    PeerSet::new(peers).map_err(SocketPeersError::Invalid)
}

/// The identifiers of the other players of `room`, by increasing slot.
#[cfg_attr(not(feature = "steam"), allow(dead_code))]
pub(crate) fn room_peer_ids(room: &RoomPairing) -> Vec<PeerId> {
    room.peers.iter().map(|&(_, peer)| peer).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::wire::tests::message;

    // Identifiants de forme Steam (univers public, compte individuel), inventés pour le test.
    const LOW: PeerId = PeerId(0x0110_0001_0000_0001);
    const HIGH: PeerId = PeerId(0x0110_0001_0000_0002);

    // Langue des menus (spec 008, critère 39) : les noms de l'API Steam vers les codes du jeu.
    #[test]
    fn steam_languages_read_as_game_codes() {
        for (name, code) in [
            ("french", "fr"),
            ("english", "en"),
            ("spanish", "es"),
            ("latam", "es"),
        ] {
            assert_eq!(game_language(name), Some(code), "{name}");
        }
    }

    #[test]
    fn any_other_steam_language_reads_as_english() {
        for name in ["german", "schinese", "brazilian", "koreana", "klingon"] {
            assert_eq!(game_language(name), Some("en"), "{name}");
        }
    }

    #[test]
    fn no_steam_language_reads_as_none() {
        assert_eq!(game_language(""), None);
    }

    // Note locale au test : la note du processus n'est touchée par aucun test.
    #[test]
    fn the_noted_language_is_the_last_one_read() {
        let note = LanguageNote::new();
        assert_eq!(note.read(), None);
        note.note(Some("fr"));
        assert_eq!(note.read(), Some("fr"));
        note.note(Some("es"));
        assert_eq!(note.read(), Some("es"));
        note.note(None);
        assert_eq!(note.read(), Some("es"));
    }

    #[test]
    fn the_app_id_is_spacewar() {
        assert_eq!(STEAM_APP_ID, 480);
    }

    // Vecteurs de référence publiés de FNV-1a 64 bits.
    #[test]
    fn fnv1a_follows_the_reference() {
        assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a_64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);
    }

    // Emplacement d'après les deux identifiants (critère 54) : le plus petit prend 0, et les
    // deux machines tombent d'accord sur les emplacements et la graine.
    #[test]
    fn both_machines_compute_the_same_duel() {
        let on_low = SteamPairing::new(LOW, HIGH).unwrap();
        let on_high = SteamPairing::new(HIGH, LOW).unwrap();
        assert_eq!(on_low.local_slot, 0);
        assert_eq!(on_low.peer, (1, HIGH));
        assert_eq!(on_high.local_slot, 1);
        assert_eq!(on_high.peer, (0, LOW));
        assert_eq!(on_low.seed, on_high.seed);
    }

    // Graine du match (critère 54) : l'empreinte des 16 octets, le plus petit identifiant
    // d'abord ; elle change avec l'un ou l'autre identifiant.
    #[test]
    fn the_seed_is_the_fnv1a_of_both_identifiers_in_order() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&LOW.0.to_le_bytes());
        bytes.extend_from_slice(&HIGH.0.to_le_bytes());
        let seed = SteamPairing::new(HIGH, LOW).unwrap().seed;
        assert_eq!(seed, fnv1a_64(&bytes));
        let other = PeerId(HIGH.0 + 1);
        assert_ne!(SteamPairing::new(LOW, other).unwrap().seed, seed);
        assert_ne!(SteamPairing::new(other, HIGH).unwrap().seed, seed);
        // Valeur figée, calculée hors de Rust : une graine qui change casserait un duel entre
        // deux versions du jeu.
        assert_eq!(seed, 0x871c_0562_8948_a75e, "{seed:#x}");
    }

    #[test]
    fn a_player_cannot_be_its_own_peer() {
        assert_eq!(SteamPairing::new(LOW, LOW), None);
        assert_eq!(SteamPairing::new(PeerId(0), PeerId(0)), None);
    }

    // Les extrêmes ne débordent pas.
    #[test]
    fn extreme_identifiers_pair() {
        let pairing = SteamPairing::new(PeerId(u64::MAX), PeerId(0)).unwrap();
        assert_eq!(pairing.local_slot, 1);
        assert_eq!(pairing.peer, (0, PeerId(0)));
    }

    // Demandes de session (critère 54) : acceptées de l'adversaire attendu seulement.
    #[test]
    fn only_the_expected_peer_opens_a_session() {
        assert!(accepts_session(&[HIGH], Some(HIGH)));
        assert!(!accepts_session(&[HIGH], Some(LOW)));
        assert!(!accepts_session(&[HIGH], None));
    }

    // Identifiants de forme Steam pour un groupe de 8, inventés pour le test.
    const fn id(account: u64) -> PeerId {
        PeerId(0x0110_0001_0000_0000 | account)
    }

    /// The 8 players of a group, given unsorted, as every machine receives the list.
    fn eight() -> Vec<PeerId> {
        [6, 2, 8, 4, 1, 7, 3, 5].map(id).to_vec()
    }

    /// Someone who is not in the group.
    const OUTSIDER: PeerId = id(9);

    // Spec 006, critère 30 : à N, une demande de session n'est acceptée que d'un identifiant
    // de la liste ; un tiers, un expéditeur sans identifiant Steam et le joueur local lui-même
    // (absent de la liste de ses pairs) sont refusés. Une liste vide refuse tout.
    #[test]
    fn only_listed_peers_open_a_session() {
        let ids = eight();
        let local = id(4);
        let room = RoomPairing::new(local, &ids).unwrap();
        let peers: Vec<PeerId> = room.peers.iter().map(|&(_, peer)| peer).collect();
        for &peer in &peers {
            assert!(accepts_session(&peers, Some(peer)), "{peer:?}");
        }
        assert!(!accepts_session(&peers, Some(OUTSIDER)));
        assert!(!accepts_session(&peers, Some(local)));
        assert!(!accepts_session(&peers, None));
        assert!(!accepts_session(&[], Some(local)));
        assert!(!accepts_session(&[], None));
    }

    // Le tri de la liste n'a aucun effet sur la décision.
    #[test]
    fn the_order_of_the_list_does_not_matter() {
        let ids = eight();
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        for remote in (0..=10).map(id).map(Some).chain([None]) {
            assert_eq!(
                accepts_session(&ids, remote),
                accepts_session(&sorted, remote)
            );
        }
    }

    // La décision du rappel de Steam, comptée : chaque refus ajoute 1, chaque acceptation
    // rien ; la copie donnée au rappel partage le compteur du socket.
    #[test]
    fn the_gate_counts_every_refusal() {
        let peers = [id(1), id(5), id(3)];
        let gate = SessionGate::new(&peers);
        let in_callback = gate.clone();
        for peer in peers {
            assert!(in_callback.admit(Some(peer)));
        }
        assert_eq!(gate.refused(), 0);
        assert!(!in_callback.admit(Some(OUTSIDER)));
        assert!(!in_callback.admit(None));
        assert!(!in_callback.admit(Some(OUTSIDER)));
        assert!(in_callback.admit(Some(id(5))));
        assert_eq!(gate.refused(), 3);
        assert_eq!(in_callback.refused(), 3);
    }

    // À un seul pair, la décision est exactement celle du duel de la spec 003 : le pair
    // attendu, et lui seul.
    #[test]
    fn a_duel_gate_is_the_one_peer_rule() {
        let gate = SessionGate::new(&[HIGH]);
        let remotes = [
            Some(HIGH),
            Some(LOW),
            None,
            Some(PeerId(0)),
            Some(PeerId(u64::MAX)),
        ];
        let mut refused = 0;
        for remote in remotes {
            let expected = remote == Some(HIGH);
            assert_eq!(gate.admit(remote), expected, "{remote:?}");
            refused += u64::from(!expected);
        }
        assert_eq!(gate.refused(), refused);
    }

    // Table des pairs du socket d'un duel : le pair seul ; le joueur local comme pair est
    // refusé (`SteamError::SelfAsPeer`, comme à la spec 003).
    #[test]
    fn a_duel_socket_serves_its_peer() {
        let link = socket_peers(LOW, &[HIGH]).unwrap();
        assert_eq!(link.peers(), [HIGH]);
        assert_eq!(
            socket_peers(LOW, &[LOW]).err(),
            Some(SocketPeersError::Local(LOW))
        );
    }

    // Table des pairs du socket d'un groupe : sur chaque machine, les N − 1 autres de la liste
    // triée, jamais soi-même ; une mise en relation calculée pour un autre joueur est refusée.
    #[test]
    fn a_room_socket_serves_the_other_players() {
        let ids = eight();
        for players in 2..=ids.len() {
            let ids = &ids[..players];
            for &local in ids {
                let room = RoomPairing::new(local, ids).unwrap();
                let link = socket_peers(local, &room_peer_ids(&room)).unwrap();
                let mut others: Vec<PeerId> =
                    ids.iter().copied().filter(|&peer| peer != local).collect();
                others.sort_unstable();
                assert_eq!(link.peers(), others);
                assert!(!link.contains(local));
                assert!(!link.contains(OUTSIDER));
            }
        }
        let theirs = RoomPairing::new(id(2), &ids).unwrap();
        assert_eq!(
            socket_peers(id(7), &room_peer_ids(&theirs)).err(),
            Some(SocketPeersError::Local(id(7)))
        );
    }

    // Une liste qui n'est pas un ensemble de pairs (vide, trop longue, doublon) est refusée
    // avant tout appel à Steam.
    #[test]
    fn an_invalid_peer_list_is_refused() {
        assert_eq!(
            socket_peers(LOW, &[]).err(),
            Some(SocketPeersError::Invalid(PeerSetError::Empty))
        );
        let others: Vec<PeerId> = eight().into_iter().filter(|&p| p != id(1)).collect();
        let mut too_many = others.clone();
        too_many.push(OUTSIDER);
        assert_eq!(
            socket_peers(id(1), &too_many).err(),
            Some(SocketPeersError::Invalid(PeerSetError::TooMany(8)))
        );
        assert_eq!(
            socket_peers(id(1), &[id(2), id(3), id(2)]).err(),
            Some(SocketPeersError::Invalid(PeerSetError::Repeated(id(2))))
        );
        assert!(socket_peers(id(1), &others).is_ok());
    }

    // Le rappel des demandes de session et le filtre des paquets reçus disent la même chose :
    // une session s'ouvre avec un expéditeur exactement quand ses paquets sont lus. Un tiers
    // dont la session est refusée, mais qui enverrait quand même, est jeté et compté.
    #[test]
    fn sessions_and_packets_follow_the_same_list() {
        let ids = eight();
        let local = id(6);
        let room = RoomPairing::new(local, &ids).unwrap();
        let peers = room_peer_ids(&room);
        let gate = SessionGate::new(&peers);
        let mut link = socket_peers(local, &peers).unwrap();
        let packet = bincode::serialize(&message(3)).unwrap();
        let remotes: Vec<Option<PeerId>> = (0..=10).map(id).map(Some).chain([None]).collect();
        for &remote in &remotes {
            assert_eq!(
                gate.admit(remote),
                link.incoming(remote, &packet).is_some(),
                "{remote:?}"
            );
        }
        let strangers = remotes.len() as u64 - (ids.len() as u64 - 1);
        assert_eq!(gate.refused(), strangers);
        assert_eq!(link.stats().unknown_source, strangers);
        assert_eq!(link.stats().received, ids.len() as u64 - 1);
    }
}
