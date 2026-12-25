//! Spec 013, tâche 3b, première moitié : de vraies `Session` qui reçoivent des messages d'entrées
//! truqués d'un joueur de la partie. Un test par famille lue dans GGRS 0.13.0 (`ggrs_wire`), au
//! duel et à 3 joueurs, en jeu et pendant la poignée de main : aucune machine ne panique, et ce
//! que chacune fait à la place est affirmé.
//!
//! - Le maillage en mémoire est sans perte ni gigue : rien n'attend un renvoi de GGRS (200 ms
//!   d'horloge réelle), tout avance au tour.
//! - Le socket du tricheur (`Tapped`) passe chaque message réel à une fonction (`Attack`), qui rend
//!   ce qui part à la place. Le `magic`, les images et les références viennent donc toujours d'un
//!   vrai message, et tout ce que rend un appel arrive au même passage au réseau de la victime.
//! - Chaque machine est appelée sous `catch_unwind` : une panique est un résultat (`End::Panic`),
//!   que le test affiche.

mod common;

use std::any::Any;
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::time::{Duration, Instant};

use common::duel::in_game;
use common::group::GROUP_IDS;
use common::sync::{delayed, straight_sums};
use common::{DRAWN_SEED, Draw, drawn_inputs};
use ggrs::{Frame, Message, NonBlockingSocket};
use sb_net::transport::memory::LinkSettings;
use sb_net::transport::mesh::{MemoryMesh, MeshSocket};
use sb_net::{
    ConfirmedStep, INPUT_DELAY, MAX_PREDICTION, NetError, PeerCounters, PeerId, Session,
    SessionSettings, SessionStatus,
};
use sb_sim::{ArenaId, MiniGame, Sandbox, StepInput};

const GAME_SEED: u64 = 0x5eed_0013;
const MESH_SEED: u64 = 0x0013_0003;
const DELAY: Frame = INPUT_DELAY as Frame;

/// The machine attacked. The cheater is the last slot.
const VICTIM: usize = 0;

/// Step from which an attack in game starts.
const ATTACK_STEP: u32 = 100;

/// Steps the game must go on for after an attack that must not stop it.
const STEPS: u32 = 200;

/// Real time added to every tour. By hand, 3 and 12 ms, for the resends of GGRS (200 ms).
const TOUR: Duration = Duration::ZERO;

/// Real time after which a game is declared stuck: a guard, not a measure.
const DEADLINE: Duration = Duration::from_secs(60);

const INPUT_KIND: u32 = 2;

/// Body of an input message of GGRS 0.13.0: status of each player, disconnection request, first
/// frame, acknowledged frame, compressed inputs.
type InputBody = (Vec<(bool, Frame)>, bool, Frame, Frame, Vec<u8>);

/// One more frame with the same input as the one before, compressed: its length (2, 0), and no
/// difference.
const SAME: [u8; 3] = [0x02, 0x02, 0x0d];

/// `count` frames from `start` with the inputs of the frame before, as a machine without news
/// sends them.
fn empty_inputs(players: usize, start: Frame, count: usize) -> InputBody {
    let statuses = vec![(false, -1); players];
    (statuses, false, start, -1, SAME.repeat(count))
}

/// A message received or sent, its input body if it is one.
#[derive(Clone)]
struct Packet {
    magic: u16,
    inputs: Option<InputBody>,
    message: Message,
}

impl Packet {
    fn read(message: &Message) -> Self {
        let bytes = bincode::serialize(message).unwrap();
        let kind = u32::from_le_bytes(bytes[2..6].try_into().unwrap());
        Packet {
            magic: u16::from_le_bytes([bytes[0], bytes[1]]),
            inputs: (kind == INPUT_KIND).then(|| bincode::deserialize(&bytes[6..]).unwrap()),
            message: message.clone(),
        }
    }

    /// An input message with the magic number of this one.
    fn forge(&self, body: &InputBody) -> Message {
        let bytes = bincode::serialize(&(self.magic, INPUT_KIND, body)).unwrap();
        bincode::deserialize(&bytes).expect("a GGRS message")
    }
}

