//! Carte de partie d'un groupe sur de vrais sockets UDP de la boucle locale (spec 006, tâche 20 ;
//! `transport::card`) : deux machines qui ne jouent pas à la même partie s'arrêtent toutes les
//! deux pendant la poignée de main, sans un pas joué, et disent en quoi elles diffèrent.
//! L'horloge des échéances est manuelle : aucune n'arrive, le refus vient bien de la carte.
//!
//! Aucun test ne rend son port au système (`common::held`) : un socket passe d'une session à la
//! suivante, et sa file est vidée entre les deux, là où un port fermé aurait perdu les paquets.

mod common;

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use common::held::{Held, drain};
use ggrs::NonBlockingSocket;
use sb_net::transport::card::{MatchCard, MatchDifference};
use sb_net::transport::udp::UdpPeerSocket;
use sb_net::{NetError, PeerId, Session, SessionClock, SessionSettings, SessionStatus};
use sb_sim::{Direction, Horizontal, LastStand, StepInput};

/// Guard, far above the milliseconds these exchanges take.
const DEADLINE: Duration = Duration::from_secs(20);

const CARD: MatchCard = MatchCard {
    game: 2,
    sim_version: 9,
    players: 2,
    seed: 77,
};

fn socket() -> (UdpPeerSocket, SocketAddr) {
    let local = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
    let socket = UdpPeerSocket::bind(local).expect("a free port");
    let address = socket.local_addr().unwrap();
    (socket, address)
}

/// A new session of side `slot` on its socket, with its card if it has one. The card starts the
/// socket over: it forgets the sessions of the match before.
fn side(slot: usize, socket: &Held, card: Option<MatchCard>) -> Session<LastStand> {
    let check = card.map(|card| socket.require_card(card));
    let remote = usize::from(slot == 0);
    let mut session = Session::new(
        LastStand::new(2, 77),
        2,
        slot,
        &[(remote, PeerId(u64::from(slot == 0)))],
        socket.clone(),
        SessionSettings::group(),
    )
    .unwrap();
    session.set_clock(SessionClock::manual());
    if let Some(check) = check {
        session.watch_match(check);
    }
    session
}

fn sockets() -> [Held; 2] {
    let ((a, at_a), (b, at_b)) = (socket(), socket());
    [Held::connect(0, a, at_b), Held::connect(1, b, at_a)]
}

fn pair(cards: [Option<MatchCard>; 2]) -> [Session<LastStand>; 2] {
    let [a, b] = sockets();
    [side(0, &a, cards[0]), side(1, &b, cards[1])]
}

