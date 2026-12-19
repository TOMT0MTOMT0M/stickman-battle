//! Compteurs d'une session (spec 006, critère 27 ; tâche 8) et leur relevé en texte, celui de la
//! soirée : un compteur par ligne, emplacements seulement, jamais d'identifiant Steam.
//!
//! Les messages et octets de chaque pair sont comptés sous GGRS, par une enveloppe du socket
//! donné à `Session::new` (`Counted`) : elle ne fait que compter ce qui passe, sans rien changer
//! ni retenir. Les octets sont ceux du message sérialisé par `bincode`, la forme que l'UDP et
//! Steam envoient (`transport::wire`) et que le maillage en mémoire compte. Un seul fil (ADR
//! 0010) : partage avec la session par `Rc<RefCell<_>>`.
//!
//! La même enveloppe relève, pour chaque pair, la dernière de ses entrées dont GGRS accuse
//! réception (`acked_frame`) : c'est ce qui permet à la session de dire quel joueur un blocage
//! attend (spec 006, tâche 7).

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
use std::time::Duration;

use ggrs::{Frame, Message, NonBlockingSocket};
use sb_sim::MAX_PLAYERS;

use crate::PeerId;

/// What a session did since it was created (spec 006, criterion 27). Read with
/// `Session::counters`; `Display` gives the text log, one counter per line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionCounters {
    pub players: usize,
    pub local_slot: usize,
    /// Calls to `advance` that simulated a new step: the steps of the game.
    pub new_steps: u64,
    /// Steps simulated again after a load, over every call.
    pub replayed_steps: u64,
    /// Calls that replayed at least one step.
    pub rollbacks: u64,
    /// Most steps replayed by one call: the depth of the deepest rollback.
    pub deepest_rollback: u64,
    /// Calls in game without a new step: the prediction window was full.
    pub blocked_calls: u64,
    /// Longest run of consecutive blocked calls, the current one included.
    pub longest_wait_calls: u64,
    /// Longest real time from the first blocked call of a run to the next new step (or to
    /// now, for the current run). Measured on the clock: never the same twice.
    pub longest_wait: Duration,
    /// Messages received from an identifier that is not a peer of the session: GGRS ignores
    /// them.
    pub unknown_received: u64,
    /// One entry per remote player, by ascending slot.
    pub peers: Vec<PeerCounters>,
}

/// Counters of one remote player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PeerCounters {
    pub slot: usize,
    /// Interruptions GGRS signalled for this peer (silence for the interruption delay).
    pub interruptions: u64,
    /// Round trip read from GGRS at the last `poll` or `advance` in game, and the longest read,
    /// in milliseconds. `None` before the first reading: GGRS gives none during the handshake
    /// nor during the first second. GGRS gives 0 until its first measure (`Session::ping_ms`).
    pub last_ping_ms: Option<u32>,
    pub max_ping_ms: Option<u32>,
    /// Messages handed to the socket for this peer, and their bytes once serialized.
    pub sent: u64,
    pub sent_bytes: u64,
    /// Messages the socket gave from this peer, and their bytes once serialized.
    pub received: u64,
    pub received_bytes: u64,
}

impl fmt::Display for SessionCounters {
    /// One counter per line, `name value`, slots only. A ping never read is `none`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "players {}", self.players)?;
        writeln!(f, "local_slot {}", self.local_slot)?;
        writeln!(f, "new_steps {}", self.new_steps)?;
        writeln!(f, "replayed_steps {}", self.replayed_steps)?;
        writeln!(f, "rollbacks {}", self.rollbacks)?;
        writeln!(f, "deepest_rollback {}", self.deepest_rollback)?;
        writeln!(f, "blocked_calls {}", self.blocked_calls)?;
        writeln!(f, "longest_wait_calls {}", self.longest_wait_calls)?;
        writeln!(f, "longest_wait_ms {}", self.longest_wait.as_millis())?;
        writeln!(f, "unknown_received {}", self.unknown_received)?;
        let ping = |ping: Option<u32>| ping.map_or_else(|| "none".to_owned(), |ms| ms.to_string());
        for peer in &self.peers {
            let slot = peer.slot;
            writeln!(f, "peer{slot}.interruptions {}", peer.interruptions)?;
            writeln!(f, "peer{slot}.last_ping_ms {}", ping(peer.last_ping_ms))?;
            writeln!(f, "peer{slot}.max_ping_ms {}", ping(peer.max_ping_ms))?;
            writeln!(f, "peer{slot}.sent {}", peer.sent)?;
            writeln!(f, "peer{slot}.sent_bytes {}", peer.sent_bytes)?;
            writeln!(f, "peer{slot}.received {}", peer.received)?;
            writeln!(f, "peer{slot}.received_bytes {}", peer.received_bytes)?;
        }
        Ok(())
    }
}

