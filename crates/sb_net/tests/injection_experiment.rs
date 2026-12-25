//! Expérience « verrou », tâches 1, 1b et 1c de la spec 013 (ADR 0021) : peut-on faire vivre un
//! joueur parti pour GGRS 0.13.0, sans qu'il apprenne le départ, en fabriquant ses messages dans
//! l'enveloppe du socket ? Résultats : `docs/specs/013-bot-remplacant.md`, « Tâche 1 : résultat »
//! et les deux sections suivantes.
//!
//! **Expérimental.** Rien ici n'est du code de production, et rien n'y change. Comme
//! `disconnect_experiment.rs`, ce fichier conduit directement les sessions P2P de GGRS avec les
//! réglages de `Session` ; les délais de déconnexion sont hors d'atteinte.
//!
//! - `Tap` : l'enveloppe du socket. Elle décode les entrées de chaque pair (différence puis RLE,
//!   comme GGRS), jette les messages d'un joueur gelé, et ajoute les messages fabriqués.
//! - L'arbitre (`Experiment::referee`) tient lieu du canal de groupe : il attend le rapport de
//!   chaque survivant, retient le **maximum** des dernières images reçues, et livre la décision à
//!   chacun avec son propre retard. Il ne connaît que ce que les enveloppes ont décodé. Une
//!   machine comble avec ses entrées et celles que porte la décision, rien d'autre.
//! - Un joueur éliminé (`Eliminated`) est remplacé sans accord ; tant qu'il répond, ses propres
//!   accusés passent, pour que sa machine puisse regarder la suite.
//! - Le bot de l'expérience est une fonction pure de l'état, très sensible à lui (`bot_input`).
//! - La référence (`Experiment::reference`) est rejouée d'une traite, sans GGRS ni réseau, depuis
//!   les entrées **données** par les joueurs, jamais depuis ce que les machines ont relevé.
//! - Tâche 1b (`Scenario::guarded`) : la garde de file (règle A) et l'accusé répété (règle D) de
//!   l'éliminé encore connecté. `Excluded` n'existe pas ici : la garde est essayée seule.
//! - Tâche 1c : le départ d'un éliminé passe par l'arbitre. Les rapports ne lisent que les
//!   entrées réelles (`Peer::real`, règle C) ; un éliminé abandonné à 100 entrées sans accusé
//!   entre dans `G` (`How::GivenUp`), et personne n'attend plus son rapport. Ni délai de 500 ms,
//!   ni `Excluded`.
//! - `Fault` retire une pièce du mécanisme à la fois : chaque témoin doit échouer, et comme prévu.
//!
//! Rien n'affirme un temps. L'horloge réelle de GGRS (relances toutes les 200 ms) change le nombre
//! de tours, avec des pertes l'écart obtenu, et sur un lien lent le tour où part un accusé répété
//! (`a_cut_on_slow_links_holds`) : là, le test affirme une plage, pas un nombre.

mod common;

use std::any::Any;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::time::{Duration, Instant};

use common::group::GROUP_IDS;
use common::{Draw, drawn_inputs};
use ggrs::{
    DesyncDetection, Frame, GgrsError, GgrsEvent, GgrsRequest, InputPredictor, Message, NULL_FRAME,
    NonBlockingSocket, P2PSession, PlayerType, SessionBuilder, SessionState,
};
use sb_net::transport::memory::LinkSettings;
use sb_net::transport::mesh::{MemoryMesh, MeshSocket};
use sb_net::{
    DESYNC_INTERVAL, FPS, HeldPredictor, INPUT_DELAY, MAX_PREDICTION, NetInput, PeerId, SbConfig,
    apply_requests_observed,
};
use sb_sim::{ArenaId, Horizontal, LastStand, MiniGame, Sandbox, StepInput};

const GAME_SEED: u64 = 0x5eed_0013;
const INPUT_SEED: u64 = 0x0013_0001;

/// Out of reach: GGRS never declares anyone disconnected on its own (spec 013, choice 2, step 1).
const NEVER: Duration = Duration::from_secs(3600);

/// Steps every survivor must confirm after the last takeover, unless the scenario says otherwise.
const LIFE: u32 = 600;
/// Steps simulated past `Scenario::life`, so that all of these are confirmed.
const MARGIN: u32 = 2 * MAX_PREDICTION as u32;
/// Step at which the first departure happens, unless the scenario says otherwise.
const LEAVE_STEP: u32 = 90;

/// The marker of the spec: bit 12 of `NetInput`, which no valid input has.
const BOT: u16 = 1 << 12;
/// The second marker, for a player who sent `BOT` itself (see `marker_against`).
const BOT_BIS: u16 = 1 << 13;

/// Last inputs of the leaver a survivor puts in its report: the whole queue of GGRS. Between
/// machines that wait for each other, `WIDEST_GAP` would do; nobody waits for an eliminated
/// player, whose machine can miss many more.
const REPORT_INPUTS: usize = 128;

/// Own inputs an eliminated player can leave unacknowledged before its machine is given up. GGRS
/// declares a peer disconnected past 128.
const SPECTATOR_LIMIT: Frame = 100;

/// Rule A: most frames a message may bring past `c`, the first frame the input queues of GGRS
/// still need. They overflow, and GGRS panics, at 127.
const QUEUE_LIMIT: Frame = 112;

/// Rule D: tours without a message carrying an acknowledgement before the envelope repeats it.
/// Tours, not frames of the session: a machine that is stuck has no new frame (see
/// `Fault::RepeatByFrame`).
const REPEAT_ACK_AFTER: u64 = 4;

/// Most frames two survivors can be apart on the leaver's inputs: the least served one, at `a`,
/// has sent its own inputs through `a + 8 + 2`; the leaver goes 8 frames past them, and sends 2
/// frames ahead.
const WIDEST_GAP: u32 = 2 * (MAX_PREDICTION + INPUT_DELAY) as u32;

// ------------------------------------------------------------------------------------------
// The private shape of the messages of GGRS 0.13.0 (`network/messages.rs`, `compression.rs`).
// ------------------------------------------------------------------------------------------

const HEADER_BYTES: usize = 6;
const INPUT_KIND: u32 = 2;
const INPUT_ACK_KIND: u32 = 3;
const QUALITY_REPORT_KIND: u32 = 4;
const QUALITY_REPLY_KIND: u32 = 5;

/// `Input`: connection status of each player, disconnection request, first frame, acknowledged
/// frame, compressed inputs.
type InputBody = (Vec<(bool, Frame)>, bool, Frame, Frame, Vec<u8>);

fn split(message: &Message) -> (u16, u32, Vec<u8>) {
    let bytes = bincode::serialize(message).unwrap();
    let magic = u16::from_le_bytes([bytes[0], bytes[1]]);
    let kind = u32::from_le_bytes(bytes[2..HEADER_BYTES].try_into().unwrap());
    (magic, kind, bytes[HEADER_BYTES..].to_vec())
}

fn forge<B: serde::Serialize>(magic: u16, kind: u32, body: &B) -> Message {
    let bytes = bincode::serialize(&(magic, kind, body)).unwrap();
    bincode::deserialize(&bytes).expect("a forged message reads as a GGRS message")
}

fn read_varint(bytes: &[u8], at: &mut usize) -> usize {
    let (mut value, mut shift) = (0usize, 0);
    loop {
        let byte = bytes[*at];
        *at += 1;
        value |= usize::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return value;
        }
        shift += 7;
    }
}

/// Inverse of the `bitfield_rle` encoding: runs of 0 or 255, and raw bytes.
fn rle_decode(bytes: &[u8]) -> Vec<u8> {
    let (mut out, mut at) = (Vec::new(), 0);
    while at < bytes.len() {
        let head = read_varint(bytes, &mut at);
        if head & 1 == 1 {
            let byte = if head & 2 == 2 { 255 } else { 0 };
            out.resize(out.len() + (head >> 2), byte);
        } else {
            let len = head >> 1;
            out.extend_from_slice(&bytes[at..at + len]);
            at += len;
        }
    }
    out
}

/// One raw run: valid for `bitfield_rle`, which only compresses better.
fn rle_encode(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut head = raw.len() << 1;
    while head >= 0x80 {
        out.push((head & 0x7f) as u8 | 0x80);
        head >>= 7;
    }
    out.push(head as u8);
    out.extend_from_slice(raw);
    out
}

/// Our number on the connection, and the frame a message acknowledges, if it acknowledges any.
fn ack_of(message: &Message) -> Option<(u16, Frame)> {
    let (magic, kind, body) = split(message);
    match kind {
        INPUT_KIND => {
            let (_, _, _, ack, _): InputBody = bincode::deserialize(&body).unwrap();
            Some((magic, ack))
        }
        INPUT_ACK_KIND => Some((magic, bincode::deserialize(&body).unwrap())),
        _ => None,
    }
}

/// Inputs of one player, each coded as a length and the difference with the one before.
fn encode_inputs(reference: u16, inputs: &[u16]) -> Vec<u8> {
    let (mut raw, mut base) = (Vec::new(), reference);
    for &input in inputs {
        raw.extend_from_slice(&2u16.to_le_bytes());
        raw.extend_from_slice(&(input ^ base).to_le_bytes());
        base = input;
    }
    rle_encode(&raw)
}

fn decode_inputs(reference: u16, bytes: &[u8]) -> Vec<u16> {
    let mut base = reference;
    rle_decode(bytes)
        .as_chunks::<4>()
        .0
        .iter()
        .map(|chunk| {
            assert_eq!(chunk[..2], [2, 0], "one player per machine, 2 bytes");
            base ^= u16::from_le_bytes([chunk[2], chunk[3]]);
            base
        })
        .collect()
}

// ------------------------------------------------------------------------------------------
// The envelope.
// ------------------------------------------------------------------------------------------

/// What the envelope of one machine knows of one peer.
#[derive(Default)]
struct Peer {
    /// Whether its messages are decoded. In a game, any peer may leave; here only those that
    /// will, to spare the time of a debug build.
    watched: bool,
    /// Magic number of the connection, read in a real message.
    magic: Option<u16>,
    /// Every input of this peer GGRS has decoded, forged ones included: a mirror of its state.
    inputs: BTreeMap<Frame, u16>,
    /// Rule C: its last `REPORT_INPUTS` real inputs, the only ones a report may carry. It stops
    /// growing once the peer is replaced.
    real: BTreeMap<Frame, u16>,
    /// Last input of this peer GGRS acknowledged to it.
    acked: Option<Frame>,
    /// Last of our own inputs GGRS sent to this peer.
    sent_through: Option<Frame>,
    /// Advantage in the last quality report of this peer.
    advantage: Option<i16>,
    /// Last of our own inputs this peer really acknowledged.
    their_ack: Option<Frame>,
    /// Eliminated, still connected: its inputs are replaced, its acknowledgements are its own.
    spectates: bool,
    frozen: bool,
    /// `Mute::after`: its inputs are withheld once this frame is there.
    muted_after: Option<Frame>,
    /// Messages of this peer dropped since the freeze.
    dropped: u64,
    /// Rule D: the last acknowledgement that left for this peer. GGRS acknowledges as soon as it
    /// decodes, so its frame is the last one GGRS decoded (`check_mirror`).
    told: Option<Told>,
}

struct Told {
    /// Our number on this connection, not the one of the peer.
    magic: u16,
    ack: Frame,
    /// `Envelope::clock` when it left.
    at: u64,
}

impl Peer {
    fn last(&self) -> Frame {
        self.inputs
            .last_key_value()
            .map_or(NULL_FRAME, |(&frame, _)| frame)
    }

    /// `L_i` of the spec.
    fn last_real(&self) -> Frame {
        self.real
            .last_key_value()
            .map_or(NULL_FRAME, |(&frame, _)| frame)
    }

    /// Mirrors `UdpProtocol::on_input`.
    fn read_inputs(&mut self, start: Frame, bytes: &[u8]) {
        let last = self.last();
        let reference = if last == NULL_FRAME {
            0
        } else {
            // GGRS keeps the inputs of the last 16 frames to decode against.
            if start - 1 < last - 2 * MAX_PREDICTION as Frame {
                return;
            }
            match self.inputs.get(&(start - 1)) {
                Some(&reference) => reference,
                None => return,
            }
        };
        for (frame, input) in (start..).zip(decode_inputs(reference, bytes)) {
            if frame > last {
                self.inputs.insert(frame, input);
                self.real.insert(frame, input);
            }
        }
        while self.real.len() > REPORT_INPUTS {
            self.real.pop_first();
        }
    }
}

struct Envelope {
    /// By slot; the own slot is never used.
    peers: Vec<Peer>,
    /// Forged messages, handed to GGRS at its next passage through the network.
    forged: Vec<(PeerId, Message)>,
    /// Drops the answers to the pings: the round trip GGRS measures, on the real clock, stays 0.
    deaf_to_pings: bool,
    /// Clears the disconnections announced by a peer.
    clears_signals: bool,
    /// Disconnections cleared.
    cleared: u64,
    /// What this machine announces wrongly in its own messages.
    signal: Option<Signal>,
    /// This machine sends other inputs to this slot, from `TWO_FACED_FROM` on.
    two_faced: Option<usize>,
    /// Its own true inputs, to code the others against.
    own_inputs: BTreeMap<Frame, u16>,
    tour: u64,
    /// Rules A and D are followed; each may still be the piece taken away.
    guarded: bool,
    keeps_queue: bool,
    repeats_acks: bool,
    /// `c` of the spec: the smaller of the confirmed and the current frame, read after the last
    /// `advance_frame`.
    needed: Frame,
    /// Current frame of the session, for `Fault::RepeatByFrame`, which counts in it.
    frame: Frame,
    counts_frames: bool,
    /// Widest distance from `c` to the last frame of a message given to GGRS.
    widest: Frame,
    /// Rule A: why the machine must stop.
    overflow: Option<String>,
    /// Acknowledgements repeated.
    repeated: u64,
}

/// A wrong announcement: a peer whose GGRS declared someone, or itself, disconnected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Signal {
    /// `disconnected` in the status of this slot.
    Slot(usize),
    /// `disconnect_requested`.
    Itself,
}

/// `held` of the jump button, in `NetInput`.
const HELD_JUMP: u16 = 1 << 5;

/// First input a two-faced player changes for its victim: `held` of the jump button.
const TWO_FACED_FROM: Frame = LEAVE_STEP as Frame - 3;

fn other_face(frame: Frame, input: u16) -> u16 {
    if frame >= TWO_FACED_FROM {
        input ^ 1 << 5
    } else {
        input
    }
}

impl Envelope {
    /// Rule A: whether GGRS may be given a message, real or forged, that brings the inputs of
    /// `slot` through `last`. Once one is refused, all are: the machine is about to stop.
    fn admits(&mut self, slot: usize, last: Frame) -> bool {
        let distance = last - self.needed;
        if self.keeps_queue && distance > QUEUE_LIMIT {
            let text = format!("frame {last} of slot {slot}, {distance} past c");
            self.overflow.get_or_insert(text);
        }
        if self.overflow.is_none() {
            self.widest = self.widest.max(distance);
        }
        self.overflow.is_none()
    }

    /// What rule D counts in.
    fn clock(&self) -> u64 {
        if self.counts_frames {
            self.frame as u64
        } else {
            self.tour
        }
    }

    /// Rule D: the acknowledgements to repeat now.
    fn repeat_acks(&mut self) -> Vec<(PeerId, Message)> {
        let now = self.clock();
        let mut messages = Vec::new();
        for (slot, peer) in self.peers.iter_mut().enumerate() {
            if let Some(told) = &mut peer.told
                && !peer.frozen
                && now >= told.at + REPEAT_ACK_AFTER
            {
                told.at = now;
                messages.push((
                    GROUP_IDS[slot],
                    forge(told.magic, INPUT_ACK_KIND, &told.ack),
                ));
            }
        }
        self.repeated += messages.len() as u64;
        messages
    }

    /// What leaves this machine for `to`, lies included.
    fn outgoing(&mut self, message: &Message, to: usize) -> Message {
        if self.signal.is_none() && self.two_faced.is_none() {
            return message.clone();
        }
        let (magic, kind, body) = split(message);
        if kind != INPUT_KIND {
            return message.clone();
        }
        let (mut status, mut requested, start, ack, mut bytes): InputBody =
            bincode::deserialize(&body).unwrap();
        match self.signal {
            Some(Signal::Slot(slot)) => status[slot].0 = true,
            Some(Signal::Itself) => requested = true,
            None => {}
        }
        if self.two_faced.is_some() {
            let reference = self.own_inputs.get(&(start - 1)).copied().unwrap_or(0);
            let inputs = decode_inputs(reference, &bytes);
            self.own_inputs
                .extend((start..).zip(inputs.iter().copied()));
            if self.two_faced == Some(to) {
                let others: Vec<u16> = (start..)
                    .zip(inputs)
                    .map(|(frame, input)| other_face(frame, input))
                    .collect();
                bytes = encode_inputs(other_face(start - 1, reference), &others);
            }
        }
        forge(magic, INPUT_KIND, &(status, requested, start, ack, bytes))
    }
}

