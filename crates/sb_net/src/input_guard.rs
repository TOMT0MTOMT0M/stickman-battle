//! Garde-fous des messages d'entrées reçus d'un pair, avant GGRS (spec 013, tâche 3b, première
//! moitié ; règle A et choix 2, « Signalements de déconnexion »). Un message truqué ne doit ni faire
//! paniquer GGRS, ni sortir un joueur de la partie. Logique pure, sans réseau ni horloge :
//! l'enveloppe du socket (`counters::Counted`) montre à `InputGuard` tout ce qui passe et compte ce
//! qu'il décide ; la session lui dit où en est GGRS (`advanced`) et lit son arrêt (`check`).
//!
//! **Miroir.** Pour chaque pair, le garde-fou suit ce que GGRS 0.13.0 a décodé (lu dans
//! `network/protocol.rs`, `on_input`) : la dernière image, et les entrées contre lesquelles GGRS sait
//! encore décoder, celles des `2 * max_prediction` images avant la dernière. Le premier message se
//! décode contre l'entrée vide ; les suivants, contre l'image `start_frame - 1`. Le miroir est
//! vérifié après chaque passage au réseau contre l'accusé que GGRS envoie : un écart arrête la
//! session (`NetError::InputsMisread`).
//!
//! **Refusé** (jamais donné à GGRS, compté `refused`) :
//!
//! - ce que `ggrs_wire` ne lit pas ;
//! - un autre `magic` que celui de la connexion, ou un autre nombre d'états que de joueurs : GGRS
//!   ignore ces messages. Il retient le `magic` de la réponse qui finit la poignée de main, et prend
//!   tout avant : un pair relancé pendant la poignée de main n'est donc pas refusé ;
//! - un premier message qui ne commence pas au délai d'entrée. Au-delà, GGRS comble le trou d'entrées
//!   vides, et sa file déborde après l'image 127 ; en deçà, il attend une suite qui ne vient pas ;
//! - ensuite, un message qui commence avant le délai d'entrée, ou au-delà de l'image qui suit la
//!   dernière reçue. Un pair honnête repart toujours de notre dernier accusé ;
//! - un message qui porterait la file de GGRS trop loin (`QUEUE_LIMIT`) : la session s'arrête
//!   (`NetError::InputsTooFarAhead`), et plus aucun message d'entrées ne passe.
//!
//! **Passé tel quel, sans rien changer au miroir** : le renvoi dont GGRS n'a pas, ou plus, la
//! référence. Un pair honnête en envoie tant que notre accusé n'est pas arrivé. GGRS en lit l'accusé
//! et ignore les entrées : les compter comme reçues mettrait le miroir en avance.
//!
//! **Réécrit** (compté `rewritten`) : un accusé au-delà de notre dernière image envoyée est ramené à
//! elle, et les signalements de déconnexion (`disconnected`, `disconnect_requested`) sont effacés.
//! GGRS déconnecterait le joueur signalé à la plus ancienne image annoncée, et recharge alors une
//! image hors de sa fenêtre : panique. Chaque machine constate un départ elle-même, par le silence
//! ou le blocage.

use std::collections::{BTreeSet, VecDeque};

use ggrs::{Frame, NULL_FRAME};
use sb_sim::MAX_PLAYERS;

use crate::counters::{HEADER_BYTES, INPUT_ACK_KIND, INPUT_KIND};
use crate::filter::{Ruling, field, kind};
use crate::input::NetInput;
use crate::session::{NetError, SYNC_ROUNDTRIPS};
use crate::transport::ggrs_wire::{DecodedInputs, InputMessage};

/// Most frames the inputs of a peer may go past the first frame GGRS still needs (rule A of spec
/// 013). The queue of a player holds 128 inputs, from the frame before that one: GGRS panics at
/// 127. The margin covers `advanced`, which can read a frame 1 too high. Between honest machines
/// that wait for each other, the distance never exceeds 20.
pub(crate) const QUEUE_LIMIT: Frame = 112;

/// Numbers of the kinds `SyncRequest` and `SyncReply` among the kinds of GGRS 0.13.0 messages.
const SYNC_REQUEST_KIND: u32 = 0;
const SYNC_REPLY_KIND: u32 = 1;

