//! Expérience « verrou », tâche 1 de la spec 013 (ADR 0021) : peut-on faire vivre un joueur parti
//! pour GGRS 0.13.0, sans qu'il apprenne le départ, en fabriquant ses messages dans l'enveloppe
//! du socket ? Résultat : `docs/specs/013-bot-remplacant.md`, « Tâche 1 : résultat ».
//!
//! **Expérimental.** Rien ici n'est du code de production, et rien n'y change. Comme
//! `disconnect_experiment.rs`, ce fichier conduit directement les sessions P2P de GGRS avec les
//! réglages de `Session` ; les délais de déconnexion sont hors d'atteinte.
//!
//! - `Tap` : l'enveloppe du socket. Elle décode les entrées de chaque pair (différence puis RLE,
//!   comme GGRS), jette les messages d'un joueur gelé, et ajoute les messages fabriqués.
//! - L'arbitre (`Experiment::referee`) tient lieu du canal de groupe : il attend le rapport de
//!   chaque survivant, retient le **maximum** des dernières images reçues, et livre la décision à
//!   chacun avec son propre retard. Il ne connaît que ce que les enveloppes ont décodé.
//! - Le bot de l'expérience est une fonction pure de l'état, très sensible à lui (`bot_input`).
//! - La référence (`Experiment::reference`) est rejouée d'une traite, sans GGRS ni réseau, depuis
//!   les entrées **données** par les joueurs, jamais depuis ce que les machines ont relevé.
//! - `Fault` retire une pièce du mécanisme à la fois : chaque témoin doit échouer, et comme prévu.
//!
//! Rien n'affirme un temps. L'horloge réelle de GGRS (relances toutes les 200 ms) ne change que le
//! nombre de tours, et avec des pertes l'écart obtenu, jamais ce qui est affirmé.

mod common;

use std::any::Any;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::time::{Duration, Instant};

use common::group::GROUP_IDS;
use common::{Draw, drawn_inputs};
use ggrs::{
    DesyncDetection, Frame, GgrsError, GgrsEvent, GgrsRequest, Message, NULL_FRAME,
    NonBlockingSocket, P2PSession, PlayerType, SessionBuilder, SessionState,
};
use sb_net::transport::memory::LinkSettings;
use sb_net::transport::mesh::{MemoryMesh, MeshSocket};
use sb_net::{
    DESYNC_INTERVAL, FPS, INPUT_DELAY, MAX_PREDICTION, NetInput, PeerId, SbConfig,
    apply_requests_observed,
};
use sb_sim::{ArenaId, Horizontal, LastStand, MiniGame, Sandbox, StepInput};

const GAME_SEED: u64 = 0x5eed_0013;
const INPUT_SEED: u64 = 0x0013_0001;

/// Out of reach: GGRS never declares anyone disconnected on its own (spec 013, choice 2, step 1).
const NEVER: Duration = Duration::from_secs(3600);

/// Steps every survivor must confirm after the last takeover.
const LIFE: u32 = 600;
/// Steps simulated past `LIFE`, so that `LIFE` steps are confirmed.
const MARGIN: u32 = 2 * MAX_PREDICTION as u32;
/// Step at which the first departure happens, unless the scenario says otherwise.
const LEAVE_STEP: u32 = 90;

/// The marker of the spec: bit 12 of `NetInput`, which no valid input has.
const BOT: u16 = 1 << 12;
/// The second marker, for a player whose last input was already `BOT` (see `forged_marker`).
const BOT_BIS: u16 = 1 << 13;

/// Last inputs of the leaver a survivor puts in its report (spec 013, choice 2, step 3).
const REPORT_INPUTS: usize = 32;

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
    /// Last input of this peer GGRS acknowledged to it.
    acked: Option<Frame>,
    /// Last of our own inputs GGRS sent to this peer.
    sent_through: Option<Frame>,
    /// Advantage in the last quality report of this peer.
    advantage: Option<i16>,
    frozen: bool,
    /// Messages of this peer dropped since the freeze.
    dropped: u64,
}

