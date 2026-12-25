//! Compteurs d'une session (spec 006, critère 27 ; tâche 8) et leur relevé en texte, celui de la
//! soirée : un compteur par ligne, emplacements seulement, jamais d'identifiant Steam.
//!
//! Les messages et octets de chaque pair sont comptés sous GGRS, par une enveloppe du socket
//! donné à `Session::new` (`Counted`). Les octets sont ceux du message sérialisé par `bincode`,
//! la forme que l'UDP et Steam envoient (`transport::wire`) et que le maillage en mémoire compte.
//! Un seul fil (ADR 0010) : partage avec la session par `Rc<RefCell<_>>`.
//!
//! L'enveloppe passe tout tel quel, sauf deux choses, avant GGRS :
//!
//! - les mesures fausses d'un pair (spec 014) : elle ramène à la borne ou jette ce que décide le
//!   filtre (`filter::rule`), et le compte (`corrected`, `dropped`) ;
//! - ses messages d'entrées truqués (spec 013) : les garde-fous (`input_guard`) les réécrivent
//!   (`rewritten`) ou les refusent (`refused`).
//!
//! Elle est au-dessus de tous les transports (mémoire, UDP, Steam) : la règle vaut pour tous.
//!
//! La même enveloppe relève, pour chaque pair, la dernière de ses entrées dont GGRS accuse
//! réception (`acked_frame`) : c'est ce qui permet à la session de dire quel joueur un blocage
//! attend (spec 006, tâche 7).

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ggrs::{Frame, Message, NonBlockingSocket};
use sb_sim::MAX_PLAYERS;

use crate::PeerId;
use crate::filter::{Ruling, rule};
use crate::input_guard::InputGuard;
use crate::session::NetError;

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
    /// Messages the socket gave from this peer, and their bytes once serialized, those corrected
    /// or dropped included.
    pub received: u64,
    pub received_bytes: u64,
    /// Messages of this peer whose measure was out of bounds and brought back to the bound
    /// before GGRS read it (spec 014): a round trip over 2 s, a reply from the future, or a
    /// frame advantage over 20. Not a proof of cheating: an honest machine that freezes for a
    /// moment gives some, on its own counters and on those of the others, and so does a very bad
    /// link, a clock set during the game, or an honest player a cheater has misled.
    pub corrected: u64,
    /// Messages of this peer that GGRS never read (spec 014): checksums of a frame the peer
    /// cannot have confirmed, or so old that nothing is left to compare it with. An honest peer
    /// gives one only if a report takes more than 7 s to arrive.
    pub dropped: u64,
    /// Input messages and acknowledgements of this peer rewritten before GGRS read them (spec
    /// 013): a disconnection announced, which an honest peer could only send as its session ends,
    /// or the acknowledgement of a frame never sent to it, which none does.
    pub rewritten: u64,
    /// Input messages of this peer that GGRS never read (spec 013): unreadable, of another
    /// connection, out of sequence, or too far ahead, which also stops the session. 0 with an
    /// honest peer.
    pub refused: u64,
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
            writeln!(f, "peer{slot}.corrected {}", peer.corrected)?;
            writeln!(f, "peer{slot}.dropped {}", peer.dropped)?;
            writeln!(f, "peer{slot}.rewritten {}", peer.rewritten)?;
            writeln!(f, "peer{slot}.refused {}", peer.refused)?;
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
    pub corrected: u64,
    pub dropped: u64,
    pub rewritten: u64,
    pub refused: u64,
}

/// What `Counted` counted, by slot.
#[derive(Clone, Debug)]
pub(crate) struct Traffic {
    pub by_slot: [PeerTraffic; MAX_PLAYERS],
    pub unknown_received: u64,
    /// Last input of each peer that GGRS has received, as it acknowledges it to that peer: the
    /// highest `ack_frame` sent to it (see `acked_frame`). `None` before the first
    /// acknowledgement.
    pub acked_input_frame: [Option<Frame>; MAX_PLAYERS],
    /// First frame of the last input message sent to each peer: the checksums it announces are
    /// judged around it (`filter`). `None` before the first one.
    pub sent_input_start: [Option<Frame>; MAX_PLAYERS],
    /// The rules on the input messages of the peers, and what they know of GGRS.
    pub guard: InputGuard,
}

