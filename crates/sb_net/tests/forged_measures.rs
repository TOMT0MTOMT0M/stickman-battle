//! Spec 014, critères 1 à 4, 7 et 8 : une vraie `Session` qui reçoit de faux paquets de mesure
//! d'un joueur de la partie, et la même partie sans paquet faux.
//!
//! - Les N sessions sont celles de `common/group.rs`, sur le maillage en mémoire. Chaque socket
//!   est enveloppé (`Tapped`) : celui du tricheur ajoute des paquets faux juste après un vrai
//!   message, avec le `magic` relevé dans ce message (sinon GGRS les ignore), et chacun note les
//!   avances que portent les rapports reçus, avant le filtre.
//! - Un tour dure au moins 1/60 s de temps réel, sans jamais rattraper un retard : GGRS cadence ses
//!   rapports sur l'horloge (200 ms), et une machine lente voit donc moins de tours par rapport,
//!   jamais plus. Les machines obéissent au conseil d'attente (`Session::skip_frames`), comme la
//!   boucle du jeu.
//! - Un faux paquet ne part en jeu qu'une fois un aller-retour non nul mesuré sur chaque machine.
//! - `assert_goes_on` compare chaque pas confirmé, entrées et somme, à la partie jouée d'une traite.

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use common::group::{FRAME, GROUP_IDS, Group};
use common::sync::{delayed, straight_sums};
use common::{DRAWN_SEED, drawn_inputs};
use ggrs::{Message, NonBlockingSocket};
use sb_net::transport::memory::LinkSettings;
use sb_net::transport::mesh::{MemoryMesh, MeshSocket};
use sb_net::{
    DESYNC_INTERVAL, INPUT_DELAY, MAX_PREDICTION, PeerCounters, PeerId, SessionSettings,
    SessionStatus,
};
use sb_replay::GameSetup;
use sb_sim::{ArenaId, Sandbox, StepInput};

const SANDBOX_SEED: u64 = 0x5eed_0014;
const ARENA: ArenaId = ArenaId::TestArena;
const MESH_SEED: u64 = 0x0014_0001;

/// Steps the game must go on for (criteria 1 and 7).
const STEPS: u32 = 600;

/// Drawn inputs: enough for the steps before the forged packet and the `STEPS` after it.
const INPUTS: usize = 2_400;

/// Real time after which a game is declared stuck: a guard, not a measure.
const DEADLINE: Duration = Duration::from_secs(120);

/// The machine that receives the forged packets. The cheater is the last slot.
const VICTIM: usize = 0;

/// Numbers of the kinds of GGRS 0.13.0 messages that are forged here (checked against GGRS by
/// the unit tests of the filter).
const QUALITY_REPORT: u32 = 4;
const QUALITY_REPLY: u32 = 5;
const CHECKSUM_REPORT: u32 = 6;

/// A forged packet, without its header.
#[derive(Clone, Copy, Debug)]
enum Forged {
    /// `QualityReply` with this `pong`.
    Pong(u128),
    /// `QualityReport` with this frame advantage, and the current time as its `ping`.
    Advantage(i16),
    /// `ChecksumReport` of this frame.
    Checksum(i32),
}

impl Forged {
    /// The message, with the magic number of a real message of the cheater. The fields of
    /// `Message` are private: it is read from its `bincode` form.
    fn message(self, magic: [u8; 2]) -> Message {
        let mut bytes = magic.to_vec();
        let mut kind = |kind: u32| bytes.extend_from_slice(&kind.to_le_bytes());
        match self {
            Forged::Pong(pong) => {
                kind(QUALITY_REPLY);
                bytes.extend_from_slice(&pong.to_le_bytes());
            }
            Forged::Advantage(advantage) => {
                kind(QUALITY_REPORT);
                let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
                bytes.extend_from_slice(&advantage.to_le_bytes());
                bytes.extend_from_slice(&now.as_millis().to_le_bytes());
            }
            Forged::Checksum(frame) => {
                kind(CHECKSUM_REPORT);
                bytes.extend_from_slice(&0u128.to_le_bytes());
                bytes.extend_from_slice(&frame.to_le_bytes());
            }
        }
        bincode::deserialize(&bytes).expect("a forged message")
    }
}

/// Orders to a `Tapped` socket, and what it saw.
#[derive(Default)]
struct Tap {
    /// Forged packets to send, in order, after the next message to that machine; an advantage,
    /// after the next real report, or the next one (every 200 ms) could replace it at once and
    /// the test would prove nothing.
    to_forge: Vec<(PeerId, Forged)>,
    forged: usize,
    /// Frame advantages of the quality reports received, as they came.
    advantages: Vec<i16>,
}