struct Tap {
    inner: MeshSocket,
    shared: Rc<RefCell<Envelope>>,
}

impl NonBlockingSocket<PeerId> for Tap {
    fn send_to(&mut self, message: &Message, to: &PeerId) {
        let mut shared = self.shared.borrow_mut();
        let sent = shared.outgoing(message, slot_of(*to));
        let at = shared.clock();
        let repeats_acks = shared.repeats_acks;
        let peer = &mut shared.peers[slot_of(*to)];
        if repeats_acks
            && let Some((magic, ack)) = ack_of(&sent)
            && ack != NULL_FRAME
        {
            peer.told = Some(Told { magic, ack, at });
        }
        if !peer.watched {
            self.inner.send_to(&sent, to);
            return;
        }
        let (_, kind, body) = split(message);
        let ack = match kind {
            INPUT_KIND => {
                let (_, _, start, ack, bytes): InputBody = bincode::deserialize(&body).unwrap();
                let count = decode_inputs(0, &bytes).len() as Frame;
                peer.sent_through = peer.sent_through.max(Some(start + count - 1));
                Some(ack)
            }
            INPUT_ACK_KIND => Some(bincode::deserialize(&body).unwrap()),
            _ => None,
        };
        peer.acked = peer.acked.max(ack);
        if !peer.frozen {
            self.inner.send_to(&sent, to);
        }
    }

    fn receive_all_messages(&mut self) -> Vec<(PeerId, Message)> {
        let mut shared = self.shared.borrow_mut();
        let shared = &mut *shared;
        if shared.repeats_acks {
            for (to, message) in shared.repeat_acks() {
                self.inner.send_to(&message, &to);
            }
        }
        let mut messages = Vec::new();
        for (from, message) in self.inner.receive_all_messages() {
            let players = shared.peers.len();
            let peer = &mut shared.peers[slot_of(from)];
            if peer.frozen {
                peer.dropped += 1;
                continue;
            }
            if !peer.watched && !shared.deaf_to_pings {
                messages.push((from, message));
                continue;
            }
            let (magic, kind, body) = split(&message);
            if shared.deaf_to_pings && kind == QUALITY_REPLY_KIND {
                continue;
            }
            if !peer.watched {
                messages.push((from, message));
                continue;
            }
            let known = peer.last();
            assert!(peer.magic.is_none_or(|known| known == magic));
            peer.magic = Some(magic);
            let message = match kind {
                INPUT_KIND => {
                    let (mut status, mut requested, start, ack, bytes): InputBody =
                        bincode::deserialize(&body).unwrap();
                    if shared.clears_signals {
                        let signals = usize::from(requested)
                            + status
                                .iter()
                                .filter(|(disconnected, _)| *disconnected)
                                .count();
                        shared.cleared += signals as u64;
                        requested = false;
                        for (disconnected, _) in &mut status {
                            *disconnected = false;
                        }
                    }
                    peer.their_ack = peer.their_ack.max(Some(ack));
                    if peer.spectates || peer.muted_after.is_some_and(|after| known >= after) {
                        // Ses entrées ne comptent plus, ou sont retenues : seul son accusé passe.
                        forge(magic, INPUT_ACK_KIND, &ack)
                    } else {
                        assert!(start >= 0 && status.len() == players, "read by GGRS");
                        peer.read_inputs(start, &bytes);
                        forge(magic, INPUT_KIND, &(status, requested, start, ack, bytes))
                    }
                }
                INPUT_ACK_KIND => {
                    let ack: Frame = bincode::deserialize(&body).unwrap();
                    peer.their_ack = peer.their_ack.max(Some(ack));
                    message
                }
                QUALITY_REPORT_KIND => {
                    let (advantage, ping): (i16, u128) = bincode::deserialize(&body).unwrap();
                    peer.advantage = Some(advantage);
                    let told = if peer.spectates { 0 } else { advantage };
                    forge(magic, QUALITY_REPORT_KIND, &(told, ping))
                }
                _ => message,
            };
            // Ce que GGRS ne saura pas décoder ne lui apporte rien, et ne remplit pas sa file.
            let (slot, last) = (slot_of(from), peer.last());
            if shared.guarded && last > known && !shared.admits(slot, last) {
                break;
            }
            messages.push((from, message));
        }
        for (from, message) in std::mem::take(&mut shared.forged) {
            let slot = slot_of(from);
            let last = shared.peers[slot].last();
            if !shared.guarded || shared.admits(slot, last) {
                messages.push((from, message));
            }
        }
        messages
    }
}

impl Envelope {
    /// Forges the message with the inputs of `slot` after the last one GGRS has, through frame
    /// `through`, as `source` gives them, and acknowledging our own inputs through `ack`. An
    /// error is the first frame `source` does not have.
    fn feed(
        &mut self,
        slot: usize,
        through: Frame,
        ack: Option<Frame>,
        fault: Fault,
        source: impl Fn(Frame) -> Option<u16>,
    ) -> Result<(), Frame> {
        let players = self.peers.len();
        let peer = &mut self.peers[slot];
        let received = peer.last();
        if through <= received {
            return Ok(());
        }
        let inputs: Vec<u16> = (received + 1..=through)
            .map(|frame| source(frame).ok_or(frame))
            .collect::<Result<_, _>>()?;
        let reference = match fault {
            Fault::BlankReference => 0,
            _ => peer.inputs.get(&received).copied().unwrap_or(0),
        };
        let magic = match fault {
            Fault::WrongMagic => peer.magic.unwrap().wrapping_add(1),
            _ => peer.magic.unwrap(),
        };
        let body: InputBody = (
            vec![(false, NULL_FRAME); players],
            false,
            received + 1,
            ack.unwrap_or(NULL_FRAME),
            encode_inputs(reference, &inputs),
        );
        self.forged
            .push((GROUP_IDS[slot], forge(magic, INPUT_KIND, &body)));
        if fault != Fault::WrongMagic {
            peer.inputs.extend((received + 1..).zip(inputs));
        }
        Ok(())
    }

    fn neutral_quality(&mut self, slot: usize) {
        let magic = self.peers[slot].magic.unwrap();
        let message = forge(magic, QUALITY_REPORT_KIND, &(0i16, 0u128));
        self.forged.push((GROUP_IDS[slot], message));
    }
}

/// What the survivors agreed on: enough for a machine that got nothing else.
#[derive(Clone, Debug)]
struct Decision {
    /// Last frame played with the inputs of the leaver.
    last: Frame,
    /// Its inputs, from the last one the least served machine has, through `last`.
    inputs: BTreeMap<Frame, u16>,
}

/// A takeover, as one machine applies it.
#[derive(Clone, Debug)]
struct Bot {
    last: Frame,
    fill: BTreeMap<Frame, u16>,
    marker: u16,
}

impl Bot {
    fn input(&self, frame: Frame) -> Option<u16> {
        if frame > self.last {
            return Some(self.marker);
        }
        // Les images 0 et 1 ne sont jamais envoyées : le délai d'entrée les laisse vides.
        let blank = (frame < INPUT_DELAY as Frame).then_some(0);
        self.fill.get(&frame).copied().or(blank)
    }
}

/// How the marker is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MarkerRule {
    /// The rule of the spec: against the prediction made from input `L`, which every machine
    /// has. The same marker everywhere.
    PredictionFromTheDecision,
    /// Against the prediction made from the last input this machine received. The machines may
    /// choose different markers.
    OwnPrediction,
    /// Wrong: always `BOT`.
    Constant,
    /// Wrong: against the last input itself, not what GGRS predicts from it.
    LastInput,
}

/// A marker GGRS cannot have predicted from `last_input` (none: it predicts the empty input).
fn marker_against(last_input: Option<u16>) -> u16 {
    let predicted = last_input.map_or(NetInput::default(), |input| {
        HeldPredictor::predict(NetInput(input))
    });
    if predicted == NetInput(BOT) {
        BOT_BIS
    } else {
        BOT
    }
}

// ------------------------------------------------------------------------------------------
// Scenarios.
// ------------------------------------------------------------------------------------------

/// The piece of the mechanism taken away.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Fault {
    #[default]
    None,
    /// No injection at all: every survivor calls `disconnect_player`, as GGRS intends.
    PlainGgrs,
    /// No filling: every survivor starts the bot after the last input it received itself.
    OwnLast,
    /// The empty input in place of the marker.
    EmptyMarker,
    /// The forged messages acknowledge nothing.
    NoAck,
    /// No neutral quality report.
    FrozenAdvantage,
    /// The first forged input is coded against the empty input.
    BlankReference,
    /// A magic number of another connection.
    WrongMagic,
    /// The decision carries `L` alone: a machine fills with the reports it can still ask for.
    BareDecision,
    /// Of two contradictory reports, the first one is believed.
    FirstReport,
    /// Reports of 32 inputs.
    ShortReports,
    /// The disconnections announced by a peer reach GGRS.
    KeepsSignals,
    /// The acknowledgements of an eliminated player still connected are forged.
    ForgedAcks,
    /// An eliminated player is never given up, however long it is silent.
    EndlessSpectator,
    /// The machine of an eliminated player plays one step per tour, even when late.
    NoCatchUp,
    /// No rule A: GGRS is given whatever arrives.
    NoQueueGuard,
    /// No rule D: only GGRS acknowledges.
    NoRepeatedAck,
    /// Rule D counts in frames of the session instead of tours.
    RepeatByFrame,
    /// No rule C: the reports are drawn from what GGRS was given, forged inputs included.
    ForgedReports,
    /// An eliminated player given up does not enter `G`: each machine keeps it to itself.
    LocalGivingUp,
}

#[derive(Clone, Copy, Debug)]
enum When {
    /// When the first machine that stays has simulated this many steps.
    Step(u32),
    /// This many tours after the first departure.
    ToursAfterFirst(u64),
    /// This many tours after the decision on the first departure.
    ToursAfterDecision(u64),
    /// This many tours after the machine of the eliminated player simulated the step of its
    /// elimination, and not before another machine has confirmed it.
    ToursAfterElimination(u64),
    /// This many tours after a first machine gave the eliminated player up.
    ToursAfterGivingUp(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum How {
    /// The leaver's links are cut one after the other, so that each other machine still present
    /// (ascending slots) receives this many frames more than the least served.
    Gaps(Vec<u32>),
    /// The process is killed: no longer called, but its messages on their way arrive.
    Killed,
    /// Only the link with this slot is cut; both keep playing with the others until everyone is
    /// stuck, then the leaver is replaced. It is still called afterwards.
    LinkWith(usize),
    /// Eliminated, and given up by a machine: it enters `G`, whatever `when` says. It is still
    /// called afterwards.
    GivenUp,
}

#[derive(Clone, Debug)]
struct Leave {
    slot: usize,
    when: When,
    how: How,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Paced {
    Never,
    UntilTheDeparture,
    Always,
}

/// What the leavers press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Habit {
    #[default]
    Plays,
    /// Touches nothing.
    Idle,
    /// Never lets go of the jump button: none of its inputs is empty.
    Presses,
    /// Sends these two values in turn: markers (hostile, or a corrupted input).
    Forges([u16; 2]),
}

/// A player eliminated at step `step` (every step after it ignores its inputs), whose machine
/// stays to watch.
#[derive(Clone, Debug)]
struct Eliminated {
    slot: usize,
    step: u32,
    /// Its machine is not called from this step of the others, for this many of their steps.
    pauses: Vec<(u32, u32)>,
    /// Its machine is expected to see the show to its end.
    watches: bool,
}

/// One direction of one link, cut for a while.
#[derive(Clone, Debug)]
struct Cut {
    from: usize,
    to: usize,
    /// Step of the reference machine at which it is cut.
    step: u32,
    tours: u64,
}

/// Once `to` has the input of frame `after` of `from`, it receives no more of them, so that it
/// falls behind. The acknowledgements still pass: without them `from` would soon be unable to
/// decode `to`, and nobody could confirm anything. Over at the first decision.
#[derive(Clone, Debug)]
struct Mute {
    from: usize,
    to: usize,
    after: Frame,
}

#[derive(Clone, Debug)]
struct Scenario {
    name: String,
    players: usize,
    link: LinkSettings,
    leaves: Vec<Leave>,
    habit: Habit,
    /// Most tours, drawn per survivor, before it freezes the leaver, then before it applies the
    /// decision.
    freeze_within: u32,
    deliver_within: u32,
    /// Frames the virtual player is kept ahead of the current frame.
    lead: Frame,
    /// This survivor is not called for this many tours from the first departure.
    paused: Option<(usize, u64)>,
    /// The first leaver starts when the others are at this step (at most `MAX_PREDICTION`, where
    /// they wait for it), and its lateness is reported.
    late: u64,
    /// Delay of the links from the leavers, when it is not the one of `link`.
    leaver_delay: Option<u32>,
    /// A few real milliseconds per tour: GGRS repeats itself and announces the advances every
    /// 200 ms.
    paced: Paced,
    marker: MarkerRule,
    eliminated: Option<Eliminated>,
    /// The machine of this slot announces a disconnection from this step on.
    signals: Option<(usize, u32, Signal)>,
    /// The first leaver sends this slot other inputs than to the rest.
    two_faced: Option<usize>,
    /// Least tours before a machine other than the one that decides learns the decision.
    deliver_after: u32,
    /// Gap obtained for each leaver, when it is not the widest one asked for.
    gaps: Option<Vec<u32>>,
    /// Every machine follows rules A and D (task 1b). Off in the scenarios of task 1.
    guarded: bool,
    cuts: Vec<Cut>,
    mutes: Vec<Mute>,
    /// Steps every survivor must confirm after the last takeover or elimination.
    life: u32,
    fault: Fault,
    seed: u64,
}

impl Scenario {
    fn new(name: impl Into<String>, players: usize, leaves: Vec<Leave>) -> Self {
        Scenario {
            name: name.into(),
            players,
            link: LinkSettings::default(),
            leaves,
            habit: Habit::Plays,
            freeze_within: 0,
            deliver_within: 6,
            lead: INPUT_DELAY as Frame,
            paused: None,
            late: 0,
            leaver_delay: None,
            paced: Paced::Never,
            marker: MarkerRule::PredictionFromTheDecision,
            eliminated: None,
            signals: None,
            two_faced: None,
            deliver_after: 0,
            gaps: None,
            guarded: false,
            cuts: Vec::new(),
            mutes: Vec::new(),
            life: LIFE,
            fault: Fault::None,
            seed: 13,
        }
    }

    /// One leaver, the last received frames spread from 0 to `gap` over the survivors.
    fn gap(players: usize, slot: usize, gap: u32) -> Self {
        let how = How::Gaps(spread(players - 1, gap));
        let when = When::Step(LEAVE_STEP);
        Scenario::new(
            format!("{players} players, gap {gap}"),
            players,
            vec![Leave { slot, when, how }],
        )
    }

    fn with(mut self, fault: Fault) -> Self {
        self.fault = fault;
        self.name = format!("{} [{fault:?}]", self.name);
        self
    }
}

/// `0` for the first of `count` survivors, `gap` for the last, evenly between.
fn spread(count: usize, gap: u32) -> Vec<u32> {
    (0..count as u32)
        .map(|rank| gap * rank / (count as u32 - 1))
        .collect()
}

/// What went wrong on a survivor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Wrong {
    Panicked,
    /// A confirmed step differs from the game played straight through.
    Diverged,
    DesyncDetected,
    ConfirmedReplayed,
    TooDeep,
    Disconnected,
    /// It did not confirm `Scenario::life` steps after the last takeover or elimination.
    Stuck,
    /// An input of the leaver is nowhere to be found.
    MissingInput,
    /// Two reports disagree on an input of the leaver: the session stops.
    Contradiction,
    /// The replaced player alone is enough for GGRS to advise waiting, every 60 frames.
    HeldBack,
    /// Rule A: the machine stopped itself before its input queues overflow.
    QueueGuard,
}

struct Machine<G: MiniGame + 'static> {
    slot: usize,
    session: P2PSession<SbConfig<G>>,
    envelope: Rc<RefCell<Envelope>>,
    game: G,
    /// `history[s - 1]`: step `s`, as last simulated.
    history: Vec<(Vec<StepInput>, u64)>,
    confirmed: u32,
    /// Slot of the eliminated player, and the step of its elimination.
    out: Option<(usize, u32)>,
    /// By slot.
    bots: Vec<Option<Bot>>,
    /// First step this machine played with the bot of each slot, in the final history.
    first_bot_step: Vec<Option<u32>>,
    wrong: Vec<(Wrong, String)>,
    deepest: Frame,
    /// Resimulated from before the leaver's first missing input in the call that got the
    /// decision: someone else's misprediction, corrected together with the takeover.
    merged_rollback: bool,
    /// Desynchronizations GGRS sees with a player already gone: see
    /// `the_checksums_of_a_gone_player_raise_a_false_alarm`.
    false_alarms: Vec<Frame>,
    crashed: bool,
    /// Tour at which the machine stopped, by rule A or a panic.
    stopped_at: Option<u64>,
    /// Tour at which this machine gave up the eliminated player.
    gave_up_at: Option<u64>,
    /// Most of our inputs the eliminated player left unacknowledged.
    most_unacked: Frame,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Here,
    /// Its links are being cut.
    Falling,
    Gone,
    Decided,
    /// Two reports contradict each other: every machine stops there.
    Contradicted,
}