impl Traffic {
    /// Why the session must stop after a passage of GGRS through the network, if it must
    /// (`InputGuard::check`).
    pub(crate) fn check_inputs(&mut self) -> Option<NetError> {
        self.guard.check(&self.acked_input_frame)
    }
}

/// Bytes of the header of a GGRS message in `bincode`: its magic number (`u16`), then the index
/// of its kind (`u32`).
pub(crate) const HEADER_BYTES: usize = 6;

/// Indexes of the kinds `Input` and `InputAck` among the kinds of GGRS 0.13.0 messages
/// (`MessageBody`).
pub(crate) const INPUT_KIND: u32 = 2;
pub(crate) const INPUT_ACK_KIND: u32 = 3;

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
            let (_, _, _, ack_frame): InputHead = bincode::deserialize(body).ok()?;
            Some(ack_frame)
        }
        INPUT_ACK_KIND => bincode::deserialize(body).ok(),
        _ => None,
    }
}

/// Fields of an input message before its inputs: connection status of each player, disconnection
/// request, first frame carried (`start_frame`), frame acknowledged (`ack_frame`).
type InputHead = (Vec<(bool, Frame)>, bool, Frame, Frame);

/// The first frame whose input `message` carries, for an input message GGRS sends; `None` for any
/// other kind. Same reading, and same coupling to the pinned GGRS, as `acked_frame`.
fn input_start(bytes: &[u8]) -> Option<Frame> {
    if bytes.get(2..HEADER_BYTES)? != INPUT_KIND.to_le_bytes() {
        return None;
    }
    let (_, _, start_frame, _): InputHead =
        bincode::deserialize(bytes.get(HEADER_BYTES..)?).ok()?;
    Some(start_frame)
}

/// The socket of a session, counting what passes through it, per slot, and keeping the forged
/// measures (`filter`) and input messages (`input_guard`) of the peers away from GGRS.
pub(crate) struct Counted<S> {
    inner: S,
    /// `(slot, peer)` of every remote player.
    peers: Vec<(usize, PeerId)>,
    traffic: Rc<RefCell<Traffic>>,
}

