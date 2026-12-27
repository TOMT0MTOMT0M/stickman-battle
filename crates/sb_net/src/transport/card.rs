//! Carte de partie : ce que les machines d'un groupe ou d'un duel comparent pendant la poignée de
//! main (spec 006, tâche 20 ; spec 003, critère 58). Aucun Steam ici, tout se teste sans la feature
//! `steam`.
//!
//! La poignée de main de GGRS ne compare rien : deux machines qui jouent à deux jeux, ou avec
//! deux versions des règles, se synchronisent, puis se désynchronisent en jeu. Le socket d'un
//! groupe ou d'un duel reçoit donc une carte (`require_card`) : le jeu, la version des règles
//! (`sb_sim::SIM_VERSION`), le nombre de joueurs et la graine du match.
//!
//! - **Sur le fil** : la carte (`CARD_BYTES` octets) précède les seuls messages de la poignée
//!   de main (`SyncRequest`, `SyncReply`). Les messages en jeu ne changent pas d'un octet. Un
//!   socket sans carte (essais de transport) n'en écrit ni n'en lit aucune.
//! - **À la réception** : un message de poignée de main sans la même carte n'est jamais rendu à
//!   GGRS, qui ne peut donc pas synchroniser les deux machines. La différence est notée dans
//!   `MatchCheck`, que la session lit : elle s'arrête sur `NetError::OtherMatch`, avant le
//!   premier pas.
//! - **L'autre bout l'apprend aussi** : `FAREWELLS` cartes seules lui partent, une seule fois
//!   par pair (donc jamais de va-et-vient). Si elles se perdent toutes, il lui reste l'échéance
//!   de la poignée de main (`GROUP_SYNC_TIMEOUT`). Un duel n'a pas d'échéance : il reste en
//!   synchronisation, sans explication, jusqu'à ce que son adversaire relance.
//!
//! - **Un pair resté dans la partie d'avant** renvoie ses entrées jusqu'à 60 s à qui relance le
//!   jeu. GGRS les prendrait pour celles de la nouvelle partie, et paniquerait sur leur grand
//!   numéro d'image. Un message en jeu n'est donc rendu qu'une fois la poignée de main finie avec
//!   ce pair, et seulement s'il vient de la session (l'en-tête de GGRS) qui l'a finie.
//! - **La session qui finit la poignée de main** est celle de la réponse à notre dernière demande
//!   (`SYNC_ROUNDTRIPS` réponses comptées, chacune à un nombre que GGRS vient de tirer ici). C'est
//!   aussi celle que GGRS retient alors, pour toujours. Une vieille poignée de main porte la même
//!   carte mais aucun de ces nombres : qu'elle arrive avant la bonne, après, plusieurs fois ou en
//!   pleine partie, elle ne compte pas. GGRS ne suffit pas seul : avant la fin de sa poignée de
//!   main, il prend les entrées de n'importe quelle session.
//! - **Ce qui se perd** : les messages en jeu d'un pair entré en jeu un peu avant nous. Comme pour
//!   un paquet perdu, GGRS renvoie ses entrées tant qu'elles n'ont pas de réponse.
//!
//! La carte commence par `MAGIC`, qu'aucun message de GGRS ne peut porter (le numéro de variante
//! y serait hors limites) : une version du jeu d'avant la carte la jette comme illisible.
//! `PROTOCOL` en est le dernier octet : à augmenter quand le format des messages ou les réglages
//! d'un groupe ou d'un duel (`SessionSettings::group`, `SessionSettings::default`) changent sans
//! que `SIM_VERSION` change.
//!
//! La graine d'un groupe Steam est une empreinte des identifiants : elle sert à comparer, et
//! n'apparaît ni dans `MatchDifference`, ni dans un `Debug`.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use ggrs::{Message, NonBlockingSocket};

use super::wire::{decode, encode};
use crate::PeerId;
use crate::session::SYNC_ROUNDTRIPS;

const MAGIC: [u8; 7] = *b"SB-ROOM";

/// Version of what a group or a duel exchanges beside the rules: message format and session settings.
pub const PROTOCOL: u8 = 1;

/// Length of a card on the wire: magic, protocol, game, rules, players, seed.
const CARD_BYTES: usize = 7 + 1 + 1 + 4 + 1 + 8;

/// Copies of the bare card sent to a machine refused, so that it learns it too.
pub(crate) const FAREWELLS: usize = 3;

