//! Huit `Session` reliées par le transport UDP sur la boucle locale, dans un même processus
//! (spec 006, critère 29) : le bac à sable, puis Last Stand avec la carte de partie des groupes
//! (`transport::card`), à 8 joueurs, les entrées tirées et les réglages de
//! l'ADR 0010. Conduite : `common/group.rs`, la même que pour le maillage en mémoire.
//!
//! Chaque machine a son socket, lié à `127.0.0.1`, port 0 (le système choisit un port libre,
//! relu ensuite : jamais de port fixe), avec une table de 7 pairs : les 7 autres sockets, sous
//! les identifiants `GROUP_IDS`. 8 sockets, 28 liens, maillage complet ; GGRS y fait sa vraie
//! poignée de main avec chacun des 7 pairs, à l'horloge réelle.
//!
//! Après la poignée de main, les 8 bouts jouent jusqu'à ce que chacun ait simulé
//! `CHECKED_STEPS + MAX_PREDICTION` pas. Puis les vérifications du critère 23 sans la
//! contre-preuve (`Group::assert_confirmed_steps`) : sur la boucle locale, chaque entrée arrive
//! très probablement avant qu'un autre bout en ait besoin, donc le test n'affirme rien sur les
//! prédictions fausses ni les rollbacks (prouvés en mémoire, `group_session.rs`).
//!
//! Le combat de Last Stand passe par les trois coups, la charge, la parade, la parade ratée, la
//! projection et l'élimination en 600 pas (vérifié par `fight_events`).
//!
//! Le temps est réel. La durée est courte (300 et 600 pas) pour rester rapide en CI ;
//! les délais limites sont des garde-fous larges, pas des seuils de réussite, et aucune boucle ne
//! réessaie. La durée affichée est une mesure.
//!
//! Intrus : un socket inconnu des 8 tables (« l'inconnu ») envoie à chaque bout, tous les 10
//! tours de la poignée de main à la fin de la partie, un paquet illisible et un message GGRS
//! valide. Chaque bout les jette et les compte dans `unknown_source`, sans panique, et la partie
//! est la même. Les paquets illisibles ou trop gros d'un pair de la table, à 7 pairs, sont
//! couverts par les tests du transport (`transport/udp.rs`).

mod common;

use std::cell::Cell;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::rc::Rc;
use std::time::{Duration, Instant};

use common::duel::{Network, in_game};
use common::group::{GROUP_IDS, Group};
use common::last_stand::fight_events;
use common::sync::{delayed, straight_sums};
use common::{DRAWN_SEED, drawn_fight, drawn_inputs};
use ggrs::{Message, NonBlockingSocket};
use sb_net::transport::card::MatchCard;
use sb_net::transport::udp::{UdpPeerSocket, UdpStats};
use sb_net::{INPUT_DELAY, MAX_PREDICTION, PeerId};
use sb_replay::GameSetup;
use sb_sim::{ArenaId, LastStand, MiniGame, SIM_VERSION, Sandbox, StepInput};

const PLAYERS: usize = 8;

const GAME_SEED: u64 = 0x5eed_0029;

/// Steps of Last Stand checked against a game played straight through (criterion 29).
const LAST_STAND_STEPS: usize = 600;

/// Steps of the sandbox checked: short, the real clock runs.
const SANDBOX_STEPS: usize = 300;

/// Real time after which the handshake, the game or the last receptions are declared stuck: a
/// guard far above the second or so they take, not a measure.
const DEADLINE: Duration = Duration::from_secs(120);

/// A valid GGRS message, `KeepAlive` with a header of 1, in its `bincode` form.
const KEEP_ALIVE: [u8; 6] = [1, 0, 7, 0, 0, 0];

/// The loopback carries the messages by itself: nothing to do at the end of a tour, nothing
/// known on its way.
struct Loopback;

impl Network for Loopback {
    fn next_tour(&self) {}

    fn in_flight(&self) -> usize {
        0
    }
}

fn loopback(port: u16) -> SocketAddr {
    SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port)
}

/// A UDP socket given to a session, whose statistics the test still reads: copied after each
/// call of the session.
struct Counted {
    socket: UdpPeerSocket,
    stats: Rc<Cell<UdpStats>>,
}