/// What GGRS knows of the inputs of one peer.
#[derive(Clone, Debug)]
struct PeerInputs {
    /// Random numbers of the handshake requests sent and not answered yet, and the answers still
    /// missing.
    sync_requests: BTreeSet<u32>,
    sync_left: u32,
    /// Magic number of the connection, 0 until the handshake is over, as in GGRS.
    magic: u16,
    /// Last frame decoded, `NULL_FRAME` before the first message.
    last: Frame,
    /// Inputs of the last frames decoded, `last` at the back: the references GGRS keeps.
    references: VecDeque<NetInput>,
    /// Last frame of our own inputs sent to this peer.
    sent_through: Frame,
}

impl PeerInputs {
    fn new() -> Self {
        PeerInputs {
            sync_requests: BTreeSet::new(),
            sync_left: SYNC_ROUNDTRIPS,
            magic: 0,
            last: NULL_FRAME,
            references: VecDeque::new(),
            sent_through: NULL_FRAME,
        }
    }

    /// The input GGRS decodes a message starting at `start` against, `None` if it has none and
    /// ignores the message. `start` is 0 to `last + 1` once a message was decoded. `kept`: frames
    /// before the last one GGRS keeps.
    fn reference(&self, start: Frame, kept: Frame) -> Option<NetInput> {
        let before = start - 1;
        // L'entrée vide, à l'image -1, sort de la table de GGRS comme les autres.
        if self.last == NULL_FRAME || (before == NULL_FRAME && self.last - before <= kept) {
            return Some(NetInput::default());
        }
        let back = usize::try_from(self.last - before).ok()?;
        let index = self.references.len().checked_sub(back + 1)?;
        self.references.get(index).copied()
    }

    /// Notes the frames of a message GGRS decodes.
    fn read(&mut self, decoded: &DecodedInputs, kept: Frame) {
        for (frame, inputs) in decoded.iter() {
            if frame > self.last {
                self.last = frame;
                self.references.extend(inputs);
            }
        }
        let kept = usize::try_from(kept).unwrap_or(0) + 1;
        let extra = self.references.len().saturating_sub(kept);
        self.references.drain(..extra);
    }

    /// Mirrors `on_sync_reply` of GGRS: an answer to one of our requests counts once, and the last
    /// one fixes the magic number.
    fn read_sync_reply(&mut self, bytes: &[u8]) {
        if self.sync_left == 0
            || !random_number(bytes).is_some_and(|number| self.sync_requests.remove(&number))
        {
            return;
        }
        self.sync_left -= 1;
        if self.sync_left == 0 {
            self.magic = field(bytes, 0).map_or(0, u16::from_le_bytes);
            self.sync_requests.clear();
        }
    }
}

/// The rules on the input messages of every peer of a session (module doc).
#[derive(Clone, Debug)]
pub(crate) struct InputGuard {
    players: usize,
    input_delay: Frame,
    /// Frames before the last one GGRS keeps as references.
    kept: Frame,
    /// The first frame GGRS still needs, as of its last `advance_frame`.
    needed: Frame,
    /// By slot; the local one is never used.
    peers: [PeerInputs; MAX_PLAYERS],
    /// Why the session must stop. Final.
    stop: Option<NetError>,
}

impl InputGuard {
    /// For a session of `players`, with the input delay and the prediction window given to GGRS.
    pub(crate) fn new(players: usize, input_delay: usize, max_prediction: usize) -> Self {
        let frames = |count: usize| Frame::try_from(count).unwrap_or(Frame::MAX);
        InputGuard {
            players,
            input_delay: frames(input_delay),
            kept: frames(max_prediction.saturating_mul(2)),
            needed: NULL_FRAME,
            peers: std::array::from_fn(|_| PeerInputs::new()),
            stop: None,
        }
    }