/// What every machine of a match must share before the first step.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct MatchCard {
    /// Identifier of the game, as in the header of a replay.
    pub game: u8,
    /// `sb_sim::SIM_VERSION` of the machine.
    pub sim_version: u32,
    pub players: u8,
    /// Seed of the match: over Steam, it stands for the list of players.
    pub seed: u64,
}

impl fmt::Debug for MatchCard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MatchCard")
            .field("game", &self.game)
            .field("sim_version", &self.sim_version)
            .field("players", &self.players)
            .finish_non_exhaustive()
    }
}

/// A socket that plays only with peers of its match: what a duel and a group give to a session.
pub trait CardSocket: NonBlockingSocket<PeerId> + 'static {
    /// Requires `card` of every peer. Give what it returns to `Session::watch_match`.
    fn require_card(&mut self, card: MatchCard) -> MatchCheck;
}

/// The first thing that differs between this machine and another, in the order to fix them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchDifference {
    /// Another version of the game. The versions of the rules when both are known and differ;
    /// `None`: the other one has no card (older build) or another protocol.
    Version(Option<(u32, u32)>),
    /// Another game: here, there.
    Game { here: u8, there: u8 },
    /// Another number of players: here, there.
    Players { here: u8, there: u8 },
    /// Everything but the seed is the same: another list of players.
    Seed,
}

impl MatchCard {
    fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&MAGIC);
        out.push(PROTOCOL);
        out.push(self.game);
        out.extend_from_slice(&self.sim_version.to_le_bytes());
        out.push(self.players);
        out.extend_from_slice(&self.seed.to_le_bytes());
    }

    /// The difference with `other`, or `None` for the same match.
    fn difference(&self, other: &MatchCard) -> Option<MatchDifference> {
        if self.sim_version != other.sim_version {
            Some(MatchDifference::Version(Some((
                self.sim_version,
                other.sim_version,
            ))))
        } else if self.game != other.game {
            Some(MatchDifference::Game {
                here: self.game,
                there: other.game,
            })
        } else if self.players != other.players {
            Some(MatchDifference::Players {
                here: self.players,
                there: other.players,
            })
        } else if self.seed != other.seed {
            Some(MatchDifference::Seed)
        } else {
            None
        }
    }
}

/// What a packet starts with.
enum Prefix<'a> {
    /// No card at all.
    None,
    /// A card of another protocol, whatever follows.
    OtherProtocol,
    /// A card of this protocol, and what follows it.
    Card(MatchCard, &'a [u8]),
    /// The magic of a card, then too few bytes.
    Cut,
}

fn read_prefix(packet: &[u8]) -> Prefix<'_> {
    let Some(rest) = packet.strip_prefix(&MAGIC) else {
        return Prefix::None;
    };
    match rest.first() {
        None => return Prefix::Cut,
        Some(&protocol) if protocol != PROTOCOL => return Prefix::OtherProtocol,
        Some(_) => {}
    }
    let Some((card, message)) = packet.split_first_chunk::<CARD_BYTES>() else {
        return Prefix::Cut;
    };
    let [
        ..,
        game,
        v0,
        v1,
        v2,
        v3,
        players,
        s0,
        s1,
        s2,
        s3,
        s4,
        s5,
        s6,
        s7,
    ] = *card;
    Prefix::Card(
        MatchCard {
            game,
            sim_version: u32::from_le_bytes([v0, v1, v2, v3]),
            players,
            seed: u64::from_le_bytes([s0, s1, s2, s3, s4, s5, s6, s7]),
        },
        message,
    )
}

/// `true` for the bytes of a `SyncRequest` or a `SyncReply` (variants 0 and 1, after the `u16`
/// header).
fn is_handshake(message: &[u8]) -> bool {
    matches!(message.get(2..6), Some([0 | 1, 0, 0, 0]))
}

/// The number a `SyncRequest` (`variant` 0) asks for, or a `SyncReply` (`variant` 1) gives back.
fn nonce_of(message: &[u8], variant: u8) -> Option<[u8; 4]> {
    match message.get(2..10)? {
        &[kind, 0, 0, 0, a, b, c, d] if kind == variant => Some([a, b, c, d]),
        _ => None,
    }
}

/// The number a GGRS session draws for itself, at the head of each of its messages.
fn session_of(message: &[u8]) -> Option<[u8; 2]> {
    message.first_chunk().copied()
}