impl Peer {
    fn last(&self) -> Frame {
        self.inputs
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
            }
        }
    }
}

struct Envelope {
    /// By slot; the own slot is never used.
    peers: Vec<Peer>,
    /// Forged messages, handed to GGRS at its next passage through the network.
    forged: Vec<(PeerId, Message)>,
}

struct Tap {
    inner: MeshSocket,
    shared: Rc<RefCell<Envelope>>,
}

impl NonBlockingSocket<PeerId> for Tap {
    fn send_to(&mut self, message: &Message, to: &PeerId) {
        let mut shared = self.shared.borrow_mut();
        let peer = &mut shared.peers[slot_of(*to)];
        if !peer.watched {
            self.inner.send_to(message, to);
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
            self.inner.send_to(message, to);
        }
    }

    fn receive_all_messages(&mut self) -> Vec<(PeerId, Message)> {
        let mut shared = self.shared.borrow_mut();
        let mut messages = Vec::new();
        for (from, message) in self.inner.receive_all_messages() {
            let peer = &mut shared.peers[slot_of(from)];
            if peer.frozen {
                peer.dropped += 1;
                continue;
            }
            if !peer.watched {
                messages.push((from, message));
                continue;
            }
            let (magic, kind, body) = split(&message);
            assert!(peer.magic.is_none_or(|known| known == magic));
            peer.magic = Some(magic);
            match kind {
                INPUT_KIND => {
                    let (_, _, start, _, bytes): InputBody = bincode::deserialize(&body).unwrap();
                    peer.read_inputs(start, &bytes);
                }
                QUALITY_REPORT_KIND => {
                    let (advantage, _): (i16, u128) = bincode::deserialize(&body).unwrap();
                    peer.advantage = Some(advantage);
                }
                _ => {}
            }
            messages.push((from, message));
        }
        messages.append(&mut shared.forged);
        messages
    }
}

impl Envelope {
    /// Forges the message with the inputs of `slot` after the last one GGRS has, through frame
    /// `through`: those of `fill` through frame `last`, then `marker`.
    fn feed(&mut self, slot: usize, through: Frame, bot: &Bot, fault: Fault) {
        let players = self.peers.len();
        let peer = &mut self.peers[slot];
        let received = peer.last();
        if through <= received {
            return;
        }
        let inputs: Vec<u16> = (received + 1..=through)
            .map(|frame| {
                if frame > bot.last {
                    bot.marker
                } else {
                    // Les images 0 et 1 ne sont jamais envoyées : le délai d'entrée les laisse vides.
                    let blank = (frame < INPUT_DELAY as Frame).then_some(0);
                    bot.fill
                        .get(&frame)
                        .copied()
                        .or(blank)
                        .unwrap_or_else(|| panic!("no report has input {frame} of slot {slot}"))
                }
            })
            .collect();
        let reference = match fault {
            Fault::BlankReference => 0,
            _ => peer.inputs.get(&received).copied().unwrap_or(0),
        };
        let magic = match fault {
            Fault::WrongMagic => peer.magic.unwrap().wrapping_add(1),
            _ => peer.magic.unwrap(),
        };
        let ack = match fault {
            Fault::NoAck => NULL_FRAME,
            _ => peer.sent_through.unwrap_or(NULL_FRAME),
        };
        let body: InputBody = (
            vec![(false, NULL_FRAME); players],
            false,
            received + 1,
            ack,
            encode_inputs(reference, &inputs),
        );
        self.forged
            .push((GROUP_IDS[slot], forge(magic, INPUT_KIND, &body)));
        if fault != Fault::WrongMagic {
            peer.inputs.extend((received + 1..).zip(inputs));
        }
    }

    fn neutral_quality(&mut self, slot: usize) {
        let magic = self.peers[slot].magic.unwrap();
        let message = forge(magic, QUALITY_REPORT_KIND, &(0i16, 0u128));
        self.forged.push((GROUP_IDS[slot], message));
    }
}