impl NonBlockingSocket<PeerId> for Counted {
    fn send_to(&mut self, msg: &Message, addr: &PeerId) {
        self.socket.send_to(msg, addr);
        self.stats.set(self.socket.stats());
    }

    fn receive_all_messages(&mut self) -> Vec<(PeerId, Message)> {
        let messages = self.socket.receive_all_messages();
        self.stats.set(self.socket.stats());
        messages
    }
}

/// `PLAYERS` UDP sockets on free loopback ports, side `i` on `sockets[i]`, each knowing the 7
/// others as `GROUP_IDS[j]`; with their addresses and the handles of their statistics. With
/// `card`, every socket requires it.
fn sockets(card: Option<MatchCard>) -> (Vec<Counted>, Vec<SocketAddr>, Vec<Rc<Cell<UdpStats>>>) {
    let mut sockets: Vec<UdpPeerSocket> = (0..PLAYERS)
        .map(|_| UdpPeerSocket::bind(loopback(0)).expect("a free port"))
        .collect();
    let addresses: Vec<SocketAddr> = sockets
        .iter()
        .map(|socket| socket.local_addr().unwrap())
        .collect();
    for (side, socket) in sockets.iter_mut().enumerate() {
        if let Some(card) = card {
            socket.require_card(card);
        }
        for (slot, &address) in addresses.iter().enumerate() {
            if slot != side {
                socket.add_peer(GROUP_IDS[slot], address).unwrap();
            }
        }
    }
    let stats: Vec<_> = (0..PLAYERS)
        .map(|_| Rc::new(Cell::new(UdpStats::default())))
        .collect();
    let counted = sockets
        .into_iter()
        .zip(&stats)
        .map(|(socket, stats)| Counted {
            socket,
            stats: Rc::clone(stats),
        })
        .collect();
    (counted, addresses, stats)
}

