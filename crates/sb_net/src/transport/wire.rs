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
//! - **Un seul pair** (`OnePeer`) : la partie du transport Steam qui ne demande pas Steam. Un
//!   message pour un autre identifiant que le pair n'est pas envoyé ; un paquet d'un autre
//!   expéditeur, ou d'un expéditeur sans identifiant Steam, est jeté. Chaque cas est compté.
//!
//! Ce module ne protège pas GGRS de lui-même : un message `Input` bien formé peut toujours faire
//! paniquer son décodage des entrées (ADR 0010 pour l'UDP, ADR 0012 pour Steam).

use bincode::Options;
use ggrs::Message;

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

/// Exchanges with one peer known by its `PeerId`, with the format and the counters above: what
/// the Steam transport does without Steam (ADR 0012, point 2). Steam only carries the bytes.
// Sans la feature `steam`, seuls les tests s'en servent.
#[cfg_attr(not(feature = "steam"), allow(dead_code))]
pub(crate) struct OnePeer {
    peer: PeerId,
    /// Reused serialization buffer.
    out: Vec<u8>,
    stats: TransportStats,
}

#[cfg_attr(not(feature = "steam"), allow(dead_code))]
impl OnePeer {
    pub(crate) fn new(peer: PeerId) -> Self {
        OnePeer {
            peer,
            out: Vec::with_capacity(MAX_PACKET),
            stats: TransportStats::default(),
        }
    }

    pub(crate) fn peer(&self) -> PeerId {
        self.peer
    }

    pub(crate) fn stats(&self) -> TransportStats {
        self.stats
    }

    /// The bytes to send for `message` addressed to `to`, or `None` (counted): `to` is not the
    /// peer, or the message is longer than `MAX_PACKET` once serialized. Call `sent` after the
    /// attempt.
    pub(crate) fn outgoing(&mut self, message: &Message, to: PeerId) -> Option<&[u8]> {
        if to != self.peer {
            self.stats.unknown_peer += 1;
            return None;
        }
        if !encode(message, &mut self.out) {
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
    /// to the session, or `None` (counted): another sender, or not one whole message.
    pub(crate) fn incoming(
        &mut self,
        from: Option<PeerId>,
        packet: &[u8],
    ) -> Option<(PeerId, Message)> {
        if from != Some(self.peer) {
            self.stats.unknown_source += 1;
            return None;
        }
        match decode(packet) {
            Some(message) => {
                self.stats.received += 1;
                Some((self.peer, message))
            }
            None => {
                self.stats.unreadable += 1;
                None
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const B: PeerId = PeerId(76_561_197_960_287_930);
    const C: PeerId = PeerId(76_561_197_960_287_931);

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

    // Filtrage par pair, à l'envoi : seul le pair reçoit ; le reste est compté.
    #[test]
    fn one_peer_sends_only_to_its_peer() {
        let mut link = OnePeer::new(B);
        assert_eq!(link.peer(), B);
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
        let mut link = OnePeer::new(B);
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
}