/// What the cheater sends to the slot given instead of a real message.
type Attack = Box<dyn FnMut(usize, &Packet) -> Vec<Message>>;

struct Tapped {
    inner: MeshSocket,
    attack: Rc<RefCell<Option<Attack>>>,
}

impl NonBlockingSocket<PeerId> for Tapped {
    fn send_to(&mut self, message: &Message, to: &PeerId) {
        let Some(attack) = &mut *self.attack.borrow_mut() else {
            return self.inner.send_to(message, to);
        };
        let slot = GROUP_IDS.iter().position(|id| id == to).unwrap();
        for message in attack(slot, &Packet::read(message)) {
            self.inner.send_to(&message, to);
        }
    }

    fn receive_all_messages(&mut self) -> Vec<(PeerId, Message)> {
        self.inner.receive_all_messages()
    }
}

/// How the session of a machine ended.
#[derive(Clone, Debug, PartialEq, Eq)]
enum End {
    /// GGRS panicked: the message. In the game, the bridge catches it.
    Panic(String),
    Error(NetError),
    Disconnected(usize),
}

fn panic_message(panic: &Box<dyn Any + Send>) -> String {
    panic
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| panic.downcast_ref::<&str>().map(|text| (*text).to_owned()))
        .unwrap_or_default()
}

/// N sessions of sandbox, the last one behind a `Tapped` socket, and the same game played
/// straight through.
struct Table {
    mesh: MemoryMesh,
    sessions: Vec<Session<Sandbox>>,
    attack: Rc<RefCell<Option<Attack>>>,
    inputs: Vec<Vec<StepInput>>,
    expected: Vec<Vec<StepInput>>,
    sums: Vec<u64>,
    confirmed: Vec<Vec<ConfirmedStep>>,
    ends: Vec<Option<End>>,
    /// The victim only polls.
    victim_polls: bool,
    started: Instant,
}

impl Table {
    fn new(players: usize) -> Self {
        Self::with_settings(players, SessionSettings::default())
    }

    fn with_settings(players: usize, settings: SessionSettings) -> Self {
        let inputs = drawn_inputs(DRAWN_SEED, players, 1_000);
        let expected = delayed(&inputs, INPUT_DELAY);
        let game = Sandbox::new(players, GAME_SEED, ArenaId::TestArena);
        let sums = straight_sums(&mut game.clone(), &expected);
        let ids = &GROUP_IDS[..players];
        let link = LinkSettings {
            delay_tours: 2,
            jitter_tours: 0,
            loss_percent: 0,
        };
        let (mesh, sockets) = MemoryMesh::new(ids, link, MESH_SEED).unwrap();
        let attack: Rc<RefCell<Option<Attack>>> = Rc::default();
        let sessions = sockets
            .into_iter()
            .enumerate()
            .map(|(slot, inner)| {
                let peers: Vec<(usize, PeerId)> = ids.iter().copied().enumerate().collect();
                let peers: Vec<_> = peers.into_iter().filter(|&(s, _)| s != slot).collect();
                let game = game.clone();
                if slot + 1 == players {
                    let attack = Rc::clone(&attack);
                    let socket = Tapped { inner, attack };
                    Session::new(game, players, slot, &peers, socket, settings).unwrap()
                } else {
                    Session::new(game, players, slot, &peers, inner, settings).unwrap()
                }
            })
            .collect();
        Table {
            mesh,
            sessions,
            attack,
            inputs,
            expected,
            sums,
            confirmed: vec![Vec::new(); players],
            ends: vec![None; players],
            victim_polls: false,
            started: Instant::now(),
        }
    }

    /// From now on, `attack` decides what the cheater sends.
    fn attack(&self, attack: impl FnMut(usize, &Packet) -> Vec<Message> + 'static) {
        *self.attack.borrow_mut() = Some(Box::new(attack));
    }