/// Messages and bytes of one peer, counted by `Counted`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PeerTraffic {
    pub sent: u64,
    pub sent_bytes: u64,
    pub received: u64,
    pub received_bytes: u64,
}

/// What `Counted` counted, by slot.
#[derive(Clone, Debug, Default)]
pub(crate) struct Traffic {
    pub by_slot: [PeerTraffic; MAX_PLAYERS],
    pub unknown_received: u64,
    /// Last input of each peer that GGRS has received, as it acknowledges it to that peer: the
    /// highest `ack_frame` sent to it (see `acked_frame`). `None` before the first
    /// acknowledgement.
    pub acked_input_frame: [Option<Frame>; MAX_PLAYERS],
}

/// Bytes of the header of a GGRS message in `bincode`: its magic number (`u16`), then the index
/// of its kind (`u32`).
const HEADER_BYTES: usize = 6;

/// Indexes of the kinds `Input` and `InputAck` among the kinds of GGRS 0.13.0 messages
/// (`MessageBody`).
const INPUT_KIND: u32 = 2;
const INPUT_ACK_KIND: u32 = 3;

/// The last input of the receiver that `message` acknowledges, for a message GGRS sends:
/// `ack_frame` of an input message or of an input acknowledgement. `None` for any other kind
/// of message, or one that does not read.
///
/// Lu dans le code de GGRS 0.13.0 (`network/messages.rs`, `network/protocol.rs`), sans y
/// toucher : les champs du message sont privés, mais il se sérialise, et c'est cette forme
/// (`bincode`) que l'UDP et Steam envoient déjà. Chaque message d'entrées et chaque accusé de
/// réception que GGRS envoie à un pair porte `ack_frame`, la dernière entrée de ce pair qu'il a
/// reçue et décodée (`last_recv_frame`), lue au moment de l'envoi. GGRS accuse réception à
/// chaque message d'entrées décodé, dans le même passage au réseau : le maximum envoyé à un pair
/// est donc, après chaque `poll` ou `advance`, la dernière entrée de ce pair qu'a GGRS, celle
/// que son image confirmée compare. La dernière image que l'expéditeur dit avoir envoyée ne
/// convient pas : GGRS jette un message qu'il ne sait pas décoder (référence de compression
/// absente) et attend son renvoi, cadencé par l'horloge réelle. Ce couplage à une forme privée
/// tient à la version figée de GGRS (ADR 0002) ; un test de `session` le vérifie contre l'image
/// confirmée de GGRS.
pub(crate) fn acked_frame(bytes: &[u8]) -> Option<Frame> {
    let kind = bytes.get(2..HEADER_BYTES)?;
    let body = bytes.get(HEADER_BYTES..)?;
    match u32::from_le_bytes(kind.try_into().ok()?) {
        INPUT_KIND => {
            // État de connexion de chaque joueur, demande de déconnexion, première image portée,
            // image accusée.
            type InputHead = (Vec<(bool, Frame)>, bool, Frame, Frame);
            let (_, _, _, ack_frame): InputHead = bincode::deserialize(body).ok()?;
            Some(ack_frame)
        }
        INPUT_ACK_KIND => bincode::deserialize(body).ok(),
        _ => None,
    }
}

/// The socket of a session, counting what passes through it, per slot.
pub(crate) struct Counted<S> {
    inner: S,
    /// `(slot, peer)` of every remote player.
    peers: Vec<(usize, PeerId)>,
    traffic: Rc<RefCell<Traffic>>,
}

impl<S> Counted<S> {
    pub(crate) fn new(inner: S, peers: &[(usize, PeerId)]) -> (Self, Rc<RefCell<Traffic>>) {
        let traffic = Rc::new(RefCell::new(Traffic::default()));
        let counted = Counted {
            inner,
            peers: peers.to_vec(),
            traffic: Rc::clone(&traffic),
        };
        (counted, traffic)
    }