struct Tapped {
    inner: MeshSocket,
    tap: Rc<RefCell<Tap>>,
}

impl NonBlockingSocket<PeerId> for Tapped {
    fn send_to(&mut self, msg: &Message, addr: &PeerId) {
        self.inner.send_to(msg, addr);
        let mut tap = self.tap.borrow_mut();
        let real = bincode::serialize(msg).unwrap();
        let is_report = real[2..6] == QUALITY_REPORT.to_le_bytes();
        let (now, later): (Vec<_>, Vec<_>) = tap.to_forge.drain(..).partition(|(to, forged)| {
            to == addr && (is_report || !matches!(forged, Forged::Advantage(_)))
        });
        tap.to_forge = later;
        tap.forged += now.len();
        for (to, forged) in now {
            self.inner.send_to(&forged.message([real[0], real[1]]), &to);
        }
    }

    fn receive_all_messages(&mut self) -> Vec<(PeerId, Message)> {
        let messages = self.inner.receive_all_messages();
        for (_, message) in &messages {
            let bytes = bincode::serialize(message).unwrap();
            if bytes[2..6] == QUALITY_REPORT.to_le_bytes() {
                let advantage = i16::from_le_bytes([bytes[6], bytes[7]]);
                self.tap.borrow_mut().advantages.push(advantage);
            }
        }
        messages
    }
}

/// A game of sandbox between N machines, and the same game played straight through.
struct Table {
    group: Group<Sandbox, MemoryMesh>,
    taps: Vec<Rc<RefCell<Tap>>>,
    expected: Vec<Vec<StepInput>>,
    sums: Vec<u64>,
    started: Instant,
    /// Round trips of machine 0, read once per tour.
    pings: Vec<u32>,
    /// A machine corrected a measure of a peer it had no round trip of yet: GGRS gives none
    /// during the first second, so the longest round trip cannot say whether it stalled then.
    corrected_before_a_ping: bool,
}

impl Table {
    fn new(players: usize) -> Self {
        let inputs = drawn_inputs(DRAWN_SEED, players, INPUTS);
        let expected = delayed(&inputs, INPUT_DELAY);
        let game = Sandbox::new(players, SANDBOX_SEED, ARENA);
        let sums = straight_sums(&mut game.clone(), &expected);
        let ids = &GROUP_IDS[..players];
        let (mesh, sockets) = MemoryMesh::new(ids, LinkSettings::default(), MESH_SEED).unwrap();
        let taps: Vec<Rc<RefCell<Tap>>> = (0..players).map(|_| Rc::default()).collect();
        let sockets: Vec<Tapped> = sockets
            .into_iter()
            .zip(&taps)
            .map(|(inner, tap)| Tapped {
                inner,
                tap: Rc::clone(tap),
            })
            .collect();
        let settings = SessionSettings::default();
        let mut group = Group::from_sockets_with_settings(game, inputs, mesh, sockets, settings);
        group.follow_advice = true;
        Table {
            group,
            taps,
            expected,
            sums,
            started: Instant::now(),
            pings: Vec::new(),
            corrected_before_a_ping: false,
        }
    }

    fn players(&self) -> usize {
        self.group.players()
    }

    fn cheater(&self) -> usize {
        self.players() - 1
    }

    /// One tour, a frame of real time at least.
    fn tour(&mut self, target: u32) {
        let start = Instant::now();
        // `(slot, peer)` sans ping avant ce tour.
        let unread: Vec<(usize, usize)> = (0..self.players())
            .flat_map(|slot| {
                let peers = self.group.sides[slot].session.counters().peers;
                let unread = peers.into_iter().filter(|p| p.last_ping_ms.is_none());
                unread.map(move |peer| (slot, peer.slot))
            })
            .collect();
        self.group.tour(target);
        self.corrected_before_a_ping |= unread
            .iter()
            .any(|&(slot, peer)| self.counted(slot, peer).corrected > 0);
        let ping = self.group.sides[0].session.ping_ms();
        self.pings.extend(ping.filter(|&ping| ping > 0));
        std::thread::sleep(FRAME.saturating_sub(start.elapsed()));
        assert!(
            self.started.elapsed() < DEADLINE,
            "stuck at steps {:?}",
            self.steps()
        );
    }

    fn steps(&self) -> Vec<u32> {
        self.group.sides.iter().map(|side| side.step()).collect()
    }