/// A takeover, as one machine applies it.
#[derive(Clone, Debug)]
struct Bot {
    /// Last frame played with the inputs of the leaver.
    last: Frame,
    fill: BTreeMap<Frame, u16>,
    marker: u16,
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
}

#[derive(Clone, Copy, Debug)]
enum When {
    /// When the first machine that stays has simulated this many steps.
    Step(u32),
    /// This many tours after the first departure.
    ToursAfterFirst(u64),
    /// This many tours after the decision on the first departure.
    ToursAfterDecision(u64),
}

#[derive(Clone, Debug)]
enum How {
    /// The leaver's links are cut one after the other, so that each other machine still present
    /// (ascending slots) receives this many frames more than the least served.
    Gaps(Vec<u32>),
    /// The process is killed: no longer called, but its messages on their way arrive.
    Killed,
    /// Only the link with this slot is cut; both keep playing with the others until everyone is
    /// stuck, then the leaver is replaced. It is still called afterwards.
    LinkWith(usize),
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
    /// Sends the `BOT` marker itself (hostile, or a corrupted input).
    ForgesMarker,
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
    /// Choose the marker so that it differs from what the leaver last sent.
    distinct_marker: bool,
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
            distinct_marker: false,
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
    /// It did not confirm `LIFE` steps after the takeover.
    Stuck,
    /// The replaced player alone is enough for GGRS to advise waiting, every 60 frames.
    HeldBack,
}

struct Machine<G: MiniGame + 'static> {
    slot: usize,
    session: P2PSession<SbConfig<G>>,
    envelope: Rc<RefCell<Envelope>>,
    game: G,
    /// `history[s - 1]`: step `s`, as last simulated.
    history: Vec<(Vec<StepInput>, u64)>,
    confirmed: u32,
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Here,
    /// Its links are being cut.
    Falling,
    Gone,
    Decided,
}

struct Leaver {
    leave: Leave,
    phase: Phase,
    gone_at: u64,
    decided_at: u64,
    /// By slot: tour from which the machine freezes the leaver, then applies the decision.
    freeze_at: Vec<u64>,
    deliver_at: Vec<u64>,
    last: Frame,
    pool: BTreeMap<Frame, u16>,
    /// Last frame received by each survivor, as reported at the decision.
    reported: BTreeMap<usize, Frame>,
}

struct Outcome {
    name: String,
    /// By leaver, in the order of the scenario: slot, `L`, last frame reported by each survivor.
    takeovers: Vec<(usize, Frame, BTreeMap<usize, Frame>)>,
    wrong: Vec<(usize, Wrong, String)>,
    deepest: Frame,
    /// Weight of the first leaver in the wait advice of each survivor, when it left late.
    weights: Vec<i32>,
    merged_rollback: bool,
    /// Survivors that saw a desynchronization with a player already gone.
    false_alarms: usize,
    /// Messages of a frozen player dropped, over all survivors.
    dropped: u64,
    /// Highest advantage a survivor held for the first leaver when it froze it.
    frozen_advantage: Option<i16>,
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