impl<S> Counted<S> {
    pub(crate) fn new(
        inner: S,
        peers: &[(usize, PeerId)],
        guard: InputGuard,
    ) -> (Self, Rc<RefCell<Traffic>>) {
        let traffic = Rc::new(RefCell::new(Traffic {
            by_slot: Default::default(),
            unknown_received: 0,
            acked_input_frame: Default::default(),
            sent_input_start: Default::default(),
            guard,
        }));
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

/// The clock GGRS measures round trips with (`millis_since_epoch` of `network/protocol.rs`), not
/// the one of the session. 0 before 1970, where GGRS itself panics.
pub(crate) fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis())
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
            if let Some(start) = input_start(&bytes) {
                traffic.sent_input_start[slot] = Some(start);
            }
            traffic.guard.sent(slot, &bytes);
        }
        self.inner.send_to(msg, addr);
    }

    fn receive_all_messages(&mut self) -> Vec<(PeerId, Message)> {
        let mut messages = self.inner.receive_all_messages();
        if messages.is_empty() {
            return messages;
        }
        // Lue après la réception : une réponse honnête n'est jamais dans le futur.
        let now = now_ms();
        let mut traffic = self.traffic.borrow_mut();
        messages.retain_mut(|(from, message)| {
            let Some(slot) = self.slot_of(*from) else {
                traffic.unknown_received += 1;
                return true;
            };
            let bytes = bincode::serialize(message).unwrap_or_default();
            let traffic = &mut *traffic;
            let sent_start = traffic.sent_input_start[slot];
            let peer = &mut traffic.by_slot[slot];
            peer.received += 1;
            peer.received_bytes += u64::try_from(bytes.len()).unwrap_or(u64::MAX);
            // Une mesure n'est jamais un message d'entrées : une seule des deux règles agit.
            let measure = rule(&bytes, now, sent_start);
            let is_measure = measure != Ruling::Keep;
            let ruling = if is_measure {
                measure
            } else {
                traffic.guard.receive(slot, &bytes)
            };
            let corrected = match ruling {
                Ruling::Keep => return true,
                Ruling::Refuse => {
                    peer.refused += 1;
                    return false;
                }
                Ruling::Correct(corrected) => bincode::deserialize(&corrected).ok(),
                Ruling::Drop => None,
            };
            match corrected {
                Some(corrected) => {
                    *message = corrected;
                    if is_measure {
                        peer.corrected += 1;
                    } else {
                        peer.rewritten += 1;
                    }
                    true
                }
                None => {
                    peer.dropped += 1;
                    false
                }
            }
        });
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
                    corrected: 3,
                    dropped: 2,
                    rewritten: 5,
                    refused: 4,
                },
                PeerCounters {
                    slot: 2,
                    ..PeerCounters::default()
                },
            ],
        };
        let text = counters.to_string();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 10 + 2 * 11);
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
            "peer0.corrected 3",
            "peer0.dropped 2",
            "peer0.rewritten 5",
            "peer0.refused 4",
            "peer2.last_ping_ms none",
            "peer2.sent 0",
            "peer2.corrected 0",
            "peer2.dropped 0",
            "peer2.refused 0",
        ] {
            assert!(lines.contains(&expected), "{expected:?} in {text}");
        }
    }

    /// The guard of a session of 3 with the usual settings.
    fn guard() -> InputGuard {
        InputGuard::new(3, crate::INPUT_DELAY, crate::MAX_PREDICTION)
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

    // Sans message truqué, l'enveloppe passe tout tel quel et compte par emplacement, en octets de
    // `bincode` ; un expéditeur inconnu est compté à part, et son message passe quand même (GGRS
    // l'ignore).
    #[test]
    fn the_counting_socket_counts_by_slot_and_changes_nothing() {
        use crate::input_guard::tests::Inputs;
        use crate::transport::wire::tests::message;
        let input: Message = bincode::deserialize(&Inputs::default().bytes()).unwrap();
        let input_size = bincode::serialize(&input).unwrap().len() as u64;
        let (a, b, stranger) = (PeerId(10), PeerId(20), PeerId(99));
        let fixed = Fixed {
            sent: Vec::new(),
            incoming: vec![(a, message(1)), (stranger, message(2)), (a, input)],
        };
        let (mut socket, traffic) = Counted::new(fixed, &[(2, a), (0, b)], guard());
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
                ..PeerTraffic::default()
            }
        );
        assert_eq!(traffic.by_slot[1], PeerTraffic::default());
        assert_eq!(traffic.unknown_received, 1);
    }

    // Spec 014, critères 6 et 8 : les mesures fausses d'un pair sont ramenées ou jetées et
    // comptées à son emplacement, toujours comptées comme reçues ; les messages dans les bornes, de
    // chaque sorte, passent octet pour octet, et ceux d'un inconnu ne sont ni jugés ni comptés ici.
    #[test]
    fn forged_measures_of_a_peer_are_corrected_or_dropped_and_counted() {
        use crate::filter::tests::{checksum, reply, report};
        use crate::input_guard::tests::Inputs;
        use crate::transport::wire::tests::message;
        let parse = |bytes: &[u8]| -> Message { bincode::deserialize(bytes).unwrap() };
        let bytes = |message: &Message| bincode::serialize(message).unwrap();
        let sync = |kind: u8| parse(&[1, 0, kind, 0, 0, 0, 9, 9, 9, 9]);
        let (honest, cheater, stranger) = (PeerId(10), PeerId(20), PeerId(99));

        // Une réponse partie il y a 1 s : loin des deux bornes, même sur une machine lente.
        let now = now_ms();
        let kept = [
            sync(0),
            sync(1),
            parse(&Inputs::default().bytes()),
            parse(&input_ack(-1)),
            parse(&report(20, 0)),
            parse(&report(-20, u128::MAX)),
            parse(&reply(now - 1_000)),
            parse(&checksum(u128::MAX, 0)),
            parse(&checksum(1, 7 + 128)),
            message(1),
        ];
        let forged = [
            reply(0),
            reply(u128::MAX),
            report(i16::MAX, 7),
            checksum(1, i32::MIN),
            checksum(1, -1),
            checksum(1, 7 + 129),
        ];
        let from = |peer: PeerId, messages: &[Message]| -> Vec<(PeerId, Message)> {
            messages.iter().map(|m| (peer, m.clone())).collect()
        };
        let forged: Vec<Message> = forged.iter().map(|bytes| parse(bytes)).collect();
        let incoming = [
            from(honest, &kept),
            from(cheater, &forged),
            from(stranger, &forged),
        ]
        .concat();
        let fixed = Fixed {
            sent: Vec::new(),
            incoming,
        };
        let (mut socket, traffic) = Counted::new(fixed, &[(1, honest), (2, cheater)], guard());
        // Nos entrées à partir de l'image 7, à chacun : les sommes se jugent autour.
        let inputs = parse(&input_acking(3, -1));
        socket.send_to(&inputs, &honest);
        socket.send_to(&inputs, &cheater);
        let received = socket.receive_all_messages();
        let of = |peer: PeerId| -> Vec<Vec<u8>> {
            let mine = received.iter().filter(|(from, _)| *from == peer);
            mine.map(|(_, message)| bytes(message)).collect()
        };
        assert_eq!(of(honest), kept.iter().map(bytes).collect::<Vec<_>>());
        assert_eq!(of(stranger), forged.iter().map(bytes).collect::<Vec<_>>());

        let after = now_ms();
        let pongs = of(cheater);
        assert_eq!(pongs.len(), 3);
        let pong = |bytes: &[u8]| u128::from_le_bytes(bytes[HEADER_BYTES..].try_into().unwrap());
        assert!((now - 2_000..=after - 2_000).contains(&pong(&pongs[0])));
        assert!((now..=after).contains(&pong(&pongs[1])));
        assert_eq!(pongs[2], report(20, 7));

        let traffic = traffic.borrow();
        let size = |messages: &[Message]| messages.iter().map(|m| bytes(m).len() as u64).sum();
        assert_eq!(
            traffic.by_slot[1],
            PeerTraffic {
                sent: 1,
                sent_bytes: size(std::slice::from_ref(&inputs)),
                received: 10,
                received_bytes: size(&kept),
                ..PeerTraffic::default()
            }
        );
        assert_eq!(
            traffic.by_slot[2],
            PeerTraffic {
                sent: 1,
                sent_bytes: size(std::slice::from_ref(&inputs)),
                received: 6,
                received_bytes: size(&forged),
                corrected: 3,
                dropped: 3,
                ..PeerTraffic::default()
            }
        );
        assert_eq!(traffic.unknown_received, 6);
    }

    // Spec 013, tâche 3b : les messages d'entrées truqués d'un pair sont réécrits ou refusés, comptés
    // à son emplacement, toujours comptés comme reçus ; ceux d'un inconnu ne sont pas jugés.
    #[test]
    fn forged_inputs_of_a_peer_are_rewritten_or_refused_and_counted() {
        use crate::input_guard::tests::Inputs;
        let parse = |bytes: &[u8]| -> Message { bincode::deserialize(bytes).unwrap() };
        let (cheater, stranger) = (PeerId(10), PeerId(99));
        let real = Inputs::default();
        let far = Inputs {
            start: 50,
            ..real.clone()
        };
        let mut signalled = real.clone();
        signalled.statuses[0].0 = true;
        let acking = Inputs {
            ack: 900,
            ..real.clone()
        };
        let forged = [&far, &signalled, &acking].map(|inputs| parse(&inputs.bytes()));
        let incoming = [cheater, stranger]
            .iter()
            .flat_map(|&from| forged.iter().map(move |message| (from, message.clone())))
            .chain([(cheater, parse(&input_ack(900)))])
            .collect();
        let fixed = Fixed {
            sent: Vec::new(),
            incoming,
        };
        let (mut socket, traffic) = Counted::new(fixed, &[(1, cheater)], guard());
        let of = |received: &[(PeerId, Message)], peer: PeerId| -> Vec<Message> {
            let from_peer = received.iter().filter(|(from, _)| *from == peer);
            from_peer.map(|(_, message)| message.clone()).collect()
        };
        let received = socket.receive_all_messages();
        let real = parse(&real.bytes());
        let kept = [real.clone(), real, parse(&input_ack(-1))];
        assert_eq!(of(&received, cheater), kept);
        assert_eq!(of(&received, stranger), forged);
        let peer = traffic.borrow().by_slot[1];
        assert_eq!((peer.received, peer.rewritten, peer.refused), (4, 3, 1));
        assert_eq!((peer.corrected, peer.dropped), (0, 0));
    }

    // Spec 014, critère 4 : une rafale de sommes d'images lointaines, en ordre décroissant, que GGRS
    // garderait toutes. Rien de ce que rend l'enveloppe, donc de ce que lit GGRS, n'en vient, avant
    // comme après nos premières entrées ; nos entrées à un autre pair n'y changent rien.
    #[test]
    fn a_burst_of_far_checksums_never_reaches_ggrs() {
        use crate::filter::tests::checksum;
        let parse = |bytes: &[u8]| -> Message { bincode::deserialize(bytes).unwrap() };
        let (cheater, other) = (PeerId(10), PeerId(20));
        let burst = || -> Vec<(PeerId, Message)> {
            let far = (0..64).map(|i| parse(&checksum(0, i32::MAX - i)));
            far.map(|message| (cheater, message)).collect()
        };
        let fixed = Fixed {
            sent: Vec::new(),
            incoming: burst(),
        };
        let (mut socket, traffic) = Counted::new(fixed, &[(1, cheater), (2, other)], guard());
        let start = |traffic: &Rc<RefCell<Traffic>>| traffic.borrow().sent_input_start;
        socket.send_to(&parse(&input_acking(3, 41)), &other);
        socket.send_to(&parse(&input_ack(41)), &cheater);
        assert_eq!(start(&traffic)[..3], [None, None, Some(7)]);
        assert_eq!(socket.receive_all_messages(), vec![]);
        socket.send_to(&parse(&input_acking(3, 41)), &cheater);
        assert_eq!(start(&traffic)[..3], [None, Some(7), Some(7)]);
        socket.inner.incoming = burst();
        assert_eq!(socket.receive_all_messages(), vec![]);
        let peer = traffic.borrow().by_slot[1];
        assert_eq!((peer.received, peer.dropped), (128, 128));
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

    // Les champs `start_frame` et `ack_frame` contre des messages d'entrées que deux sessions
    // s'envoient, lus par leur forme `Debug`. Seuls ceux dont les deux diffèrent prouvent quelque
    // chose : avec un lien retardé, presque tous.
    #[test]
    fn the_input_start_and_ack_are_those_of_messages_made_by_ggrs() {
        use crate::filter::tests::Recorded;
        use crate::transport::memory::{LinkSettings, MemoryLink};
        use crate::{Session, SessionSettings};
        use sb_sim::{ArenaId, Sandbox, StepInput};

        let field = |text: &str, name: &str| -> Frame {
            let after = text.split_once(name).expect("the field").1;
            let digits = after.split([',', ' ']).next().unwrap();
            digits.parse().expect("a frame")
        };
        let ids = [PeerId(10), PeerId(20)];
        let slow = LinkSettings {
            delay_tours: 3,
            ..LinkSettings::default()
        };
        let (link, a, b) = MemoryLink::new(ids, slow, 1);
        let sent = Rc::new(RefCell::new(Vec::new()));
        let mut sessions: Vec<Session<Sandbox>> = [a, b]
            .into_iter()
            .enumerate()
            .map(|(slot, inner)| {
                let other = 1 - slot;
                let socket = Recorded {
                    inner,
                    sent: Rc::clone(&sent),
                };
                Session::new(
                    Sandbox::new(2, 1, ArenaId::TestArena),
                    2,
                    slot,
                    &[(other, ids[other])],
                    socket,
                    SessionSettings::default(),
                )
                .unwrap()
            })
            .collect();
        let start = std::time::Instant::now();
        let mut differing = 0;
        while differing < 100 {
            assert!(start.elapsed() < Duration::from_secs(60), "{differing}");
            for session in &mut sessions {
                session.advance(StepInput::default()).unwrap();
                session.take_confirmed();
            }
            link.next_tour();
            std::thread::sleep(Duration::from_millis(5));
            for message in sent.borrow_mut().drain(..) {
                let bytes = bincode::serialize(&message).unwrap();
                let text = format!("{message:?}");
                if !text.contains("Input(Input {") {
                    assert_eq!(input_start(&bytes), None, "{text}");
                    continue;
                }
                let start_frame = field(&text, "start_frame: ");
                let ack_frame = field(&text, "ack_frame: ");
                assert_eq!(input_start(&bytes), Some(start_frame), "{text}");
                assert_eq!(acked_frame(&bytes), Some(ack_frame), "{text}");
                differing += u32::from(start_frame != ack_frame);
            }
        }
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
        let (mut socket, traffic) = Counted::new(fixed, &[(1, one), (2, two)], guard());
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