    fn status(&self, slot: usize) -> SessionStatus {
        self.group.sides[slot].session.status()
    }

    /// Plays until every machine has measured a round trip that is not 0 with each other one.
    fn play_until_measured(&mut self) {
        while !self.group.sides.iter().all(|side| {
            let peers = side.session.counters().peers;
            peers.iter().all(|peer| peer.last_ping_ms > Some(0))
        }) {
            self.tour(u32::MAX);
        }
    }

    /// The cheater sends `packets` to `to` after its next message to it (see `Tap::to_forge`).
    fn forge(&mut self, to: usize, packets: &[Forged]) {
        let mut tap = self.taps[self.cheater()].borrow_mut();
        tap.to_forge
            .extend(packets.iter().map(|&forged| (GROUP_IDS[to], forged)));
    }

    /// Tours until the packets ordered have left, and one more: they have been received.
    fn deliver(&mut self) {
        let cheater = self.cheater();
        while !self.taps[cheater].borrow().to_forge.is_empty() {
            self.tour(u32::MAX);
        }
        self.tour(u32::MAX);
    }

    /// Every machine simulates `STEPS` more steps, and the confirmed ones have the inputs and
    /// the checksums of the game played straight through, the same on every machine.
    fn assert_goes_on(&mut self, context: &str) {
        let target = self.steps().into_iter().max().unwrap() + STEPS;
        while self.steps().iter().any(|&step| step < target) {
            self.tour(target);
        }
        for slot in 0..self.players() {
            assert!(
                common::duel::in_game(self.status(slot)),
                "{context}: side {slot} is {:?}",
                self.status(slot)
            );
        }
        self.group.assert_confirmed_steps(
            GameSetup::Sandbox { arena: ARENA },
            SANDBOX_SEED,
            (&self.expected, &self.sums),
            target as usize - MAX_PREDICTION,
            context,
        );
    }

    /// What `slot` counted about `peer`.
    fn counted(&self, slot: usize, peer: usize) -> PeerCounters {
        let counters = self.group.sides[slot].session.counters();
        *counters.peers.iter().find(|p| p.slot == peer).unwrap()
    }
}

/// `pong = 0` in game, to every other machine.
fn a_forged_reply_in_game(players: usize) {
    let mut table = Table::new(players);
    table.play_until_measured();
    let cheater = table.cheater();
    let corrected = |table: &Table, slot| table.counted(slot, cheater).corrected;
    let before: Vec<u64> = (0..cheater).map(|slot| corrected(&table, slot)).collect();
    for to in 0..cheater {
        table.forge(to, &[Forged::Pong(0)]);
    }
    table.deliver();
    for (slot, &before) in before.iter().enumerate() {
        assert!(corrected(&table, slot) > before, "side {slot}");
    }
    table.assert_goes_on(&format!("pong = 0 in game, {players} players"));
}

// Critère 1 : sans le filtre, panique de `protocol.rs:303`.
#[test]
fn a_forged_reply_does_not_stop_a_duel() {
    a_forged_reply_in_game(2);
}

// Critère 2, à 3 joueurs.
#[test]
fn a_forged_reply_does_not_stop_a_group() {
    a_forged_reply_in_game(3);
}

/// `pong = 0` with the very first message of the cheater.
fn a_forged_reply_during_the_handshake(players: usize) {
    let context = format!("pong = 0 during the handshake, {players} players");
    let mut table = Table::new(players);
    for to in 0..table.cheater() {
        table.forge(to, &[Forged::Pong(0)]);
    }
    table.deliver();
    let cheater = table.cheater();
    for slot in 0..cheater {
        assert_eq!(
            table.status(slot),
            SessionStatus::Synchronizing,
            "{context}"
        );
    }
    table.assert_goes_on(&context);
    // Un vrai aller-retour a remplacé le faux.
    for slot in 0..cheater {
        let peer = table.counted(slot, cheater);
        assert!(peer.corrected > 0, "{context}: side {slot}");
        let ping = peer.last_ping_ms;
        assert!(ping > Some(0) && ping < Some(2_000), "{context}: {ping:?}");
    }
}

// Critère 2, pendant la poignée de main.
#[test]
fn a_forged_reply_during_the_handshake_does_not_stop_a_duel() {
    a_forged_reply_during_the_handshake(2);
}

#[test]
fn a_forged_reply_during_the_handshake_does_not_stop_a_group() {
    a_forged_reply_during_the_handshake(3);
}

