//! Messages de GGRS sur le réseau, communs aux transports UDP et Steam (ADR 0010, point 4 ;
//! ADR 0012) : format, limites et compteurs. Rien ici ne dépend de Steam : tout se teste sans
//! la feature `steam`.
//!
//! - **Format** : chaque message de GGRS est un paquet, sérialisé par `bincode` 1.3.3 avec les
//!   options de `bincode::serialize` (entiers de taille fixe, petit-boutiste), plus une limite de
//!   `MAX_PACKET` octets et le refus des octets en trop. Un message qui dépasse la limite n'est
//!   pas envoyé : les messages de GGRS font quelques dizaines d'octets.
//! - **Lecture** : un paquet plus long que `MAX_PACKET`, tronqué, avec des octets en trop ou
//!   illisible ne rend rien, sans panique. La désérialisation ne lit jamais au-delà du paquet ;
//!   une longueur de vecteur mensongère ne fait réserver à `serde` qu'1 Mio au plus, rendu
//!   aussitôt.
//! - **Ensemble de pairs** (`PeerSet`, de 1 à `MAX_PEERS` identifiants triés) : la partie du
//!   transport Steam qui ne demande pas Steam (ADR 0012 ; ADR 0014, point 5). Un message pour
//!   un identifiant hors de l'ensemble n'est pas envoyé ; un paquet d'un expéditeur hors de
//!   l'ensemble, ou sans identifiant Steam, est jeté. Chaque cas est compté. À un seul pair,
//!   c'est exactement le filtre du duel de la spec 003.
//!
//! La carte de partie d'un groupe ou d'un duel (module `card`) s'ajoute devant les messages de la poignée de
//! main, et seulement si `require_card` est appelé.
//!
//! Ce module ne protège pas GGRS de lui-même : un message `Input` bien formé peut toujours faire
//! paniquer son décodage des entrées (ADR 0010 pour l'UDP, ADR 0012 pour Steam).

use bincode::Options;
use ggrs::Message;

use sb_sim::MAX_PLAYERS;

use super::card::{CardGate, Incoming, MatchCard, MatchCheck};
use crate::PeerId;

/// Longest packet sent or read, in bytes: the receive buffer of the `UdpNonBlockingSocket` of
/// GGRS. A GGRS message of a duel is a few tens of bytes.
pub const MAX_PACKET: usize = 4096;

/// Most packets read by one `receive_all_messages`, dropped ones included: bounds the work and
/// the memory of one call, even under a flood. GGRS sends a handful of messages per frame.
/// The excess waits for the next call: 64 per frame at 60 frames per second is far above what
/// a peer sends.
pub const MAX_PACKETS_PER_RECEIVE: usize = 64;

/// What a transport did since it was created. The same counters for every transport; a
/// counter a transport cannot meet stays at 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TransportStats {
    /// Packets handed to the system (UDP) or to Steam for a known peer.
    pub sent: u64,
    /// Messages for an identifier that is not a known peer: dropped.
    pub unknown_peer: u64,
    /// Messages longer than `MAX_PACKET` once serialized: not sent.
    pub too_large: u64,
    /// Sends the system or Steam refused: ignored, as a lost packet (GGRS sends again).
    pub send_failed: u64,
    /// Packets read and handed to the session.
    pub received: u64,
    /// Packets from a source that is not a known peer: dropped. Over UDP, an address absent
    /// from the table; over Steam, another Steam identifier, or none.
    pub unknown_source: u64,
    /// Packets from a peer that are not one whole GGRS message, or longer than `MAX_PACKET`:
    /// dropped. Over UDP on Linux, also a datagram longer than the buffer (truncated).
    pub unreadable: u64,
    /// UDP only: receive errors other than "nothing waiting", counted while reading goes on.
    /// On Windows, also a datagram longer than the buffer, which the system drops. Steam never
    /// reports a receive error.
    pub receive_failed: u64,
    /// Packets from a peer in another match, or in-game packets of a session that has not finished
    /// the handshake (`transport::card`): dropped. Always 0 without a card.
    pub other_match: u64,
}