/// What was true when a player left, then when the reports about it were taken: shows that the
/// situation a scenario aims at did occur.
#[derive(Clone, Debug, Default)]
struct Exit {
    gone_at: u64,
    /// Tours since its machine simulated the step of its elimination, and steps past it.
    tours: u64,
    steps: u32,
    /// Machines that had confirmed its elimination when it left.
    confirmed_then: Vec<usize>,
    /// Machines that had put the eliminated player in `G` when this one left.
    frozen_out: Vec<usize>,
    /// Survivors that had confirmed its elimination when the reports were taken, and the others.
    confirmed: Vec<usize>,
    behind: Vec<usize>,
    /// Inputs it sent past its elimination that were not empty.
    pressed: usize,
    /// Frames one survivor forged and another really received, with another input.
    contested: Vec<Frame>,
    /// Slots whose report the decision still waited for, the last time it was tried.
    waits_for: Vec<usize>,
}

struct Leaver {
    leave: Leave,
    exit: Exit,
    /// First input two reports disagree on.
    contradiction: String,
    phase: Phase,
    gone_at: u64,
    decided_at: u64,
    /// By slot: tour from which the machine freezes the leaver, then applies the decision.
    freeze_at: Vec<u64>,
    deliver_at: Vec<u64>,
    /// Slot of the machine that decided. The others adopt its decision.
    decider: usize,
    decision: Decision,
    /// Last inputs received by each survivor, as reported at the decision.
    reports: BTreeMap<usize, BTreeMap<Frame, u16>>,
    /// Last frame received by each survivor, as reported at the decision.
    reported: BTreeMap<usize, Frame>,
}

struct Outcome {
    name: String,
    players: usize,
    /// By leaver.
    exits: Vec<Exit>,
    /// Slots the bot played, on any survivor.
    bots: Vec<usize>,
    /// By leaver, in the order of the scenario: slot, `L`, last frame reported by each survivor.
    takeovers: Vec<(usize, Frame, BTreeMap<usize, Frame>)>,
    wrong: Vec<(usize, Wrong, String)>,
    deepest: Frame,
    /// Weight of the first leaver in the wait advice of each survivor, when it left late.
    weights: Vec<i32>,
    merged_rollback: bool,
    /// Survivors that saw a desynchronization with a player already gone.
    false_alarms: usize,
    /// Disconnections announced by a peer and cleared, over all survivors.
    cleared: u64,
    /// Messages of a frozen player dropped, over all survivors.
    dropped: u64,
    /// Highest advantage a survivor held for the first leaver when it froze it.
    frozen_advantage: Option<i16>,
    /// By machine: tour at which it gave up the eliminated player.
    gave_up: BTreeMap<usize, u64>,
    /// Tour at which the machine of the eliminated player stopped, by rule A or a panic.
    spectator_stopped_at: Option<u64>,
    /// Most inputs a machine had sent the eliminated player without an acknowledgement.
    most_unacked: Frame,
    /// Widest distance from `c` to the last frame of a message its GGRS was given.
    widest: Frame,
    /// Steps it was behind when the reference machine reached its last one.
    late: u32,
    /// Acknowledgements it repeated.
    repeated: u64,
}

impl Outcome {
    fn gap(&self, leaver: usize) -> u32 {
        let reported = &self.takeovers[leaver].2;
        let least = reported.values().min().unwrap();
        (reported.values().max().unwrap() - least) as u32
    }

    fn has(&self, wrong: Wrong) -> bool {
        self.wrong.iter().any(|&(_, kind, _)| kind == wrong)
    }

    /// No failure, and not one false alarm.
    fn assert_holds(&self) {
        self.assert_holds_with_alarms(0..=0);
    }

    /// No failure, and a false alarm on this many survivors.
    fn assert_holds_with_alarms(&self, expected: RangeInclusive<usize>) {
        assert!(self.wrong.is_empty(), "{}: {:#?}", self.name, self.wrong);
        assert!(
            expected.contains(&self.false_alarms),
            "{}: false alarm on {} survivors, expected {expected:?}",
            self.name,
            self.false_alarms
        );
    }

    /// Exactly these failures on `slot`, and none elsewhere.
    fn assert_only(&self, slot: usize, expected: &[Wrong]) {
        let mut got: Vec<Wrong> = self.wrong.iter().map(|&(_, kind, _)| kind).collect();
        got.sort_unstable();
        got.dedup();
        let elsewhere = self.wrong.iter().any(|&(s, _, _)| s != slot);
        assert!(
            !elsewhere && got == expected,
            "{}: expected {expected:?} on slot {slot} only, got {:#?}",
            self.name,
            self.wrong
        );
    }

    fn assert_fails_with(&self, expected: Wrong) {
        assert!(
            self.has(expected),
            "{}: expected {expected:?}, got {:#?}",
            self.name,
            self.wrong
        );
    }
}

/// The bot of the experiment: pure, and different as soon as the state is.
fn bot_input<G: MiniGame>(game: &G, slot: usize) -> StepInput {
    let mut draw = Draw(game.checksum() ^ (slot as u64 + 1).wrapping_mul(0x9e37_79b9));
    let mut input = StepInput::default();
    let phase = game.step() / 24 + slot as u32;
    input.direction.horizontal =
        [Horizontal::Left, Horizontal::Right, Horizontal::None][phase as usize % 3];
    input.jump.pressed = draw.below(12) == 0;
    input.jump.held = draw.below(3) != 0;
    input.action.pressed = draw.below(16) == 0;
    input
}

fn slot_of(id: PeerId) -> usize {
    GROUP_IDS.iter().position(|&known| known == id).unwrap()
}

fn panic_message(panic: &Box<dyn Any + Send>) -> String {
    panic
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| panic.downcast_ref::<&str>().map(|text| (*text).to_owned()))
        .unwrap_or_default()
}

struct Experiment<G: MiniGame + 'static> {
    scenario: Scenario,
    fresh: G,
    mesh: MemoryMesh,
    machines: Vec<Machine<G>>,
    leavers: Vec<Leaver>,
    /// `inputs[f][slot]`: what the player gives at current frame `f`, played at frame `f + 2`.
    inputs: Vec<Vec<NetInput>>,
    draw: Draw,
    /// Tours in a row without a new step anywhere, and the instant of the last new step.
    idle: u32,
    progress_at: Instant,
    /// By cut of the scenario: tour at which it started.
    cut_at: Vec<Option<u64>>,
    /// Steps the eliminated player is behind, as long as the reference machine plays.
    late: u32,
    /// Tour at which the eliminated player was seen at the step of its elimination.
    out_at: Option<u64>,
}

