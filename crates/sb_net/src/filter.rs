//! Filtre des messages de mesure reçus d'un pair, avant GGRS (spec 014, règles 1 à 3) : une
//! mesure fausse ne doit ni arrêter ni figer la partie. Fonctions pures, l'heure est un argument ;
//! l'enveloppe du socket (`counters::Counted`) les appelle sur chaque message d'un pair et compte
//! ce qu'elles décident.
//!
//! Lu dans le code de GGRS 0.13.0 (`network/messages.rs`, `network/protocol.rs`) :
//!
//! - `on_quality_reply` prend pour aller-retour l'heure courante moins `pong`, sans borne ;
//!   `update_local_frame_advantage` le multiplie par 60 dans un `i32`, et panique au-delà de
//!   19,9 h (`overflow-checks`, ADR 0002) ;
//! - `on_quality_report` garde l'avance annoncée telle quelle, et le conseil d'attente en suit la
//!   moyenne : une seule avance de 32 767 fige la partie ;
//! - `on_checksum_report` soustrait 310 à l'image annoncée dès que 32 sommes sont en attente, et
//!   panique pour l'image `i32::MIN`.
//!
//! Les champs d'un message sont privés : comme `counters::acked_frame`, le filtre lit sa forme
//! `bincode`, celle que l'UDP et Steam envoient. Ce couplage tient à la version figée de GGRS ; un
//! test vérifie les numéros et les champs contre des messages produits par GGRS.

use crate::counters::HEADER_BYTES;

/// Numbers of the kinds `QualityReport`, `QualityReply` and `ChecksumReport` among the kinds of
/// GGRS 0.13.0 messages (`MessageBody`).
const QUALITY_REPORT_KIND: u32 = 4;
const QUALITY_REPLY_KIND: u32 = 5;
const CHECKSUM_REPORT_KIND: u32 = 6;

/// Longest round trip believed, in milliseconds. A game at such a round trip is blocked anyway
/// (prediction window of 8 frames, input delay of 2).
const MAX_ROUND_TRIP_MS: u128 = 2_000;

/// Largest frame advantage believed, either way, in frames. An honest one is about half the
/// round trip in frames, plus or minus 10: 19 at 300 ms.
const MAX_FRAME_ADVANTAGE: i16 = 20;

/// What becomes of a message received from a peer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Ruling {
    /// Handed to GGRS as it came.
    Keep,
    /// Its measure is out of bounds: these bytes, with the measure brought back to the bound,
    /// replace the message.
    Correct(Vec<u8>),
    /// Never handed to GGRS.
    Drop,
}

/// Rules on a message of a peer, given in its `bincode` form. `now_ms` is the clock GGRS reads
/// (`SystemTime`, milliseconds since 1970) when the message was received.
pub(crate) fn rule(bytes: &[u8], now_ms: u128) -> Ruling {
    match kind(bytes) {
        Some(QUALITY_REPLY_KIND) => bring_back(bytes, u128::from_le_bytes, |pong| {
            pong.clamp(now_ms.saturating_sub(MAX_ROUND_TRIP_MS), now_ms)
                .to_le_bytes()
        }),
        // L'avance est le premier champ ; `ping`, qui suit, ne change pas.
        Some(QUALITY_REPORT_KIND) => bring_back(bytes, i16::from_le_bytes, |advantage| {
            advantage
                .clamp(-MAX_FRAME_ADVANTAGE, MAX_FRAME_ADVANTAGE)
                .to_le_bytes()
        }),
        // La somme (`u128`), puis l'image.
        Some(CHECKSUM_REPORT_KIND) => match field(bytes, HEADER_BYTES + size_of::<u128>()) {
            Some(frame) if i32::from_le_bytes(frame) < 0 => Ruling::Drop,
            _ => Ruling::Keep,
        },
        _ => Ruling::Keep,
    }
}

/// The number of the kind of a message, after its magic number.
fn kind(bytes: &[u8]) -> Option<u32> {
    field(bytes, size_of::<u16>()).map(u32::from_le_bytes)
}

/// The `N` bytes at `at`, if the message is that long.
fn field<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
    bytes.get(at..at + N)?.try_into().ok()
}

