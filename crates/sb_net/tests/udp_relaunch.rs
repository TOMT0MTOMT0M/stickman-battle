//! Rejouer après une partie finie, à 3 joueurs, sur de vrais sockets UDP de la boucle locale
//! (spec 006, critère 41 ; `transport::card`) : une manche de Last Stand se joue jusqu'à son
//! classement, puis les trois machines relancent avec la même graine et la même carte. Tout ce
//! qu'elles s'étaient envoyé, poignées de main et entrées depuis la première image, arrive encore
//! pendant la nouvelle poignée de main, puis une seconde fois en pleine partie.
//!
//! Chaque joueur tenait une touche dans l'ancienne partie et n'en touche aucune dans la nouvelle :
//! une seule entrée ancienne se voit dans les pas confirmés, et change les sommes.

mod common;

use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use common::held::Held;
use common::sync::straight_sums;
use sb_net::transport::card::MatchCard;
use sb_net::transport::udp::UdpPeerSocket;
use sb_net::{PeerId, Session, SessionSettings, SessionStatus};
use sb_sim::{Button, Direction, Horizontal, LastStand, SIM_VERSION, StepInput};

const PLAYERS: usize = 3;
const SEED: u64 = 77;
const CARD: MatchCard = MatchCard {
    game: 2,
    sim_version: SIM_VERSION,
    players: PLAYERS as u8,
    seed: SEED,
};

/// Guard for each match, far above the seconds it takes.
const DEADLINE: Duration = Duration::from_secs(60);

/// Old packets of one link sent again at each turn: with 2 links, under what a socket reads at
/// once.
const OLD_PER_TURN: usize = 10;

/// Le réseau entre les machines : il garde ce que chacune envoie à chaque autre.
struct Relay {
    /// `ends[me][other]` : `other`, vu par `me`.
    ends: Vec<Vec<UdpSocket>>,
    machines: Vec<SocketAddr>,
    /// `kept[from][to]`
    kept: Vec<Vec<Vec<Vec<u8>>>>,
}

fn id(slot: usize) -> PeerId {
    PeerId(10 + slot as u64)
}

fn others(me: usize) -> impl Iterator<Item = usize> {
    (0..PLAYERS).filter(move |&other| other != me)
}

fn links() -> impl Iterator<Item = (usize, usize)> {
    (0..PLAYERS).flat_map(|from| others(from).map(move |to| (from, to)))
}

impl Relay {
    fn new() -> (Self, Vec<Held>) {
        let end = |_| {
            let end = UdpSocket::bind("127.0.0.1:0").unwrap();
            end.set_nonblocking(true).unwrap();
            end
        };
        let ends: Vec<Vec<UdpSocket>> = (0..PLAYERS)
            .map(|_| (0..PLAYERS).map(end).collect())
            .collect();
        let mut machines = Vec::new();
        let held = (0..PLAYERS)
            .map(|me| {
                let socket = UdpPeerSocket::bind("127.0.0.1:0".parse().unwrap()).unwrap();
                machines.push(socket.local_addr().unwrap());
                let peers: Vec<_> = others(me)
                    .map(|other| (id(other), ends[me][other].local_addr().unwrap()))
                    .collect();
                Held::among(socket, &peers)
            })
            .collect();
        let relay = Relay {
            ends,
            machines,
            kept: vec![vec![Vec::new(); PLAYERS]; PLAYERS],
        };
        (relay, held)
    }

    /// Fait suivre ce qui attend.
    fn carry(&mut self) {
        let mut buffer = [0; 2048];
        for (from, to) in links() {
            while let Ok((length, _)) = self.ends[from][to].recv_from(&mut buffer) {
                let packet = &buffer[..length];
                self.repeat(from, to, packet);
                self.kept[from][to].push(packet.to_vec());
            }
        }
    }

    /// Remet `packet` à `to`, comme s'il venait de `from`.
    fn repeat(&self, from: usize, to: usize, packet: &[u8]) {
        self.ends[to][from]
            .send_to(packet, self.machines[to])
            .unwrap();
    }
}