/// What a packet of a known peer brings.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Incoming {
    Message(Message),
    Unreadable,
    /// The same card alone: nothing to do.
    SameMatch,
    /// Another match, already said to that peer, or an in-game message of a session that has not
    /// finished the handshake (left from a previous match, or too early): dropped.
    Refused,
    /// Another match, seen for the first time: send it `farewell` (`FAREWELLS` times).
    RefusedNow,
}

/// The machines seen in another match, shared between a socket and the session above it.
#[derive(Clone, Debug, Default)]
pub struct MatchCheck {
    others: Rc<RefCell<Vec<(PeerId, MatchDifference)>>>,
}

impl MatchCheck {
    /// The machines in another match, in the order seen, with the first difference read.
    pub fn others(&self) -> Vec<(PeerId, MatchDifference)> {
        self.others.borrow().clone()
    }

    /// Notes `peer`; `true` the first time.
    fn note(&self, peer: PeerId, difference: MatchDifference) -> bool {
        let mut others = self.others.borrow_mut();
        if others.iter().any(|&(known, _)| known == peer) {
            return false;
        }
        others.push((peer, difference));
        true
    }
}

/// The card of a socket: nothing is written or checked without one.
#[derive(Default)]
pub(crate) struct CardGate {
    card: Option<(MatchCard, MatchCheck)>,
    /// Numbers of our `SyncRequest`s without an answer yet, with the peer asked. As many as GGRS
    /// keeps: forgetting one would miss a reply that GGRS counts.
    asked: RefCell<Vec<(PeerId, [u8; 4])>>,
    handshakes: RefCell<Vec<(PeerId, Handshake)>>,
}

/// How far the handshake is with one peer, counted as GGRS counts it.
#[derive(Default)]
struct Handshake {
    replies: u32,
    /// The session that gave the last reply: the only one GGRS listens to from then on.
    session: Option<[u8; 2]>,
}

impl CardGate {
    pub(crate) fn require(&mut self, card: MatchCard) -> MatchCheck {
        let check = MatchCheck::default();
        self.card = Some((card, check.clone()));
        self.asked.borrow_mut().clear();
        self.handshakes.borrow_mut().clear();
        check
    }

    /// Counts `message`, a handshake message of `from` with the right card, if it answers one of
    /// our requests.
    fn count_reply(&self, from: PeerId, message: &[u8]) {
        let Some(nonce) = nonce_of(message, 1) else {
            return;
        };
        let mut asked = self.asked.borrow_mut();
        let Some(rank) = asked.iter().position(|&known| known == (from, nonce)) else {
            return;
        };
        asked.swap_remove(rank);
        let mut handshakes = self.handshakes.borrow_mut();
        let rank = handshakes
            .iter()
            .position(|&(peer, _)| peer == from)
            .unwrap_or_else(|| {
                handshakes.push((from, Handshake::default()));
                handshakes.len() - 1
            });
        let handshake = &mut handshakes[rank].1;
        if handshake.session.is_none() {
            handshake.replies += 1;
            if handshake.replies == SYNC_ROUNDTRIPS {
                handshake.session = session_of(message);
            }
        }
    }

    /// `true` if `session` is the one that finished the handshake with `from`.
    fn in_game(&self, from: PeerId, session: Option<[u8; 2]>) -> bool {
        session.is_some()
            && self
                .handshakes
                .borrow()
                .iter()
                .any(|(peer, handshake)| *peer == from && handshake.session == session)
    }

    /// `wire::encode` of a message for `to`, with the card before a handshake message.
    pub(crate) fn encode(&self, to: PeerId, message: &Message, out: &mut Vec<u8>) -> bool {
        if !encode(message, out) {
            return false;
        }
        if let Some((card, _)) = &self.card
            && is_handshake(out)
        {
            let nonce = nonce_of(out, 0).map(|nonce| (to, nonce));
            self.asked.borrow_mut().extend(nonce);
            let mut prefix = Vec::with_capacity(CARD_BYTES);
            card.write(&mut prefix);
            out.splice(..0, prefix);
        }
        true
    }

    /// The bare card, for a machine in another match. Empty without a card.
    pub(crate) fn farewell(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(CARD_BYTES);
        if let Some((card, _)) = &self.card {
            card.write(&mut out);
        }
        out
    }