/// Rules on the first field of the body: kept when `clamp` leaves its bytes as they are.
fn bring_back<T, const N: usize>(
    bytes: &[u8],
    read: impl Fn([u8; N]) -> T,
    clamp: impl Fn(T) -> [u8; N],
) -> Ruling {
    let Some(came) = field(bytes, HEADER_BYTES) else {
        return Ruling::Keep;
    };
    let believed = clamp(read(came));
    if believed == came {
        return Ruling::Keep;
    }
    let mut corrected = bytes.to_vec();
    corrected[HEADER_BYTES..HEADER_BYTES + N].copy_from_slice(&believed);
    Ruling::Correct(corrected)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use ggrs::{Message, NonBlockingSocket};
    use sb_sim::{ArenaId, Sandbox, StepInput};

    use super::*;
    use crate::transport::memory::{LinkSettings, MemoryLink, MemorySocket};
    use crate::{PeerId, Session, SessionSettings};

    /// 25 December 2026, in milliseconds since 1970.
    pub(crate) const NOW: u128 = 1_798_156_800_000;

    fn bytes(kind: u32, body: &[&[u8]]) -> Vec<u8> {
        let mut out = vec![0x34, 0x12];
        out.extend_from_slice(&kind.to_le_bytes());
        out.extend(body.iter().copied().flatten());
        out
    }

    pub(crate) fn reply(pong: u128) -> Vec<u8> {
        bytes(5, &[&pong.to_le_bytes()])
    }

    pub(crate) fn report(advantage: i16, ping: u128) -> Vec<u8> {
        bytes(4, &[&advantage.to_le_bytes(), &ping.to_le_bytes()])
    }

    pub(crate) fn checksum(checksum: u128, frame: i32) -> Vec<u8> {
        bytes(6, &[&checksum.to_le_bytes(), &frame.to_le_bytes()])
    }

    fn message(bytes: &[u8]) -> Message {
        bincode::deserialize(bytes).expect("a GGRS message")
    }

    // Critère 5, réponse au ping : de maintenant − 2 s à maintenant, bornes comprises.
    #[test]
    fn a_reply_is_brought_back_between_two_seconds_ago_and_now() {
        for pong in [NOW, NOW - 1, NOW - 1_000, NOW - 1_999, NOW - 2_000] {
            assert_eq!(rule(&reply(pong), NOW), Ruling::Keep, "{pong}");
        }
        for (pong, believed) in [
            (NOW + 1, NOW),
            (NOW + 600_000, NOW),
            (u128::MAX, NOW),
            (NOW - 2_001, NOW - 2_000),
            (NOW - 71_582_790, NOW - 2_000),
            (0, NOW - 2_000),
        ] {
            let ruling = rule(&reply(pong), NOW);
            assert_eq!(ruling, Ruling::Correct(reply(believed)), "{pong}");
        }
        // Une horloge à moins de 2 s de 1970 : pas de débordement.
        assert_eq!(rule(&reply(0), 1_000), Ruling::Keep);
        assert_eq!(rule(&reply(1_001), 1_000), Ruling::Correct(reply(1_000)));
    }

    // Critère 5, avance ; le `ping` du rapport ne change pas, quelle que soit sa valeur.
    #[test]
    fn an_advantage_is_brought_back_between_minus_20_and_20() {
        for ping in [0, NOW, u128::MAX] {
            for advantage in -20..=20 {
                let ruling = rule(&report(advantage, ping), NOW);
                assert_eq!(ruling, Ruling::Keep, "{advantage}");
            }
            for (advantage, believed) in [(21, 20), (-21, -20), (i16::MAX, 20), (i16::MIN, -20)] {
                let ruling = rule(&report(advantage, ping), NOW);
                let expected = Ruling::Correct(report(believed, ping));
                assert_eq!(ruling, expected, "{advantage}");
            }
        }
    }

    // Critère 5, somme de contrôle.
    #[test]
    fn a_checksum_of_a_negative_frame_is_dropped() {
        for sum in [0, u128::MAX] {
            for frame in [0, 1, 310, i32::MAX] {
                assert_eq!(rule(&checksum(sum, frame), NOW), Ruling::Keep, "{frame}");
            }
            for frame in [-1, -310, i32::MIN] {
                assert_eq!(rule(&checksum(sum, frame), NOW), Ruling::Drop, "{frame}");
            }
        }
    }

    // Critère 6 : les autres sortes de messages passent, même avec des octets qui seraient hors
    // bornes dans une mesure ; un message corrigé reste un message de GGRS, `magic` compris.
    #[test]
    fn other_messages_are_kept_and_a_corrected_one_reads_back() {
        for kind in [0, 1, 2, 3, 7, 8, u32::MAX] {
            let other = bytes(kind, &[&[0xff; 40]]);
            assert_eq!(rule(&other, NOW), Ruling::Keep, "kind {kind}");
        }
        for (came, believed) in [
            (reply(0), reply(NOW - 2_000)),
            (report(i16::MAX, NOW), report(20, NOW)),
        ] {
            let Ruling::Correct(corrected) = rule(&came, NOW) else {
                panic!("not corrected");
            };
            assert_eq!(message(&corrected), message(&believed));
        }
    }

    // Un message trop court ne vient jamais de `bincode::serialize` ; il ne fait pas paniquer.
    #[test]
    fn a_short_message_is_kept() {
        for whole in [reply(0), report(i16::MAX, 0), checksum(0, i32::MIN)] {
            for len in [0, 1, 5, HEADER_BYTES, HEADER_BYTES + 1] {
                assert_eq!(rule(&whole[..len], NOW), Ruling::Keep, "{len} bytes");
            }
        }
    }

    /// The end of a memory link, noting what GGRS sends.
    struct Recorded {
        inner: MemorySocket,
        sent: Rc<RefCell<Vec<Message>>>,
    }

    impl NonBlockingSocket<PeerId> for Recorded {
        fn send_to(&mut self, msg: &Message, addr: &PeerId) {
            self.sent.borrow_mut().push(msg.clone());
            self.inner.send_to(msg, addr);
        }

        fn receive_all_messages(&mut self) -> Vec<(PeerId, Message)> {
            self.inner.receive_all_messages()
        }
    }

    // Les numéros des trois sortes et la place de leurs champs, contre des messages que deux
    // sessions s'envoient, lus par leur forme `Debug`. Un rapport de qualité part 200 ms après le
    // début du jeu : le test joue jusqu'à voir les trois sortes.
    #[test]
    fn the_kinds_and_fields_are_those_of_messages_made_by_ggrs() {
        let ids = [PeerId(10), PeerId(20)];
        let (link, a, b) = MemoryLink::new(ids, LinkSettings::default(), 1);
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
        let start = Instant::now();
        let mut seen = [0; 3];
        while seen.contains(&0) {
            assert!(start.elapsed() < Duration::from_secs(60), "seen {seen:?}");
            for session in &mut sessions {
                session.advance(StepInput::default()).unwrap();
                session.take_confirmed();
            }
            link.next_tour();
            std::thread::sleep(Duration::from_millis(5));
            for message in sent.borrow_mut().drain(..) {
                let bytes = bincode::serialize(&message).unwrap();
                let text = format!("{message:?}");
                let body = |at: usize| HEADER_BYTES + at;
                let (expected, index) = match kind(&bytes).unwrap() {
                    QUALITY_REPORT_KIND => {
                        let advantage = i16::from_le_bytes(field(&bytes, body(0)).unwrap());
                        let ping = u128::from_le_bytes(field(&bytes, body(2)).unwrap());
                        let fields = format!("frame_advantage: {advantage}, ping: {ping}");
                        (format!("QualityReport(QualityReport {{ {fields} }})"), 0)
                    }
                    QUALITY_REPLY_KIND => {
                        let pong = u128::from_le_bytes(field(&bytes, body(0)).unwrap());
                        (format!("QualityReply(QualityReply {{ pong: {pong} }})"), 1)
                    }
                    CHECKSUM_REPORT_KIND => {
                        let sum = u128::from_le_bytes(field(&bytes, body(0)).unwrap());
                        let frame = i32::from_le_bytes(field(&bytes, body(16)).unwrap());
                        let fields = format!("checksum: {sum}, frame: {frame}");
                        (format!("ChecksumReport(ChecksumReport {{ {fields} }})"), 2)
                    }
                    _ => {
                        for name in ["Quality", "Checksum"] {
                            assert!(!text.contains(name), "{text}");
                        }
                        continue;
                    }
                };
                assert!(text.contains(&expected), "{expected} in {text}");
                seen[index] += 1;
            }
        }
    }
}