/// `bincode::serialize` options (fixed-size integers, little endian), bounded to `MAX_PACKET`
/// bytes, refusing trailing bytes.
fn options() -> impl Options {
    bincode::DefaultOptions::new()
        .with_fixint_encoding()
        .with_limit(MAX_PACKET as u64)
        .reject_trailing_bytes()
}

/// Writes `message` into `out`, emptied first. `false` (nothing usable in `out`): longer than
/// `MAX_PACKET` bytes once serialized.
pub(crate) fn encode(message: &Message, out: &mut Vec<u8>) -> bool {
    out.clear();
    options().serialize_into(out, message).is_ok()
}

/// The GGRS message that `packet` is, whole: `None` if it is longer than `MAX_PACKET`, shorter
/// than a message, has bytes left over, or is not a message.
pub(crate) fn decode(packet: &[u8]) -> Option<Message> {
    if packet.len() > MAX_PACKET {
        return None;
    }
    options().deserialize(packet).ok()
}

/// Most peers of one machine: the other players of a group of `MAX_PLAYERS`.
pub const MAX_PEERS: usize = MAX_PLAYERS - 1;

/// Why a list of identifiers is not a `PeerSet`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PeerSetError {
    /// No identifier.
    Empty,
    /// More than `MAX_PEERS` identifiers: the number given.
    TooMany(usize),
    /// An identifier given twice.
    Repeated(PeerId),
}

/// Exchanges with 1 to `MAX_PEERS` peers known by their `PeerId`, with the format and the
/// counters above: what the Steam transport does without Steam (ADR 0012, point 2 ; ADR 0014,
/// point 5). Steam only carries the bytes. The peers are kept sorted, without repetition, in a
/// `Vec` (no `HashSet`): with one peer, it filters exactly as the one-peer filter of spec 003.
// Sans la feature `steam`, seuls les tests s'en servent.
#[cfg_attr(not(feature = "steam"), allow(dead_code))]
pub(crate) struct PeerSet {
    /// Sorted, without repetition, 1 to `MAX_PEERS` identifiers.
    peers: Vec<PeerId>,
    /// Reused serialization buffer.
    out: Vec<u8>,
    stats: TransportStats,
    /// The match this socket plays, if it was given one.
    gate: CardGate,
    /// Peers to tell that they are in another match, by rank.
    farewells: Vec<usize>,
}

#[cfg_attr(not(feature = "steam"), allow(dead_code))]
impl PeerSet {
    /// The set of `peers`, in any order. Errors: no identifier, more than `MAX_PEERS`, or one
    /// given twice.
    pub(crate) fn new(peers: &[PeerId]) -> Result<Self, PeerSetError> {
        if peers.is_empty() {
            return Err(PeerSetError::Empty);
        }
        if peers.len() > MAX_PEERS {
            return Err(PeerSetError::TooMany(peers.len()));
        }
        let mut sorted = peers.to_vec();
        sorted.sort_unstable();
        if let Some(pair) = sorted.windows(2).find(|pair| pair[0] == pair[1]) {
            return Err(PeerSetError::Repeated(pair[0]));
        }
        Ok(PeerSet {
            peers: sorted,
            out: Vec::with_capacity(MAX_PACKET),
            stats: TransportStats::default(),
            gate: CardGate::default(),
            farewells: Vec::new(),
        })
    }

    /// Plays only with peers of the match `card` (`transport::card`).
    pub(crate) fn require_card(&mut self, card: MatchCard) -> MatchCheck {
        self.gate.require(card)
    }

    /// The ranks of the peers `incoming` just refused, and the packet to send them
    /// (`card::FAREWELLS` times each). Empties the list.
    pub(crate) fn take_farewells(&mut self) -> (Vec<usize>, Vec<u8>) {
        (std::mem::take(&mut self.farewells), self.gate.farewell())
    }

    /// The set of one peer: a duel. The Steam socket builds every set, a duel's included, with
    /// `new` (`steam::socket_peers`).
    #[cfg(test)]
    pub(crate) fn one(peer: PeerId) -> Self {
        Self::new(&[peer]).expect("one identifier is a set")
    }