    /// One call of every machine not over: `advance`, or `poll` alone (`victim_polls`). A machine
    /// over is never called again.
    fn tour(&mut self) {
        let mut progress = false;
        for (slot, session) in self.sessions.iter_mut().enumerate() {
            if self.ends[slot].is_some() {
                continue;
            }
            let step = session.game().step();
            let input = self.inputs[step as usize][slot];
            let called = catch_unwind(AssertUnwindSafe(|| {
                if self.victim_polls && slot == VICTIM {
                    session.poll();
                    Ok(())
                } else {
                    session.advance(input).map(|_| ())
                }
            }));
            self.ends[slot] = match called {
                Err(panic) => Some(End::Panic(panic_message(&panic))),
                Ok(Err(error)) => Some(End::Error(error)),
                Ok(Ok(())) => match (session.failure(), session.status()) {
                    (Some(error), _) => Some(End::Error(error.clone())),
                    (_, SessionStatus::Disconnected { slot }) => Some(End::Disconnected(slot)),
                    _ => None,
                },
            };
            if !matches!(self.ends[slot], Some(End::Panic(_))) {
                self.confirmed[slot].extend(session.take_confirmed());
                progress |= session.game().step() > step;
            }
        }
        self.mesh.next_tour();
        std::thread::sleep(TOUR);
        if !progress {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(self.started.elapsed() < DEADLINE, "stuck: {:?}", self.ends);
    }

    /// What the victim counted about the cheater.
    fn counted(&self) -> PeerCounters {
        let counters = self.sessions[VICTIM].counters();
        *counters.peers.last().unwrap()
    }

    fn step(&self, slot: usize) -> u32 {
        self.sessions[slot].game().step()
    }

    fn play_to(&mut self, step: u32) {
        while (0..self.sessions.len()).any(|slot| self.step(slot) < step) {
            self.tour();
            assert!(self.ends.iter().all(Option::is_none), "{:?}", self.ends);
        }
    }

    /// Tours until the victim is over.
    fn play_to_the_end_of_the_victim(&mut self) -> End {
        while self.ends[VICTIM].is_none() {
            self.tour();
        }
        self.ends[VICTIM].clone().unwrap()
    }

    /// `STEPS` more steps on every machine, whose confirmed steps are those of the game played
    /// straight through.
    fn assert_goes_on(&mut self, context: &str) {
        let target = (0..self.sessions.len()).map(|slot| self.step(slot)).max();
        let target = target.unwrap() + STEPS;
        while (0..self.sessions.len()).any(|slot| self.step(slot) < target) {
            self.tour();
            assert!(
                self.ends.iter().all(Option::is_none),
                "{context}: {:?}",
                self.ends
            );
        }
        for (slot, session) in self.sessions.iter().enumerate() {
            assert!(in_game(session.status()), "{context}: side {slot}");
            let confirmed = &self.confirmed[slot];
            assert!(
                confirmed.len() + MAX_PREDICTION >= target as usize,
                "{context}: side {slot}, {} steps",
                confirmed.len()
            );
            self.assert_confirmed(slot, context);
        }
    }

    /// The confirmed steps of `slot` are those of the game played straight through.
    fn assert_confirmed(&self, slot: usize, context: &str) {
        for (index, step) in self.confirmed[slot].iter().enumerate() {
            assert_eq!(
                (&step.inputs, step.checksum),
                (&self.expected[index], self.sums[index]),
                "{context}: side {slot}, step {}",
                index + 1
            );
        }
    }
}

/// When the forged messages arrive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum When {
    /// With the first message of the cheater: the victim is still in its handshake.
    Handshake,
    /// Instead of an input message of the cheater, from `ATTACK_STEP` on.
    InGame,
}

const EVERYWHERE: [(usize, When); 4] = [
    (2, When::Handshake),
    (3, When::Handshake),
    (2, When::InGame),
    (3, When::InGame),
];