impl<G: MiniGame + 'static> Experiment<G> {
    fn new(scenario: Scenario, fresh: G) -> Self {
        let players = scenario.players;
        let ids = &GROUP_IDS[..players];
        // La poignée de main se fait sans perte : ses relances suivent l'horloge réelle.
        let (mesh, sockets) = MemoryMesh::new(ids, LinkSettings::default(), scenario.seed).unwrap();
        let mut machines: Vec<Machine<G>> = sockets
            .into_iter()
            .enumerate()
            .map(|(slot, socket)| new_machine(slot, players, socket, fresh.clone()))
            .collect();
        for leave in &scenario.leaves {
            for machine in &machines {
                machine.envelope.borrow_mut().peers[leave.slot].watched = true;
            }
        }
        for machine in &mut machines {
            machine.out = scenario.eliminated.as_ref().map(|out| (out.slot, out.step));
            let mut envelope = machine.envelope.borrow_mut();
            envelope.deaf_to_pings = scenario.late > 0;
            envelope.clears_signals = scenario.fault != Fault::KeepsSignals;
            envelope.guarded = scenario.guarded;
            envelope.keeps_queue = scenario.guarded && scenario.fault != Fault::NoQueueGuard;
            envelope.counts_frames = scenario.fault == Fault::RepeatByFrame;
            envelope.repeats_acks = scenario.guarded && scenario.fault != Fault::NoRepeatedAck;
            let others = scenario.eliminated.iter().map(|out| out.slot);
            if scenario.guarded {
                // La garde lit les entrées de tous les pairs.
                for peer in &mut envelope.peers {
                    peer.watched = true;
                }
            }
            for mute in scenario.mutes.iter().filter(|m| m.to == machine.slot) {
                envelope.peers[mute.from].muted_after = Some(mute.after);
            }
            for slot in others.chain(scenario.signals.map(|(slot, ..)| slot)) {
                envelope.peers[slot].watched = true;
            }
            if scenario.leaves.first().map(|leave| leave.slot) == Some(machine.slot) {
                envelope.two_faced = scenario.two_faced;
            }
        }
        let mut inputs: Vec<Vec<NetInput>> =
            drawn_inputs(INPUT_SEED ^ scenario.seed, players, 1400)
                .into_iter()
                .map(|step| step.into_iter().map(NetInput::from).collect())
                .collect();
        for leave in &scenario.leaves {
            for (frame, step) in inputs.iter_mut().enumerate() {
                match scenario.habit {
                    Habit::Plays => {}
                    Habit::Idle => step[leave.slot] = NetInput::default(),
                    Habit::Presses => step[leave.slot].0 |= HELD_JUMP,
                    Habit::Forges(values) => step[leave.slot] = NetInput(values[frame % 2]),
                }
            }
        }
        let leavers = scenario
            .leaves
            .iter()
            .map(|leave| Leaver {
                leave: leave.clone(),
                exit: Exit::default(),
                contradiction: String::new(),
                phase: Phase::Here,
                gone_at: 0,
                decided_at: 0,
                freeze_at: vec![0; players],
                deliver_at: vec![0; players],
                decider: 0,
                decision: Decision {
                    last: NULL_FRAME,
                    inputs: BTreeMap::new(),
                },
                reports: BTreeMap::new(),
                reported: BTreeMap::new(),
            })
            .collect();
        Experiment {
            cut_at: vec![None; scenario.cuts.len()],
            late: 0,
            out_at: None,
            draw: Draw(scenario.seed),
            scenario,
            fresh,
            mesh,
            machines,
            leavers,
            inputs,
            idle: 0,
            progress_at: Instant::now(),
        }
    }

    /// Machines whose result is judged: those that never leave.
    fn staying(&self) -> Vec<usize> {
        (0..self.scenario.players)
            .filter(|&slot| self.leavers.iter().all(|l| l.leave.slot != slot))
            .collect()
    }

    /// Slots not gone at this moment.
    fn present(&self) -> Vec<usize> {
        (0..self.scenario.players)
            .filter(|&slot| {
                self.leavers.iter().all(|l| {
                    l.leave.slot != slot || matches!(l.phase, Phase::Here | Phase::Falling)
                })
            })
            .collect()
    }

    fn last_received(&self, machine: usize, of: usize) -> Frame {
        self.machines[machine].envelope.borrow().peers[of].last()
    }

    fn gone(&mut self, index: usize) {
        let tour = self.mesh.tour();
        let players = self.scenario.players;
        let within = self.scenario.freeze_within;
        let freeze_at = (0..players)
            .map(|_| tour + u64::from(self.draw.below(within + 1)))
            .collect();
        let slot = self.leavers[index].leave.slot;
        let mut exit = Exit {
            gone_at: tour,
            ..Exit::default()
        };
        if let Some(out) = &self.scenario.eliminated {
            let others = || self.machines.iter().filter(|m| m.slot != slot);
            exit.tours = self.out_at.map_or(0, |at| tour - at);
            exit.steps = self.machines[slot].game.step().saturating_sub(out.step);
            // À l'image courante `f`, une machine a envoyé ses entrées jusqu'à `f + 1`.
            let first = out.step as usize - INPUT_DELAY;
            let given = self
                .inputs
                .iter()
                .skip(first)
                .take(exit.steps as usize + INPUT_DELAY);
            exit.pressed = given
                .filter(|step| step[slot] != NetInput::default())
                .count();
            exit.confirmed_then = others()
                .filter(|m| m.confirmed >= out.step)
                .map(|m| m.slot)
                .collect();
            exit.frozen_out = others()
                .filter(|m| m.envelope.borrow().peers[out.slot].frozen)
                .map(|m| m.slot)
                .collect();
        }
        let leaver = &mut self.leavers[index];
        leaver.exit = exit;
        leaver.phase = Phase::Gone;
        leaver.gone_at = tour;
        leaver.freeze_at = freeze_at;
    }

    /// Between two tours: makes the departures, and decides once every machine still present has
    /// frozen the leaver.
    fn referee(&mut self) {
        let tour = self.mesh.tour();
        let gave_up_at = self.machines.iter().filter_map(|m| m.gave_up_at).min();
        let mut out_confirmed = false;
        if let Some(out) = &self.scenario.eliminated {
            if self.machines[out.slot].game.step() >= out.step {
                self.out_at.get_or_insert(tour);
            }
            let mut others = self.machines.iter().filter(|m| m.slot != out.slot);
            out_confirmed = others.any(|m| m.confirmed >= out.step);
        }
        for index in 0..self.leavers.len() {
            let Leave { slot, when, how } = self.leavers[index].leave.clone();
            if self.leavers[index].phase == Phase::Here {
                let first = &self.leavers[0];
                let is_time = match when {
                    _ if how == How::GivenUp => {
                        gave_up_at.is_some() && self.scenario.fault != Fault::LocalGivingUp
                    }
                    When::ToursAfterElimination(tours) => {
                        out_confirmed && self.out_at.is_some_and(|at| tour >= at + tours)
                    }
                    When::ToursAfterGivingUp(tours) => {
                        gave_up_at.is_some_and(|at| tour >= at + tours)
                    }
                    When::Step(step) => self.machines[self.reference_machine()].game.step() >= step,
                    When::ToursAfterFirst(tours) => {
                        matches!(first.phase, Phase::Gone | Phase::Decided)
                            && tour >= first.gone_at + tours
                    }
                    When::ToursAfterDecision(tours) => {
                        first.phase == Phase::Decided && tour >= first.decided_at + tours
                    }
                };
                if !is_time {
                    continue;
                }
                self.leavers[index].phase = Phase::Falling;
                self.idle = 0;
                if let How::LinkWith(other) = how {
                    self.mesh
                        .set_pair_cut(GROUP_IDS[slot], GROUP_IDS[other], true)
                        .unwrap();
                }
            }
            if self.leavers[index].phase == Phase::Falling {
                match how {
                    How::Killed | How::GivenUp => self.gone(index),
                    How::LinkWith(_) if self.idle >= 3 => self.gone(index),
                    How::LinkWith(_) => {}
                    How::Gaps(gaps) => {
                        let others: Vec<usize> =
                            self.present().into_iter().filter(|&s| s != slot).collect();
                        let least = others
                            .iter()
                            .map(|&s| self.last_received(s, slot))
                            .min()
                            .unwrap();
                        let mut waiting = false;
                        for (&other, &gap) in others.iter().zip(&gaps) {
                            if self.last_received(other, slot) - least >= gap as Frame {
                                self.mesh
                                    .set_link_cut(GROUP_IDS[slot], GROUP_IDS[other], true)
                                    .unwrap();
                            } else {
                                waiting = true;
                            }
                        }
                        if !waiting || self.idle >= 5 {
                            self.mesh.set_end_cut(GROUP_IDS[slot], true).unwrap();
                            self.gone(index);
                        }
                    }
                }
            }
            // La décision est partie avec les seules machines qui l'avaient.
            let known = |s: usize| self.machines[s].bots[slot].is_some();
            if self.leavers[index].phase == Phase::Decided
                && tour > self.leavers[index].decided_at
                && !self.present().into_iter().any(known)
            {
                self.leavers[index].phase = Phase::Gone;
            }
            if self.leavers[index].phase == Phase::Gone {
                self.decide(index);
            }
        }
    }

    /// Takes the reports of the machines still present, if all of them have frozen the leaver and
    /// hear each other: a machine drops the reports of whoever it has frozen.
    fn decide(&mut self, index: usize) {
        let slot = self.leavers[index].leave.slot;
        let present = self.present();
        let has_frozen = |s: usize, of: usize| self.machines[s].envelope.borrow().peers[of].frozen;
        let waits_for: Vec<usize> = (present.iter().copied())
            .filter(|&s| !has_frozen(s, slot) || present.iter().any(|&o| has_frozen(o, s)))
            .collect();
        self.leavers[index].exit.waits_for.clone_from(&waits_for);
        if !waits_for.is_empty() {
            return;
        }
        self.look_at_the_elimination(index, &present);
        let fault = self.scenario.fault;
        let kept = match fault {
            Fault::ShortReports => 32,
            _ => REPORT_INPUTS,
        };
        // Par image : la première machine qui la rapporte, et l'entrée.
        let mut pool: BTreeMap<Frame, (usize, u16)> = BTreeMap::new();
        let mut contradiction = None;
        let mut reports = BTreeMap::new();
        let mut reported = BTreeMap::new();
        for &s in &present {
            let envelope = self.machines[s].envelope.borrow();
            let peer = &envelope.peers[slot];
            let (source, last) = match fault {
                Fault::ForgedReports => (&peer.inputs, peer.last()),
                _ => (&peer.real, peer.last_real()),
            };
            let report: BTreeMap<Frame, u16> = source
                .iter()
                .rev()
                .take(kept)
                .map(|(&frame, &input)| (frame, input))
                .collect();
            for (&frame, &input) in &report {
                let (by, first) = *pool.entry(frame).or_insert((s, input));
                if first != input {
                    contradiction.get_or_insert_with(|| {
                        format!("frame {frame}: {first} from slot {by}, {input} from slot {s}")
                    });
                }
                if self.scenario.two_faced.is_none() && fault != Fault::ForgedReports {
                    // Critère 3 : ce que l'enveloppe a décodé est ce que le joueur a donné.
                    let given = usize::try_from(frame).unwrap() - INPUT_DELAY;
                    assert_eq!(NetInput(input), self.inputs[given][slot], "frame {frame}");
                }
            }
            reported.insert(s, last);
            reports.insert(s, report);
        }
        let tour = self.mesh.tour();
        let (after, within) = (self.scenario.deliver_after, self.scenario.deliver_within);
        let mut deliver_at: Vec<u64> = (0..self.scenario.players)
            .map(|_| tour + u64::from(after + self.draw.below(within + 1)))
            .collect();
        // Celle qui décide l'applique aussitôt.
        deliver_at[present[0]] = tour;
        let leaver = &mut self.leavers[index];
        let least = *reported.values().min().unwrap();
        leaver.decision = Decision {
            last: *reported.values().max().unwrap(),
            inputs: (pool.split_off(&least).into_iter())
                .map(|(frame, (_, input))| (frame, input))
                .collect(),
        };
        leaver.decider = present[0];
        leaver.reports = reports;
        leaver.reported = reported;
        leaver.deliver_at = deliver_at;
        leaver.decided_at = tour;
        leaver.phase = if contradiction.is_some() && fault != Fault::FirstReport {
            Phase::Contradicted
        } else {
            Phase::Decided
        };
        leaver.contradiction = contradiction.unwrap_or_default();
        for mute in &self.scenario.mutes {
            self.machines[mute.to].envelope.borrow_mut().peers[mute.from].muted_after = None;
        }
    }

    /// Notes what the reports about the eliminated player, now leaving, are drawn from.
    fn look_at_the_elimination(&mut self, index: usize, present: &[usize]) {
        let slot = self.leavers[index].leave.slot;
        let Some(out) = self.scenario.eliminated.as_ref().filter(|o| o.slot == slot) else {
            return;
        };
        let (confirmed, behind) =
            (present.iter()).partition(|&&s| self.machines[s].confirmed >= out.step);
        let mut contested = BTreeSet::new();
        for &s in present {
            let envelope = self.machines[s].envelope.borrow();
            let peer = &envelope.peers[slot];
            for (&frame, &forged) in peer.inputs.range(peer.last_real() + 1..) {
                let differs = |&o: &usize| {
                    let other = self.machines[o].envelope.borrow();
                    let real = other.peers[slot].real.get(&frame).copied();
                    real.is_some_and(|real| real != forged)
                };
                if present.iter().any(differs) {
                    contested.insert(frame);
                }
            }
        }
        let exit = &mut self.leavers[index].exit;
        exit.confirmed = confirmed;
        exit.behind = behind;
        exit.contested = contested.into_iter().collect();
    }

    /// Before a call of machine `index`: freezes, applies decisions, keeps the virtual players
    /// ahead. Returns the leavers' first missing frames for the decisions applied now.
    fn prepare(&mut self, index: usize) -> Vec<Frame> {
        let tour = self.mesh.tour();
        let present = self.present();
        let Scenario {
            fault,
            lead,
            marker,
            ..
        } = self.scenario;
        let machine = &mut self.machines[index];
        machine.envelope.borrow_mut().tour = tour;
        let mut taken_over = Vec::new();
        for leaver in &self.leavers {
            let slot = leaver.leave.slot;
            if slot == machine.slot || !matches!(leaver.phase, Phase::Gone | Phase::Decided) {
                continue;
            }
            let mut envelope = machine.envelope.borrow_mut();
            if tour >= leaver.freeze_at[machine.slot] {
                envelope.peers[slot].frozen = true;
            }
            if leaver.phase != Phase::Decided || tour < leaver.deliver_at[machine.slot] {
                continue;
            }
            if machine.bots[slot].is_none() {
                let own_last = envelope.peers[slot].last();
                taken_over.push(own_last + 1);
                let own_input = envelope.peers[slot].inputs.get(&own_last).copied();
                let decision = &leaver.decision;
                let fill = match fault {
                    // Rien que ce que les machines encore là, et celle-ci, ont reçu elles-mêmes.
                    Fault::BareDecision => leaver
                        .reports
                        .iter()
                        .filter(|(s, _)| present.contains(s))
                        .flat_map(|(_, report)| report.clone())
                        .collect(),
                    _ => decision.inputs.clone(),
                };
                machine.bots[slot] = Some(Bot {
                    last: if fault == Fault::OwnLast {
                        own_last
                    } else {
                        decision.last
                    },
                    fill,
                    marker: match marker {
                        _ if fault == Fault::EmptyMarker => 0,
                        MarkerRule::PredictionFromTheDecision => {
                            marker_against(decision.inputs.get(&decision.last).copied())
                        }
                        MarkerRule::OwnPrediction => marker_against(own_input),
                        MarkerRule::LastInput if own_input == Some(BOT) => BOT_BIS,
                        MarkerRule::LastInput | MarkerRule::Constant => BOT,
                    },
                });
                if fault == Fault::PlainGgrs {
                    // Refusé si un pair l'a déjà signalé : GGRS l'a alors déconnecté lui-même.
                    let _ = machine.session.disconnect_player(slot);
                } else if fault != Fault::FrozenAdvantage {
                    envelope.neutral_quality(slot);
                }
            }
            if fault != Fault::PlainGgrs {
                let through = machine.session.current_frame() + lead;
                let bot = machine.bots[slot].as_ref().unwrap();
                let ack = match fault {
                    Fault::NoAck => None,
                    _ => envelope.peers[slot].sent_through,
                };
                let fed = envelope.feed(slot, through, ack, fault, |frame| bot.input(frame));
                if let Err(frame) = fed {
                    machine.crashed = true;
                    let text = format!("frame {frame} of slot {slot}");
                    machine.wrong.push((Wrong::MissingInput, text));
                }
            }
        }
        if let Some((slot, step, signal)) = self.scenario.signals
            && slot == machine.slot
            && machine.game.step() >= step
        {
            machine.envelope.borrow_mut().signal = Some(signal);
        }
        machine.replace_eliminated(lead, fault);
        taken_over
    }

    /// One call of machine `index`. Returns whether a new step was simulated.
    fn call(&mut self, index: usize, target: u32) -> bool {
        if self.machines[index].crashed {
            return false;
        }
        let taken_over = self.prepare(index);
        if self.machines[index].crashed {
            return false;
        }
        let players = self.scenario.players;
        let machine = &mut self.machines[index];
        let before = machine.session.current_frame();
        let only_poll = machine.game.step() >= target;
        let result = catch_unwind(AssertUnwindSafe(|| {
            if only_poll {
                machine.session.poll_remote_clients();
                return Ok(Vec::new());
            }
            let input = self.inputs[usize::try_from(before).unwrap()][machine.slot];
            machine.session.add_local_input(machine.slot, input)?;
            machine.session.advance_frame()
        }));
        let requests = match result {
            Ok(Ok(requests)) => requests,
            Ok(Err(GgrsError::NotSynchronized)) => Vec::new(),
            Ok(Err(error)) => panic!("slot {}: {error}", machine.slot),
            Err(panic) => {
                machine.crashed = true;
                machine.stopped_at = Some(self.mesh.tour());
                machine.wrong.push((Wrong::Panicked, panic_message(&panic)));
                return false;
            }
        };
        // Règle A : la vraie session enverrait `Leave`, que l'essai n'a pas.
        let overflow = machine.envelope.borrow_mut().overflow.take();
        if let Some(text) = overflow {
            machine.crashed = true;
            machine.stopped_at = Some(self.mesh.tour());
            machine.wrong.push((Wrong::QueueGuard, text));
            return false;
        }
        if !only_poll {
            let (confirmed, current) = (
                machine.session.confirmed_frame(),
                machine.session.current_frame(),
            );
            let mut envelope = machine.envelope.borrow_mut();
            envelope.needed = confirmed.min(current);
            envelope.frame = current;
        }
        machine.read_events();
        machine.check_mirror(self.scenario.fault);

        let step = machine.game.step();
        for request in requests {
            if let GgrsRequest::LoadGameState { frame, .. } = &request {
                machine.deepest = machine.deepest.max(before - frame);
                machine.merged_rollback |= taken_over.iter().any(|first| frame < first);
            }
            machine.apply(players, request);
        }
        if !only_poll {
            let through = u32::try_from(machine.session.confirmed_frame() + 1).unwrap_or(0);
            machine.confirmed = machine.confirmed.max(through.min(machine.game.step()));
        }
        machine.game.step() > step
    }

    /// The first machine that stays and plays: the clock of the scenarios.
    fn reference_machine(&self) -> usize {
        let out = self.scenario.eliminated.as_ref().map(|out| out.slot);
        let mut staying = self.staying().into_iter();
        staying.find(|&slot| Some(slot) != out).unwrap()
    }

    /// Whether the machine of an eliminated player is late: nobody waits for it, and its queues
    /// overflow if it never catches up.
    fn must_catch_up(&self, slot: usize) -> bool {
        let steps = self.machines[self.reference_machine()].game.step();
        self.scenario.fault != Fault::NoCatchUp
            && self.scenario.eliminated.as_ref().map(|out| out.slot) == Some(slot)
            && self.machines[slot].game.step() + 4 < steps
    }

    /// Whether machine `slot` is called at this tour.
    fn is_called(&self, slot: usize) -> bool {
        let tour = self.mesh.tour();
        let steps = self.machines[self.reference_machine()].game.step();
        if let Some(out) = &self.scenario.eliminated {
            let paused = |&(from, during): &(u32, u32)| (from..from + during).contains(&steps);
            if slot == out.slot && out.pauses.iter().any(paused) {
                return false;
            }
        }
        if let Some(first) = self.leavers.first() {
            if let Some((paused, tours)) = self.scenario.paused {
                let left = matches!(first.phase, Phase::Gone | Phase::Decided);
                if slot == paused && left && tour < first.gone_at + tours {
                    return false;
                }
            }
            if slot == first.leave.slot && u64::from(steps) < self.scenario.late {
                return false;
            }
        }
        self.present().contains(&slot)
            || self.leavers.iter().any(|leaver| {
                leaver.leave.slot == slot
                    && matches!(leaver.leave.how, How::LinkWith(_) | How::GivenUp)
            })
    }

    /// Starts and ends the cuts of the scenario.
    fn cut_links(&mut self) {
        let tour = self.mesh.tour();
        let steps = self.machines[self.reference_machine()].game.step();
        for (cut, since) in self.scenario.cuts.iter().zip(&mut self.cut_at) {
            let link = (GROUP_IDS[cut.from], GROUP_IDS[cut.to]);
            if since.is_none() && steps >= cut.step {
                *since = Some(tour);
                self.mesh.set_link_cut(link.0, link.1, true).unwrap();
            }
            if since.is_some_and(|since| tour == since.saturating_add(cut.tours)) {
                self.mesh.set_link_cut(link.0, link.1, false).unwrap();
            }
        }
    }

    fn tour(&mut self, target: u32) {
        self.cut_links();
        self.referee();
        let mut progress = false;
        for index in 0..self.machines.len() {
            if self.is_called(index) {
                progress |= self.call(index, target);
                if self.must_catch_up(index) {
                    progress |= self.call(index, target);
                }
            }
        }
        if let Some(out) = &self.scenario.eliminated {
            let steps = self.machines[self.reference_machine()].game.step();
            if steps < target {
                self.late = steps.saturating_sub(self.machines[out.slot].game.step());
            }
        }
        self.mesh.next_tour();
        if progress {
            self.idle = 0;
            self.progress_at = Instant::now();
        } else {
            self.idle += 1;
            // Un message perdu n'est renvoyé que sur l'horloge réelle de GGRS.
            if self.idle > 40 {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    fn handshake(&mut self) {
        let started = Instant::now();
        let running = |m: &Machine<G>| m.session.current_state() == SessionState::Running;
        while !self.machines.iter().all(running) {
            for machine in &mut self.machines {
                machine.session.poll_remote_clients();
            }
            self.mesh.next_tour();
            assert!(started.elapsed() < Duration::from_secs(10), "handshake");
        }
        self.mesh.set_defaults(self.scenario.link).unwrap();
        if let Some(delay_tours) = self.scenario.leaver_delay {
            let settings = LinkSettings {
                delay_tours,
                ..self.scenario.link
            };
            for leave in &self.scenario.leaves {
                for to in (0..self.scenario.players).filter(|&to| to != leave.slot) {
                    let (from, to) = (GROUP_IDS[leave.slot], GROUP_IDS[to]);
                    self.mesh
                        .set_link_settings(from, to, Some(settings))
                        .unwrap();
                }
            }
        }
        self.progress_at = Instant::now();
    }

    fn run(mut self) -> Outcome {
        let started = Instant::now();
        self.handshake();
        let staying = self.staying();
        // Un témoin qui se bloque est jugé vite ; sinon, large devant les relances de GGRS.
        let patience = match self.scenario.fault {
            Fault::None => Duration::from_secs(10),
            _ => Duration::from_millis(700),
        };
        loop {
            let phase = |phase| move |l: &Leaver| l.phase == phase;
            if self.leavers.iter().any(phase(Phase::Contradicted)) {
                break;
            }
            let decided = self.leavers.iter().all(phase(Phase::Decided));
            let target = if decided {
                self.wanted() + MARGIN
            } else {
                u32::MAX
            };
            let done = |&s: &usize| {
                let machine = &self.machines[s];
                machine.crashed || machine.game.step() >= target
            };
            let given_up = |s: &usize| {
                let out = self.scenario.eliminated.as_ref();
                out.is_some_and(|out| out.slot == *s && !out.watches)
            };
            if staying.iter().filter(|s| !given_up(s)).all(done)
                || self.progress_at.elapsed() > patience
            {
                break;
            }
            let here = self.leavers.first().is_some_and(|l| l.phase == Phase::Here);
            match self.scenario.paced {
                Paced::UntilTheDeparture if !here => {}
                Paced::Never => {}
                _ => std::thread::sleep(Duration::from_millis(3)),
            }
            self.tour(target);
        }
        // GGRS ne donne ses mesures qu'une seconde après la poignée de main.
        if self.scenario.late > 0 {
            let second = Duration::from_millis(1_100);
            std::thread::sleep(second.saturating_sub(started.elapsed()));
        }
        let outcome = self.outcome();
        println!(
            "{:<58} takeovers {:?} deepest {} false alarms {} {} ({:?})",
            outcome.name,
            outcome
                .takeovers
                .iter()
                .enumerate()
                .map(|(i, &(slot, last, _))| (slot, last + 1, outcome.gap(i)))
                .collect::<Vec<_>>(),
            outcome.deepest,
            outcome.false_alarms,
            if outcome.wrong.is_empty() {
                "ok".to_owned()
            } else {
                let mut kinds: Vec<Wrong> = outcome.wrong.iter().map(|&(_, w, _)| w).collect();
                kinds.sort_unstable();
                kinds.dedup();
                format!("{kinds:?}")
            },
            started.elapsed(),
        );
        // Les écarts annoncés sont ceux obtenus.
        for (index, leaver) in self.leavers.iter().enumerate() {
            if let How::Gaps(asked) = &leaver.leave.how
                && leaver.phase == Phase::Decided
                && self.scenario.fault != Fault::KeepsSignals
            {
                let widest = asked.iter().max().unwrap();
                let expected = self.scenario.gaps.as_ref().map_or(widest, |g| &g[index]);
                assert_eq!(outcome.gap(index), *expected, "{} ({index})", outcome.name);
            }
        }
        outcome
    }

    /// First frame of the bot of `leaver`. None as long as its decision is awaited, or if it is an
    /// eliminated player that never entered `G`.
    fn bot_from(&self, leaver: &Leaver) -> Option<Frame> {
        let out = self.scenario.eliminated.as_ref().map(|out| out.slot);
        match leaver.phase {
            Phase::Gone => None,
            Phase::Here if out == Some(leaver.leave.slot) => None,
            _ => Some(leaver.decision.last + 1),
        }
    }

    /// The game played straight through, without GGRS nor network: the inputs given by the
    /// players, those of a leaver through `L` included, then the bot.
    fn reference(&self, steps: u32) -> Vec<(Vec<StepInput>, u64)> {
        let mut game = self.fresh.clone();
        (0..steps as usize)
            .map(|frame| {
                let inputs: Vec<StepInput> = (0..self.scenario.players)
                    .map(|slot| {
                        let bot = self.leavers.iter().any(|leaver| {
                            leaver.leave.slot == slot
                                && self
                                    .bot_from(leaver)
                                    .is_some_and(|from| frame as Frame >= from)
                        });
                        let out = self.scenario.eliminated.as_ref();
                        if out.is_some_and(|o| o.slot == slot && frame >= o.step as usize) {
                            return StepInput::default();
                        }
                        match frame.checked_sub(INPUT_DELAY) {
                            _ if bot => bot_input(&game, slot),
                            Some(given) => StepInput::from(self.inputs[given][slot]),
                            None => StepInput::default(),
                        }
                    })
                    .collect();
                game.advance(&inputs);
                (inputs, game.checksum())
            })
            .collect()
    }

    /// Steps every judged machine must confirm: `Scenario::life` after the last takeover or
    /// elimination.
    fn wanted(&self) -> u32 {
        let bots = self.leavers.iter().map(|l| l.decision.last + 1);
        let out = self.scenario.eliminated.iter().map(|out| out.step as Frame);
        u32::try_from(bots.chain(out).max().unwrap()).unwrap() + self.scenario.life
    }

    fn outcome(&self) -> Outcome {
        let staying = self.staying();
        let decided = self.leavers.iter().all(|l| l.phase == Phase::Decided);
        let wanted = self.wanted();
        let longest = staying.iter().map(|&s| self.machines[s].confirmed).max();
        let truth = self.reference(longest.unwrap());
        let mut wrong = Vec::new();
        let mut weights = Vec::new();
        for leaver in &self.leavers {
            if leaver.phase == Phase::Contradicted {
                let text = format!("about slot {}, {}", leaver.leave.slot, leaver.contradiction);
                for &s in &staying {
                    wrong.push((s, Wrong::Contradiction, text.clone()));
                }
            }
        }
        for &s in &staying {
            let machine = &self.machines[s];
            let mut note = |kind, text| wrong.push((s, kind, text));
            for (kind, text) in &machine.wrong {
                note(*kind, text.clone());
            }
            let span = machine.confirmed as usize;
            if let Some(step) = (0..span).find(|&i| machine.history[i] != truth[i]) {
                note(Wrong::Diverged, format!("step {}", step + 1));
            }
            if !decided || machine.confirmed < wanted {
                let mut text = format!("confirmed {} of {wanted}", machine.confirmed);
                for leaver in self.leavers.iter().filter(|l| l.phase == Phase::Gone) {
                    let (slot, waits_for) = (leaver.leave.slot, &leaver.exit.waits_for);
                    text += &format!(", the decision about slot {slot} waits for {waits_for:?}");
                }
                note(Wrong::Stuck, text);
            }
            if machine.deepest > MAX_PREDICTION as Frame {
                note(Wrong::TooDeep, format!("{} frames", machine.deepest));
            }
            for leaver in &self.leavers {
                let first = machine.first_bot_step[leaver.leave.slot];
                // L'image `L + 1` est le pas `L + 2`. Aucun bot pour un joueur déjà éliminé.
                let out = self.scenario.eliminated.as_ref();
                let already_out = |from: Frame| {
                    out.is_some_and(|out| {
                        out.slot == leaver.leave.slot && from >= out.step as Frame
                    })
                };
                let from = self.bot_from(leaver).filter(|&from| !already_out(from));
                let agreed = from.map(|from| u32::try_from(from + 1).unwrap());
                if first != agreed {
                    note(
                        Wrong::Diverged,
                        format!("bot from step {first:?}, not {agreed:?}"),
                    );
                }
            }
            // Ce que le partant pèse dans le conseil d'attente de GGRS (`time_sync.rs`), une
            // fois passée la moyenne de 30 images ; GGRS retient le plus lourd des pairs, et
            // conseille d'attendre à partir de 3. Lu chez lui seul : l'estimation que les
            // survivants ont les uns des autres suit l'horloge réelle.
            if self.scenario.late > 0
                && let leaver = self.leavers[0].leave.slot
                && let Ok(stats) = machine.session.network_stats(leaver)
            {
                let weight = (stats.remote_frames_behind - stats.local_frames_behind) / 2;
                weights.push(weight);
                if weight >= 3 {
                    note(Wrong::HeldBack, format!("{weight} frames, {stats:?}"));
                }
            }
        }
        let first = self.leavers.first().map(|l| l.leave.slot);
        let envelopes = || staying.iter().map(|&s| self.machines[s].envelope.borrow());
        let out = self.scenario.eliminated.as_ref();
        let spectator = out.map(|out| &self.machines[out.slot]);
        Outcome {
            exits: self.leavers.iter().map(|l| l.exit.clone()).collect(),
            bots: (0..self.scenario.players)
                .filter(|&slot| {
                    let played = |&s: &usize| self.machines[s].first_bot_step[slot].is_some();
                    staying.iter().any(played)
                })
                .collect(),
            gave_up: (self.machines.iter())
                .filter_map(|m| Some((m.slot, m.gave_up_at?)))
                .collect(),
            spectator_stopped_at: spectator.and_then(|m| m.stopped_at),
            most_unacked: self.machines.iter().map(|m| m.most_unacked).max().unwrap(),
            widest: spectator.map_or(0, |m| m.envelope.borrow().widest),
            late: self.late,
            repeated: spectator.map_or(0, |m| m.envelope.borrow().repeated),
            name: self.scenario.name.clone(),
            players: self.scenario.players,
            takeovers: self
                .leavers
                .iter()
                .map(|l| {
                    let mut reported = l.reported.clone();
                    if reported.is_empty() {
                        reported.insert(0, NULL_FRAME);
                    }
                    (l.leave.slot, l.decision.last, reported)
                })
                .collect(),
            wrong,
            deepest: staying
                .iter()
                .map(|&s| self.machines[s].deepest)
                .max()
                .unwrap(),
            weights,
            merged_rollback: staying.iter().any(|&s| self.machines[s].merged_rollback),
            false_alarms: staying
                .iter()
                .filter(|&&s| !self.machines[s].false_alarms.is_empty())
                .count(),
            cleared: envelopes().map(|e| e.cleared).sum(),
            dropped: envelopes()
                .map(|e| e.peers.iter().map(|p| p.dropped).sum::<u64>())
                .sum(),
            frozen_advantage: envelopes().filter_map(|e| e.peers[first?].advantage).max(),
        }
    }
}

impl<G: MiniGame + 'static> Machine<G> {
    fn read_events(&mut self) {
        let events: Vec<_> = self.session.events().collect();
        for event in events {
            match event {
                GgrsEvent::Disconnected { addr } => {
                    let text = format!("slot {}", slot_of(addr));
                    self.wrong.push((Wrong::Disconnected, text));
                }
                GgrsEvent::DesyncDetected { frame, addr, .. }
                    if self.envelope.borrow().peers[slot_of(addr)].frozen =>
                {
                    self.false_alarms.push(frame);
                }
                GgrsEvent::DesyncDetected { frame, addr, .. } => {
                    let text = format!("frame {frame}, with slot {}", slot_of(addr));
                    self.wrong.push((Wrong::DesyncDetected, text));
                }
                _ => {}
            }
        }
    }

    /// Once the elimination is confirmed, feeds GGRS empty inputs in place of the eliminated
    /// player. As long as its machine answers, its acknowledgements are its own: forged ones
    /// would make GGRS forget inputs it never received.
    fn replace_eliminated(&mut self, lead: Frame, fault: Fault) {
        let Some((slot, step)) = self.out else { return };
        if slot == self.slot || self.confirmed < step {
            return;
        }
        let mut envelope = self.envelope.borrow_mut();
        // Pas de rapport de qualité fabriqué tant qu'elle est là : GGRS y répondrait à la vraie
        // machine, qui calculerait un aller-retour absurde et paniquerait (dépassement dans
        // `update_local_frame_advantage`). Les siens passent, avance mise à 0.
        let peer = &mut envelope.peers[slot];
        peer.spectates = true;
        let (sent, theirs) = (peer.sent_through, peer.their_ack);
        let late = sent.unwrap_or(NULL_FRAME) - theirs.unwrap_or(NULL_FRAME);
        if !peer.frozen {
            self.most_unacked = self.most_unacked.max(late);
        }
        if late >= SPECTATOR_LIMIT
            && !matches!(fault, Fault::EndlessSpectator | Fault::ForgedAcks)
            && !peer.frozen
        {
            peer.frozen = true;
            self.gave_up_at = Some(envelope.tour);
            envelope.neutral_quality(slot);
        }
        let ack = if envelope.peers[slot].frozen || fault == Fault::ForgedAcks {
            sent
        } else {
            theirs
        };
        let through = self.session.current_frame() + lead;
        let fed = envelope.feed(slot, through, ack, fault, |_| Some(0));
        fed.expect("the empty input is always there");
    }

    /// The last input the envelope decoded is the last one GGRS acknowledges, for every peer.
    fn check_mirror(&self, fault: Fault) {
        if !matches!(
            fault,
            Fault::PlainGgrs | Fault::WrongMagic | Fault::KeepsSignals
        ) {
            for (slot, peer) in self.envelope.borrow().peers.iter().enumerate() {
                if let Some(acked) = peer.acked {
                    assert_eq!(peer.last(), acked, "slot {} about {slot}", self.slot);
                }
            }
        }
    }

    /// Runs one request, the marker translated from the state before the step.
    fn apply(&mut self, players: usize, mut request: GgrsRequest<SbConfig<G>>) {
        if let GgrsRequest::AdvanceFrame { inputs } = &mut request {
            let step = self.game.step();
            // Un joueur éliminé se lit comme l'entrée vide, quoi que chacun ait reçu de lui.
            if let Some((slot, out_at)) = self.out
                && step >= out_at
            {
                inputs[slot].0 = NetInput::default();
            }
            for (slot, bot) in self.bots.iter().enumerate() {
                let Some(bot) = bot else { continue };
                let after = Frame::try_from(step).unwrap() > bot.last;
                let first = &mut self.first_bot_step[slot];
                if first.is_some_and(|first| first > step) {
                    *first = None;
                }
                if after && inputs[slot].0 == NetInput(bot.marker) {
                    inputs[slot].0 = NetInput::from(bot_input(&self.game, slot));
                    first.get_or_insert(step + 1);
                }
            }
        }
        let (history, confirmed, wrong) = (&mut self.history, self.confirmed, &mut self.wrong);
        apply_requests_observed(
            &mut self.game,
            players,
            vec![request],
            |step, inputs, checksum| {
                if step <= confirmed {
                    wrong.push((Wrong::ConfirmedReplayed, format!("step {step}")));
                }
                history.truncate(step as usize - 1);
                history.push((inputs.to_vec(), checksum));
            },
        )
        .unwrap();
    }
}

fn new_machine<G: MiniGame + 'static>(
    slot: usize,
    players: usize,
    socket: MeshSocket,
    game: G,
) -> Machine<G> {
    let mut builder = SessionBuilder::<SbConfig<G>>::new()
        .with_num_players(players)
        .unwrap()
        .with_input_delay(INPUT_DELAY)
        .with_max_prediction_window(MAX_PREDICTION)
        .with_disconnect_timeout(NEVER)
        .with_disconnect_notify_delay(NEVER)
        .with_desync_detection_mode(DesyncDetection::On {
            interval: DESYNC_INTERVAL,
        })
        .with_fps(FPS)
        .unwrap()
        .add_player(PlayerType::Local, slot)
        .unwrap();
    for (other, &id) in GROUP_IDS[..players].iter().enumerate() {
        if other != slot {
            builder = builder.add_player(PlayerType::Remote(id), other).unwrap();
        }
    }
    let envelope = Rc::new(RefCell::new(Envelope {
        peers: (0..players).map(|_| Peer::default()).collect(),
        forged: Vec::new(),
        deaf_to_pings: false,
        clears_signals: true,
        cleared: 0,
        signal: None,
        two_faced: None,
        own_inputs: BTreeMap::new(),
        tour: 0,
        guarded: false,
        keeps_queue: false,
        repeats_acks: false,
        needed: 0,
        frame: 0,
        counts_frames: false,
        widest: 0,
        overflow: None,
        repeated: 0,
    }));
    let tap = Tap {
        inner: socket,
        shared: Rc::clone(&envelope),
    };
    Machine {
        slot,
        session: builder.start_p2p_session(tap).unwrap(),
        envelope,
        game,
        history: Vec::new(),
        confirmed: 0,
        out: None,
        bots: vec![None; players],
        first_bot_step: vec![None; players],
        wrong: Vec::new(),
        deepest: 0,
        merged_rollback: false,
        false_alarms: Vec::new(),
        crashed: false,
        stopped_at: None,
        gave_up_at: None,
        most_unacked: 0,
    }
}