    /// The peers, sorted.
    pub(crate) fn peers(&self) -> &[PeerId] {
        &self.peers
    }

    pub(crate) fn contains(&self, peer: PeerId) -> bool {
        self.position(peer).is_some()
    }

    /// Rank of `peer` in `peers()`, or `None` if it is not in the set.
    pub(crate) fn position(&self, peer: PeerId) -> Option<usize> {
        self.peers.binary_search(&peer).ok()
    }

    pub(crate) fn stats(&self) -> TransportStats {
        self.stats
    }

    /// The bytes to send for `message` addressed to `to`, or `None` (counted): `to` is not a
    /// peer, or the message is longer than `MAX_PACKET` once serialized. Call `sent` after the
    /// attempt.
    pub(crate) fn outgoing(&mut self, message: &Message, to: PeerId) -> Option<&[u8]> {
        if !self.contains(to) {
            self.stats.unknown_peer += 1;
            return None;
        }
        if !self.gate.encode(to, message, &mut self.out) {
            self.stats.too_large += 1;
            return None;
        }
        Some(&self.out)
    }

    /// Counts the attempt to send the bytes `outgoing` gave.
    pub(crate) fn sent(&mut self, accepted: bool) {
        if accepted {
            self.stats.sent += 1;
        } else {
            self.stats.send_failed += 1;
        }
    }

