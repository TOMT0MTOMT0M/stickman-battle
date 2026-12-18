//! Deux `DuelSession` reliées par le transport UDP sur la boucle locale (spec 003, critère 39),
//! dans un même processus : le bac à sable à 2 joueurs, les entrées tirées et les réglages de
//! l'ADR 0010. Conduite : `common/duel.rs`, la même que pour le transport en mémoire.
//!
//! Chaque bout est lié à `127.0.0.1`, port 0 : le système choisit un port libre, relu ensuite,
//! pour que deux tests ou deux jobs de CI ne se gênent pas. Seule la boucle locale sert : aucun
//! pare-feu n'intervient, sous Windows comme sous Linux.
//!
//! Après la poignée de main, les deux bouts jouent jusqu'à ce que chacun ait simulé
//! `CHECKED_STEPS + MAX_PREDICTION` pas, pour que ses `CHECKED_STEPS` premiers pas soient
//! confirmés. Puis les vérifications du critère 32 : sur ces pas, les deux bouts ont reçu les
//! entrées tirées décalées de 2 images et ont les sommes d'une partie jouée d'une traite avec
//! elles ; les pas rendus par `take_confirmed` sont les mêmes des deux côtés sur leur partie
//! commune, et ceux de cette partie jouée d'une traite. À chaque appel, la conduite vérifie
//! aussi les critères 33 et 34 (entrées prises, pas confirmés sans trou ni double).
//!
//! Le temps est réel : la boucle locale livre en quelques microsecondes, et GGRS relance un
//! message resté sans réponse après 200 ms. Les délais limites sont larges ; aucun test ne
//! dépend d'une marge serrée.
//!
//! Rollbacks : sur la boucle locale, chaque entrée arrive avant que l'autre bout en ait besoin,
//! donc ce duel n'en provoque très probablement aucun, et le test n'affirme rien à leur sujet.
//! Le rollback est prouvé par les tests en mémoire (`duel_session.rs`, critère 31) et ne dépend
//! pas du transport ; les prédictions sous UDP seront provoquées au critère 46 (tâche 12b).
//!
//! Intrus (critère 39) : un socket inconnu des deux bouts (« l'inconnu ») leur envoie un paquet
//! illisible et un message GGRS valide ; un second socket, déclaré dans la table de chaque bout
//! sous un identifiant que la session ne connaît pas (`INTRUDER`), leur envoie des paquets
//! illisibles. L'adresse du vrai pair ne peut pas être prise dans un même processus : ce second
//! socket tient lieu d'adresse connue qui envoie n'importe quoi. Les compteurs `UdpStats` de
//! chaque bout, relus à la fin, doivent compter chaque paquet de l'inconnu dans
//! `unknown_source` et chaque paquet du second dans `unreadable`.

mod common;

use std::cell::Cell;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::rc::Rc;
use std::time::{Duration, Instant};

use common::duel::{Behaviour, Duel, IDS, Network, in_game};
use common::sync::{delayed, straight_sums};
use common::{DRAWN_SEED, drawn_inputs};
use ggrs::{Message, NonBlockingSocket};
use sb_net::transport::udp::{UdpPeerSocket, UdpStats};
use sb_net::{DuelSettings, INPUT_DELAY, MAX_PREDICTION, PeerId};
use sb_sim::{ArenaId, Sandbox, StepInput};

/// A valid GGRS message, `KeepAlive` with a header of 1, in its `bincode` form.
const KEEP_ALIVE: [u8; 6] = [1, 0, 7, 0, 0, 0];

/// Identifier under which each side declares the intruder that sends unreadable packets: not
/// a player of the session.
const INTRUDER: PeerId = PeerId(99);

const GAME_SEED: u64 = 0x5eed_0039;

/// Steps checked against a game played straight through (critère 39).
const CHECKED_STEPS: usize = 600;

/// Steps each side simulates, so that the checked ones are confirmed (`common/duel.rs`).
const TARGET_STEPS: u32 = (CHECKED_STEPS + MAX_PREDICTION) as u32;