/// One advantage of 32 767 to `VICTIM`, then 3 s of game: GGRS advises a wait at most once
/// every 60 frames, from an average over 30, so the whole effect of the packet is in there.
fn one_forged_advantage(players: usize) {
    let context = format!("advantage of 32 767, {players} players");
    let mut table = Table::new(players);
    table.play_until_measured();
    let cheater = table.cheater();
    let before = table.group.waits[VICTIM].skipped;
    let corrected = table.counted(VICTIM, cheater).corrected;
    table.forge(VICTIM, &[Forged::Advantage(i16::MAX)]);
    table.deliver();
    // Aucun vrai rapport n'a encore remplacé le faux.
    let last = table.taps[VICTIM].borrow().advantages.last().copied();
    assert_eq!(last, Some(i16::MAX), "{context}");
    for _ in 0..180 {
        table.tour(u32::MAX);
    }
    let skipped = table.group.waits[VICTIM].skipped - before;
    println!("{context}: {skipped} steps skipped by the victim");
    assert!(skipped <= 10, "{context}: {skipped} steps skipped");
    assert!(
        table.counted(VICTIM, cheater).corrected > corrected,
        "{context}"
    );
    table.assert_goes_on(&context);
}

// Critère 3 : sans le filtre, la victime reste figée.
#[test]
fn one_forged_advantage_does_not_freeze_a_duel() {
    one_forged_advantage(2);
}

#[test]
fn one_forged_advantage_does_not_freeze_a_group() {
    one_forged_advantage(3);
}

// Critère 4 : plus de 32 sommes en attente chez GGRS, puis l'image `i32::MIN`, dont il soustrait
// 310. Les images qui remplissent sa table sont dans la fenêtre du filtre, et restent : proches les
// unes des autres (aucune n'en fait effacer une autre), et jamais comparées, car GGRS ne garde ses
// propres sommes qu'aux multiples de `DESYNC_INTERVAL`. Tout arrive dans la même réception : sans la
// règle, la panique ne dépend pas du moment de l'injection.
#[test]
fn a_checksum_of_a_negative_frame_does_not_stop_a_duel() {
    let mut table = Table::new(2);
    table.play_until_measured();
    let interval = i32::try_from(DESYNC_INTERVAL).unwrap();
    let waiting = (1..60).filter(|frame| frame % interval != 0);
    let waiting: Vec<Forged> = waiting.map(Forged::Checksum).collect();
    assert!(waiting.len() > 32);
    table.forge(VICTIM, &waiting);
    table.forge(VICTIM, &[Forged::Checksum(i32::MIN)]);
    table.deliver();
    assert_eq!(table.taps[1].borrow().forged, waiting.len() + 1);
    // Le seul message jeté reste compté comme reçu, et le relevé en texte le dit (critère 8).
    let peer = table.counted(VICTIM, 1);
    let link = table.group.mesh.link_stats(GROUP_IDS[1], GROUP_IDS[VICTIM]);
    assert_eq!(peer.dropped, 1);
    assert_eq!(peer.received, link.unwrap().delivered);
    let text = table.group.sides[VICTIM].session.counters().to_string();
    assert!(text.lines().any(|line| line == "peer1.dropped 1"), "{text}");
    table.assert_goes_on("checksum of frame i32::MIN");
    assert_eq!(table.counted(VICTIM, 1).dropped, 1);
}

// Critère 4 : une rafale d'images lointaines, en ordre décroissant, 64 à la fois pendant 30 tours. Que
// rien n'en arrive à GGRS se voit dans l'enveloppe (`a_burst_of_far_checksums_never_reaches_ggrs`,
// dans `counters`) ; ici, chacune est comptée jetée et la partie continue.
#[test]
fn a_burst_of_far_checksums_does_not_stop_a_duel() {
    let mut table = Table::new(2);
    table.play_until_measured();
    let mut sent = 0;
    for _ in 0..30 {
        let burst: Vec<Forged> = (sent..sent + 64)
            .map(|i| Forged::Checksum(i32::MAX - i))
            .collect();
        table.forge(VICTIM, &burst);
        table.deliver();
        sent += 64;
    }
    assert_eq!(table.counted(VICTIM, 1).dropped, sent.unsigned_abs().into());
    table.assert_goes_on("burst of far checksums");
    assert_eq!(table.counted(VICTIM, 1).dropped, sent.unsigned_abs().into());
}

/// Longest round trip, as GGRS measures it, at which an honest advantage must stay within 20
/// frames (spec 014, « Pourquoi 20 images »).
const HONEST_PING_MS: u32 = 300;

/// Runs before giving up on a machine that keeps stalling.
const ATTEMPTS: usize = 3;