fn run(scenario: Scenario) -> Outcome {
    let game = Sandbox::new(scenario.players, GAME_SEED, ArenaId::TestArena);
    Experiment::new(scenario, game).run()
}

fn killed(slot: usize, when: When) -> Leave {
    let how = How::Killed;
    Leave { slot, when, how }
}

// ------------------------------------------------------------------------------------------
// The mechanism holds.
// ------------------------------------------------------------------------------------------

/// The budget of one minute in debug: at 8 players, one case out of three. In release, which the
/// CI runs too, all of them.
fn is_spared(players: usize, rank: usize) -> bool {
    cfg!(debug_assertions) && players == 8 && rank % 3 != 2
}

/// Criteria 1 to 3: every gap a clean network allows, from 0 to `WIDEST_GAP` (the spec asks for
/// 17), spread over the survivors. The gap obtained is the one asked for.
fn every_gap(players: usize) {
    for gap in 0..=WIDEST_GAP {
        if is_spared(players, gap as usize) {
            continue;
        }
        // Le partant change d'emplacement d'un écart à l'autre.
        let outcome = run(Scenario::gap(players, gap as usize % players, gap));
        outcome.assert_holds();
    }
}

#[test]
fn every_gap_holds_at_3_players() {
    every_gap(3);
}

#[test]
fn every_gap_holds_at_5_players() {
    every_gap(5);
}

#[test]
fn every_gap_holds_at_8_players() {
    every_gap(8);
}

/// The bound between machines that wait for each other: a wider gap cannot be reached.
#[test]
fn no_gap_is_wider_than_the_bound() {
    let outcome = run(Scenario {
        gaps: Some(vec![WIDEST_GAP]),
        ..Scenario::gap(3, 0, WIDEST_GAP + 10)
    });
    outcome.assert_holds();
}

/// Delay, jitter and loss; the leaver is killed, its last messages arrive or not, and every
/// survivor freezes it, then learns the decision, at its own tour.
fn rough_network(players: usize) {
    for (rank, &(delay_tours, jitter_tours, loss_percent)) in
        [(2, 0, 0), (3, 2, 0), (1, 3, 5), (2, 4, 10), (4, 6, 20)]
            .iter()
            .enumerate()
    {
        for freeze_within in [0, 12] {
            if is_spared(players, 2 * rank + freeze_within as usize / 12) {
                continue;
            }
            let slot = (rank + 1) % players;
            let leaves = vec![killed(slot, When::Step(LEAVE_STEP))];
            let name = format!(
                "{players} players, delay {delay_tours}, jitter {jitter_tours}, loss \
                 {loss_percent} %, freeze within {freeze_within}"
            );
            let outcome = run(Scenario {
                link: LinkSettings {
                    delay_tours,
                    jitter_tours,
                    loss_percent,
                },
                freeze_within,
                deliver_within: 15,
                seed: 100 + rank as u64,
                ..Scenario::new(name, players, leaves)
            });
            // Avec des pertes, une somme du partant peut arriver sans les entrées qu'elle suppose.
            let alarms = if loss_percent == 0 { 0 } else { players - 1 };
            outcome.assert_holds_with_alarms(0..=alarms);
        }
    }
}