/// `messages` input messages one after the other, of `frames` frames each, in one passage through
/// the network: the inputs go on from the last real one, repeated.
fn overflow(players: usize, when: When, messages: usize, frames: usize) -> Table {
    let mut table = Table::new(players);
    if when == When::InGame {
        table.play_to(ATTACK_STEP);
    }
    let mut done = false;
    table.attack(move |to, packet| {
        let mut out = vec![packet.message.clone()];
        if to != VICTIM || done {
            return out;
        }
        let start = match (when, &packet.inputs) {
            (When::Handshake, _) => DELAY,
            // Le vrai message d'abord : la suite repart de sa dernière image.
            (When::InGame, Some((.., start, _, bytes))) => {
                let decoded = sb_net::transport::ggrs_wire::InputMessage::parse(
                    &bincode::serialize(&packet.message).unwrap(),
                )
                .unwrap()
                .decode(&[Default::default()])
                .unwrap();
                assert!(!bytes.is_empty());
                start + decoded.frames() as Frame
            }
            (When::InGame, None) => return out,
        };
        done = true;
        out.extend((0..messages).map(|index| {
            let start = start + (index * frames) as Frame;
            packet.forge(&empty_inputs(players, start, frames))
        }));
        out
    });
    table
}

fn an_overflow_does_not_panic(messages: usize, frames: usize) {
    for (players, when) in EVERYWHERE {
        for victim_polls in [false, true] {
            let context = format!(
                "{messages} of {frames} frames, {players} players, {when:?}, {victim_polls}"
            );
            let mut table = overflow(players, when, messages, frames);
            table.victim_polls = victim_polls;
            let end = table.play_to_the_end_of_the_victim();
            let End::Error(error) = end else {
                panic!("{context}: {end:?}");
            };
            let NetError::InputsTooFarAhead {
                slot,
                frame,
                needed,
            } = error
            else {
                panic!("{context}: {error:?}");
            };
            assert_eq!(slot, players - 1, "{context}");
            assert!(frame - needed > 112, "{context}: {frame}, {needed}");
            assert_eq!(needed == -1, when == When::Handshake, "{context}: {needed}");
            assert!(table.counted().refused > 0, "{context}");
            // Acquis : même erreur, le jeu ne bouge plus, les pas confirmés sont ceux de la partie.
            let step = table.step(VICTIM);
            let session = &mut table.sessions[VICTIM];
            session.poll();
            assert_eq!(session.advance(StepInput::default()), Err(error));
            assert_eq!(session.status(), SessionStatus::Failed, "{context}");
            assert_eq!(table.step(VICTIM), step, "{context}");
            table.assert_confirmed(VICTIM, &context);
            // Les autres machines attendent, sans erreur.
            for _ in 0..50 {
                table.tour();
            }
            assert!(table.ends[1..].iter().all(Option::is_none), "{context}");
        }
    }
}

// Famille 1 : 128 images d'un coup, `start_frame` juste. Sans la règle, la file de GGRS déborde.
#[test]
fn a_queue_filled_by_one_message_stops_the_session_without_panic() {
    an_overflow_does_not_panic(1, 128);
}

// Famille 1, en plusieurs messages lus dans un même `poll`, chacun petit.
#[test]
fn a_queue_filled_by_several_messages_stops_the_session_without_panic() {
    an_overflow_does_not_panic(5, 30);
}

/// Whom the cheater declares disconnected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Victim,
    /// Slot 1: the cheater itself in a duel, the third player with 3.
    Other,
    /// `disconnect_requested`.
    Request,
}

/// The cheater declares `target` disconnected in every input message to the victim, from
/// `ATTACK_STEP` on or from the start. `hidden`: until then it says it received nothing from
/// anyone, so that the last frame GGRS keeps for the target is -1; otherwise that frame is the
/// real one.
fn false_disconnection(players: usize, when: When, target: Target, hidden: bool) -> Table {
    let table = Table::new(players);
    table.attack(move |to, packet| {
        let (VICTIM, Some(mut body)) = (to, packet.inputs.clone()) else {
            return vec![packet.message.clone()];
        };
        if hidden {
            for (_, last_frame) in &mut body.0 {
                *last_frame = -1;
            }
        }
        if when == When::Handshake || body.2 >= ATTACK_STEP as Frame {
            match target {
                Target::Victim => body.0[VICTIM].0 = true,
                Target::Other => body.0[1].0 = true,
                Target::Request => body.1 = true,
            }
        }
        vec![packet.forge(&body)]
    });
    table
}

