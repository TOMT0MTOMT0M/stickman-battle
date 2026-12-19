//! Compteurs d'une session (spec 006, critère 27 ; tâche 8) et leur relevé en texte, celui de la
//! soirée : un compteur par ligne, emplacements seulement, jamais d'identifiant Steam.
//!
//! Les messages et octets de chaque pair sont comptés sous GGRS, par une enveloppe du socket
//! donné à `Session::new` (`Counted`) : elle ne fait que compter ce qui passe, sans rien changer
//! ni retenir. Les octets sont ceux du message sérialisé par `bincode`, la forme que l'UDP et
//! Steam envoient (`transport::wire`) et que le maillage en mémoire compte. Un seul fil (ADR
//! 0010) : partage avec la session par `Rc<RefCell<_>>`.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
use std::time::Duration;

use ggrs::{Message, NonBlockingSocket};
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
            let mut traffic = self.traffic.borrow_mut();
            let peer = &mut traffic.by_slot[slot];
            peer.sent += 1;
            peer.sent_bytes += size(msg);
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
}