    /// Reads a packet of the known peer `from`.
    pub(crate) fn read(&self, from: PeerId, packet: &[u8]) -> Incoming {
        let whole = |bytes: &[u8]| decode(bytes).map_or(Incoming::Unreadable, Incoming::Message);
        let Some((card, check)) = &self.card else {
            return whole(packet);
        };
        let refused = |difference| {
            if check.note(from, difference) {
                Incoming::RefusedNow
            } else {
                Incoming::Refused
            }
        };
        match read_prefix(packet) {
            Prefix::None => match whole(packet) {
                Incoming::Message(_) if is_handshake(packet) => {
                    refused(MatchDifference::Version(None))
                }
                Incoming::Message(_) if !self.in_game(from, session_of(packet)) => {
                    Incoming::Refused
                }
                other => other,
            },
            Prefix::OtherProtocol => refused(MatchDifference::Version(None)),
            Prefix::Cut => Incoming::Unreadable,
            Prefix::Card(theirs, rest) => match card.difference(&theirs) {
                Some(difference) => refused(difference),
                None if rest.is_empty() => Incoming::SameMatch,
                None if is_handshake(rest) => {
                    let read = whole(rest);
                    if matches!(read, Incoming::Message(_)) {
                        self.count_reply(from, rest);
                    }
                    read
                }
                None => Incoming::Unreadable,
            },
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::transport::wire::tests::{bad_packets, input_bytes, message};

    const B: PeerId = PeerId(0x0110_0001_0000_000b);

    pub(crate) const CARD: MatchCard = MatchCard {
        game: 2,
        sim_version: 9,
        players: 8,
        seed: 0x0123_4567_89ab_cdef,
    };

    /// The session number of `handshake`.
    const SESSION: u16 = 7;

    /// An `Input` message of the session `session`.
    pub(crate) fn input(session: u16) -> Message {
        let mut bytes = input_bytes(2, &[5, 6, 7]);
        bytes[..2].copy_from_slice(&session.to_le_bytes());
        bincode::deserialize(&bytes).expect("an Input message")
    }

    /// A `SyncRequest` (variant 0) or a `SyncReply` (variant 1).
    pub(crate) fn handshake(variant: u8) -> Message {
        bincode::deserialize(&[7, 0, variant, 0, 0, 0, 1, 2, 3, 4]).expect("a sync message")
    }

    /// The `SyncRequest` or the `SyncReply` of the session `session` with the number `nonce`.
    pub(crate) fn sync(session: u16, variant: u8, nonce: u32) -> Message {
        let mut bytes = session.to_le_bytes().to_vec();
        bytes.extend([variant, 0, 0, 0]);
        bytes.extend(nonce.to_le_bytes());
        bincode::deserialize(&bytes).expect("a sync message")
    }

    /// Asks for `nonce` and reads the answer of the session `session` of `from`.
    fn round_trip(gate: &CardGate, from: PeerId, session: u16, nonce: u32) {
        bytes(gate, &sync(99, 0, nonce));
        let reply = sync(session, 1, nonce);
        let packet = bytes(gate, &reply);
        assert_eq!(gate.read(from, &packet), Incoming::Message(reply));
    }

    fn gate(card: MatchCard) -> (CardGate, MatchCheck) {
        let mut gate = CardGate::default();
        let check = gate.require(card);
        (gate, check)
    }

    fn bytes(gate: &CardGate, message: &Message) -> Vec<u8> {
        let mut out = Vec::new();
        assert!(gate.encode(B, message, &mut out));
        out
    }

    // Sans carte : les octets sont ceux de `bincode`, rien n'est refusé.
    #[test]
    fn without_a_card_nothing_changes() {
        let gate = CardGate::default();
        for message in [message(5), handshake(0), handshake(1)] {
            let raw = bincode::serialize(&message).unwrap();
            assert_eq!(bytes(&gate, &message), raw);
            assert_eq!(gate.read(B, &raw), Incoming::Message(message));
        }
        assert!(gate.farewell().is_empty());
    }

    // Avec une carte : seuls les messages de la poignée de main grandissent, et se relisent.
    #[test]
    fn only_the_handshake_carries_the_card() {
        let (gate, check) = gate(CARD);
        for message in [handshake(0), handshake(1)] {
            let raw = bincode::serialize(&message).unwrap();
            let sent = bytes(&gate, &message);
            assert_eq!(sent.len(), raw.len() + CARD_BYTES);
            assert!(decode(&sent).is_none(), "an older build drops it");
            assert_eq!(gate.read(B, &sent), Incoming::Message(message));
        }
        for nonce in 0..SYNC_ROUNDTRIPS {
            round_trip(&gate, B, SESSION, nonce);
        }
        for message in [message(SESSION), input(SESSION)] {
            let raw = bincode::serialize(&message).unwrap();
            assert_eq!(bytes(&gate, &message), raw);
            assert_eq!(gate.read(B, &raw), Incoming::Message(message));
        }
        assert_eq!(gate.read(B, &gate.farewell()), Incoming::SameMatch);
        assert!(check.others().is_empty());
    }

    // Un pair encore dans la partie d'avant : ses messages en jeu n'arrivent pas à la session, ni
    // avant sa carte, ni après s'ils viennent de son ancienne session. Ce n'est pas un refus : il
    // peut relancer et jouer.
    #[test]
    fn a_message_left_from_a_previous_match_never_reaches_the_session() {
        let (gate, check) = gate(CARD);
        let raw = |message: &Message| bincode::serialize(message).unwrap();
        let (old, new) = (input(SESSION + 1), input(SESSION));
        assert_eq!(gate.read(B, &raw(&old)), Incoming::Refused);
        assert_eq!(gate.read(B, &raw(&new)), Incoming::Refused);
        // Une carte seule ne dit pas la session.
        assert_eq!(gate.read(B, &gate.farewell()), Incoming::SameMatch);
        assert_eq!(gate.read(B, &raw(&new)), Incoming::Refused);

        let hello = bytes(&gate, &handshake(0));
        assert_eq!(gate.read(B, &hello), Incoming::Message(handshake(0)));
        // Tant que la poignée de main n'est pas finie, GGRS prendrait les entrées de n'importe qui.
        for nonce in 0..SYNC_ROUNDTRIPS {
            assert_eq!(gate.read(B, &raw(&old)), Incoming::Refused);
            assert_eq!(gate.read(B, &raw(&new)), Incoming::Refused);
            round_trip(&gate, B, SESSION, nonce);
        }
        assert_eq!(gate.read(B, &raw(&old)), Incoming::Refused);
        assert_eq!(gate.read(B, &raw(&new)), Incoming::Message(new.clone()));
        // La carte d'un pair ne vaut pas pour un autre.
        let other = PeerId(B.0 + 1);
        assert_eq!(gate.read(other, &raw(&new)), Incoming::Refused);
        assert!(check.others().is_empty());
    }

    // Deux parties quittées de même carte : leurs poignées de main et leurs entrées arrivent à
    // n'importe quel moment, plusieurs fois. Aucune entrée d'avant ne passe, et celles de la
    // session en cours passent dès la fin de sa poignée de main, pour toujours.
    #[test]
    fn an_old_handshake_changes_nothing_whenever_it_comes() {
        let raw = |message: &Message| bincode::serialize(message).unwrap();
        for at in 0..=SYNC_ROUNDTRIPS + 2 {
            for copies in [1, 7] {
                let (gate, check) = gate(CARD);
                let stale = || {
                    for session in [SESSION + 1, SESSION + 2] {
                        for _ in 0..copies {
                            for variant in [0, 1] {
                                // Une réponse à une demande de la partie d'avant.
                                let old = sync(session, variant, 1000 + u32::from(session));
                                let packet = {
                                    let (there, _) = self::gate(CARD);
                                    bytes(&there, &old)
                                };
                                assert_eq!(gate.read(B, &packet), Incoming::Message(old));
                            }
                            assert_eq!(gate.read(B, &raw(&input(session))), Incoming::Refused);
                        }
                    }
                };
                for turn in 0..=SYNC_ROUNDTRIPS + 2 {
                    if turn == at {
                        stale();
                    }
                    if turn < SYNC_ROUNDTRIPS {
                        round_trip(&gate, B, SESSION, turn);
                    }
                    let expected = if turn + 1 < SYNC_ROUNDTRIPS {
                        Incoming::Refused
                    } else {
                        Incoming::Message(input(SESSION))
                    };
                    assert_eq!(gate.read(B, &raw(&input(SESSION))), expected);
                }
                assert!(check.others().is_empty());
            }
        }
    }

    // La réponse d'un pair à la demande faite à un autre ne compte pas : GGRS compte par pair.
    #[test]
    fn a_reply_to_another_peer_does_not_count() {
        let (gate, _) = gate(CARD);
        let other = PeerId(B.0 + 1);
        let playing = bincode::serialize(&input(SESSION)).unwrap();
        for nonce in 0..SYNC_ROUNDTRIPS {
            bytes(&gate, &sync(99, 0, nonce));
            let reply = bytes(&gate, &sync(SESSION, 1, nonce));
            gate.read(other, &reply);
            assert_eq!(gate.read(other, &playing), Incoming::Refused);
        }
        // Les demandes faites à `B` attendent toujours ses réponses à lui.
        for nonce in 0..SYNC_ROUNDTRIPS {
            let reply = bytes(&gate, &sync(SESSION, 1, nonce));
            gate.read(B, &reply);
        }
        assert_eq!(gate.read(B, &playing), Incoming::Message(input(SESSION)));
    }

    // Une réponse répétée par le réseau ne compte qu'une fois, comme chez GGRS.
    #[test]
    fn a_repeated_reply_counts_once() {
        let (gate, _) = gate(CARD);
        round_trip(&gate, B, SESSION, 0);
        let again = bytes(&gate, &sync(SESSION, 1, 0));
        let playing = bincode::serialize(&input(SESSION)).unwrap();
        for _ in 0..2 * SYNC_ROUNDTRIPS {
            gate.read(B, &again);
            assert_eq!(gate.read(B, &playing), Incoming::Refused);
        }
    }

    // Chaque différence est nommée, dans l'ordre version, jeu, nombre, liste ; le message n'est
    // jamais rendu, et l'adieu ne part qu'une fois.
    #[test]
    fn a_different_match_is_refused_once_and_named() {
        let cases = [
            (
                MatchCard {
                    sim_version: 8,
                    game: 0,
                    players: 3,
                    seed: 1,
                },
                MatchDifference::Version(Some((9, 8))),
            ),
            (
                MatchCard {
                    game: 0,
                    players: 3,
                    seed: 1,
                    ..CARD
                },
                MatchDifference::Game { here: 2, there: 0 },
            ),
            (
                MatchCard {
                    players: 3,
                    seed: 1,
                    ..CARD
                },
                MatchDifference::Players { here: 8, there: 3 },
            ),
            (MatchCard { seed: 1, ..CARD }, MatchDifference::Seed),
        ];
        for (theirs, difference) in cases {
            let (here, check) = gate(CARD);
            let (there, _) = gate(theirs);
            let request = bytes(&there, &handshake(0));
            assert_eq!(here.read(B, &request), Incoming::RefusedNow);
            assert_eq!(here.read(B, &request), Incoming::Refused);
            assert_eq!(check.others(), [(B, difference)]);
            // La carte seule suffit à le dire.
            let (here, check) = gate(CARD);
            assert_eq!(here.read(B, &there.farewell()), Incoming::RefusedNow);
            assert_eq!(check.others(), [(B, difference)]);
        }
    }

    // Une version d'avant la carte ou un autre protocole : une autre version.
    #[test]
    fn a_handshake_without_this_card_is_another_version() {
        let mut other = bytes(&gate(CARD).0, &handshake(0));
        other[MAGIC.len()] = PROTOCOL + 1;
        for packet in [
            bincode::serialize(&handshake(0)).unwrap(),
            bincode::serialize(&handshake(1)).unwrap(),
            other,
        ] {
            let (here, check) = gate(CARD);
            assert_eq!(here.read(B, &packet), Incoming::RefusedNow);
            assert_eq!(check.others(), [(B, MatchDifference::Version(None))]);
        }
    }

    // Octets hostiles ou coupés : illisibles, sans panique ni refus de la partie.
    #[test]
    fn a_corrupt_packet_never_refuses_the_match() {
        let (gate, check) = gate(CARD);
        let whole = bytes(&gate, &handshake(0));
        let mut packets = bad_packets();
        packets.extend(
            (1..whole.len())
                .filter(|&n| n != CARD_BYTES)
                .map(|n| whole[..n].to_vec()),
        );
        packets.push([gate.farewell(), bincode::serialize(&message(5)).unwrap()].concat());
        for packet in packets {
            assert_eq!(gate.read(B, &packet), Incoming::Unreadable, "{packet:?}");
        }
        assert!(check.others().is_empty());
    }

    // La graine vient des identifiants Steam : elle ne s'écrit nulle part.
    #[test]
    fn the_debug_form_hides_the_seed() {
        let text = format!("{CARD:?}");
        assert!(
            !text.contains("seed") && !text.contains(&CARD.seed.to_string()),
            "{text}"
        );
    }
}