    fn assert_holds(&self) {
        assert!(self.wrong.is_empty(), "{}: {:#?}", self.name, self.wrong);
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
}

impl<G: MiniGame + 'static> Experiment<G> {
    fn new(scenario: Scenario, fresh: G) -> Self {
        let players = scenario.players;
        let ids = &GROUP_IDS[..players];
        // La poignée de main se fait sans perte : ses relances suivent l'horloge réelle.
        let (mesh, sockets) = MemoryMesh::new(ids, LinkSettings::default(), scenario.seed).unwrap();
        let machines: Vec<Machine<G>> = sockets
            .into_iter()
            .enumerate()
            .map(|(slot, socket)| new_machine(slot, players, socket, fresh.clone()))
            .collect();
        for leave in &scenario.leaves {
            for machine in &machines {
                machine.envelope.borrow_mut().peers[leave.slot].watched = true;
            }
        }
        let mut inputs: Vec<Vec<NetInput>> =
            drawn_inputs(INPUT_SEED ^ scenario.seed, players, 1400)
                .into_iter()
                .map(|step| step.into_iter().map(NetInput::from).collect())
                .collect();
        for leave in &scenario.leaves {
            for step in &mut inputs {
                match scenario.habit {
                    Habit::Plays => {}
                    Habit::Idle => step[leave.slot] = NetInput::default(),
                    Habit::ForgesMarker => step[leave.slot] = NetInput(BOT),
                }
            }
        }
        let leavers = scenario
            .leaves
            .iter()
            .map(|leave| Leaver {
                leave: leave.clone(),
                phase: Phase::Here,
                gone_at: 0,
                decided_at: 0,
                freeze_at: vec![0; players],
                deliver_at: vec![0; players],
                last: NULL_FRAME,
                pool: BTreeMap::new(),
                reported: BTreeMap::new(),
            })
            .collect();
        Experiment {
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

    /// Slots that never leave.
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
        let leaver = &mut self.leavers[index];
        leaver.phase = Phase::Gone;
        leaver.gone_at = tour;
        leaver.freeze_at = freeze_at;
    }

    /// Between two tours: makes the departures, and decides once every machine still present has
    /// frozen the leaver.
    fn referee(&mut self) {
        let tour = self.mesh.tour();
        for index in 0..self.leavers.len() {
            let Leave { slot, when, how } = self.leavers[index].leave.clone();
            if self.leavers[index].phase == Phase::Here {
                let first = &self.leavers[0];
                let is_time = match when {
                    When::Step(step) => self.machines[self.staying()[0]].game.step() >= step,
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
                    How::Killed => self.gone(index),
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
            if self.leavers[index].phase == Phase::Gone {
                self.decide(index);
            }
        }
    }

    /// Takes the reports of the machines still present, if all of them have frozen the leaver.
    fn decide(&mut self, index: usize) {
        let slot = self.leavers[index].leave.slot;
        let present = self.present();
        let frozen = |&s: &usize| self.machines[s].envelope.borrow().peers[slot].frozen;
        if !present.iter().all(frozen) {
            return;
        }
        let mut pool: BTreeMap<Frame, u16> = BTreeMap::new();
        let mut reported = BTreeMap::new();
        for &s in &present {
            let envelope = self.machines[s].envelope.borrow();
            let peer = &envelope.peers[slot];
            reported.insert(s, peer.last());
            for (&frame, &input) in peer.inputs.iter().rev().take(REPORT_INPUTS) {
                assert_eq!(*pool.entry(frame).or_insert(input), input);
                // Critère 3 : ce que l'enveloppe a décodé est ce que le joueur a donné.
                let given = usize::try_from(frame).unwrap() - INPUT_DELAY;
                assert_eq!(NetInput(input), self.inputs[given][slot], "frame {frame}");
            }
        }
        let tour = self.mesh.tour();
        let within = self.scenario.deliver_within;
        let deliver_at = (0..self.scenario.players)
            .map(|_| tour + u64::from(self.draw.below(within + 1)))
            .collect();
        let leaver = &mut self.leavers[index];
        leaver.last = *reported.values().max().unwrap();
        leaver.pool = pool;
        leaver.reported = reported;
        leaver.deliver_at = deliver_at;
        leaver.decided_at = tour;
        leaver.phase = Phase::Decided;
    }

    /// Before a call of machine `index`: freezes, applies decisions, keeps the virtual players
    /// ahead. Returns the leavers' first missing frames for the decisions applied now.
    fn prepare(&mut self, index: usize) -> Vec<Frame> {
        let tour = self.mesh.tour();
        let Scenario { fault, lead, .. } = self.scenario;
        let machine = &mut self.machines[index];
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
                let last_input = envelope.peers[slot].inputs.get(&own_last).copied();
                machine.bots[slot] = Some(Bot {
                    last: if fault == Fault::OwnLast {
                        own_last
                    } else {
                        leaver.last
                    },
                    fill: leaver.pool.clone(),
                    marker: match fault {
                        Fault::EmptyMarker => 0,
                        _ if self.scenario.distinct_marker && last_input == Some(BOT) => BOT_BIS,
                        _ => BOT,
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
                // Tout ce qu'un survivant a reçu est donné d'un coup, puis le marqueur.
                envelope.feed(slot, through.max(bot.last + 1), bot, fault);
            }
        }
        taken_over
    }

    /// One call of machine `index`. Returns whether a new step was simulated.
    fn call(&mut self, index: usize, target: u32) -> bool {
        if self.machines[index].crashed {
            return false;
        }
        let taken_over = self.prepare(index);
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
                machine.wrong.push((Wrong::Panicked, panic_message(&panic)));
                return false;
            }
        };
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

    /// Whether machine `slot` is called at this tour.
    fn is_called(&self, slot: usize) -> bool {
        let tour = self.mesh.tour();
        let first = &self.leavers[0];
        if let Some((paused, tours)) = self.scenario.paused {
            let left = matches!(first.phase, Phase::Gone | Phase::Decided);
            if slot == paused && left && tour < first.gone_at + tours {
                return false;
            }
        }
        let steps = self.machines[self.staying()[0]].game.step();
        if slot == first.leave.slot && u64::from(steps) < self.scenario.late {
            return false;
        }
        self.present().contains(&slot)
            || self.leavers.iter().any(|leaver| {
                leaver.leave.slot == slot && matches!(leaver.leave.how, How::LinkWith(_))
            })
    }

    fn tour(&mut self, target: u32) {
        self.referee();
        let mut progress = false;
        for index in 0..self.machines.len() {
            if self.is_called(index) {
                progress |= self.call(index, target);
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
            let decided = self.leavers.iter().all(|l| l.phase == Phase::Decided);
            let target = if decided {
                let last = self.leavers.iter().map(|l| l.last).max().unwrap();
                u32::try_from(last + 1).unwrap() + LIFE + MARGIN
            } else {
                u32::MAX
            };
            let done = |&s: &usize| {
                let machine = &self.machines[s];
                machine.crashed || machine.game.step() >= target
            };
            if staying.iter().all(done) || self.progress_at.elapsed() > patience {
                break;
            }
            let here = self.leavers[0].phase == Phase::Here;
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
        outcome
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
                            leaver.leave.slot == slot && frame as Frame > leaver.last
                        });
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

    fn outcome(&self) -> Outcome {
        let staying = self.staying();
        let decided = self.leavers.iter().all(|l| l.phase == Phase::Decided);
        let last = self.leavers.iter().map(|l| l.last).max().unwrap();
        let wanted = u32::try_from(last + 1).unwrap() + LIFE;
        let longest = staying.iter().map(|&s| self.machines[s].confirmed).max();
        let truth = self.reference(longest.unwrap());
        let mut wrong = Vec::new();
        let mut weights = Vec::new();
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
                note(
                    Wrong::Stuck,
                    format!("confirmed {} of {wanted}", machine.confirmed),
                );
            }
            if machine.deepest > MAX_PREDICTION as Frame {
                note(Wrong::TooDeep, format!("{} frames", machine.deepest));
            }
            for leaver in &self.leavers {
                let first = machine.first_bot_step[leaver.leave.slot];
                // L'image `L + 1` est le pas `L + 2`.
                let agreed = u32::try_from(leaver.last + 2).unwrap();
                if first != Some(agreed) {
                    note(
                        Wrong::Diverged,
                        format!("bot from step {first:?}, not {agreed}"),
                    );
                }
            }
            // Ce que le partant pèse dans le conseil d'attente de GGRS (`time_sync.rs`), une
            // fois passée la moyenne de 30 images ; GGRS retient le plus lourd des pairs, et
            // conseille d'attendre à partir de 3. Lu chez lui seul : l'estimation que les
            // survivants ont les uns des autres suit l'horloge réelle.
            let leaver = self.leavers[0].leave.slot;
            if self.scenario.late > 0
                && let Ok(stats) = machine.session.network_stats(leaver)
            {
                let weight = (stats.remote_frames_behind - stats.local_frames_behind) / 2;
                weights.push(weight);
                if weight >= 3 {
                    note(Wrong::HeldBack, format!("{weight} frames, {stats:?}"));
                }
            }
        }
        let first = self.leavers[0].leave.slot;
        let envelopes = || staying.iter().map(|&s| self.machines[s].envelope.borrow());
        Outcome {
            name: self.scenario.name.clone(),
            takeovers: self
                .leavers
                .iter()
                .map(|l| {
                    let mut reported = l.reported.clone();
                    if reported.is_empty() {
                        reported.insert(0, NULL_FRAME);
                    }
                    (l.leave.slot, l.last, reported)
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
            dropped: envelopes()
                .map(|e| e.peers.iter().map(|p| p.dropped).sum::<u64>())
                .sum(),
            frozen_advantage: envelopes().filter_map(|e| e.peers[first].advantage).max(),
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

    /// The last input the envelope decoded is the last one GGRS acknowledges, for every peer.
    fn check_mirror(&self, fault: Fault) {
        if !matches!(fault, Fault::PlainGgrs | Fault::WrongMagic) {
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
        bots: vec![None; players],
        first_bot_step: vec![None; players],
        wrong: Vec::new(),
        deepest: 0,
        merged_rollback: false,
        false_alarms: Vec::new(),
        crashed: false,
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
        assert_eq!(outcome.gap(0), gap, "{}", outcome.name);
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

/// The bound behind the 32 inputs of a report: a wider gap cannot be reached.
#[test]
fn no_gap_is_wider_than_the_bound() {
    let outcome = run(Scenario::gap(3, 0, WIDEST_GAP + 10));
    outcome.assert_holds();
    assert_eq!(outcome.gap(0), WIDEST_GAP);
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
            outcome.assert_holds();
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
            .assert_holds();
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
                    slot: players - 1,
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
    let outcome = run(Scenario::new(
        "5 players, the best served leaves",
        5,
        leaves,
    ));
    outcome.assert_holds();
    assert_eq!(outcome.takeovers[0].2.len(), 3, "reports of 1, 2 and 3");
    assert_eq!(outcome.gap(0), 4);
    assert_eq!(outcome.false_alarms, 3, "every survivor, for nothing");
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
        assert!(outcome.frozen_advantage.unwrap() >= 8, "it was late");
        assert_eq!(outcome.weights.len(), players - 1, "read on every survivor");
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

        for gap in [3, 9, 20] {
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

#[test]
fn a_frozen_advantage_would_hold_the_survivors_back() {
    let scenario = late_leaver(3).with(Fault::FrozenAdvantage);
    run(scenario).assert_fails_with(Wrong::HeldBack);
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

/// A hole in the spec: a player whose last inputs are the marker itself. GGRS predicts the
/// marker, `apply_requests` reads it as the empty input before the takeover, and the injected
/// marker matches the prediction: those steps are never resimulated with the bot. A marker
/// chosen different from the last input received closes it.
#[test]
fn a_forged_marker_needs_a_distinct_one() {
    for players in [3, 5, 8] {
        let mut scenario = Scenario::gap(players, 0, 5);
        scenario.name += ", forged marker";
        scenario.habit = Habit::ForgesMarker;
        run(scenario.clone()).assert_fails_with(Wrong::Diverged);
        scenario.name += ", distinct marker";
        scenario.distinct_marker = true;
        run(scenario).assert_holds();
    }
}