/// Plays both sides until `done`, or panics at the deadline.
fn play(sessions: &mut [Session<LastStand>], done: impl Fn(&[Session<LastStand>]) -> bool) {
    let start = Instant::now();
    while !done(sessions) {
        for session in sessions.iter_mut() {
            let _ = session.advance(StepInput::default());
        }
        assert!(
            start.elapsed() < DEADLINE,
            "stuck: {:?}",
            sessions.iter().map(Session::status).collect::<Vec<_>>()
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn refusal(session: &Session<LastStand>) -> MatchDifference {
    assert_eq!(session.status(), SessionStatus::Failed);
    assert_eq!(session.game().round_view().over_at, 0);
    assert_eq!(session.counters().new_steps, 0, "no step was played");
    match session.failure() {
        Some(NetError::OtherMatch { others }) if others.len() == 1 => {
            assert_eq!(others[0].0, 1 - session.local_slot());
            others[0].1
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_same_card_lets_the_game_start() {
    let mut sessions = pair([Some(CARD), Some(CARD)]);
    play(&mut sessions, |sessions| {
        sessions.iter().all(|s| s.counters().new_steps >= 60)
    });
    assert!(sessions.iter().all(|s| s.failure().is_none()));
}

#[test]
fn both_sides_refuse_another_match_and_name_the_difference() {
    let cases = [
        (
            MatchCard {
                sim_version: 8,
                ..CARD
            },
            MatchDifference::Version(Some((9, 8))),
            MatchDifference::Version(Some((8, 9))),
        ),
        (
            MatchCard { game: 0, ..CARD },
            MatchDifference::Game { here: 2, there: 0 },
            MatchDifference::Game { here: 0, there: 2 },
        ),
        (
            MatchCard { players: 3, ..CARD },
            MatchDifference::Players { here: 2, there: 3 },
            MatchDifference::Players { here: 3, there: 2 },
        ),
        (
            MatchCard { seed: 78, ..CARD },
            MatchDifference::Seed,
            MatchDifference::Seed,
        ),
    ];
    for (theirs, here, there) in cases {
        let mut sessions = pair([Some(CARD), Some(theirs)]);
        play(&mut sessions, |sessions| {
            sessions.iter().all(|s| s.failure().is_some())
        });
        assert_eq!(
            [refusal(&sessions[0]), refusal(&sessions[1])],
            [here, there]
        );
    }
}

// Une machine sans carte (version d'avant) : la machine du groupe refuse. L'autre, qui
// ne connaît pas les cartes, continue sa poignée de main sans jamais entrer en jeu.
#[test]
fn a_machine_without_a_card_never_starts_with_a_group() {
    let mut sessions = pair([Some(CARD), None]);
    play(&mut sessions, |sessions| sessions[0].failure().is_some());
    assert_eq!(refusal(&sessions[0]), MatchDifference::Version(None));
    for _ in 0..50 {
        sessions[1].poll();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(sessions[1].status(), SessionStatus::Synchronizing);
}

// La machine en retard : la première a déjà envoyé ses demandes dans le vide quand la seconde
// arrive. Celle-ci l'apprend quand même, par la carte que la première lui renvoie en refusant.
#[test]
fn a_late_machine_learns_the_refusal() {
    let ((a, at_a), (mut b, at_b)) = (socket(), socket());
    let mut first = side(0, &Held::connect(0, a, at_b), Some(CARD));
    for _ in 0..10 {
        first.poll();
    }
    // Les demandes parties avant l'arrivée de la seconde sont perdues : sans pair dans sa table,
    // son socket les jette et les compte.
    let start = Instant::now();
    while b.stats().unknown_source == 0 {
        first.poll();
        b.receive_all_messages();
        assert!(start.elapsed() < DEADLINE, "nothing sent: {:?}", b.stats());
        std::thread::sleep(Duration::from_millis(1));
    }
    drain(&mut b);
    let mut late = side(
        1,
        &Held::connect(1, b, at_a),
        Some(MatchCard { game: 0, ..CARD }),
    );
    let start = Instant::now();
    while late.failure().is_none() || first.failure().is_none() {
        late.poll();
        first.poll();
        assert!(start.elapsed() < DEADLINE);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(refusal(&first), MatchDifference::Game { here: 2, there: 0 });
    assert_eq!(refusal(&late), MatchDifference::Game { here: 0, there: 2 });
}

// Rejouer : la première machine quitte et relance pendant que l'autre est encore dans la partie
// d'avant, qui lui renvoie ses entrées. Elles n'atteignent pas la nouvelle session (GGRS y
// paniquerait sur leur numéro d'image), qui attend, puis joue quand l'autre relance aussi.
#[test]
fn a_machine_left_in_the_previous_match_does_not_break_the_next_one() {
    let [a, b] = sockets();
    let mut previous = [side(0, &a, Some(CARD)), side(1, &b, Some(CARD))];
    // Au-delà des 128 images que GGRS garde par joueur.
    play(&mut previous, |sessions| {
        sessions.iter().all(|s| s.counters().new_steps >= 300)
    });
    let [first, mut left] = previous;
    drop(first);
    // Ce qui attendait la session quittée ne doit pas atteindre la suivante par la file.
    a.drain();
    let mut first = side(0, &a, Some(CARD));
    // GGRS renvoie les entrées sans réponse toutes les 200 ms.
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(700) {
        let _ = left.advance(StepInput::default());
        first.poll();
        assert_eq!(first.status(), SessionStatus::Synchronizing);
        std::thread::sleep(Duration::from_millis(1));
    }
    drop(left);
    b.drain();
    let mut sessions = [first, side(1, &b, Some(CARD))];
    play(&mut sessions, |sessions| {
        sessions.iter().all(|s| s.counters().new_steps >= 60)
    });
    assert!(sessions.iter().all(|s| s.failure().is_none()));
}

/// Un relais entre les deux machines, qui garde tout ce que la première envoie à la seconde.
struct Relay {
    /// Le bout que chaque machine prend pour l'autre.
    ends: [UdpSocket; 2],
    machines: [SocketAddr; 2],
    kept: Vec<Vec<u8>>,
}

impl Relay {
    /// Le relais et les deux sockets qui passent par lui.
    fn sockets() -> (Self, [Held; 2]) {
        let ((a, at_a), (b, at_b)) = (socket(), socket());
        let ends = [(); 2].map(|()| {
            let end = UdpSocket::bind("127.0.0.1:0").unwrap();
            end.set_nonblocking(true).unwrap();
            end
        });
        let at = [&ends[0], &ends[1]].map(|end| end.local_addr().unwrap());
        let held = [Held::connect(0, a, at[0]), Held::connect(1, b, at[1])];
        let relay = Relay {
            ends,
            machines: [at_a, at_b],
            kept: Vec::new(),
        };
        (relay, held)
    }

    /// Fait suivre ce qui attend.
    fn carry(&mut self) {
        let mut buffer = [0; 2048];
        for from in [0, 1] {
            while let Ok((length, _)) = self.ends[from].recv_from(&mut buffer) {
                let packet = &buffer[..length];
                self.ends[1 - from]
                    .send_to(packet, self.machines[1 - from])
                    .unwrap();
                if from == 0 {
                    self.kept.push(packet.to_vec());
                }
            }
        }
    }

    /// Remet `packet` à la seconde machine, comme s'il venait de la première.
    fn repeat(&self, packet: &[u8]) {
        self.ends[1].send_to(packet, self.machines[1]).unwrap();
    }
}

/// Quand les paquets de la partie d'avant arrivent chez la seconde machine.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Old {
    /// Tous, avant que la première ait relancé.
    First,
    /// Un par tour, à partir de la relance : pendant la poignée de main, puis en jeu.
    OneByOne,
    /// Tous, en pleine partie.
    InGame,
}

// Spec 006, critère 41 : rejouer la même partie (même graine, même carte). La première machine
// tenait « droite » dans la partie d'avant, et ne touche à rien dans la nouvelle ; tout ce qu'elle
// avait envoyé, poignée de main puis entrées depuis la première image, arrive une seconde fois.
// Aucune de ces entrées n'est jouée, et la partie va au bout.
#[test]
fn no_input_of_the_previous_match_enters_the_next_one() {
    let right = StepInput {
        direction: Direction {
            horizontal: Horizontal::Right,
            ..Direction::default()
        },
        ..StepInput::default()
    };
    for old in [Old::First, Old::OneByOne, Old::InGame] {
        let (mut relay, [a, b]) = Relay::sockets();
        let start = Instant::now();
        let turn = |relay: &mut Relay, sessions: &mut [Session<LastStand>; 2], input| {
            let _ = sessions[0].advance(input);
            relay.carry();
            let _ = sessions[1].advance(StepInput::default());
            relay.carry();
            assert!(start.elapsed() < DEADLINE, "{old:?}: stuck");
            std::thread::sleep(Duration::from_millis(1));
        };
        let mut sessions = [side(0, &a, Some(CARD)), side(1, &b, Some(CARD))];
        while sessions.iter().any(|s| s.counters().new_steps < 60) {
            turn(&mut relay, &mut sessions, right);
        }
        let before = sessions[1].take_confirmed();
        assert!(before.iter().any(|step| step.inputs[0] == right), "{old:?}");
        drop(sessions);
        relay.carry();
        a.drain();
        b.drain();

        let mut kept = std::mem::take(&mut relay.kept).into_iter();
        assert!(kept.len() > 60, "{old:?}: {} old packets", kept.len());
        let mut second = side(1, &b, Some(CARD));
        if old == Old::First {
            for packet in kept.by_ref() {
                relay.repeat(&packet);
                let _ = second.advance(StepInput::default());
            }
            std::thread::sleep(Duration::from_millis(20));
            second.poll();
            assert_eq!(second.status(), SessionStatus::Synchronizing);
        }
        let mut sessions = [side(0, &a, Some(CARD)), second];
        let mut confirmed = [0; 2];
        while sessions.iter().any(|s| s.counters().new_steps < 300) {
            if old == Old::OneByOne
                && let Some(packet) = kept.next()
            {
                relay.repeat(&packet);
            }
            if old == Old::InGame && sessions[1].counters().new_steps >= 60 {
                kept.by_ref().for_each(|packet| relay.repeat(&packet));
            }
            turn(&mut relay, &mut sessions, StepInput::default());
            for (session, count) in sessions.iter_mut().zip(&mut confirmed) {
                for step in session.take_confirmed() {
                    let neutral = [StepInput::default(); 2];
                    assert_eq!(step.inputs, neutral, "{old:?}: step {}", step.step);
                    *count += 1;
                }
            }
        }
        assert_eq!(kept.len(), 0, "{old:?}: every old packet came");
        assert!(sessions.iter().all(|s| s.failure().is_none()), "{old:?}");
        assert!(confirmed.iter().all(|&count| count > 200), "{old:?}");
    }
}
