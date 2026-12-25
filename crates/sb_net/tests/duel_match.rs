//! Carte de partie d'un duel sur de vrais sockets UDP de la boucle locale (spec 003, critère 58) :
//! le Sabre à 2 avec les réglages du duel. Deux machines de versions différentes s'arrêtent toutes
//! les deux avant le premier pas ; avec la même carte, la partie est celle d'avant la carte.
//!
//! Les différences de jeu, de nombre et de graine, et la machine en retard, sont dans
//! `udp_match.rs`, avec les réglages d'un groupe : ici, ce que le duel a en propre, dont l'absence
//! d'échéance de synchronisation. Les textes sont testés dans le pont (`sb_godot`).

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use ggrs::Message;
use sb_net::transport::card::{MatchCard, MatchDifference};
use sb_net::transport::udp::UdpPeerSocket;
use sb_net::{ConfirmedStep, DuelSession, DuelSettings, NetError, PeerId, SessionStatus};
use sb_sim::{Horizontal, MiniGame, SIM_VERSION, Sabre, StepInput};

/// Guard, far above the time these exchanges take.
const DEADLINE: Duration = Duration::from_secs(30);

const SEED: u64 = 58;

/// The card of this build, as the bridge makes it for a duel.
const CARD: MatchCard = MatchCard {
    game: 1,
    sim_version: SIM_VERSION,
    players: Sabre::PLAYERS as u8,
    seed: SEED,
};

const OLDER: MatchCard = MatchCard {
    sim_version: SIM_VERSION - 1,
    ..CARD
};

/// What a card on the wire starts with, its protocol number coming next.
const MAGIC: &[u8] = b"SB-ROOM";

/// Bytes of a card, and of a handshake message of GGRS.
const CARD_BYTES: usize = 22;
const HANDSHAKE_BYTES: usize = 10;

/// The sabre under the rules of this build, or of another one where nobody can move.
#[derive(Clone)]
struct Build {
    game: Sabre,
    frozen: bool,
}

impl MiniGame for Build {
    fn advance(&mut self, inputs: &[StepInput]) {
        if self.frozen {
            self.game.advance(&vec![StepInput::default(); inputs.len()]);
        } else {
            self.game.advance(inputs);
        }
    }
    fn step(&self) -> u32 {
        self.game.step()
    }
    fn checksum(&self) -> u64 {
        self.game.checksum()
    }
    fn ranking(&self) -> Vec<u8> {
        self.game.ranking()
    }
}

type Duel = DuelSession<Build>;

fn loopback() -> SocketAddr {
    SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0)
}

fn socket() -> (UdpPeerSocket, SocketAddr) {
    let socket = UdpPeerSocket::bind(loopback()).expect("a free port");
    let address = socket.local_addr().unwrap();
    (socket, address)
}

/// Side `slot` of a duel, reaching the other at `other`, with its card if its build has one.
fn side(
    slot: usize,
    mut socket: UdpPeerSocket,
    other: SocketAddr,
    card: Option<MatchCard>,
    frozen: bool,
) -> Duel {
    let peer = PeerId(1 - slot as u64);
    socket.add_peer(peer, other).unwrap();
    let check = card.map(|card| socket.require_card(card));
    let game = Build {
        game: Sabre::new(Sabre::PLAYERS, SEED),
        frozen,
    };
    let peers = [(1 - slot, peer)];
    let settings = DuelSettings::default();
    let mut duel = Duel::new(game, Sabre::PLAYERS, slot, &peers, socket, settings).unwrap();
    if let Some(check) = check {
        duel.watch_match(check);
    }
    duel
}

fn pair(cards: [Option<MatchCard>; 2]) -> [Duel; 2] {
    let ((a, at_a), (b, at_b)) = (socket(), socket());
    [
        side(0, a, at_b, cards[0], false),
        side(1, b, at_a, cards[1], false),
    ]
}

/// Both walk toward each other.
fn walk(slot: usize) -> StepInput {
    let mut input = StepInput::default();
    input.direction.horizontal = [Horizontal::Right, Horizontal::Left][slot];
    input
}