/// Real time after which the handshake or the game is declared stuck: far above the few
/// hundred milliseconds both take.
const DEADLINE: Duration = Duration::from_secs(60);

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

/// Two UDP sockets on free loopback ports, side `i` on `sockets[i]`, each knowing the other as
/// `IDS[1 - i]`, and `intruder` as `INTRUDER` if given; with the handles of their statistics.
fn sockets(intruder: Option<SocketAddr>) -> ([Counted; 2], [Rc<Cell<UdpStats>>; 2]) {
    let mut sockets = [0, 1].map(|_| UdpPeerSocket::bind(loopback(0)).expect("a free port"));
    let addresses = [0, 1].map(|side| sockets[side].local_addr().unwrap());
    for (side, socket) in sockets.iter_mut().enumerate() {
        socket.add_peer(IDS[1 - side], addresses[1 - side]).unwrap();
        if let Some(intruder) = intruder {
            socket.add_peer(INTRUDER, intruder).unwrap();
        }
    }
    let stats = [0, 1].map(|_| Rc::new(Cell::new(UdpStats::default())));
    let handles = stats.clone();
    let [socket_0, socket_1] = sockets;
    let [stats_0, stats_1] = stats;
    let counted = [
        Counted {
            socket: socket_0,
            stats: stats_0,
        },
        Counted {
            socket: socket_1,
            stats: stats_1,
        },
    ];
    (counted, handles)
}