/// The links of an honest game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Links {
    /// No delay, no loss.
    Perfect,
    /// 150 ms of round trip (9 tours: 4 one way, 5 the other) and 5 % of losses.
    Slow,
}

/// `STEPS` steps without a forged packet: nothing is corrected nor dropped. `late`: machine 0
/// starts to play 20 tours after the others, which run as far ahead of it as GGRS lets them.
///
/// Les mesures de GGRS suivent l'horloge réelle : une machine de CI qui se fige un instant allonge
/// l'aller-retour, et l'avance avec lui. Une mesure ramenée fait donc échouer le test si l'aller-retour
/// est resté sous `HONEST_PING_MS`. Au-dessus, l'essai n'est plus celui d'un lien à 150 ms : il ne dit
/// rien de la borne et il est rejoué. Il l'est aussi si une mesure a été ramenée avant que GGRS donne
/// un ping (première seconde) : un gel à ce moment ne se voit pas dans l'aller-retour relevé.
/// `ATTEMPTS` essais en tout ; ensuite le test échoue, faute d'avoir pu vérifier. Une somme jetée, elle, ne dépend pas de l'horloge : aucune, à chaque essai.
fn an_honest_game(players: usize, links: Links, late: bool) {
    let context = format!("honest, {players} players, {links:?}, late start: {late}");
    for attempt in 1..=ATTEMPTS {
        let mut table = Table::new(players);
        if links == Links::Slow {
            let ids = &GROUP_IDS[..players];
            for &from in ids {
                for &to in ids.iter().filter(|&&to| to != from) {
                    let link = LinkSettings {
                        delay_tours: if from < to { 3 } else { 4 },
                        jitter_tours: 0,
                        loss_percent: 5,
                    };
                    let mesh = &table.group.mesh;
                    mesh.set_link_settings(from, to, Some(link)).unwrap();
                }
            }
        }
        if late {
            while (0..players).any(|slot| !common::duel::in_game(table.status(slot))) {
                table.tour(u32::MAX);
            }
            table.group.start_late(0, 20);
        }
        table.play_until_measured();
        table.assert_goes_on(&context);
        table.pings.sort_unstable();
        let median = table.pings[table.pings.len() / 2];

        let (mut ping, mut largest, mut reports, mut corrected) = (0, 0, 0, 0);
        for slot in 0..players {
            let advantages = &table.taps[slot].borrow().advantages;
            let peers = table.group.sides[slot].session.counters().peers;
            corrected += peers.iter().map(|peer| peer.corrected).sum::<u64>();
            assert!(peers.iter().all(|peer| peer.dropped == 0), "{context}");
            ping = ping.max(peers.iter().filter_map(|p| p.max_ping_ms).max().unwrap());
            largest = largest.max(advantages.iter().map(|a| a.unsigned_abs()).max().unwrap());
            reports += advantages.len();
        }
        let lost = table.group.link_totals().lost;
        println!(
            "forged-measures: {context}: largest advantage {largest} frames over {reports} \
             reports, round trip {median} ms (median), {ping} ms (longest), {lost} messages lost"
        );
        assert_eq!(lost > 0, links == Links::Slow, "{context}");
        if corrected == 0 {
            assert!(largest <= 20, "{context}: advantage of {largest} frames");
            return;
        }
        let early = table.corrected_before_a_ping;
        assert!(
            ping > HONEST_PING_MS || early,
            "{context}: {corrected} measures corrected, advantage of {largest} frames at {ping} ms"
        );
        println!(
            "forged-measures: {context}: attempt {attempt}, {corrected} measures corrected, the \
             machine stalled (before the first ping: {early})"
        );
    }
    panic!("{context}: not verified, the machine stalled in {ATTEMPTS} attempts");
}

// Critère 7, sans délai puis avec 150 ms d'aller-retour et 5 % de pertes.
#[test]
fn nothing_is_corrected_in_an_honest_duel() {
    an_honest_game(2, Links::Perfect, false);
}

#[test]
fn nothing_is_corrected_in_an_honest_duel_on_a_slow_link() {
    an_honest_game(2, Links::Slow, false);
}

#[test]
fn nothing_is_corrected_in_an_honest_group_on_a_slow_link() {
    an_honest_game(3, Links::Slow, false);
}

// Le cas honnête le plus éloigné de 0 : le retard d'une machine s'ajoute à celui du lien.
#[test]
fn nothing_is_corrected_in_an_honest_group_with_a_late_start_on_a_slow_link() {
    an_honest_game(3, Links::Slow, true);
}