#[test]
fn a_rough_network_holds_at_3_players() {
    rough_network(3);
}

#[test]
fn a_rough_network_holds_at_5_players() {
    rough_network(5);
}

#[test]
fn a_rough_network_holds_at_8_players() {
    rough_network(8);
}

/// Two departures at the same moment, each with its own gaps.
#[test]
fn two_departures_at_once_hold() {
    for players in [5, 8] {
        for (rank, gap) in [0, 7, 17].into_iter().enumerate() {
            if is_spared(players, rank) {
                continue;
            }
            let when = When::Step(LEAVE_STEP);
            let mut backwards = spread(players - 1, gap);
            backwards.reverse();
            let leaves = vec![
                Leave {
                    slot: 1,
                    when,
                    how: How::Gaps(spread(players - 1, gap)),
                },
                Leave {
                    slot: 3,
                    when,
                    how: How::Gaps(backwards),
                },
            ];
            let name = format!("{players} players, two at once, gap {gap}");
            run(Scenario::new(name, players, leaves)).assert_holds();

            let leaves = vec![killed(0, when), killed(2, when)];
            let name = format!("{players} players, two killed at once, seed {gap}");
            run(Scenario {
                link: LinkSettings {
                    delay_tours: 2,
                    jitter_tours: 3,
                    loss_percent: 5,
                },
                freeze_within: 10,
                deliver_within: 15,
                seed: u64::from(gap),
                ..Scenario::new(name, players, leaves)
            })
            .assert_holds_with_alarms(0..=players - 2);
        }
    }
}

/// The second player leaves while the first is being replaced: before the decision, between the
/// decision and its delivery to everyone, and after.
#[test]
fn a_departure_during_a_takeover_holds() {
    for players in [5, 8] {
        for (rank, when) in [
            When::ToursAfterFirst(1),
            When::ToursAfterFirst(5),
            When::ToursAfterFirst(11),
            When::ToursAfterDecision(0),
            When::ToursAfterDecision(3),
            When::ToursAfterDecision(9),
            When::ToursAfterDecision(30),
        ]
        .into_iter()
        .enumerate()
        {
            if is_spared(players, rank) {
                continue;
            }
            let leaves = vec![
                Leave {
                    slot: 0,
                    when: When::Step(LEAVE_STEP),
                    how: How::Gaps(spread(players - 1, 13)),
                },
                Leave {
                    // Pas le mieux servi : voir la fausse alarme.
                    slot: players - 2,
                    when,
                    how: How::Gaps(spread(players - 2, 6)),
                },
            ];
            let name = format!("{players} players, second {when:?}");
            run(Scenario {
                freeze_within: 8,
                deliver_within: 12,
                ..Scenario::new(name, players, leaves)
            })
            .assert_holds();
        }
    }
}

/// The only machine that has the last inputs of the leaver leaves before the decision: the
/// maximum is the one of the machines that remain, and nobody misses an input.
///
/// A hole in the spec: that machine had confirmed steps with inputs of the first leaver nobody
/// else has, and had sent their checksum. The survivors agree with each other, but GGRS reports a
/// desynchronization with the machine that is gone, on which `Session` would stop everyone. An
/// alarm from a frozen player must be ignored, as this experiment does.
#[test]
fn the_checksums_of_a_gone_player_raise_a_false_alarm() {
    let leaves = vec![
        Leave {
            slot: 0,
            when: When::Step(LEAVE_STEP),
            how: How::Gaps(vec![0, 2, 4, 17]),
        },
        killed(4, When::ToursAfterFirst(0)),
    ];
    let outcome = run(Scenario {
        gaps: Some(vec![4]),
        ..Scenario::new("5 players, the best served leaves", 5, leaves)
    });
    outcome.assert_holds_with_alarms(3..=3);
    assert_eq!(outcome.takeovers[0].2.len(), 3, "reports of 1, 2 and 3");
}

/// The best served leaves right after another machine decided thanks to its report: those that
/// adopt the decision find in it the inputs nobody present has received.
fn adopted_after_the_best_served_left() -> Scenario {
    let leaves = vec![
        Leave {
            slot: 0,
            when: When::Step(LEAVE_STEP),
            how: How::Gaps(vec![0, 2, 4, 17]),
        },
        killed(4, When::ToursAfterDecision(0)),
    ];
    Scenario {
        deliver_after: 3,
        ..Scenario::new("5 players, decided, then the best served leaves", 5, leaves)
    }
}

#[test]
fn a_decision_outlives_the_best_served() {
    let outcome = run(adopted_after_the_best_served_left());
    outcome.assert_holds();
    assert_eq!(outcome.takeovers[0].2.len(), 4, "its report counted");
}

/// The only machine that has the decision leaves with it: the others decide again, on what they
/// have.
#[test]
fn a_decision_lost_with_its_machine_is_taken_again() {
    let leaves = vec![
        Leave {
            slot: 4,
            when: When::Step(LEAVE_STEP),
            how: How::Gaps(vec![17, 0, 2, 4]),
        },
        killed(0, When::ToursAfterDecision(2)),
    ];
    let outcome = run(Scenario {
        deliver_after: 6,
        gaps: Some(vec![4]),
        ..Scenario::new("5 players, the decision leaves", 5, leaves)
    });
    // Celle qui est partie avait déjà joué sa propre décision.
    outcome.assert_holds_with_alarms(3..=3);
    assert_eq!(outcome.takeovers[0].2.len(), 3, "decided again");
}

/// A leaver that sent different inputs to different machines: GGRS holds both for good, nobody
/// can be brought back. Every machine stops, with a named reason.
#[test]
fn contradictory_reports_stop_everyone() {
    for players in [3, 5, 8] {
        let mut scenario = Scenario::gap(players, 0, 5);
        scenario.name += ", two-faced";
        scenario.two_faced = Some(1);
        let outcome = run(scenario);
        let stopped = |&(_, kind, _): &&(usize, Wrong, String)| *kind == Wrong::Contradiction;
        assert_eq!(outcome.wrong.iter().filter(stopped).count(), players - 1);
        assert!(!outcome.has(Wrong::Panicked));
    }
}

/// A peer that announces someone disconnected, or itself: its GGRS declared it, or it lies.
/// Cleared in the envelope, it changes nothing.
#[test]
fn a_disconnection_announced_by_a_peer_is_ignored() {
    for players in [3, 5, 8] {
        for scenario in signalled(players) {
            let outcome = run(scenario);
            outcome.assert_holds();
            assert!(outcome.cleared > 0, "{}: nothing announced", outcome.name);
        }
    }
}

/// The machine of slot 2 announces: a player still there, the leaver as it leaves, itself.
fn signalled(players: usize) -> Vec<Scenario> {
    [
        (LEAVE_STEP - 30, Signal::Slot(1)),
        (LEAVE_STEP + 2, Signal::Slot(0)),
        (LEAVE_STEP - 30, Signal::Itself),
    ]
    .into_iter()
    .map(|(step, signal)| {
        let mut scenario = Scenario::gap(players, 0, 8);
        scenario.name += &format!(", announces {signal:?}");
        scenario.signals = Some((2, step, signal));
        scenario
    })
    .collect()
}

/// A single link cut: the higher slot is replaced, the others keep playing, and what the
/// replaced machine still sends is dropped.
#[test]
fn a_single_cut_link_holds() {
    for players in [3, 5, 8] {
        let leaves = vec![Leave {
            slot: players - 1,
            when: When::Step(LEAVE_STEP),
            how: How::LinkWith(0),
        }];
        let name = format!("{players} players, one link cut");
        let outcome = run(Scenario {
            paced: if players == 3 {
                Paced::Always
            } else {
                Paced::Never
            },
            ..Scenario::new(name, players, leaves)
        });
        outcome.assert_holds();
        assert!(outcome.gap(0) >= 2, "a gap plain GGRS panics on");
        if players == 3 {
            assert!(outcome.dropped > 0, "the replaced player still talks");
        }
    }
}

/// The takeover reaches GGRS in the same call as the correction of another player: the
/// survivors are resimulating every tour, and the decision comes at once (`Leave`). The links of
/// the leaver are the fastest, so that the other correction goes further back than its own.
#[test]
fn a_departure_during_a_rollback_holds() {
    for players in [3, 5, 8] {
        // Une prédiction peut être juste : des départs jusqu'à ce qu'un tombe bien.
        let merged = (0..8).any(|shift| {
            let leaves = vec![killed(1, When::Step(LEAVE_STEP + 7 * shift))];
            let name = format!("{players} players, during a rollback, shift {shift}");
            let outcome = run(Scenario {
                link: LinkSettings {
                    delay_tours: 5,
                    ..LinkSettings::default()
                },
                leaver_delay: Some(3),
                deliver_within: 0,
                ..Scenario::new(name, players, leaves)
            });
            outcome.assert_holds();
            outcome.merged_rollback
        });
        assert!(merged, "never both corrections in one call");
    }
}

/// The leaver was late when it left, and said so: nobody waits for it once it is replaced.
#[test]
fn a_frozen_advantage_holds_nobody_back() {
    for players in [3, 5, 8] {
        let outcome = run(late_leaver(players));
        outcome.assert_holds();
        assert_eq!(outcome.frozen_advantage, Some(8), "it was late");
        assert_eq!(outcome.weights, vec![0; players - 1], "on every survivor");
    }
}

fn late_leaver(players: usize) -> Scenario {
    let leaves = vec![killed(players - 1, When::Step(LEAVE_STEP))];
    Scenario {
        late: MAX_PREDICTION as u64,
        paced: Paced::UntilTheDeparture,
        // Le moins d'avance possible : une grande avance cache ce piège.
        lead: 1,
        ..Scenario::new(format!("{players} players, late leaver"), players, leaves)
    }
}

/// A survivor freezes for a while (window moved, loading) as the player leaves: it reports and
/// takes over late.
#[test]
fn a_paused_survivor_holds() {
    for (players, tours) in [(3, 30), (5, 60), (8, 200)] {
        let name = format!("{players} players, a survivor paused {tours} tours");
        let leaves = vec![killed(0, When::Step(LEAVE_STEP))];
        run(Scenario {
            link: LinkSettings {
                delay_tours: 2,
                jitter_tours: 2,
                ..LinkSettings::default()
            },
            paused: Some((2, tours)),
            ..Scenario::new(name, players, leaves)
        })
        .assert_holds();
    }
}

/// Criterion 5: the leaver never sent an input, to anyone, or to some only.
#[test]
fn a_leaver_without_any_input_holds() {
    for players in [3, 5, 8] {
        let when = When::Step(0);
        let name = format!("{players} players, never played");
        let outcome = run(Scenario::new(name, players, vec![killed(1, when)]));
        outcome.assert_holds();
        assert_eq!(outcome.takeovers[0].1, NULL_FRAME, "the bot plays step 1");

        // Pas plus de 13 : GGRS ne sait pas décoder la suite tant que son premier message n'est
        // pas accusé, donc le partant s'arrête 8 images après la première entrée du muet.
        for gap in [3, 9, 13] {
            let name = format!("{players} players, some never heard it, gap {gap}");
            let how = How::Gaps(spread(players - 1, gap));
            let outcome = run(Scenario::new(
                name,
                players,
                vec![Leave { slot: 1, when, how }],
            ));
            outcome.assert_holds();
            assert!(outcome.takeovers[0].2.values().any(|&l| l == NULL_FRAME));
        }
    }
}

/// Criterion 5, other half: the leaver touched nothing, so GGRS had predicted right.
#[test]
fn an_idle_leaver_holds() {
    for (players, gap) in [(3, 0), (3, 9), (5, 17), (8, 17)] {
        let mut scenario = Scenario::gap(players, 0, gap);
        scenario.name += ", idle";
        scenario.habit = Habit::Idle;
        run(scenario).assert_holds();
    }
}

/// How far ahead the virtual player is kept does not matter, from the least to a wide margin.
#[test]
fn any_lead_holds() {
    for lead in [1, 8, 60] {
        let mut scenario = Scenario::gap(5, 2, 11);
        scenario.name += &format!(", lead {lead}");
        scenario.lead = lead;
        run(scenario).assert_holds();
    }
}

/// The same on Last Stand, the first game that will need it.
#[test]
fn last_stand_holds() {
    for (players, gap) in [(3, 17), (8, 0), (8, 17)] {
        let mut scenario = Scenario::gap(players, 1, gap);
        scenario.name += ", Last Stand";
        let game = LastStand::new(players, GAME_SEED);
        Experiment::new(scenario, game).run().assert_holds();
    }
}

// ------------------------------------------------------------------------------------------
// Negative controls: each piece taken away fails, and as expected.
// ------------------------------------------------------------------------------------------

/// The same scenarios without the mechanism: GGRS panics, or the survivors part.
#[test]
fn without_the_mechanism_ggrs_panics() {
    for players in [3, 5, 8] {
        for gap in [4, 17] {
            let scenario = Scenario::gap(players, 0, gap).with(Fault::PlainGgrs);
            run(scenario).assert_fails_with(Wrong::Panicked);
        }
        let leaves = vec![Leave {
            slot: players - 1,
            when: When::Step(LEAVE_STEP),
            how: How::LinkWith(0),
        }];
        let name = format!("{players} players, one link cut");
        run(Scenario::new(name, players, leaves).with(Fault::PlainGgrs))
            .assert_fails_with(Wrong::Panicked);
    }
}

#[test]
fn without_the_common_frame_the_survivors_part() {
    let outcome = run(Scenario::gap(3, 0, 5).with(Fault::OwnLast));
    outcome.assert_fails_with(Wrong::Diverged);
    outcome.assert_fails_with(Wrong::DesyncDetected);
}

/// The empty input in place of the marker: GGRS had predicted it, and does not resimulate.
#[test]
fn an_empty_marker_is_not_enough() {
    let mut scenario = Scenario::gap(3, 0, 5).with(Fault::EmptyMarker);
    scenario.habit = Habit::Idle;
    run(scenario).assert_fails_with(Wrong::Diverged);
}

#[test]
fn a_virtual_player_that_acknowledges_nothing_is_disconnected() {
    run(Scenario::gap(3, 0, 5).with(Fault::NoAck)).assert_fails_with(Wrong::Disconnected);
}

/// Everything read here counts tours, not time: the pings are not answered, so the round trip of
/// GGRS stays 0 on any machine. The leaver says it is 8 frames late, the virtual one is 1 ahead.
#[test]
fn a_frozen_advantage_would_hold_the_survivors_back() {
    let outcome = run(late_leaver(3).with(Fault::FrozenAdvantage));
    outcome.assert_fails_with(Wrong::HeldBack);
    assert_eq!(outcome.weights, [3, 3]);
}

#[test]
fn a_wrong_reference_gives_wrong_inputs() {
    let scenario = Scenario::gap(3, 0, 5).with(Fault::BlankReference);
    run(scenario).assert_fails_with(Wrong::Diverged);
}

#[test]
fn a_wrong_magic_number_leaves_everyone_stuck() {
    run(Scenario::gap(3, 0, 5).with(Fault::WrongMagic)).assert_fails_with(Wrong::Stuck);
}

/// The decision carries `L` alone: the machines that adopt it once the best served has left find
/// its inputs nowhere.
#[test]
fn a_decision_without_its_inputs_is_not_enough() {
    let scenario = adopted_after_the_best_served_left().with(Fault::BareDecision);
    run(scenario).assert_fails_with(Wrong::MissingInput);
}

/// Believing one of two contradictory reports lets the survivors play different games.
#[test]
fn choosing_between_contradictory_reports_parts_the_survivors() {
    let mut scenario = Scenario::gap(3, 0, 5).with(Fault::FirstReport);
    scenario.two_faced = Some(1);
    run(scenario).assert_fails_with(Wrong::Diverged);
}

#[test]
fn a_disconnection_announced_by_a_peer_would_break_the_group() {
    for scenario in signalled(3) {
        let outcome = run(scenario.with(Fault::KeepsSignals));
        assert!(
            outcome.has(Wrong::Panicked) || outcome.has(Wrong::Disconnected),
            "{}: {:#?}",
            outcome.name,
            outcome.wrong
        );
    }
}

// ------------------------------------------------------------------------------------------
// The marker.
// ------------------------------------------------------------------------------------------

/// What a leaver can send to be predicted as a marker: the marker itself, with a `pressed` bit
/// `HeldPredictor` clears, or both markers in turn, so that machines that did not receive as many
/// inputs do not have the same last one.
const FORGED: [[u16; 2]; 8] = [
    [BOT; 2],
    [BOT | 1 << 4; 2],
    [BOT_BIS; 2],
    [BOT_BIS | 1 << 4; 2],
    [BOT, BOT_BIS],
    [BOT_BIS, BOT],
    [BOT | 1 << 4, BOT_BIS | 1 << 4],
    [BOT_BIS | 1 << 4, BOT | 1 << 4],
];