fn a_false_disconnection_changes_nothing(target: Target) {
    for (players, when) in EVERYWHERE {
        for hidden in [true, false] {
            let context = format!("{target:?}, {players} players, {when:?}, hidden: {hidden}");
            let mut table = false_disconnection(players, when, target, hidden);
            table.play_to(ATTACK_STEP + 50);
            let counted = table.counted();
            assert!(counted.rewritten >= 40, "{context}: {counted:?}");
            table.assert_goes_on(&context);
            assert_eq!(table.counted().refused, 0, "{context}");
        }
    }
}

// Famille 2 : l'autre joueur déclaré déconnecté (le tricheur lui-même au duel).
#[test]
fn a_false_disconnection_of_the_other_changes_nothing() {
    a_false_disconnection_changes_nothing(Target::Other);
}

// Famille 2 : la victime déclarée déconnectée. Sans la règle, rien non plus : GGRS ne déconnecte pas
// le joueur local.
#[test]
fn a_false_disconnection_of_the_victim_changes_nothing() {
    a_false_disconnection_changes_nothing(Target::Victim);
}

// Famille 2 : `disconnect_requested`, que GGRS prend pour un départ du tricheur.
#[test]
fn a_disconnection_request_changes_nothing() {
    a_false_disconnection_changes_nothing(Target::Request);
}

// Famille 3 : le premier message d'entrées commence loin. Sans la règle, GGRS comble le trou
// d'entrées vides, et sa file déborde au-delà de l'image 127.
#[test]
fn a_far_first_frame_changes_nothing() {
    for (players, when) in EVERYWHERE {
        for start in [0, 1, 3, 50, 127, 128, 200, Frame::MAX - 1] {
            let context = format!("start {start}, {players} players, {when:?}");
            let mut table = Table::new(players);
            let mut done = false;
            table.attack(move |to, packet| {
                let real = packet.message.clone();
                if to != VICTIM || done || (when == When::InGame && packet.inputs.is_none()) {
                    return vec![real];
                }
                done = true;
                vec![packet.forge(&empty_inputs(players, start, 1)), real]
            });
            table.play_to(ATTACK_STEP);
            table.assert_goes_on(&context);
            let counted = table.counted();
            assert_eq!((counted.refused, counted.rewritten), (1, 0), "{context}");
        }
    }
}

// Un accusé d'images jamais envoyées, dans les messages d'entrées et seul (`InputAck`) : jamais
// d'erreur chez la victime. En jeu, sur un lien sans perte, rien ne change. Dès la poignée de main,
// le menteur se prive lui-même des premières entrées (GGRS ne lui renvoie pas ce qu'il dit avoir) :
// il se bloque, et la victime l'attend comme un joueur qui ne répond plus.
#[test]
fn an_acknowledgement_of_the_future_harms_only_the_liar() {
    for (players, when) in EVERYWHERE {
        let context = format!("future acknowledgements, {players} players, {when:?}");
        let mut table = Table::new(players);
        if when == When::InGame {
            table.play_to(ATTACK_STEP);
        }
        table.attack(move |to, packet| {
            let mut out = vec![packet.message.clone()];
            if let (VICTIM, Some(mut body)) = (to, packet.inputs.clone()) {
                body.3 = 1_000_000;
                out = vec![packet.forge(&body)];
                let ack = bincode::serialize(&(packet.magic, 3u32, Frame::MAX)).unwrap();
                out.push(bincode::deserialize(&ack).unwrap());
            }
            out
        });
        if when == When::InGame {
            table.assert_goes_on(&context);
        } else {
            for _ in 0..200 {
                table.tour();
            }
            assert!(table.ends.iter().all(Option::is_none), "{context}");
            let waited = table.sessions[VICTIM].waiting_for();
            assert_eq!(waited, [players - 1], "{context}");
            table.assert_confirmed(VICTIM, &context);
        }
        let counted = table.counted();
        assert!(counted.rewritten > 0, "{context}: {counted:?}");
        assert_eq!(counted.refused, 0, "{context}");
    }
}

