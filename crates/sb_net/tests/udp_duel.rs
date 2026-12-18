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

mod common;

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use common::duel::{Behaviour, Duel, IDS, Network, in_game};
use common::sync::{delayed, straight_sums};
use common::{DRAWN_SEED, drawn_inputs};
use sb_net::transport::udp::UdpPeerSocket;
use sb_net::{DuelSettings, INPUT_DELAY, MAX_PREDICTION};
use sb_sim::{ArenaId, Sandbox, StepInput};

/// A valid GGRS message, `KeepAlive` with a header of 1, in its `bincode` form.
const KEEP_ALIVE: [u8; 6] = [1, 0, 7, 0, 0, 0];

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

/// Two UDP sockets on free loopback ports, side `i` on `sockets[i]`, each knowing the other as
/// `IDS[1 - i]`.
fn sockets() -> [UdpPeerSocket; 2] {
    let mut sockets = [0, 1].map(|_| UdpPeerSocket::bind(loopback(0)).expect("a free port"));
    let addresses = [0, 1].map(|side| sockets[side].local_addr().unwrap());
    for (side, socket) in sockets.iter_mut().enumerate() {
        socket.add_peer(IDS[1 - side], addresses[1 - side]).unwrap();
    }
    sockets
}

/// Synchronizes two sessions over the loopback and plays `CHECKED_STEPS` confirmed steps, then
/// checks criterion 32. With `stranger`, a socket the sessions do not know sends both sides,
/// every 10 tours from the handshake on, a packet that is no GGRS message and a valid GGRS
/// message: both are dropped, the duel goes on as without them.
fn play(stranger: bool) {
    let context = if stranger {
        "UDP on the loopback, with a stranger"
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
    let sockets = sockets();
    let targets = sockets
        .each_ref()
        .map(|socket| socket.local_addr().unwrap());
    let mut duel = Duel::from_sockets(game, inputs, Loopback, sockets, DuelSettings::default());
    let stranger = stranger.then(|| UdpSocket::bind(loopback(0)).expect("a free port"));
    let mut packets_sent = 0;
    let mut spray = |tour: usize| {
        if let Some(stranger) = &stranger
            && tour.is_multiple_of(10)
        {
            for target in targets {
                for packet in [&b"not a GGRS message"[..], &KEEP_ALIVE] {
                    // Une erreur d'envoi ne fait qu'un paquet de moins : rien à vérifier.
                    packets_sent += usize::from(stranger.send_to(packet, target).is_ok());
                }
            }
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
    eprintln!(
        "{context}: synchronized in {sync_tours} tours and {synchronized:?}, {:?} in all, \
         {packets_sent} packets from the stranger; side 0 {:?}; side 1 {:?}",
        started.elapsed(),
        duel.sides[0].stats,
        duel.sides[1].stats,
    );
}

// Critère 39 : 600 pas confirmés sur la boucle locale, avec les vérifications du critère 32.
#[test]
fn two_sessions_over_the_loopback_play_600_confirmed_steps() {
    play(false);
}

// Critère 39 : des paquets d'un expéditeur inconnu, illisibles ou non, pendant la poignée de
// main et la partie, sont ignorés sans panique ; la partie est la même.
#[test]
fn packets_from_a_stranger_do_not_disturb_the_duel() {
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