fn start(held: &[Held]) -> Vec<Session<LastStand>> {
    held.iter()
        .enumerate()
        .map(|(me, socket)| {
            let check = socket.require_card(CARD);
            let peers: Vec<_> = others(me).map(|other| (other, id(other))).collect();
            let game = LastStand::new(PLAYERS, SEED);
            let settings = SessionSettings::group();
            let mut session =
                Session::new(game, PLAYERS, me, &peers, socket.clone(), settings).unwrap();
            session.watch_match(check);
            session
        })
        .collect()
}

/// `true` for the bytes of a GGRS `Input` message (variant 2), which never has a card.
fn is_input(packet: &[u8]) -> bool {
    matches!(packet.get(2..6), Some([2, 0, 0, 0]))
}

#[test]
fn a_finished_match_leaves_nothing_in_the_next_one() {
    let right = StepInput {
        direction: Direction {
            horizontal: Horizontal::Right,
            ..Direction::default()
        },
        ..StepInput::default()
    };
    let jump = StepInput {
        jump: Button {
            pressed: false,
            held: true,
        },
        ..StepInput::default()
    };
    // J1 et J2 sortent de la plateforme, J3 gagne.
    let before = [right, right, jump];
    let (mut relay, held) = Relay::new();
    let mut sessions = start(&held);
    let clock = Instant::now();
    while sessions.iter().any(|s| s.game().round_view().over_at == 0) {
        for (session, input) in sessions.iter_mut().zip(before) {
            session.advance(input).unwrap();
            relay.carry();
        }
        assert!(clock.elapsed() < DEADLINE, "the first match never ends");
        std::thread::sleep(Duration::from_millis(1));
    }
    for session in &mut sessions {
        let steps = session.take_confirmed();
        for (slot, input) in before.iter().enumerate() {
            assert!(steps.iter().any(|step| step.inputs[slot] == *input));
        }
    }
    drop(sessions);
    relay.carry();
    held.iter().for_each(Held::drain);
    let old = std::mem::replace(&mut relay.kept, vec![vec![Vec::new(); PLAYERS]; PLAYERS]);

    let mut sessions = start(&held);
    let clock = Instant::now();
    let neutral = vec![StepInput::default(); PLAYERS];
    let mut sums = vec![Vec::new(); PLAYERS];
    // Entrées anciennes remises à chaque machine pendant sa poignée de main.
    let mut early = [0; PLAYERS];
    // Où en est la remise des anciens paquets : d'abord pendant la poignée de main, puis en jeu.
    let (mut at, mut in_game) = (0, false);
    let longest = links().map(|(from, to)| old[from][to].len()).max().unwrap();
    let mut turn = 0;
    while !in_game || at < longest || sessions.iter().any(|s| s.counters().new_steps < 400) {
        let waiting = sessions
            .iter()
            .any(|s| s.status() == SessionStatus::Synchronizing);
        if !in_game && sessions.iter().all(|s| s.counters().new_steps >= 60) {
            (at, in_game) = (0, true);
        }
        if waiting || in_game {
            for (from, to) in links() {
                let synchronizing = sessions[to].status() == SessionStatus::Synchronizing;
                for packet in old[from][to].iter().skip(at).take(OLD_PER_TURN) {
                    relay.repeat(from, to, packet);
                    early[to] += usize::from(synchronizing && is_input(packet));
                }
            }
            at += OLD_PER_TURN;
        }
        for (session, sums) in sessions.iter_mut().zip(&mut sums) {
            session.advance(StepInput::default()).unwrap();
            for step in session.take_confirmed() {
                assert_eq!(step.inputs, neutral, "step {}", step.step);
                sums.push(step.checksum);
            }
            // Rien de neuf pendant les premiers tours : l'ancien arrive le premier.
            if turn >= 5 {
                relay.carry();
            }
        }
        turn += 1;
        assert!(
            clock.elapsed() < DEADLINE,
            "stuck: {:?}",
            sessions.iter().map(Session::status).collect::<Vec<_>>()
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(early.iter().all(|&inputs| inputs > 0), "{early:?}");
    let expected = straight_sums(
        &mut LastStand::new(PLAYERS, SEED),
        &vec![neutral; sums.iter().map(Vec::len).max().unwrap()],
    );
    for (me, sums) in sums.iter().enumerate() {
        assert_eq!(sessions[me].failure(), None);
        assert!(sums.len() > 300, "J{}: {} steps", me + 1, sums.len());
        assert_eq!(*sums, expected[..sums.len()], "J{}", me + 1);
    }
}