    /// Notes a message sent to `slot`, in its `bincode` form.
    pub(crate) fn sent(&mut self, slot: usize, bytes: &[u8]) {
        let peer = &mut self.peers[slot];
        match kind(bytes) {
            Some(SYNC_REQUEST_KIND) if peer.sync_left > 0 => {
                peer.sync_requests.extend(random_number(bytes));
            }
            Some(INPUT_KIND) => {
                // Une seule entrée par image : la nôtre. La référence ne change pas leur nombre.
                let decoded = InputMessage::parse(bytes)
                    .and_then(|message| message.decode(&[NetInput::default()]));
                if let Ok(decoded) = decoded {
                    peer.sent_through = peer.sent_through.max(decoded.last_frame());
                }
            }
            _ => {}
        }
    }

    /// Rules on a message received from `slot`, in its `bincode` form, in the order GGRS will read
    /// them.
    pub(crate) fn receive(&mut self, slot: usize, bytes: &[u8]) -> Ruling {
        match kind(bytes) {
            Some(SYNC_REPLY_KIND) => {
                self.peers[slot].read_sync_reply(bytes);
                Ruling::Keep
            }
            Some(INPUT_KIND) => self.receive_inputs(slot, bytes).unwrap_or(Ruling::Refuse),
            Some(INPUT_ACK_KIND) => self.receive_ack(slot, bytes),
            _ => Ruling::Keep,
        }
    }

    /// Notes where GGRS stands right after a successful `advance_frame`, never after a poll: that is
    /// when it frees its input queues, up to the smaller of the two frames.
    pub(crate) fn advanced(&mut self, confirmed: Frame, current: Frame) {
        self.needed = confirmed.min(current);
    }

    /// After a passage of GGRS through the network: why the session must stop, if it must. `acked`
    /// is the highest frame GGRS has acknowledged to each slot.
    pub(crate) fn check(&mut self, acked: &[Option<Frame>; MAX_PLAYERS]) -> Option<NetError> {
        if self.stop.is_none() {
            // GGRS accuse chaque message qu'il décode, dans le même passage.
            let known = self.peers.iter().map(|peer| peer.last);
            let acked = acked.iter().map(|acked| acked.unwrap_or(NULL_FRAME));
            let wrong = known.zip(acked).position(|(known, acked)| known != acked);
            self.stop = wrong.map(|slot| NetError::InputsMisread { slot });
        }
        self.stop.clone()
    }

    /// `None`: refused.
    fn receive_inputs(&mut self, slot: usize, bytes: &[u8]) -> Option<Ruling> {
        if self.stop.is_some() {
            return None;
        }
        let peer = &mut self.peers[slot];
        let message = InputMessage::parse(bytes).ok()?;
        if peer.magic != 0 && message.magic() != peer.magic {
            return None;
        }
        if message.statuses().len() != self.players {
            return None;
        }
        let start = message.start_frame();
        let follows = if peer.last == NULL_FRAME {
            start == self.input_delay
        } else {
            (self.input_delay..=peer.last + 1).contains(&start)
        };
        if !follows {
            return None;
        }
        let reference = peer.reference(start, self.kept);
        // Sans référence, la forme se juge quand même : un refus ne dépend pas de ses valeurs.
        let decoded = message.decode(&[reference.unwrap_or_default()]).ok()?;
        if reference.is_some() {
            let last = decoded.last_frame();
            if last > peer.last && last - self.needed > QUEUE_LIMIT {
                self.stop = Some(NetError::InputsTooFarAhead {
                    slot,
                    frame: last,
                    needed: self.needed,
                });
                return None;
            }
            peer.read(&decoded, self.kept);
        }
        let announces =
            message.disconnect_requested() || message.statuses().iter().any(|s| s.disconnected);
        let ack = message.ack_frame().min(peer.sent_through);
        Some(if announces || ack != message.ack_frame() {
            Ruling::Correct(without_disconnections(&message, ack))
        } else {
            Ruling::Keep
        })
    }

    fn receive_ack(&self, slot: usize, bytes: &[u8]) -> Ruling {
        let sent_through = self.peers[slot].sent_through;
        match field(bytes, HEADER_BYTES).map(Frame::from_le_bytes) {
            Some(ack) if ack > sent_through => {
                let mut corrected = bytes.to_vec();
                corrected[HEADER_BYTES..].copy_from_slice(&sent_through.to_le_bytes());
                Ruling::Correct(corrected)
            }
            _ => Ruling::Keep,
        }
    }
}