    fn slot_of(&self, peer: PeerId) -> Option<usize> {
        self.peers
            .iter()
            .find(|&&(_, known)| known == peer)
            .map(|&(slot, _)| slot)
    }
}

/// Bytes of `message` once serialized as the transports send it (`bincode::serialize`).
fn size(message: &Message) -> u64 {
    bincode::serialized_size(message).unwrap_or(0)
}

impl<S: NonBlockingSocket<PeerId>> NonBlockingSocket<PeerId> for Counted<S> {
    fn send_to(&mut self, msg: &Message, addr: &PeerId) {
        if let Some(slot) = self.slot_of(*addr) {
            let bytes = bincode::serialize(msg).unwrap_or_default();
            let mut traffic = self.traffic.borrow_mut();
            let peer = &mut traffic.by_slot[slot];
            peer.sent += 1;
            peer.sent_bytes += u64::try_from(bytes.len()).unwrap_or(u64::MAX);
            if let Some(frame) = acked_frame(&bytes) {
                let acked = &mut traffic.acked_input_frame[slot];
                *acked = Some(acked.map_or(frame, |acked| acked.max(frame)));
            }
        }
        self.inner.send_to(msg, addr);
    }

    fn receive_all_messages(&mut self) -> Vec<(PeerId, Message)> {
        let messages = self.inner.receive_all_messages();
        let mut traffic = self.traffic.borrow_mut();
        for (from, message) in &messages {
            match self.slot_of(*from) {
                Some(slot) => {
                    let peer = &mut traffic.by_slot[slot];
                    peer.received += 1;
                    peer.received_bytes += size(message);
                }
                None => traffic.unknown_received += 1,
            }
        }
        messages
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Le relevé : un compteur par ligne, `nom valeur`, un ping jamais lu écrit `none`.
    #[test]
    fn the_text_log_has_one_counter_per_line() {
        let counters = SessionCounters {
            players: 3,
            local_slot: 1,
            new_steps: 600,
            replayed_steps: 40,
            rollbacks: 12,
            deepest_rollback: 7,
            blocked_calls: 9,
            longest_wait_calls: 4,
            longest_wait: Duration::from_millis(1_234),
            unknown_received: 0,
            peers: vec![
                PeerCounters {
                    slot: 0,
                    interruptions: 1,
                    last_ping_ms: Some(33),
                    max_ping_ms: Some(50),
                    sent: 10,
                    sent_bytes: 200,
                    received: 11,
                    received_bytes: 220,
                },
                PeerCounters {
                    slot: 2,
                    ..PeerCounters::default()
                },
            ],
        };
        let text = counters.to_string();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 10 + 2 * 7);
        for line in &lines {
            assert_eq!(line.split(' ').count(), 2, "{line:?}");
        }
        for expected in [
            "players 3",
            "local_slot 1",
            "new_steps 600",
            "deepest_rollback 7",
            "longest_wait_ms 1234",
            "peer0.interruptions 1",
            "peer0.last_ping_ms 33",
            "peer0.max_ping_ms 50",
            "peer0.received_bytes 220",
            "peer2.last_ping_ms none",
            "peer2.sent 0",
        ] {
            assert!(lines.contains(&expected), "{expected:?} in {text}");
        }
    }

    /// A socket that keeps what is sent and gives back a fixed list.
    struct Fixed {
        sent: Vec<(PeerId, Message)>,
        incoming: Vec<(PeerId, Message)>,
    }

    impl NonBlockingSocket<PeerId> for Fixed {
        fn send_to(&mut self, msg: &Message, addr: &PeerId) {
            self.sent.push((*addr, msg.clone()));
        }

        fn receive_all_messages(&mut self) -> Vec<(PeerId, Message)> {
            std::mem::take(&mut self.incoming)
        }
    }