/// Synchronizes two sessions over the loopback and plays `CHECKED_STEPS` confirmed steps, then
/// checks criterion 32. With `intruders`, every 10 tours from the handshake on, the stranger
/// sends each side an unreadable packet and a valid GGRS message, and the declared intruder an
/// unreadable packet (module doc): all are dropped and counted, the duel goes on as without
/// them.
fn play(intruders: bool) {
    let context = if intruders {
        "UDP on the loopback, with intruders"
    } else {
        "UDP on the loopback"
    };
    let started = Instant::now();
    let inputs = drawn_inputs(DRAWN_SEED, 2, TARGET_STEPS as usize + 1);
    let expected = delayed(&inputs, INPUT_DELAY);
    let sums = straight_sums(
        &mut Sandbox::new(2, GAME_SEED, ArenaId::TestArena),
        &expected,
    );
    let game = Sandbox::new(2, GAME_SEED, ArenaId::TestArena);
    let intruders =
        intruders.then(|| [0, 1].map(|_| UdpSocket::bind(loopback(0)).expect("a free port")));
    let declared = intruders
        .as_ref()
        .map(|[_, declared]| declared.local_addr().unwrap());
    let (sockets, stats) = sockets(declared);
    let targets = sockets
        .each_ref()
        .map(|counted| counted.socket.local_addr().unwrap());
    let mut duel = Duel::from_sockets(game, inputs, Loopback, sockets, DuelSettings::default());
    // `sent[side]` : paquets de l'inconnu, puis de l'intrus déclaré, que le système a acceptés
    // vers ce bout. Une erreur d'envoi ne fait qu'un paquet de moins.
    let sent = Cell::new([[0u64; 2]; 2]);
    let spray = |tour: usize| {
        if let Some([stranger, declared]) = &intruders
            && tour.is_multiple_of(10)
        {
            let mut counts = sent.get();
            for (side, &target) in targets.iter().enumerate() {
                for packet in [&b"not a GGRS message"[..], &KEEP_ALIVE] {
                    counts[side][0] += u64::from(stranger.send_to(packet, target).is_ok());
                }
                counts[side][1] += u64::from(declared.send_to(b"\xff\xff", target).is_ok());
            }
            sent.set(counts);
        }
    };

    let start = Instant::now();
    let mut tour = 0;
    while !duel.sides.iter().all(|side| in_game(side.session.status())) {
        spray(tour);
        duel.tour([Behaviour::Play; 2]);
        tour += 1;
        assert!(start.elapsed() < DEADLINE, "{context}: not synchronized");
        std::thread::sleep(Duration::from_millis(1));
    }
    let (sync_tours, synchronized) = (tour, started.elapsed());
    duel.play_until(TARGET_STEPS, DEADLINE, |tour| {
        spray(sync_tours + tour);
        [Behaviour::Play; 2]
    });

    duel.assert_confirmed_steps(&expected[..CHECKED_STEPS], &sums[..CHECKED_STEPS], context);
    assert_confirmed_steps_are_the_truth(&duel, &expected, &sums, context);

    // Les derniers paquets des intrus peuvent attendre dans la file : les deux bouts ne font
    // plus que recevoir jusqu'à les avoir tous comptés.
    let sent = sent.get();
    let dropped = |side: usize| {
        let stats = stats[side].get();
        [stats.unknown_source, stats.unreadable]
    };
    let start = Instant::now();
    while (0..2).any(|side| dropped(side) != sent[side]) {
        duel.tour([Behaviour::Poll; 2]);
        assert!(
            start.elapsed() < DEADLINE
                && (0..2)
                    .all(|side| dropped(side)[0] <= sent[side][0]
                        && dropped(side)[1] <= sent[side][1]),
            "{context}: sent {sent:?}, side 0 {:?}, side 1 {:?}",
            stats[0].get(),
            stats[1].get()
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    if intruders.is_some() {
        for (side, sent) in sent.iter().enumerate() {
            assert!(
                sent[0] > 0 && sent[1] > 0,
                "{context}: side {side}, {sent:?} sent"
            );
        }
    }
    for (side, stats) in stats.iter().enumerate() {
        let stats = stats.get();
        assert_eq!(
            (stats.unknown_peer, stats.too_large, stats.send_failed),
            (0, 0, 0),
            "{context}: side {side}"
        );
        assert!(
            stats.sent > 0 && stats.received > 0,
            "{context}: side {side}"
        );
    }
    eprintln!(
        "{context}: synchronized in {sync_tours} tours and {synchronized:?}, {:?} in all, \
         intruder packets {sent:?}; side 0 {:?}, {:?}; side 1 {:?}, {:?}",
        started.elapsed(),
        duel.sides[0].stats,
        stats[0].get(),
        duel.sides[1].stats,
        stats[1].get(),
    );
}

// Critère 39 : 600 pas confirmés sur la boucle locale, avec les vérifications du critère 32.
#[test]
fn two_sessions_over_the_loopback_play_600_confirmed_steps() {
    play(false);
}

// Critère 39 : des paquets d'un expéditeur inconnu, illisibles ou non, et des paquets
// illisibles d'une adresse connue, pendant la poignée de main et la partie, sont jetés et
// comptés par le transport, sans panique ; la partie est la même.
#[test]
fn packets_from_intruders_are_dropped_and_do_not_disturb_the_duel() {
    play(true);
}

/// Critère 32 on `take_confirmed`: the steps each side was given are those of the game played
/// straight through, and the same on both sides over their common part, which covers the
/// checked steps.
fn assert_confirmed_steps_are_the_truth(
    duel: &Duel<Sandbox, Loopback>,
    expected: &[Vec<StepInput>],
    sums: &[u64],
    context: &str,
) {
    let confirmed = [&duel.sides[0].confirmed, &duel.sides[1].confirmed];
    let common = confirmed[0].len().min(confirmed[1].len());
    assert!(
        common >= CHECKED_STEPS,
        "{context}: {common} steps in common"
    );
    for (slot, steps) in confirmed.iter().enumerate() {
        for (index, step) in steps.iter().enumerate() {
            assert_eq!(step.step as usize, index + 1, "{context}: side {slot}");
            assert_eq!(
                (&step.inputs, step.checksum),
                (&expected[index], sums[index]),
                "{context}: side {slot}, step {} against the game played straight through",
                step.step
            );
        }
    }
    assert_eq!(confirmed[0][..common], confirmed[1][..common], "{context}");
}