/// Plays both sides until `done`, `between` running after each tour; panics at the deadline.
fn play_with(duels: &mut [Duel; 2], mut between: impl FnMut(), done: impl Fn(&[Duel; 2]) -> bool) {
    let start = Instant::now();
    while !done(duels) {
        for (slot, duel) in duels.iter_mut().enumerate() {
            let _ = duel.advance(walk(slot));
        }
        between();
        assert!(
            start.elapsed() < DEADLINE,
            "stuck: {:?}",
            duels.each_ref().map(Duel::status)
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn play(duels: &mut [Duel; 2], done: impl Fn(&[Duel; 2]) -> bool) {
    play_with(duels, || {}, done);
}

fn both_played(steps: u32) -> impl Fn(&[Duel; 2]) -> bool {
    move |duels| duels.iter().all(|duel| duel.game().step() >= steps)
}

/// The confirmed steps are the same on both sides, and those of the sabre played straight through.
fn assert_same_duel(duels: &mut [Duel; 2], at_least: usize) {
    let confirmed: [Vec<ConfirmedStep>; 2] = duels.each_mut().map(Duel::take_confirmed);
    let common = confirmed[0].len().min(confirmed[1].len());
    assert!(
        common >= at_least,
        "only {common} confirmed steps in common"
    );
    assert_eq!(confirmed[0][..common], confirmed[1][..common]);
    let mut truth = Sabre::new(Sabre::PLAYERS, SEED);
    for step in &confirmed[0][..common] {
        truth.advance(&step.inputs);
        assert_eq!((step.step, step.checksum), (truth.step(), truth.checksum()));
    }
}

/// The refusal of `duel`, which must not have played a step.
fn refusal(duel: &Duel) -> MatchDifference {
    assert_eq!(duel.status(), SessionStatus::Failed);
    assert_eq!(duel.game().step(), 0, "no step was played");
    assert_eq!(duel.counters().new_steps, 0, "no step was played");
    match duel.failure() {
        Some(NetError::OtherMatch { others }) if others.len() == 1 => {
            assert_eq!(others[0].0, 1 - duel.local_slot());
            others[0].1
        }
        other => panic!("{other:?}"),
    }
}

fn both_stopped(duels: &[Duel; 2]) -> bool {
    duels.iter().all(|duel| duel.failure().is_some())
}

/// A machine between the two sides: each reaches the other through it. It keeps every packet,
/// and may change them.
struct Relay {
    socket: UdpSocket,
    ends: [SocketAddr; 2],
    change: fn(&mut Vec<u8>),
    seen: Vec<Vec<u8>>,
}

impl Relay {
    fn forward(&mut self) {
        let mut buffer = [0; 2048];
        while let Ok((length, from)) = self.socket.recv_from(&mut buffer) {
            let mut packet = buffer[..length].to_vec();
            (self.change)(&mut packet);
            let to = self.ends[usize::from(from == self.ends[0])];
            self.socket.send_to(&packet, to).expect("the loopback");
            self.seen.push(packet);
        }
    }
}

fn relayed(change: fn(&mut Vec<u8>)) -> (Relay, [Duel; 2]) {
    let ((a, at_a), (b, at_b)) = (socket(), socket());
    let middle = UdpSocket::bind(loopback()).expect("a free port");
    middle.set_nonblocking(true).unwrap();
    let at = middle.local_addr().unwrap();
    let duels = [
        side(0, a, at, Some(CARD), false),
        side(1, b, at, Some(CARD), false),
    ];
    let relay = Relay {
        socket: middle,
        ends: [at_a, at_b],
        change,
        seen: Vec::new(),
    };
    (relay, duels)
}

// Pourquoi il faut une carte : sans elle, deux versions dont une règle diffère entrent en duel,
// puis se désynchronisent.
#[test]
fn without_a_card_two_versions_play_then_desynchronize() {
    let ((a, at_a), (b, at_b)) = (socket(), socket());
    let mut duels = [side(0, a, at_b, None, false), side(1, b, at_a, None, true)];
    play(&mut duels, |duels| {
        duels.iter().any(|duel| duel.failure().is_some())
    });
    assert!(duels.iter().all(|duel| duel.game().step() > 0));
    assert!(duels.iter().any(|duel| {
        matches!(duel.failure(), Some(NetError::Desync { .. }))
            && duel.status() == SessionStatus::Desynchronized
    }));
}

#[test]
fn the_same_version_plays_the_same_duel() {
    let mut duels = pair([Some(CARD); 2]);
    play(&mut duels, both_played(400));
    assert!(duels.iter().all(|duel| duel.failure().is_none()));
    assert_same_duel(&mut duels, 300);
}

#[test]
fn two_versions_are_refused_on_both_sides_before_the_first_step() {
    let mut duels = pair([Some(CARD), Some(OLDER)]);
    play(&mut duels, both_stopped);
    let versions = |here, there| MatchDifference::Version(Some((here, there)));
    assert_eq!(
        duels.each_ref().map(refusal),
        [
            versions(SIM_VERSION, SIM_VERSION - 1),
            versions(SIM_VERSION - 1, SIM_VERSION),
        ]
    );
}

// Un autre protocole : le relais change le numéro que porte chaque carte, donc chaque côté voit en
// face une machine d'un autre protocole. Les règles ne sont alors pas connues.
#[test]
fn another_protocol_is_refused_on_both_sides() {
    let (mut relay, mut duels) = relayed(|packet| {
        if packet.starts_with(MAGIC) {
            packet[MAGIC.len()] += 1;
        }
    });
    play_with(&mut duels, || relay.forward(), both_stopped);
    assert_eq!(
        duels.each_ref().map(refusal),
        [MatchDifference::Version(None); 2]
    );
}

// Une version d'avant la carte : elle n'en envoie ni n'en lit. La machine à jour refuse, l'autre
// reste en synchronisation, sans échéance, et ne joue jamais. Dans les deux ordres.
#[test]
fn a_build_without_a_card_never_enters_the_duel() {
    for old in [0, 1] {
        let mut cards = [Some(CARD); 2];
        cards[old] = None;
        let mut duels = pair(cards);
        play(&mut duels, |duels| duels[1 - old].failure().is_some());
        assert_eq!(refusal(&duels[1 - old]), MatchDifference::Version(None));
        // Au-delà de la relance de GGRS (200 ms).
        for _ in 0..500 {
            let _ = duels[old].advance(walk(old));
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(duels[old].status(), SessionStatus::Synchronizing);
        assert_eq!(duels[old].game().step(), 0);
    }
}

// Un joueur relance pendant que l'autre est encore dans la partie d'avant : il attend, sans panique
// ni refus, puis joue quand l'autre relance aussi.
#[test]
fn a_player_left_in_the_previous_duel_does_not_break_the_next_one() {
    let ((a, at_a), (b, at_b)) = (socket(), socket());
    let mut previous = [
        side(0, a, at_b, Some(CARD), false),
        side(1, b, at_a, Some(CARD), false),
    ];
    // Au-delà des 128 images que GGRS garde par joueur.
    play(&mut previous, both_played(300));
    let [first, mut left] = previous;
    drop(first);
    let again = UdpPeerSocket::bind(at_a).expect("the port just freed");
    let mut first = side(0, again, at_b, Some(CARD), false);
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(700) {
        let _ = left.advance(walk(1));
        let _ = first.advance(walk(0));
        assert_eq!(first.status(), SessionStatus::Synchronizing);
        assert_eq!(first.game().step(), 0);
        std::thread::sleep(Duration::from_millis(1));
    }
    drop(left);
    let again = UdpPeerSocket::bind(at_b).expect("the port just freed");
    let mut duels = [first, side(1, again, at_a, Some(CARD), false)];
    play(&mut duels, both_played(100));
    assert!(duels.iter().all(|duel| duel.failure().is_none()));
    assert_same_duel(&mut duels, 60);
}

// Sur le fil : la carte précède les seuls messages de la poignée de main. Tout autre paquet est un
// message de GGRS entier, sans un octet de plus, et aucune carte ne part une fois les deux en jeu.
#[test]
fn no_byte_is_added_after_the_handshake() {
    let (mut relay, mut duels) = relayed(|_| {});
    play_with(&mut duels, || relay.forward(), both_played(1));
    // Ce qui était en route quand le second est entré en jeu.
    play_with(&mut duels, || relay.forward(), both_played(30));
    let in_game = relay.seen.len();
    play_with(&mut duels, || relay.forward(), both_played(330));
    assert!(relay.seen.len() > in_game + 300, "{}", relay.seen.len());
    assert!(relay.seen.iter().any(|packet| packet.starts_with(MAGIC)));
    for (index, packet) in relay.seen.iter().enumerate() {
        if packet.starts_with(MAGIC) {
            assert!(index < in_game, "a card in game: packet {index}");
            assert_eq!(packet.len(), CARD_BYTES + HANDSHAKE_BYTES);
        } else {
            let message: Message = bincode::deserialize(packet).expect("a GGRS message");
            assert_eq!(&bincode::serialize(&message).unwrap(), packet);
        }
    }
}