    // L'enveloppe passe tout tel quel et compte par emplacement, en octets de `bincode` ; un
    // expéditeur inconnu est compté à part, et son message passe quand même (GGRS l'ignore).
    #[test]
    fn the_counting_socket_counts_by_slot_and_changes_nothing() {
        use crate::transport::wire::tests::{input_bytes, message};
        let input: Message = bincode::deserialize(&input_bytes(2, &[5, 6, 7])).unwrap();
        let input_size = bincode::serialize(&input).unwrap().len() as u64;
        let (a, b, stranger) = (PeerId(10), PeerId(20), PeerId(99));
        let fixed = Fixed {
            sent: Vec::new(),
            incoming: vec![(a, message(1)), (stranger, message(2)), (a, input)],
        };
        let (mut socket, traffic) = Counted::new(fixed, &[(2, a), (0, b)]);
        socket.send_to(&message(4), &b);
        socket.send_to(&message(5), &b);
        socket.send_to(&message(6), &a);
        let received = socket.receive_all_messages();
        assert_eq!(received.len(), 3);
        assert_eq!(received[1].0, stranger);
        assert_eq!(
            socket
                .inner
                .sent
                .iter()
                .map(|(to, _)| *to)
                .collect::<Vec<_>>(),
            vec![b, b, a]
        );
        let bytes = bincode::serialize(&message(0)).unwrap().len() as u64;
        assert_ne!(bytes, input_size);
        let traffic = traffic.borrow();
        assert_eq!(
            traffic.by_slot[0],
            PeerTraffic {
                sent: 2,
                sent_bytes: 2 * bytes,
                ..PeerTraffic::default()
            }
        );
        assert_eq!(
            traffic.by_slot[2],
            PeerTraffic {
                sent: 1,
                sent_bytes: bytes,
                received: 2,
                received_bytes: bytes + input_size,
            }
        );
        assert_eq!(traffic.by_slot[1], PeerTraffic::default());
        assert_eq!(traffic.unknown_received, 1);
    }

    /// `bincode` form of a GGRS input message with `statuses` connection statuses, acknowledging
    /// `ack_frame`, and no input.
    fn input_acking(statuses: usize, ack_frame: Frame) -> Vec<u8> {
        let mut out = vec![1, 0, 2, 0, 0, 0];
        out.extend_from_slice(&(statuses as u64).to_le_bytes());
        for slot in 0..statuses {
            out.push(0);
            out.extend_from_slice(&(slot as Frame * 10).to_le_bytes());
        }
        out.push(0); // disconnect_requested
        out.extend_from_slice(&7i32.to_le_bytes()); // start_frame
        out.extend_from_slice(&ack_frame.to_le_bytes());
        out.extend_from_slice(&0u64.to_le_bytes()); // bytes
        out
    }

    /// `bincode` form of a GGRS input acknowledgement of `ack_frame`.
    fn input_ack(ack_frame: Frame) -> Vec<u8> {
        let mut out = vec![1, 0, 3, 0, 0, 0];
        out.extend_from_slice(&ack_frame.to_le_bytes());
        out
    }

    // Tâche 7 de la spec 006 : la dernière entrée de chaque pair que GGRS a reçue se lit dans
    // l'accusé (`ack_frame`) des messages d'entrées et des accusés envoyés à ce pair ; le maximum
    // envoyé est gardé, les autres sortes de messages et les messages reçus n'y touchent pas.
    #[test]
    fn the_last_input_of_each_peer_is_read_in_what_ggrs_acknowledges_to_it() {
        use crate::transport::wire::tests::message;
        let parse = |bytes: &[u8]| -> Message { bincode::deserialize(bytes).unwrap() };
        for bytes in [input_acking(3, 41), input_ack(41)] {
            assert_eq!(bincode::serialize(&parse(&bytes)).unwrap(), bytes);
            assert_eq!(acked_frame(&bytes), Some(41));
            assert_eq!(acked_frame(&bytes[..HEADER_BYTES + 3]), None);
        }
        assert_eq!(acked_frame(&input_acking(8, -1)), Some(-1));
        assert_eq!(acked_frame(&bincode::serialize(&message(1)).unwrap()), None);

        let (one, two) = (PeerId(10), PeerId(20));
        let fixed = Fixed {
            sent: Vec::new(),
            incoming: vec![(one, parse(&input_ack(99))), (two, parse(&input_ack(99)))],
        };
        let (mut socket, traffic) = Counted::new(fixed, &[(1, one), (2, two)]);
        socket.send_to(&parse(&input_acking(3, 41)), &one);
        socket.send_to(&parse(&input_ack(39)), &one);
        socket.send_to(&message(3), &one);
        socket.send_to(&parse(&input_ack(12)), &PeerId(99));
        assert_eq!(socket.receive_all_messages().len(), 2);
        let traffic = traffic.borrow();
        assert_eq!(traffic.acked_input_frame[1], Some(41));
        assert_eq!(traffic.acked_input_frame[2], None);
        assert_eq!(traffic.acked_input_frame[0], None);
    }
}