fn forged(players: usize, values: [u16; 2], rule: MarkerRule) -> Outcome {
    let mut scenario = Scenario::gap(players, 0, 5);
    scenario.name += &format!(", {:#x} {:#x}, {rule:?}", values[0], values[1]);
    scenario.habit = Habit::Forges(values);
    scenario.marker = rule;
    run(scenario)
}

/// Whatever the last input, GGRS cannot have predicted the marker.
#[test]
fn a_marker_is_never_what_ggrs_predicts() {
    assert_ne!(marker_against(None), 0);
    for last in 0..=u16::MAX {
        let marker = NetInput(marker_against(Some(last)));
        assert_ne!(marker, HeldPredictor::predict(NetInput(last)));
        assert_eq!(StepInput::from(marker), StepInput::default());
    }
}

/// Chosen from input `L`, that the decision carries: the same marker on every machine, and
/// different from the prediction of each. If a machine had predicted right through `L`, its
/// prediction is the one input `L` gives; if not, it resimulates from before `L + 1` anyway.
#[test]
fn a_marker_against_the_prediction_holds() {
    for players in [3, 5, 8] {
        for (rank, values) in FORGED.into_iter().enumerate() {
            // En debug, à 8 : les cas 1, 4 et 7.
            if is_spared(players, rank + 1) {
                continue;
            }
            forged(players, values, MarkerRule::PredictionFromTheDecision).assert_holds();
        }
    }
}

/// Chosen by each machine from its own last input: the markers differ from one machine to the
/// other, which nobody sees, since each translates its own before the game.
#[test]
fn a_marker_against_the_own_prediction_holds_too() {
    for players in [3, 5] {
        for values in [FORGED[1], FORGED[6], FORGED[7]] {
            forged(players, values, MarkerRule::OwnPrediction).assert_holds();
        }
    }
}

#[test]
fn a_constant_marker_can_be_forged() {
    for players in [3, 5, 8] {
        for values in [FORGED[0], FORGED[1]] {
            forged(players, values, MarkerRule::Constant).assert_fails_with(Wrong::Diverged);
        }
    }
}

/// Comparing with the last input itself forgets that GGRS clears the `pressed` bits.
#[test]
fn a_marker_against_the_last_input_can_be_forged() {
    for players in [3, 5, 8] {
        let outcome = forged(players, FORGED[1], MarkerRule::LastInput);
        outcome.assert_fails_with(Wrong::Diverged);
    }
}

// ------------------------------------------------------------------------------------------
// The eliminated player who stays to watch (spec 013, choice 6).
// ------------------------------------------------------------------------------------------

const OUT_STEP: u32 = 80;

fn spectator(name: &str, players: usize, link: LinkSettings, pauses: Vec<(u32, u32)>) -> Scenario {
    Scenario {
        link,
        eliminated: Some(Eliminated {
            slot: 1,
            step: OUT_STEP,
            pauses,
            watches: true,
        }),
        ..Scenario::new(format!("{players} players, {name}"), players, Vec::new())
    }
}

const LOSSY: LinkSettings = LinkSettings {
    delay_tours: 2,
    jitter_tours: 3,
    loss_percent: 20,
};

/// Its inputs are replaced without any agreement, its own acknowledgements pass: with losses, the
/// others and its own machine play the same game to the end.
#[test]
fn an_eliminated_player_keeps_watching() {
    for players in [3, 5, 8] {
        for loss_percent in [5, 20] {
            let link = LinkSettings {
                loss_percent,
                ..LOSSY
            };
            let name = format!("watches, loss {loss_percent} %");
            run(spectator(&name, players, link, Vec::new())).assert_holds();
        }
    }
}

/// Forged acknowledgements make GGRS forget what the spectator never received: its show freezes
/// at the first loss, while the others play on.
#[test]
fn forged_acknowledgements_freeze_the_spectator() {
    for players in [3, 5] {
        let scenario = spectator("watches, loss 20 %", players, LOSSY, Vec::new());
        run(scenario.with(Fault::ForgedAcks)).assert_only(1, &[Wrong::Stuck]);
    }
}

/// Twice frozen for more than a second (70 steps), it catches up, playing two steps per tour.
#[test]
fn a_late_spectator_catches_up() {
    let pauses = vec![(150, 70), (290, 70)];
    for players in [3, 5] {
        let scenario = spectator("pauses", players, LinkSettings::default(), pauses.clone());
        run(scenario).assert_holds();
    }
    let scenario = spectator("pauses", 3, LinkSettings::default(), pauses);
    run(scenario.with(Fault::NoCatchUp)).assert_only(1, &[Wrong::Panicked, Wrong::Stuck]);
}

/// Silent for good: past `SPECTATOR_LIMIT` unacknowledged inputs its machine is given up, and the
/// others never notice. Without that limit GGRS declares it disconnected.
#[test]
fn a_silent_spectator_is_given_up() {
    let silent = |players| {
        let mut scenario = spectator("silent", players, LOSSY, vec![(150, u32::MAX / 2)]);
        scenario.eliminated.as_mut().unwrap().watches = false;
        scenario
    };
    for players in [3, 5, 8] {
        run(silent(players)).assert_only(1, &[Wrong::Stuck]);
    }
    run(silent(3).with(Fault::EndlessSpectator)).assert_fails_with(Wrong::Disconnected);
}

/// Another player leaves while the spectator is frozen: it missed far more inputs than
/// `WIDEST_GAP`, and takes over from the decision like the others. A report of 32 inputs would
/// not do.
fn left_behind() -> Scenario {
    Scenario {
        leaves: vec![killed(3, When::Step(210))],
        gaps: None,
        ..spectator(
            "a departure as the spectator is frozen",
            5,
            LinkSettings::default(),
            vec![(150, 62)],
        )
    }
}

#[test]
fn a_departure_as_the_spectator_is_frozen_holds() {
    let outcome = run(left_behind());
    outcome.assert_holds();
    assert!(outcome.gap(0) > 32, "gap {}", outcome.gap(0));
    let short = run(left_behind().with(Fault::ShortReports));
    short.assert_only(1, &[Wrong::Diverged, Wrong::Stuck, Wrong::MissingInput]);
}

// ------------------------------------------------------------------------------------------
// Rules A and D of the eliminated player who stays to watch (task 1b).
//
// `Excluded` does not exist here: nothing stops the spectator before the guard. The spectator is
// slot 1, the machine whose link is cut slot 0, unless a case says otherwise.
// ------------------------------------------------------------------------------------------

/// Step of the cuts and of the first pause: the elimination has long been confirmed everywhere.
const CUT_STEP: u32 = 150;
const FOR_GOOD: u64 = u64::MAX;

fn guarded(mut scenario: Scenario, cuts: Vec<Cut>) -> Scenario {
    scenario.guarded = true;
    scenario.cuts = cuts;
    scenario
}

fn cut(from: usize, to: usize, tours: u64) -> Cut {
    let step = CUT_STEP;
    Cut {
        from,
        to,
        step,
        tours,
    }
}

/// Runs a case of task 1b, and prints what it measured.
fn measured(scenario: Scenario) -> Outcome {
    let outcome = run(scenario);
    println!(
        "    most unacked {}, widest queue {}, late {}, repeated {}, gave up {:?}, stopped {:?}",
        outcome.most_unacked,
        outcome.widest,
        outcome.late,
        outcome.repeated,
        outcome.gave_up,
        outcome.spectator_stopped_at,
    );
    outcome
}

impl Outcome {
    /// Nobody gave up the spectator, and it had caught up when the others reached the end.
    fn assert_watched(&self) {
        self.assert_holds();
        assert!(self.gave_up.is_empty(), "{}: {:?}", self.name, self.gave_up);
        assert!(self.late <= 4, "{}: {} steps late", self.name, self.late);
        assert!(self.most_unacked < SPECTATOR_LIMIT);
    }

    /// The spectator stopped for this reason, every other machine gave it up at 100 and plays on.
    /// Returns those that had given it up before it stopped.
    ///
    /// That no wider message reached GGRS is true by construction once the guard is on. What
    /// shows that the limit is low enough is
    /// `the_queue_overflows_one_frame_before_the_distance_says`.
    fn assert_stopped(&self, reason: Wrong) -> Vec<usize> {
        let mut expected = [Wrong::Stuck, reason];
        expected.sort_unstable();
        self.assert_only(1, &expected);
        assert_eq!(self.gave_up.len(), self.players - 1, "{}", self.name);
        assert_eq!(self.most_unacked, SPECTATOR_LIMIT, "{}", self.name);
        if reason == Wrong::Panicked {
            let of_the_queue = |text: &String| text.contains("INPUT_QUEUE_LENGTH");
            assert!(self.wrong.iter().any(|(_, _, text)| of_the_queue(text)));
        }
        let stopped = self.spectator_stopped_at.unwrap();
        let before = self.gave_up.iter().filter(|&(_, &tour)| tour < stopped);
        before.map(|(&slot, _)| slot).collect()
    }
}

/// Criterion 12 bis, first case: slot 0 no longer serves the spectator, the others still do.
fn unserved(players: usize, both_ways: bool) -> Scenario {
    let mut cuts = vec![cut(0, 1, FOR_GOOD)];
    if both_ways {
        cuts.push(cut(1, 0, FOR_GOOD));
    }
    let name = format!("no longer served by one, both ways {both_ways}");
    let mut scenario = spectator(&name, players, LinkSettings::default(), Vec::new());
    scenario.eliminated.as_mut().unwrap().watches = false;
    guarded(scenario, cuts)
}

/// Rule A: the spectator stops itself with a named reason. Slot 0 gave it up first, at 100, and
/// `Excluded` would have come; the others, which still heard it, had not.
#[test]
fn a_spectator_one_player_no_longer_serves_stops_itself() {
    for players in [3, 5, 8] {
        for (rank, both_ways) in [(1, true), (2, false)] {
            if is_spared(players, rank) {
                continue;
            }
            let outcome = measured(unserved(players, both_ways));
            assert_eq!(outcome.assert_stopped(Wrong::QueueGuard), [0]);
            // Au premier message de trop, peu après l'abandon : le temps qu'aurait `Excluded`.
            let refused = |(_, _, text): &(usize, Wrong, String)| text.ends_with(", 113 past c");
            assert!(outcome.wrong.iter().any(refused), "{:?}", outcome.wrong);
            let since = outcome.spectator_stopped_at.unwrap() - outcome.gave_up[&0];
            assert_eq!(since, if both_ways { 14 } else { 13 });
        }
    }
}

#[test]
fn without_the_queue_guard_ggrs_panics_at_the_spectator() {
    for (rank, players) in [3, 5, 8].into_iter().enumerate() {
        let scenario = unserved(players, rank == 1).with(Fault::NoQueueGuard);
        assert_eq!(measured(scenario).assert_stopped(Wrong::Panicked), [0]);
    }
}

/// Criterion 12 bis, second case: frozen twice for 70 steps, `apart` tours apart.
fn frozen_twice(players: usize, apart: u32) -> Scenario {
    let pauses = vec![(CUT_STEP, 70), (CUT_STEP + 70 + apart, 70)];
    let name = format!("frozen twice, {apart} apart");
    let link = LinkSettings::default();
    guarded(spectator(&name, players, link, pauses), Vec::new())
}

/// Rule A without anyone giving the spectator up: its own lateness adds up.
#[test]
fn a_spectator_frozen_twice_in_a_row_stops_itself() {
    for players in [3, 5, 8] {
        let outcome = measured(frozen_twice(players, 10));
        assert_eq!(outcome.assert_stopped(Wrong::QueueGuard), []);
        let outcome = measured(frozen_twice(players, 70));
        outcome.assert_watched();
        assert_eq!(outcome.widest, 73);
    }
    // La limite : 26 passages d'écart arrêtent encore, 27 non.
    let outcome = measured(frozen_twice(3, 26));
    assert_eq!(outcome.assert_stopped(Wrong::QueueGuard), []);
    let outcome = measured(frozen_twice(3, 27));
    outcome.assert_watched();
    assert_eq!(outcome.widest, QUEUE_LIMIT);
    let scenario = frozen_twice(3, 10).with(Fault::NoQueueGuard);
    assert_eq!(measured(scenario).assert_stopped(Wrong::Panicked), []);
}

/// Read after `advance_frame`, `c` is one more than the one GGRS used for a late spectator: the
/// queue overflows at a distance of 126 instead of 127. The margin of `QUEUE_LIMIT` covers it.
#[test]
fn the_queue_overflows_one_frame_before_the_distance_says() {
    let outcome = measured(frozen_twice(3, 14).with(Fault::NoQueueGuard));
    outcome.assert_holds();
    assert_eq!(outcome.widest, 125);
    let outcome = measured(frozen_twice(3, 13).with(Fault::NoQueueGuard));
    outcome.assert_stopped(Wrong::Panicked);
    assert_eq!(outcome.widest, 126);
}

/// Criterion 14 ter: one direction of the link between the spectator and a player is cut for
/// `tours`; the player changes with the case.
fn cut_for_a_while(players: usize, rank: usize, from_spectator: bool) -> Scenario {
    let (tours, other) = [(30, 0), (45, 2), (60, players - 1)][rank];
    let (from, to) = if from_spectator {
        (1, other)
    } else {
        (other, 1)
    };
    let name = format!("{from} to {to} cut for {tours} tours");
    let scenario = spectator(&name, players, LinkSettings::default(), Vec::new());
    guarded(scenario, vec![cut(from, to, tours)])
}

/// Most inputs of the player the spectator left unacknowledged. Not less than the cut lasted: it
/// did cut, and the player played on meanwhile. Under the limit: `assert_watched`.
fn assert_unacked(outcome: &Outcome, tours: u32) {
    let name = &outcome.name;
    assert!(outcome.most_unacked >= tours as Frame, "{name}");
}

/// Rule D: the player gets again a reference the spectator still has.
#[test]
fn a_spectator_cut_from_a_player_catches_up() {
    for players in [3, 5, 8] {
        for rank in 0..3 {
            if is_spared(players, rank) {
                continue;
            }
            let outcome = measured(cut_for_a_while(players, rank, true));
            outcome.assert_watched();
            assert!(outcome.repeated > 0);
            let (tours, expected) = [(30, 35), (45, 51), (60, 63)][rank];
            assert_unacked(&outcome, tours);
            // L'horloge de GGRS n'y peut rien : la machine coupée accuse d'avance les entrées de
            // l'éliminé. Sans délai, il n'a plus rien à relancer dès qu'il est bloqué.
            assert_eq!(outcome.most_unacked, expected, "{}", outcome.name);
        }
    }
}

/// Nothing is sent to the player any more, and the spectator ignores what it sends. GGRS will not
/// send its inputs again either, with an acknowledgement, after 200 ms: the player acknowledged
/// them all in advance. So this does not depend on the speed of the machine. The spectator stays
/// frozen, the player gives it up at 100, then its own guard stops it, `Excluded` missing.
#[test]
fn without_the_repeated_acknowledgement_the_spectator_stays_frozen() {
    for (rank, players) in [3, 5, 8].into_iter().enumerate() {
        let other = [0, 2, players - 1][rank];
        let scenario = cut_for_a_while(players, rank, true).with(Fault::NoRepeatedAck);
        let outcome = measured(scenario);
        assert_eq!(outcome.repeated, 0);
        assert_eq!(outcome.assert_stopped(Wrong::QueueGuard), [other]);
    }
}

/// Counted in frames of the session, the 4 frames never pass: once stuck, the spectator plays
/// none. The shortest cut already loses it.
#[test]
fn a_repetition_counted_in_frames_of_the_session_never_comes() {
    let scenario = cut_for_a_while(3, 0, true).with(Fault::RepeatByFrame);
    let outcome = measured(scenario);
    assert_eq!(outcome.repeated, 0);
    assert_eq!(outcome.assert_stopped(Wrong::QueueGuard), [0]);
}

/// The other direction repairs itself: the spectator received nothing, its reference is intact.
/// With rule D and without it.
#[test]
fn a_player_cut_from_the_spectator_needs_no_repetition() {
    for players in [3, 5, 8] {
        for rank in 0..3 {
            if is_spared(players, rank) {
                continue;
            }
            let (tours, expected) = [(30, 33), (45, 48), (60, 63)][rank];
            for fault in [Fault::None, Fault::NoRepeatedAck] {
                let outcome = measured(cut_for_a_while(players, rank, false).with(fault));
                outcome.assert_watched();
                assert_unacked(&outcome, tours);
                assert_eq!(outcome.most_unacked, expected, "{}", outcome.name);
            }
        }
    }
}