/// A forged variant of a real input message, every field drawn around plausible values.
fn drawn_forgery(draw: &mut Draw, players: usize, packet: &Packet, body: &InputBody) -> Message {
    let mut packet = packet.clone();
    let mut body = body.clone();
    let real_start = body.2;
    let near = |draw: &mut Draw, around: Frame, spread: u32| {
        around + draw.below(2 * spread + 1) as Frame - spread as Frame
    };
    if draw.below(12) == 0 {
        packet.magic = packet.magic.wrapping_add(1);
    }
    if draw.below(12) == 0 {
        body.0.resize(draw.below(9) as usize, (false, 0));
    }
    for status in &mut body.0 {
        if draw.below(4) == 0 {
            *status = (draw.below(2) == 0, near(draw, real_start, 30).max(-1));
        }
    }
    body.1 = draw.below(6) == 0;
    body.2 = match draw.below(8) {
        0 => draw.below(5) as Frame,
        1 => near(draw, real_start, 200).max(-1),
        _ => near(draw, real_start, 4).max(-1),
    };
    if draw.below(3) == 0 {
        body.3 = near(draw, body.3, 40);
    }
    let extra = if draw.below(20) == 0 { 126 } else { 3 };
    for _ in 0..draw.below(extra) {
        body.4.extend_from_slice(&SAME);
    }
    if draw.below(12) == 0 {
        body.4.pop();
    }
    if draw.below(12) == 0 {
        body.4 = (0..players * 3).map(|_| draw.below(256) as u8).collect();
    }
    packet.forge(&body)
}

// Messages tirés au hasard autour des vrais, à graine : aucune panique, aucune déconnexion, et le
// miroir du garde-fou ne s'écarte jamais de l'accusé de GGRS (`InputsMisread`). Une partie peut
// finir sur la garde de file, ou aller au bout avec les entrées que le tricheur a choisies : la
// comparaison des sommes est coupée, elle arrêterait presque chaque partie au premier faux.
#[test]
fn drawn_forgeries_never_panic_nor_mislead_the_mirror() {
    let settings = SessionSettings {
        desync_interval: 0,
        ..SessionSettings::default()
    };
    let (mut stopped, mut went_on, mut refused, mut rewritten) = (0, 0, 0, 0);
    for seed in 0..60 {
        let players = 2 + seed as usize % 2;
        let mut table = Table::with_settings(players, settings);
        let mut draw = Draw(0x0013_3b00 + seed);
        table.attack(move |to, packet| {
            let mut out = vec![packet.message.clone()];
            if let (VICTIM, Some(body)) = (to, &packet.inputs) {
                for _ in 0..draw.below(3) {
                    let forged = drawn_forgery(&mut draw, players, packet, body);
                    out.insert(draw.below(2) as usize, forged);
                }
            }
            out
        });
        for _ in 0..600 {
            table.tour();
            if table.ends[VICTIM].is_some() || table.step(VICTIM) >= 400 {
                break;
            }
        }
        match &table.ends[VICTIM] {
            None => went_on += u32::from(table.step(VICTIM) >= 400),
            Some(End::Error(NetError::InputsTooFarAhead { .. })) => stopped += 1,
            Some(end) => panic!("seed {seed}: {end:?} at step {}", table.step(VICTIM)),
        }
        refused += table.counted().refused;
        rewritten += table.counted().rewritten;
    }
    println!("{went_on} went on, {stopped} stopped, {refused} refused, {rewritten} rewritten");
    assert!(went_on > 0 && stopped > 0 && refused > 1_000 && rewritten > 1_000);
}