/// `message` in its `bincode` form, with no player announced disconnected, no disconnection
/// requested, and `ack_frame` acknowledged; the rest unchanged.
fn without_disconnections(message: &InputMessage<'_>, ack_frame: Frame) -> Vec<u8> {
    let compressed = message.compressed();
    let mut out = message.magic().to_le_bytes().to_vec();
    out.extend_from_slice(&INPUT_KIND.to_le_bytes());
    out.extend_from_slice(&(message.statuses().len() as u64).to_le_bytes());
    for status in message.statuses() {
        out.push(0);
        out.extend_from_slice(&status.last_frame.to_le_bytes());
    }
    out.push(0);
    out.extend_from_slice(&message.start_frame().to_le_bytes());
    out.extend_from_slice(&ack_frame.to_le_bytes());
    out.extend_from_slice(&(compressed.len() as u64).to_le_bytes());
    out.extend_from_slice(compressed);
    out
}

/// The number a handshake message carries.
fn random_number(bytes: &[u8]) -> Option<u32> {
    field(bytes, HEADER_BYTES).map(u32::from_le_bytes)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{INPUT_DELAY, MAX_PREDICTION};

    const DELAY: Frame = INPUT_DELAY as Frame;
    const PEER: usize = 1;
    const OTHER: usize = 2;
    const MAGIC: u16 = 7;

    /// An input message to forge, by default the first one of an honest peer of 3 players.
    #[derive(Clone)]
    pub(crate) struct Inputs {
        pub magic: u16,
        pub statuses: Vec<(bool, Frame)>,
        pub requested: bool,
        pub start: Frame,
        pub ack: Frame,
        /// Input of the frame before `start`, and those of the message.
        pub reference: u16,
        pub inputs: Vec<u16>,
    }

    impl Default for Inputs {
        fn default() -> Self {
            Inputs {
                magic: MAGIC,
                statuses: vec![(false, NULL_FRAME); 3],
                requested: false,
                start: DELAY,
                ack: NULL_FRAME,
                reference: 0,
                inputs: vec![0],
            }
        }
    }

    impl Inputs {
        /// `count` frames from `start`, each with `input_at` its frame.
        fn run(start: Frame, count: Frame) -> Self {
            Inputs {
                start,
                reference: if start == DELAY {
                    0
                } else {
                    input_at(start - 1)
                },
                inputs: (start..start + count).map(input_at).collect(),
                ..Inputs::default()
            }
        }

        /// The message in its `bincode` form.
        pub(crate) fn bytes(&self) -> Vec<u8> {
            let mut base = self.reference;
            let mut compressed = Vec::new();
            for &input in &self.inputs {
                // Une suite brute de 4 octets : longueur 2, puis la différence.
                compressed.extend_from_slice(&[4 << 1, 2, 0]);
                compressed.extend_from_slice(&(input ^ base).to_le_bytes());
                base = input;
            }
            let body = (
                &self.statuses,
                self.requested,
                self.start,
                self.ack,
                compressed,
            );
            bincode::serialize(&(self.magic, INPUT_KIND, body)).unwrap()
        }
    }

    /// Different from one frame to the next.
    fn input_at(frame: Frame) -> u16 {
        (frame as u16).wrapping_mul(0x1235) & 0x0fff
    }

    fn message(magic: u16, kind: u32, value: u32) -> Vec<u8> {
        bincode::serialize(&(magic, kind, value)).unwrap()
    }

    fn guard() -> InputGuard {
        InputGuard::new(3, INPUT_DELAY, MAX_PREDICTION)
    }

    /// A guard that has read the frames up to `last` of `PEER`.
    fn guard_at(last: Frame) -> InputGuard {
        let mut guard = guard();
        for frame in DELAY..=last {
            guard.advanced(frame - 1, frame);
            let bytes = Inputs::run(frame, 1).bytes();
            assert_eq!(guard.receive(PEER, &bytes), Ruling::Keep, "{frame}");
        }
        assert_eq!(guard.peers[PEER].last, last);
        guard
    }

    /// The ruling on `inputs`, and the last frame read then.
    fn receive(guard: &mut InputGuard, inputs: &Inputs) -> (Ruling, Frame) {
        let ruling = guard.receive(PEER, &inputs.bytes());
        (ruling, guard.peers[PEER].last)
    }

    // Famille 3 : le premier message commence au délai d'entrée, et là seulement.
    #[test]
    fn the_first_message_starts_at_the_input_delay() {
        for start in [0, 1, 3, 4, 50, 127, 128, Frame::MAX - 2] {
            let mut guard = guard();
            let forged = Inputs {
                start,
                ..Inputs::default()
            };
            assert_eq!(
                receive(&mut guard, &forged),
                (Ruling::Refuse, NULL_FRAME),
                "{start}"
            );
            // Le vrai premier message passe ensuite, et rien n'arrête la session.
            let real = Inputs::run(DELAY, 3);
            assert_eq!(receive(&mut guard, &real), (Ruling::Keep, 4));
            assert_eq!(
                guard.check(&[None, Some(4), None, None, None, None, None, None]),
                None
            );
        }
    }

    // Le piège de la relecture : un renvoi depuis le délai d'entrée, après le premier message, est
    // ignoré par GGRS alors qu'il se lit. Il passe, sans compter comme reçu, même avec du neuf.
    #[test]
    fn a_resend_ggrs_cannot_decode_passes_and_is_not_read() {
        let mut guard = guard();
        assert_eq!(
            receive(&mut guard, &Inputs::run(DELAY, 1)),
            (Ruling::Keep, 2)
        );
        for count in [1, 2, 9] {
            let resend = Inputs::run(DELAY, count);
            assert_eq!(receive(&mut guard, &resend), (Ruling::Keep, 2), "{count}");
        }
        assert_eq!(receive(&mut guard, &Inputs::run(3, 5)), (Ruling::Keep, 7));

        // GGRS garde les 16 images avant la dernière : contre l'image 23, plus rien.
        let mut guard = guard_at(40);
        let old = Inputs::run(24, 30);
        assert_eq!(receive(&mut guard, &old), (Ruling::Keep, 40));
        let kept = Inputs::run(25, 17);
        assert_eq!(receive(&mut guard, &kept), (Ruling::Keep, 41));
    }

    // Une fois un message reçu : ni trou, ni retour avant le délai d'entrée. GGRS décoderait sinon
    // un message de l'image 0 contre l'entrée vide, tant qu'il la garde.
    #[test]
    fn a_later_message_follows_what_was_received() {
        for last in [2, 10, 40] {
            let mut guard = guard_at(last);
            for start in [0, 1, last + 2, last + 100, Frame::MAX - 100] {
                let forged = Inputs {
                    start,
                    inputs: vec![9; 60],
                    ..Inputs::default()
                };
                assert_eq!(
                    receive(&mut guard, &forged),
                    (Ruling::Refuse, last),
                    "{start} after {last}"
                );
            }
            let next = Inputs::run(last + 1, 1);
            assert_eq!(receive(&mut guard, &next), (Ruling::Keep, last + 1));
        }
    }

    // Sans délai d'entrée, le premier message commence à 0 et son renvoi se décode contre l'entrée
    // vide, tant que GGRS la garde : 16 images avant la dernière.
    #[test]
    fn without_an_input_delay_a_resend_is_decoded_against_the_blank_input() {
        let from_0 = |count: Frame| Inputs {
            start: 0,
            inputs: (0..count).map(input_at).collect(),
            ..Inputs::default()
        };
        let mut guard = InputGuard::new(3, 0, MAX_PREDICTION);
        assert_eq!(receive(&mut guard, &from_0(1)), (Ruling::Keep, 0));
        assert_eq!(receive(&mut guard, &from_0(16)), (Ruling::Keep, 15));
        assert_eq!(receive(&mut guard, &from_0(17)), (Ruling::Keep, 16));
        assert_eq!(receive(&mut guard, &from_0(20)), (Ruling::Keep, 16));
    }

    // Les entrées gardées comme références sont les vraies, d'un message au suivant.
    #[test]
    fn the_references_are_the_inputs_received() {
        let guard = guard_at(60);
        let peer = &guard.peers[PEER];
        assert_eq!(peer.references.len(), 17);
        for start in 45..=61 {
            let expected = NetInput(input_at(start - 1));
            assert_eq!(peer.reference(start, guard.kept), Some(expected), "{start}");
        }
        assert_eq!(peer.reference(44, guard.kept), None);
    }

    // Règle A : 112 images passent, la 113e arrête tout, et l'arrêt est acquis.
    #[test]
    fn the_queue_guard_stops_at_its_limit_for_good() {
        let mut guard = guard_at(10);
        guard.advanced(9, 30);
        // `needed` = 9 ; en deux messages, cumulés.
        assert_eq!(
            receive(&mut guard, &Inputs::run(11, 60)),
            (Ruling::Keep, 70)
        );
        assert_eq!(
            receive(&mut guard, &Inputs::run(71, 51)),
            (Ruling::Keep, 121)
        );
        let mut acked = [None; MAX_PLAYERS];
        acked[PEER] = Some(121);
        assert_eq!(guard.check(&acked), None);
        assert_eq!(
            receive(&mut guard, &Inputs::run(122, 1)),
            (Ruling::Refuse, 121)
        );
        let stop = Some(NetError::InputsTooFarAhead {
            slot: PEER,
            frame: 122,
            needed: 9,
        });
        assert_eq!(guard.check(&acked), stop);
        // Même en règle, plus rien ne passe, de personne ; et l'erreur ne change plus.
        guard.advanced(100, 100);
        assert_eq!(
            receive(&mut guard, &Inputs::run(122, 1)),
            (Ruling::Refuse, 121)
        );
        assert_eq!(
            guard.receive(OTHER, &Inputs::default().bytes()),
            Ruling::Refuse
        );
        assert_eq!(guard.check(&[None; MAX_PLAYERS]), stop);
    }

    // `needed` est la plus petite des deux images ; un renvoi sans rien de neuf ne compte pas.
    #[test]
    fn the_queue_guard_counts_from_the_frame_ggrs_needs() {
        for (confirmed, current) in [(20, 30), (30, 20)] {
            let mut guard = guard_at(10);
            guard.advanced(confirmed, current);
            assert_eq!(
                receive(&mut guard, &Inputs::run(11, 122)),
                (Ruling::Keep, 132)
            );
            assert_eq!(
                receive(&mut guard, &Inputs::run(130, 3)),
                (Ruling::Keep, 132)
            );
            assert_eq!(receive(&mut guard, &Inputs::run(133, 1)).0, Ruling::Refuse);
        }
        // Avant le premier pas, rien n'est libéré.
        let mut guard = guard();
        assert_eq!(
            receive(&mut guard, &Inputs::run(2, 110)),
            (Ruling::Keep, 111)
        );
        assert_eq!(receive(&mut guard, &Inputs::run(112, 1)).0, Ruling::Refuse);
    }

    // Famille 2 : les signalements sont effacés, le reste du message ne change pas.
    #[test]
    fn announced_disconnections_are_cleared() {
        let real = Inputs {
            statuses: vec![(false, 5), (false, -1), (false, 7)],
            ..Inputs::run(DELAY, 4)
        };
        for (requested, gone) in [(true, vec![]), (false, vec![0]), (true, vec![0, 1, 2])] {
            let mut forged = real.clone();
            forged.requested = requested;
            for slot in gone {
                forged.statuses[slot].0 = true;
            }
            let mut guard = guard();
            let corrected = Ruling::Correct(real.bytes());
            assert_eq!(receive(&mut guard, &forged), (corrected, 5));
        }
    }

    // L'accusé d'une image jamais envoyée est ramené à la dernière envoyée à ce pair.
    #[test]
    fn an_acknowledgement_stops_at_the_last_frame_sent() {
        let mut guard = guard();
        let acking = |ack| Inputs {
            ack,
            ..Inputs::run(DELAY, 1)
        };
        let ack = |ack: Frame| bincode::serialize(&(MAGIC, INPUT_ACK_KIND, ack)).unwrap();
        // Rien d'envoyé, puis les images 2 à 6 ; à un autre pair, davantage.
        guard.sent(OTHER, &Inputs::run(DELAY, 20).bytes());
        for sent in [NULL_FRAME, 6] {
            for honest in [NULL_FRAME, sent] {
                assert_eq!(receive(&mut guard, &acking(honest)).0, Ruling::Keep);
                assert_eq!(guard.receive(PEER, &ack(honest)), Ruling::Keep);
            }
            for forged in [sent + 1, 1_000, Frame::MAX - 1] {
                let corrected = Ruling::Correct(acking(sent).bytes());
                assert_eq!(receive(&mut guard, &acking(forged)).0, corrected);
                let corrected = Ruling::Correct(ack(sent));
                assert_eq!(guard.receive(PEER, &ack(forged)), corrected);
            }
            guard.sent(PEER, &Inputs::run(DELAY, 5).bytes());
        }
    }

    // `magic` : tout passe pendant la poignée de main, puis seul celui de sa dernière réponse. Une
    // réponse inconnue ou répétée ne compte pas.
    #[test]
    fn the_magic_number_is_the_one_that_ended_the_handshake() {
        let mut guard = guard();
        let with = |magic, start| Inputs {
            magic,
            ..Inputs::run(start, 1)
        };
        assert_eq!(receive(&mut guard, &with(1, 2)), (Ruling::Keep, 2));
        for number in 0..SYNC_ROUNDTRIPS {
            assert_eq!(receive(&mut guard, &with(3, 2)).0, Ruling::Keep);
            guard.sent(PEER, &message(9, SYNC_REQUEST_KIND, number));
            guard.receive(PEER, &message(1, SYNC_REPLY_KIND, number + 100));
            for _ in 0..2 {
                guard.receive(PEER, &message(2, SYNC_REPLY_KIND, number));
            }
        }
        assert_eq!(receive(&mut guard, &with(1, 3)), (Ruling::Refuse, 2));
        assert_eq!(receive(&mut guard, &with(2, 3)), (Ruling::Keep, 3));
    }

    // Ce que GGRS ignore ou ne lirait pas : un autre nombre d'états, aucune image, trop d'images,
    // un message coupé. Même sans référence, la forme est jugée.
    #[test]
    fn a_message_ggrs_would_not_read_is_refused() {
        for mut guard in [guard(), guard_at(40)] {
            let last = guard.peers[PEER].last;
            let start = if last == NULL_FRAME { DELAY } else { 5 };
            let good = Inputs::run(start, 1);
            let mut bad = Vec::new();
            for count in [0, 2, 4] {
                let mut forged = good.clone();
                forged.statuses = vec![(false, 0); count];
                bad.push(forged.bytes());
                forged.requested = true;
                bad.push(forged.bytes());
            }
            for count in [0, 129] {
                bad.push(Inputs::run(start, count).bytes());
            }
            let bytes = good.bytes();
            bad.push(bytes[..bytes.len() - 1].to_vec());
            for bytes in bad {
                assert_eq!(guard.receive(PEER, &bytes), Ruling::Refuse);
                assert_eq!(guard.peers[PEER].last, last);
            }
            assert_eq!(guard.receive(PEER, &bytes), Ruling::Keep);
            assert_eq!(guard.stop, None);
        }
    }

    // Le miroir contre l'accusé de GGRS : un écart, dans un sens ou dans l'autre, est une erreur
    // nommée qui reste.
    #[test]
    fn a_mirror_that_differs_from_ggrs_stops_the_session() {
        for wrong in [None, Some(9), Some(11)] {
            let mut guard = guard_at(10);
            let mut acked = [None; MAX_PLAYERS];
            acked[OTHER] = Some(NULL_FRAME);
            acked[PEER] = Some(10);
            assert_eq!(guard.check(&acked), None);
            let right = acked;
            acked[PEER] = wrong;
            let stop = Some(NetError::InputsMisread { slot: PEER });
            assert_eq!(guard.check(&acked), stop, "{wrong:?}");
            assert_eq!(guard.check(&right), stop);
            assert_eq!(
                receive(&mut guard, &Inputs::run(11, 1)),
                (Ruling::Refuse, 10)
            );
        }
    }
}