/// The longest cut, each direction in turn, on links with a delay of 5 tours: the
/// acknowledgements come back later still, and stay under the limit. No loss here: with losses
/// the count depends on the draw (measured by hand, see the spec).
///
/// From the spectator, a range and not a number: for a few tours after it gets stuck, it waits
/// for the acknowledgement of its own last inputs. If GGRS sends them again just then, 200 ms
/// after the last input it read, the repetition starts again from there, and the first one to
/// pass after the cut comes a few tours earlier or later.
#[test]
fn a_cut_on_slow_links_holds() {
    for from_spectator in [true, false] {
        let mut scenario = cut_for_a_while(3, 2, from_spectator);
        scenario.name += ", delay 5";
        scenario.link.delay_tours = 5;
        let outcome = measured(scenario);
        outcome.assert_watched();
        assert_unacked(&outcome, 60);
        if !from_spectator {
            assert_eq!(outcome.most_unacked, 78);
        }
    }
}

/// Both rules on a lossy network: neither gets in the way.
#[test]
fn a_spectator_under_both_rules_keeps_watching() {
    for players in [3, 5] {
        let scenario = spectator("watches, both rules", players, LOSSY, Vec::new());
        measured(guarded(scenario, Vec::new())).assert_watched();
    }
}

// ------------------------------------------------------------------------------------------
// The eliminated player who leaves, and the one given up (task 1c): rule C, and `G`.
//
// Rules A and D are followed everywhere. Neither the 500 ms of criterion 14 quater nor
// `Excluded` exist here.
// ------------------------------------------------------------------------------------------

/// The slots other than `out`, those of `mask` first: one bit per slot, in their order, neither
/// none nor all.
fn split_by(players: usize, out: usize, mask: u32) -> (Vec<usize>, Vec<usize>) {
    let survivors: Vec<usize> = (0..players).filter(|&slot| slot != out).collect();
    let of_mask = |slot: &usize| {
        let rank = survivors.iter().position(|s| s == slot).unwrap();
        mask >> rank & 1 == 1
    };
    survivors.iter().partition(|&slot| of_mask(slot))
}

/// Criterion 14 bis: slot `out` never lets go of its button, and leaves `tours` tours after the
/// step of its elimination. The survivors of `mask` cannot confirm it before the decision: each
/// lacks the inputs of one player past frame `after`. In turn, of a survivor that has confirmed
/// (then it received more real inputs of the leaver than that one kept), and of the leaver itself
/// (then it lacks the last ones that count); `first` says which comes first.
fn out_and_gone(
    players: usize,
    out: usize,
    tours: u64,
    mask: u32,
    first: usize,
    after: Frame,
) -> Scenario {
    let (late, ahead) = split_by(players, out, mask);
    let mute = |(rank, &to): (usize, &usize)| Mute {
        from: [ahead[0], out][(rank + first) % 2],
        to,
        after,
    };
    let leave = killed(out, When::ToursAfterElimination(tours));
    let name = format!("{players} players, {out} out, gone {tours} later, late {late:?}, {first}");
    Scenario {
        mutes: late.iter().enumerate().map(mute).collect(),
        habit: Habit::Presses,
        seed: 1_000 + tours * 10 + players as u64,
        ..given_out(Scenario::new(name, players, vec![leave]), out)
    }
}

/// Like `is_spared`, for the longer series of task 1c: at 8 players in debug, one case out of six.
fn is_thinned(players: usize, rank: usize) -> bool {
    cfg!(debug_assertions) && players == 8 && rank % 6 != 2
}

/// `LIFE`, shorter in debug for the budget of the file: still past the 128 inputs GGRS keeps.
const SHORT_LIFE: u32 = if cfg!(debug_assertions) { 150 } else { LIFE };

/// Slot `out` is eliminated at `OUT_STEP`, rules A and D are followed.
fn given_out(scenario: Scenario, out: usize) -> Scenario {
    Scenario {
        eliminated: Some(Eliminated {
            slot: out,
            step: OUT_STEP,
            pauses: Vec::new(),
            watches: true,
        }),
        guarded: true,
        life: SHORT_LIFE,
        ..scenario
    }
}

/// Criterion 14 quater: slot `out` is given up at 100 unacknowledged inputs, then slot `gone`
/// leaves, `after` tours later. The machine of `out` is frozen for good, or, with `unheard_by`,
/// plays on while its links with that slot are cut.
fn given_up_then_gone(
    players: usize,
    out: usize,
    gone: usize,
    after: u64,
    unheard_by: Option<usize>,
) -> Scenario {
    let leaves = vec![
        Leave {
            slot: out,
            when: When::ToursAfterGivingUp(0),
            how: How::GivenUp,
        },
        killed(gone, When::ToursAfterGivingUp(after)),
    ];
    let name = format!(
        "{players} players, {out} given up, {gone} gone {after} later, unheard by {unheard_by:?}"
    );
    let mut scenario = given_out(Scenario::new(name, players, leaves), out);
    scenario.freeze_within = 6;
    match unheard_by {
        Some(by) => scenario.cuts = vec![cut(by, out, FOR_GOOD), cut(out, by, FOR_GOOD)],
        None => scenario.eliminated.as_mut().unwrap().pauses = vec![(CUT_STEP, u32::MAX / 2)],
    }
    scenario
}

impl Outcome {
    /// Nobody noticed: same steps and checksums as the reference everywhere, no false alarm, and
    /// the bot played these slots only. (`outcome` compares the steps, the inputs included.)
    fn assert_unnoticed(&self, bots: &[usize]) {
        self.assert_holds();
        assert_eq!(self.bots, bots, "{}", self.name);
    }

    /// The situation of criterion 14 bis did occur: some survivors had confirmed the elimination
    /// as the player left, and still not those of `late` as the reports were taken; it was
    /// pressing its button after its elimination.
    fn assert_split(&self, late: &[usize]) {
        let (name, exit) = (&self.name, &self.exits[0]);
        assert!(!exit.confirmed_then.is_empty(), "{name}: {exit:?}");
        assert!(!exit.confirmed.is_empty(), "{name}: {exit:?}");
        assert!(!late.is_empty(), "{name}");
        assert!(
            late.iter().all(|s| exit.behind.contains(s)),
            "{name}: {exit:?}"
        );
        assert!(exit.pressed > 0, "{name}: {exit:?}");
    }

    /// Reports drawn from what GGRS was given would have contradicted each other.
    fn assert_contested(&self) {
        let exit = &self.exits[0];
        assert!(!exit.contested.is_empty(), "{}: {exit:?}", self.name);
    }
}

/// One case of the series of criterion 14 bis: the slot of the leaver, the survivors that are
/// late, the frame they stop at and the tours they take to freeze the leaver change with it.
fn departure(players: usize, tours: u64, first: usize) -> (Scenario, Vec<usize>) {
    let case = tours as usize;
    let masks = (1 << (players - 1)) - 2;
    let mask = 1 + (case * 5 + first) as u32 % masks;
    let after = OUT_STEP as Frame - [9, 5, 2][case % 3];
    let mut scenario = out_and_gone(players, case % players, tours, mask, first, after);
    scenario.freeze_within = [0, 6, 12][case / 3 % 3];
    let late = scenario.mutes.iter().map(|mute| mute.to).collect();
    (scenario, late)
}

/// Rule C: 0 to 20 tours after its elimination. The leaver plays 17 steps past it at most: it
/// still waits for the machines that are late.
fn an_eliminated_player_leaves(players: usize) {
    for tours in 0..=20 {
        for first in [0, 1] {
            if is_thinned(players, 2 * tours as usize + first) {
                continue;
            }
            let (scenario, late) = departure(players, tours, first);
            let outcome = run(scenario);
            outcome.assert_unnoticed(&[]);
            outcome.assert_split(&late);
            let exit = &outcome.exits[0];
            assert_eq!(exit.tours, tours, "{}", outcome.name);
            assert!(exit.steps <= 17, "{}: {exit:?}", outcome.name);
            // Dès un tour, des rapports tirés de ce que GGRS a reçu se contrediraient.
            if first == 0 && tours > 0 {
                outcome.assert_contested();
            }
        }
    }
}

#[test]
fn an_eliminated_player_leaves_at_3_players() {
    an_eliminated_player_leaves(3);
}

#[test]
fn an_eliminated_player_leaves_at_5_players() {
    an_eliminated_player_leaves(5);
}

#[test]
fn an_eliminated_player_leaves_at_8_players() {
    an_eliminated_player_leaves(8);
}

/// Delay, jitter and loss.
const ROUGH: [LinkSettings; 4] = [
    LinkSettings {
        delay_tours: 2,
        jitter_tours: 0,
        loss_percent: 0,
    },
    LinkSettings {
        delay_tours: 3,
        jitter_tours: 2,
        loss_percent: 0,
    },
    LinkSettings {
        delay_tours: 2,
        jitter_tours: 4,
        loss_percent: 10,
    },
    LinkSettings {
        delay_tours: 4,
        jitter_tours: 6,
        loss_percent: 20,
    },
];

/// The same with delay, jitter and loss. The tours are the least: the player leaves once a
/// survivor has confirmed its elimination.
fn rough_departure(players: usize) {
    let mut contested = 0;
    for (rank, link) in ROUGH.into_iter().enumerate() {
        for (turn, tours) in [5, 12, 20].into_iter().enumerate() {
            if is_thinned(players, 3 * rank + (turn + rank) % 3) {
                continue;
            }
            let first = (rank + turn) % 2;
            let masks = (1 << (players - 1)) - 2;
            let mask = 1 + (rank * 7 + turn * 3) as u32 % masks;
            let out = (rank + turn) % players;
            let after = OUT_STEP as Frame - 9;
            let mut scenario = out_and_gone(players, out, tours, mask, first, after);
            let late: Vec<usize> = scenario.mutes.iter().map(|mute| mute.to).collect();
            scenario.name += &format!(", rough {rank}");
            scenario.link = link;
            scenario.freeze_within = 12;
            scenario.deliver_within = 15;
            let outcome = run(scenario);
            outcome.assert_unnoticed(&[]);
            outcome.assert_split(&late);
            assert!(outcome.exits[0].tours >= tours);
            contested += usize::from(!outcome.exits[0].contested.is_empty());
        }
    }
    // Combien : les relances de GGRS suivent l'horloge réelle, et changent les tirages.
    assert!(contested > 0);
}

#[test]
fn an_eliminated_player_leaves_a_rough_network_at_3_players() {
    rough_departure(3);
}

#[test]
fn an_eliminated_player_leaves_a_rough_network_at_5_players() {
    rough_departure(5);
}

#[test]
fn an_eliminated_player_leaves_a_rough_network_at_8_players() {
    rough_departure(8);
}

/// Without rule C, the reports are drawn from what GGRS was given: a machine that has replaced
/// the player reports empty inputs, another its real ones, and the game stops for everyone.
/// Wrongly: the same game holds with the rule (`an_eliminated_player_leaves`).
#[test]
fn reports_with_forged_inputs_stop_everyone() {
    for players in [3, 5, 8] {
        for tours in [1, 10, 20] {
            let (scenario, late) = departure(players, tours, 0);
            let out = scenario.leaves[0].slot;
            let outcome = run(scenario.with(Fault::ForgedReports));
            outcome.assert_split(&late);
            outcome.assert_everyone(&[Wrong::Stuck, Wrong::Contradiction]);
            // La première image où une entrée fabriquée, vide, en contredit une vraie.
            let frame = outcome.exits[0].contested[0];
            assert!(frame >= OUT_STEP as Frame);
            let about = format!("about slot {out}, frame {frame}: ");
            for (_, kind, text) in &outcome.wrong {
                if *kind == Wrong::Contradiction {
                    let inputs = text.strip_prefix(&about).expect(text);
                    let forged = |input: &str| input.starts_with("0 from slot");
                    assert_eq!(
                        inputs.split(", ").filter(|i| forged(i)).count(),
                        1,
                        "{text}"
                    );
                }
            }
        }
    }
}

impl Outcome {
    /// Exactly these failures on every survivor.
    fn assert_everyone(&self, expected: &[Wrong]) {
        let leaves = |slot: &usize| self.takeovers.iter().any(|(s, ..)| s == slot);
        for slot in (0..self.players).filter(|slot| !leaves(slot)) {
            let mut got: Vec<Wrong> = (self.wrong.iter())
                .filter(|(s, ..)| *s == slot)
                .map(|&(_, kind, _)| kind)
                .collect();
            got.sort_unstable();
            assert_eq!(
                got, expected,
                "{}, slot {slot}: {:?}",
                self.name, self.wrong
            );
        }
    }

    /// The eliminated player was given up at 100 unacknowledged inputs, by `unheard_by` alone if
    /// it is the only one that no longer heard it, and `gone` left `after` tours later.
    fn assert_given_up_first(&self, out: usize, after: u64, unheard_by: Option<usize>) {
        let name = &self.name;
        let gave_up_at = *self.gave_up.values().min().expect(name);
        assert_eq!(self.most_unacked, SPECTATOR_LIMIT, "{name}");
        assert!(!self.gave_up.contains_key(&out), "{name}");
        if let Some(by) = unheard_by {
            let by_itself: Vec<usize> = self.gave_up.keys().copied().collect();
            assert_eq!(by_itself, [by], "{name}: the others learnt it");
        }
        assert_eq!(self.exits[1].gone_at, gave_up_at + after, "{name}");
    }
}

/// The four cases of each number of players: tours between the two, eliminated player, second
/// leaver, and the machine that no longer hears the first, if the first is not simply frozen.
fn given_up_cases(players: usize) -> [(u64, usize, usize, Option<usize>); 4] {
    [
        (1, 0, 1, None),
        (12, 1, players - 1, None),
        (1, 1, 0, Some(2)),
        (12, players - 1, 1, Some(0)),
    ]
}

/// Given up, the eliminated player enters `G`, everywhere: the decision about the next leaver
/// does not wait for its report, and the bot of that one plays the same everywhere. At 3
/// players, a single survivor is left: compared with the reference alone.
fn given_up_then_a_departure(players: usize) {
    for (rank, (after, out, gone, by)) in given_up_cases(players).into_iter().enumerate() {
        for (turn, link) in [LinkSettings::default(), ROUGH[1], ROUGH[2]]
            .into_iter()
            .enumerate()
        {
            if is_thinned(players, rank + turn) {
                continue;
            }
            let mut scenario = given_up_then_gone(players, out, gone, after, by);
            scenario.name += &format!(", link {turn}");
            scenario.link = link;
            scenario.seed = 2_000 + (10 * rank + turn) as u64;
            let outcome = run(scenario);
            outcome.assert_unnoticed(&[gone]);
            outcome.assert_given_up_first(out, after, by);
            // Au second départ, l'abandonné est gelé chez tous les autres ; ou, un tour après
            // l'abandon, chez ceux-là seuls qui ont compté 100 dès ce tour.
            let first = outcome.exits[1].gone_at - after;
            let counted = |s: &usize| outcome.gave_up.get(s) == Some(&first);
            let others = (0..players).filter(|&s| s != out && s != gone);
            let expected: Vec<usize> = others.filter(|s| after > 1 || counted(s)).collect();
            assert_eq!(outcome.exits[1].frozen_out, expected, "{}", outcome.name);
            for (_, _, reported) in &outcome.takeovers {
                assert!(!reported.contains_key(&out), "{}", outcome.name);
            }
        }
    }
}

#[test]
fn a_departure_after_a_spectator_was_given_up_holds_at_3_players() {
    given_up_then_a_departure(3);
}

#[test]
fn a_departure_after_a_spectator_was_given_up_holds_at_5_players() {
    given_up_then_a_departure(5);
}

#[test]
fn a_departure_after_a_spectator_was_given_up_holds_at_8_players() {
    given_up_then_a_departure(8);
}

/// Kept out of `G`, the player given up is still a survivor: the decision waits for its report,
/// which never comes (frozen) or which one machine drops, and the game stays stuck.
#[test]
fn a_spectator_given_up_outside_the_group_blocks_the_decision() {
    for players in [3, 5, 8] {
        for (rank, (after, out, gone, by)) in given_up_cases(players).into_iter().enumerate() {
            if is_thinned(players, rank) {
                continue;
            }
            let scenario = given_up_then_gone(players, out, gone, after, by);
            let outcome = run(scenario.with(Fault::LocalGivingUp));
            outcome.assert_given_up_first(out, after, by);
            outcome.assert_everyone(&[Wrong::Stuck]);
            let reason = format!(", the decision about slot {gone} waits for [{out}]");
            let because = |(_, _, text): &(usize, Wrong, String)| text.ends_with(&reason);
            assert!(outcome.wrong.iter().all(because), "{:?}", outcome.wrong);
        }
    }
}
