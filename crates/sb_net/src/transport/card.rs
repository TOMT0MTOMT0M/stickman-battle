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
//!   numéro d'image. Un message en jeu n'est donc rendu que s'il vient de la session (l'en-tête
//!   de GGRS) dont la dernière poignée de main portait la bonne carte. Rien de légitime ne se
//!   perd : un pair n'entre en jeu qu'après nos réponses à ses demandes, donc après sa carte.
//!
//! La carte commence par `MAGIC`, qu'aucun message de GGRS ne peut porter (le numéro de variante
//! y serait hors limites) : une version du jeu d'avant la carte la jette comme illisible.
//! `PROTOCOL` en est le dernier octet : à augmenter quand change, sans que `SIM_VERSION` change, ce
//! que les machines doivent toutes savoir faire en plus des règles : le format des messages, les
//! réglages d'un groupe ou d'un duel (`SessionSettings::group`, `SessionSettings::default`), et la
//! revanche, dont les votes passent par les entrées après la fin (spec 008, critère 31 bis). Les
//! replays et les records ne le portent pas : ils restent lisibles.
//!
//! - 1 : jusqu'à la 0.1.3, sans revanche. Ce jeu ne vote jamais, et ne lit pas un vote.
//! - 2 : la revanche.
//!
//! La graine d'un groupe Steam est une empreinte des identifiants : elle sert à comparer, et
//! n'apparaît ni dans `MatchDifference`, ni dans un `Debug`.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use ggrs::{Message, NonBlockingSocket};

use super::wire::{decode, encode};
use crate::PeerId;

const MAGIC: [u8; 7] = *b"SB-ROOM";

/// Version of what a group or a duel exchanges beside the rules: message format, session settings,
/// and the votes of a rematch.
pub const PROTOCOL: u8 = 2;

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
    /// Another match, already said to that peer, or a message left from a previous one: dropped.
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
    /// The session of each peer whose last handshake had the right card.
    sessions: RefCell<Vec<(PeerId, [u8; 2])>>,
}

impl CardGate {
    pub(crate) fn require(&mut self, card: MatchCard) -> MatchCheck {
        let check = MatchCheck::default();
        self.card = Some((card, check.clone()));
        self.sessions.borrow_mut().clear();
        check
    }

    /// Notes the session of `from`, which has just shown the right card.
    fn greet(&self, from: PeerId, session: Option<[u8; 2]>) {
        let Some(session) = session else { return };
        let mut sessions = self.sessions.borrow_mut();
        match sessions.iter_mut().find(|(peer, _)| *peer == from) {
            Some((_, known)) => *known = session,
            None => sessions.push((from, session)),
        }
    }

    fn greeted(&self, from: PeerId, session: Option<[u8; 2]>) -> bool {
        self.sessions
            .borrow()
            .iter()
            .any(|&(peer, known)| peer == from && Some(known) == session)
    }

    /// `wire::encode`, with the card before a handshake message.
    pub(crate) fn encode(&self, message: &Message, out: &mut Vec<u8>) -> bool {
        if !encode(message, out) {
            return false;
        }
        if let Some((card, _)) = &self.card
            && is_handshake(out)
        {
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
                Incoming::Message(_) if !self.greeted(from, session_of(packet)) => {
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
                        self.greet(from, session_of(rest));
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
    fn input(session: u16) -> Message {
        let mut bytes = input_bytes(2, &[5, 6, 7]);
        bytes[..2].copy_from_slice(&session.to_le_bytes());
        bincode::deserialize(&bytes).expect("an Input message")
    }

    /// A `SyncRequest` (variant 0) or a `SyncReply` (variant 1).
    pub(crate) fn handshake(variant: u8) -> Message {
        bincode::deserialize(&[7, 0, variant, 0, 0, 0, 1, 2, 3, 4]).expect("a sync message")
    }

    fn gate(card: MatchCard) -> (CardGate, MatchCheck) {
        let mut gate = CardGate::default();
        let check = gate.require(card);
        (gate, check)
    }

    fn bytes(gate: &CardGate, message: &Message) -> Vec<u8> {
        let mut out = Vec::new();
        assert!(gate.encode(message, &mut out));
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
        assert_eq!(gate.read(B, &raw(&old)), Incoming::Refused);
        assert_eq!(gate.read(B, &raw(&new)), Incoming::Message(new.clone()));
        // La carte d'un pair ne vaut pas pour un autre.
        let other = PeerId(B.0 + 1);
        assert_eq!(gate.read(other, &raw(&new)), Incoming::Refused);
        assert!(check.others().is_empty());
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