/// Critère 29 : 8 sockets UDP sur 127.0.0.1, une table de 7 pairs chacun, finissent la poignée
/// de main et jouent `checked` pas ; leurs pas confirmés sont identiques, égaux à la partie jouée
/// d'une traite, et leurs replays égaux octet pour octet. Les paquets de l'inconnu sont jetés et
/// comptés par chaque bout.
fn eight_play<G: MiniGame + 'static>(
    game: G,
    setup: GameSetup,
    inputs: Vec<Vec<StepInput>>,
    checked: usize,
    card: Option<MatchCard>,
) {
    let context = &format!("8 players, UDP on the loopback, {setup:?}");
    let target = steps_to_play(checked);
    let started = Instant::now();
    let expected = delayed(&inputs, INPUT_DELAY);
    let sums = straight_sums(&mut game.clone(), &expected);
    let (sockets, addresses, stats) = sockets(card);
    let mut group = Group::from_sockets(game, inputs, Loopback, sockets);
    assert_eq!(group.players(), PLAYERS);

    let stranger = UdpSocket::bind(loopback(0)).expect("a free port");
    // `sent[side]` : paquets de l'inconnu que le système a acceptés vers ce bout. Une erreur
    // d'envoi ne fait qu'un paquet de moins.
    let mut sent = [0u64; PLAYERS];
    let mut spray = |tour: usize| {
        if tour.is_multiple_of(10) {
            for (side, &target) in addresses.iter().enumerate() {
                for packet in [&b"not a GGRS message"[..], &KEEP_ALIVE] {
                    sent[side] += u64::from(stranger.send_to(packet, target).is_ok());
                }
            }
        }
    };

    let start = Instant::now();
    let mut tour = 0;
    while !group
        .sides
        .iter()
        .all(|side| in_game(side.session.status()))
    {
        spray(tour);
        group.tour(u32::MAX);
        tour += 1;
        assert!(
            start.elapsed() < DEADLINE,
            "{context}: not synchronized after {tour} tours, {:?}",
            group
                .sides
                .iter()
                .map(|side| side.session.status())
                .collect::<Vec<_>>()
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    let (sync_tours, synchronized) = (tour, started.elapsed());

    let start = Instant::now();
    while group.sides.iter().any(|side| side.step() < target) {
        spray(tour);
        if !group.tour(target) {
            std::thread::sleep(Duration::from_millis(1));
        }
        tour += 1;
        assert!(
            start.elapsed() < DEADLINE,
            "{context}: steps {:?} after {tour} tours",
            group
                .sides
                .iter()
                .map(|side| side.step())
                .collect::<Vec<_>>()
        );
    }
    let played = started.elapsed();

    group.assert_confirmed_steps(setup, GAME_SEED, (&expected, &sums), checked, context);
    for (slot, side) in group.sides.iter().enumerate() {
        assert!(
            in_game(side.session.status()),
            "{context}: side {slot} is {:?}",
            side.session.status()
        );
    }

    // Les derniers paquets de l'inconnu peuvent attendre dans la file : les 8 bouts ne font plus
    // que recevoir jusqu'à les avoir tous comptés. « Au moins » : un autre test qui tourne en
    // même temps peut envoyer vers un port relâché que le système vient de redonner à un bout.
    let start = Instant::now();
    while (0..PLAYERS).any(|side| stats[side].get().unknown_source < sent[side]) {
        group.tour(target);
        assert!(
            start.elapsed() < DEADLINE,
            "{context}: sent {sent:?}, counted {:?}",
            stats
                .iter()
                .map(|stats| stats.get().unknown_source)
                .collect::<Vec<_>>()
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    for (side, stats) in stats.iter().enumerate() {
        let stats = stats.get();
        assert!(sent[side] > 0, "{context}: side {side}, nothing sent");
        assert_eq!(
            (stats.unknown_peer, stats.too_large, stats.send_failed),
            (0, 0, 0),
            "{context}: side {side}"
        );
        assert_eq!(stats.unreadable, 0, "{context}: side {side} {stats:?}");
        assert!(
            stats.sent > 0 && stats.received > 0,
            "{context}: side {side} {stats:?}"
        );
    }

    let sent_total: u64 = stats.iter().map(|stats| stats.get().sent).sum();
    let rollbacks: usize = group.sides.iter().map(|side| side.stats.rollbacks).sum();
    let full_windows: usize = group.sides.iter().map(|side| side.stats.blocked).sum();
    eprintln!(
        "{context}: synchronized in {sync_tours} tours and {synchronized:?}, {target} steps \
         played in {:?}, {:?} in all, {tour} tours; longest lead {} steps, {rollbacks} rollbacks, \
         {full_windows} calls with a full window, {sent_total} packets sent in the mesh; \
         stranger packets {sent:?}",
        played - synchronized,
        started.elapsed(),
        group.max_lead,
    );
    for (slot, stats) in stats.iter().enumerate() {
        eprintln!(
            "{context}: side {slot} {:?}, {:?}",
            group.sides[slot].stats,
            stats.get()
        );
    }
}

/// Steps each side simulates, so that `checked` are confirmed (`common/group.rs`).
fn steps_to_play(checked: usize) -> u32 {
    u32::try_from(checked + MAX_PREDICTION).unwrap()
}

#[test]
fn eight_sessions_over_the_loopback_play_the_same_confirmed_steps() {
    let arena = ArenaId::TestArena;
    eight_play(
        Sandbox::new(PLAYERS, GAME_SEED, arena),
        GameSetup::Sandbox { arena },
        drawn_inputs(
            DRAWN_SEED,
            PLAYERS,
            steps_to_play(SANDBOX_STEPS) as usize + 1,
        ),
        SANDBOX_STEPS,
        None,
    );
}

#[test]
fn eight_sessions_over_the_loopback_play_the_last_stand() {
    let new_game = || LastStand::new(PLAYERS, GAME_SEED);
    let inputs = drawn_fight(
        DRAWN_SEED,
        new_game(),
        PLAYERS,
        steps_to_play(LAST_STAND_STEPS) as usize + 1,
    );
    // Les 600 pas confirmés passent par les coups, la charge, la parade et les éliminations.
    let received = delayed(&inputs, INPUT_DELAY);
    fight_events(
        new_game(),
        &received[..LAST_STAND_STEPS],
        "Last Stand over UDP",
    );
    eight_play(
        new_game(),
        GameSetup::LastStand {
            arena: sb_sim::LastStandArenaId::Flat,
        },
        inputs,
        LAST_STAND_STEPS,
        Some(MatchCard {
            game: 2,
            sim_version: SIM_VERSION,
            players: 8,
            seed: GAME_SEED,
        }),
    );
}
