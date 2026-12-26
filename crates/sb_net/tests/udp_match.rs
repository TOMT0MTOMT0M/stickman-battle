//! Carte de partie d'un groupe sur de vrais sockets UDP de la boucle locale (spec 006, tâche 20 ;
//! `transport::card`) : deux machines qui ne jouent pas à la même partie s'arrêtent toutes les
//! deux pendant la poignée de main, sans un pas joué, et disent en quoi elles diffèrent.
//! L'horloge des échéances est manuelle : aucune n'arrive, le refus vient bien de la carte.
//!
//! Aucun test ne rend son port au système : un autre test ou programme pourrait le prendre avant
//! la réouverture. Un socket reste ouvert dans le test, passe d'une session à la suivante, et sa
//! file est vidée entre les deux, là où un port fermé aurait perdu les paquets.

use std::cell::RefCell;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::rc::Rc;
use std::time::{Duration, Instant};

use ggrs::{Message, NonBlockingSocket};
use sb_net::transport::card::{MatchCard, MatchDifference};
use sb_net::transport::udp::UdpPeerSocket;
use sb_net::{NetError, PeerId, Session, SessionClock, SessionSettings, SessionStatus};
use sb_sim::{LastStand, StepInput};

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

/// A socket the test keeps, and so its port, while sessions use it one after the other.
#[derive(Clone)]
struct Held(Rc<RefCell<UdpPeerSocket>>);

impl NonBlockingSocket<PeerId> for Held {
    fn send_to(&mut self, msg: &Message, addr: &PeerId) {
        self.0.borrow_mut().send_to(msg, addr);
    }

    fn receive_all_messages(&mut self) -> Vec<(PeerId, Message)> {
        self.0.borrow_mut().receive_all_messages()
    }
}

/// The socket of side `slot` of a pair, which reaches the other at `other`.
fn connect(slot: usize, mut socket: UdpPeerSocket, other: SocketAddr) -> Held {
    socket
        .add_peer(PeerId(u64::from(slot == 0)), other)
        .unwrap();
    Held(Rc::new(RefCell::new(socket)))
}

/// A new session of side `slot` on its socket, with its card if it has one. The card starts the
/// socket over: it forgets the sessions of the match before.
fn side(slot: usize, socket: &Held, card: Option<MatchCard>) -> Session<LastStand> {
    let check = card.map(|card| socket.0.borrow_mut().require_card(card));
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

/// Throws away what waits on a socket that no session reads, as a closed port would have.
/// Nobody must be sending to it any more.
fn drain(socket: &mut UdpPeerSocket) {
    // Le temps que les derniers paquets envoyés soient dans la file.
    std::thread::sleep(Duration::from_millis(20));
    loop {
        let before = socket.stats();
        socket.receive_all_messages();
        if socket.stats() == before {
            break;
        }
    }
}

fn sockets() -> [Held; 2] {
    let ((a, at_a), (b, at_b)) = (socket(), socket());
    [connect(0, a, at_b), connect(1, b, at_a)]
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
    let mut first = side(0, &connect(0, a, at_b), Some(CARD));
    for _ in 0..10 {
        first.poll();
    }
    // Les demandes parties avant l'arrivée de la seconde sont perdues : sans pair dans sa table,
    // son socket les jette et les compte.
    let start = Instant::now();
    while b.stats().unknown_source == 0 {
        b.receive_all_messages();
        assert!(start.elapsed() < DEADLINE, "nothing sent: {:?}", b.stats());
        std::thread::sleep(Duration::from_millis(1));
    }
    drain(&mut b);
    let mut late = side(1, &connect(1, b, at_a), Some(MatchCard { game: 0, ..CARD }));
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
    drain(&mut a.0.borrow_mut());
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
    drain(&mut b.0.borrow_mut());
    let mut sessions = [first, side(1, &b, Some(CARD))];
    play(&mut sessions, |sessions| {
        sessions.iter().all(|s| s.counters().new_steps >= 60)
    });
    assert!(sessions.iter().all(|s| s.failure().is_none()));
}