    /// The message a packet from `from` (`None`: a sender without a Steam identifier) brings
    /// to the session, with its sender, or `None` (counted): a sender out of the set, or not
    /// one whole message.
    pub(crate) fn incoming(
        &mut self,
        from: Option<PeerId>,
        packet: &[u8],
    ) -> Option<(PeerId, Message)> {
        let Some((peer, rank)) = from.and_then(|peer| Some((peer, self.position(peer)?))) else {
            self.stats.unknown_source += 1;
            return None;
        };
        match self.gate.read(peer, packet) {
            Incoming::Message(message) => {
                self.stats.received += 1;
                return Some((peer, message));
            }
            Incoming::Unreadable => self.stats.unreadable += 1,
            Incoming::SameMatch => {}
            Incoming::Refused => self.stats.other_match += 1,
            Incoming::RefusedNow => {
                self.stats.other_match += 1;
                self.farewells.push(rank);
            }
        }
        None
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const B: PeerId = PeerId(0x0110_0001_0000_000b);
    const C: PeerId = PeerId(0x0110_0001_0000_000c);

    /// The 7 peers of one machine of a group of 8, given unsorted; `C` is not one of them.
    fn seven() -> [PeerId; MAX_PEERS] {
        [0x31, 0x0b, 0x52, 0x0d, 0x77, 0x0a, 0x40].map(|low| PeerId(0x0110_0001_0000_0000 + low))
    }

    /// A GGRS message told apart by its header: `Message` has no public constructor, so it is
    /// read from its `bincode` form (`u16` header, then the `KeepAlive` variant, number 7).
    pub(crate) fn message(tag: u16) -> Message {
        let [low, high] = tag.to_le_bytes();
        bincode::deserialize(&[low, high, 7, 0, 0, 0]).expect("a KeepAlive message")
    }

    /// `bincode` form of an `Input` message (variant 2) with `statuses` connection statuses
    /// claimed, none written unless `statuses` is small, and `bytes` as its inputs.
    pub(crate) fn input_bytes(statuses: u64, bytes: &[u8]) -> Vec<u8> {
        let mut out = vec![1, 0, 2, 0, 0, 0];
        out.extend_from_slice(&statuses.to_le_bytes());
        if statuses <= 8 {
            for _ in 0..statuses {
                out.push(0); // disconnected
                out.extend_from_slice(&(-1i32).to_le_bytes()); // last_frame
            }
            out.push(0); // disconnect_requested
            out.extend_from_slice(&0i32.to_le_bytes()); // start_frame
            out.extend_from_slice(&(-1i32).to_le_bytes()); // ack_frame
            out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
            out.extend_from_slice(bytes);
        }
        out
    }

    /// Packets that are not one whole GGRS message, each of a different kind.
    pub(crate) fn bad_packets() -> Vec<Vec<u8>> {
        let valid = bincode::serialize(&message(6)).unwrap();
        let input = input_bytes(2, &[1, 2, 3, 4]);
        assert!(bincode::deserialize::<Message>(&input).is_ok());
        let mut trailing = valid.clone();
        trailing.push(0);
        vec![
            b"not a GGRS message at all".to_vec(),
            valid[..valid.len() - 1].to_vec(),
            input[..input.len() - 2].to_vec(),
            trailing,
            vec![1, 0, 99, 0, 0, 0],
            Vec::new(),
            vec![0; MAX_PACKET + 1],
            input_bytes(u64::MAX, &[]),
            input_bytes(1 << 40, &[]),
        ]
    }

    // Découpage des octets (spec 003, critère 54) : un message est exactement les octets de
    // `bincode::serialize`, et se relit à l'identique, entrées comprises.
    #[test]
    fn a_message_is_its_bincode_bytes_and_reads_back() {
        let mut out = vec![9; 3];
        for message in [
            message(5),
            bincode::deserialize(&input_bytes(2, &[5, 6, 7])).unwrap(),
        ] {
            assert!(encode(&message, &mut out));
            assert_eq!(out, bincode::serialize(&message).unwrap());
            assert_eq!(decode(&out), Some(message));
        }
    }

    // Limites : un message de plus de `MAX_PACKET` octets ne s'écrit pas ; un paquet de plus
    // de `MAX_PACKET` octets ne se lit pas, même s'il contient un message entier.
    #[test]
    fn the_limit_holds_both_ways() {
        let huge: Message = bincode::deserialize(&input_bytes(2, &[3; MAX_PACKET])).unwrap();
        assert!(!encode(&huge, &mut Vec::new()));

        // Un message d'exactement `MAX_PACKET` octets passe ; un octet de plus, non.
        let header = input_bytes(2, &[]).len();
        let exact: Message =
            bincode::deserialize(&input_bytes(2, &vec![1; MAX_PACKET - header])).unwrap();
        let mut out = Vec::new();
        assert!(encode(&exact, &mut out));
        assert_eq!(out.len(), MAX_PACKET);
        assert_eq!(decode(&out), Some(exact));
        let over = input_bytes(2, &vec![1; MAX_PACKET - header + 1]);
        assert_eq!(over.len(), MAX_PACKET + 1);
        assert!(bincode::deserialize::<Message>(&over).is_ok());
        assert_eq!(decode(&over), None);
    }

    // Paquets hostiles : aucun ne se lit, aucun ne fait paniquer.
    #[test]
    fn a_corrupt_packet_reads_as_nothing() {
        for packet in bad_packets() {
            assert_eq!(decode(&packet), None, "{packet:?}");
        }
    }

    // Filtrage par pair, à l'envoi : seul le pair reçoit ; le reste est compté. Un ensemble
    // d'un seul pair (le duel) se comporte comme le filtre à un pair de la spec 003.
    #[test]
    fn one_peer_sends_only_to_its_peer() {
        let mut link = PeerSet::one(B);
        assert_eq!(link.peers(), [B]);
        assert_eq!(link.outgoing(&message(1), C), None);
        let bytes = link.outgoing(&message(2), B).map(<[u8]>::to_vec);
        assert_eq!(bytes, Some(bincode::serialize(&message(2)).unwrap()));
        link.sent(true);
        assert!(link.outgoing(&message(3), B).is_some());
        link.sent(false);
        let huge: Message = bincode::deserialize(&input_bytes(2, &[3; MAX_PACKET])).unwrap();
        assert_eq!(link.outgoing(&huge, B), None);
        assert_eq!(
            link.stats(),
            TransportStats {
                sent: 1,
                unknown_peer: 1,
                too_large: 1,
                send_failed: 1,
                ..TransportStats::default()
            }
        );
    }

    // Filtrage par pair, à la réception : un paquet d'un autre identifiant, ou sans
    // identifiant Steam, est jeté même s'il est lisible ; un paquet illisible du pair aussi.
    #[test]
    fn one_peer_reads_only_whole_messages_from_its_peer() {
        let mut link = PeerSet::one(B);
        let valid = bincode::serialize(&message(4)).unwrap();
        assert_eq!(link.incoming(Some(C), &valid), None);
        assert_eq!(link.incoming(None, &valid), None);
        let bad = bad_packets();
        for packet in &bad {
            assert_eq!(link.incoming(Some(B), packet), None);
        }
        assert_eq!(link.incoming(Some(B), &valid), Some((B, message(4))));
        assert_eq!(
            link.stats(),
            TransportStats {
                received: 1,
                unknown_source: 2,
                unreadable: bad.len() as u64,
                ..TransportStats::default()
            }
        );
    }

    // Un ensemble de pairs (ADR 0014, point 5) : de 1 à 7 identifiants distincts, gardés triés.
    #[test]
    fn a_peer_set_holds_1_to_7_distinct_identifiers_sorted() {
        let peers = seven();
        let set = PeerSet::new(&peers).unwrap();
        let mut sorted = peers;
        sorted.sort_unstable();
        assert_eq!(set.peers(), sorted);
        assert!(peers.iter().all(|&peer| set.contains(peer)));
        assert!(!set.contains(C));
        assert_eq!(PeerSet::new(&[B]).unwrap().peers(), PeerSet::one(B).peers());

        assert_eq!(PeerSet::new(&[]).err(), Some(PeerSetError::Empty));
        let mut eight = peers.to_vec();
        eight.push(C);
        assert_eq!(PeerSet::new(&eight).err(), Some(PeerSetError::TooMany(8)));
        assert_eq!(
            PeerSet::new(&[peers[2], B, peers[2]]).err(),
            Some(PeerSetError::Repeated(peers[2]))
        );
    }

    // Rang d'un pair dans l'ensemble trié (spec 006, tâche 9 : le socket Steam y range
    // l'identité Steam de chaque pair) ; rien pour un identifiant hors de l'ensemble.
    #[test]
    fn a_peer_has_its_rank_in_the_sorted_set() {
        let set = PeerSet::new(&seven()).unwrap();
        for (rank, &peer) in set.peers().iter().enumerate() {
            assert_eq!(set.position(peer), Some(rank));
        }
        assert_eq!(set.position(C), None);
        assert_eq!(PeerSet::one(B).position(B), Some(0));
        assert_eq!(PeerSet::one(B).position(C), None);
    }

    // À l'envoi, à N : chaque pair de l'ensemble reçoit ses octets ; un identifiant hors de
    // l'ensemble et un message trop gros sont jetés et comptés, comme à un pair.
    #[test]
    fn a_peer_set_sends_only_to_its_peers() {
        let mut link = PeerSet::new(&seven()).unwrap();
        for (index, peer) in seven().into_iter().enumerate() {
            let tag = u16::try_from(index).unwrap();
            let bytes = link.outgoing(&message(tag), peer).map(<[u8]>::to_vec);
            assert_eq!(bytes, Some(bincode::serialize(&message(tag)).unwrap()));
            link.sent(index != 3);
        }
        assert_eq!(link.outgoing(&message(9), C), None);
        let huge: Message = bincode::deserialize(&input_bytes(2, &[3; MAX_PACKET])).unwrap();
        assert_eq!(link.outgoing(&huge, seven()[0]), None);
        assert_eq!(
            link.stats(),
            TransportStats {
                sent: 6,
                unknown_peer: 1,
                too_large: 1,
                send_failed: 1,
                ..TransportStats::default()
            }
        );
    }

    // À la réception, à N : un paquet lisible de chaque pair passe sous son identifiant ; un
    // paquet d'un expéditeur hors de l'ensemble, ou sans identifiant Steam, est jeté même s'il
    // est lisible ; un paquet illisible ou trop gros d'un pair aussi. Chaque cas est compté.
    #[test]
    fn a_peer_set_reads_only_whole_messages_from_its_peers() {
        let mut link = PeerSet::new(&seven()).unwrap();
        let valid = bincode::serialize(&message(4)).unwrap();
        assert_eq!(link.incoming(Some(C), &valid), None);
        assert_eq!(link.incoming(None, &valid), None);
        let bad = bad_packets();
        for (index, packet) in bad.iter().enumerate() {
            let peer = seven()[index % MAX_PEERS];
            assert_eq!(link.incoming(Some(peer), packet), None);
        }
        for peer in seven() {
            assert_eq!(link.incoming(Some(peer), &valid), Some((peer, message(4))));
        }
        assert_eq!(
            link.stats(),
            TransportStats {
                received: MAX_PEERS as u64,
                unknown_source: 2,
                unreadable: bad.len() as u64,
                ..TransportStats::default()
            }
        );
    }

    // Le chemin du socket Steam, sans Steam (`transport::card`) : une poignée de main entière entre
    // deux ensembles de pairs, puis une entrée lue. Avant la dernière réponse, et d'une autre
    // session ensuite, l'entrée est jetée et comptée.
    #[test]
    fn a_peer_set_with_a_card_reads_inputs_once_the_handshake_is_over() {
        use crate::session::SYNC_ROUNDTRIPS;
        use crate::transport::card::tests::{CARD, input, sync};
        const HERE: u16 = 21;
        const THERE: u16 = 22;
        let peers = seven();
        let (mut here, mut there) = (PeerSet::new(&peers).unwrap(), PeerSet::one(C));
        here.require_card(CARD);
        there.require_card(CARD);
        let from = Some(peers[0]);
        let playing = there.outgoing(&input(THERE), C).unwrap().to_vec();
        for nonce in 0..SYNC_ROUNDTRIPS {
            assert_eq!(here.incoming(from, &playing), None);
            let ask = sync(HERE, 0, nonce);
            let packet = here.outgoing(&ask, peers[0]).unwrap().to_vec();
            assert_eq!(there.incoming(Some(C), &packet), Some((C, ask)));
            let answer = sync(THERE, 1, nonce);
            let packet = there.outgoing(&answer, C).unwrap().to_vec();
            assert_eq!(here.incoming(from, &packet), Some((peers[0], answer)));
        }
        assert_eq!(
            here.incoming(from, &playing),
            Some((peers[0], input(THERE)))
        );
        let stale = there.outgoing(&input(THERE + 1), C).unwrap().to_vec();
        assert_eq!(here.incoming(from, &stale), None);
        assert_eq!(here.incoming(Some(peers[1]), &playing), None);
        let rounds = u64::from(SYNC_ROUNDTRIPS);
        assert_eq!(
            (here.stats().received, here.stats().other_match),
            (rounds + 1, rounds + 2)
        );
    }

    // Un groupe (`transport::card`) : un pair d'une autre partie n'arrive jamais à la session,
    // est compté, et reçoit un adieu une seule fois. Le même match passe.
    #[test]
    fn a_peer_set_with_a_card_refuses_another_match_once() {
        use crate::transport::card::tests::{CARD, handshake};
        let peers = seven();
        let mut here = PeerSet::new(&peers).unwrap();
        let check = here.require_card(CARD);
        let mut same = PeerSet::one(B);
        same.require_card(CARD);
        let mut other = PeerSet::one(B);
        other.require_card(MatchCard { game: 1, ..CARD });
        let good = same.outgoing(&handshake(0), B).unwrap().to_vec();
        let bad = other.outgoing(&handshake(0), B).unwrap().to_vec();

        assert_eq!(
            here.incoming(Some(peers[0]), &good),
            Some((peers[0], handshake(0)))
        );
        assert_eq!(here.incoming(Some(peers[1]), &bad), None);
        assert_eq!(here.incoming(Some(peers[1]), &bad), None);
        let (ranks, farewell) = here.take_farewells();
        assert_eq!(ranks, [here.position(peers[1]).unwrap()]);
        assert!(here.take_farewells().0.is_empty());
        assert_eq!(check.others().len(), 1);
        assert_eq!((here.stats().received, here.stats().other_match), (1, 2));
        // L'adieu dit la différence à l'autre bout.
        let there = other.require_card(MatchCard { game: 1, ..CARD });
        assert_eq!(other.incoming(Some(B), &farewell), None);
        assert_eq!(there.others().len(), 1);
    }
}
