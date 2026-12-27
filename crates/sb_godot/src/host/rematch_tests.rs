//! La revanche en ligne de bout en bout (spec 008, critère 31 bis) : N hôtes lancés comme dans le
//! jeu (`duel::launch_udp`, `room::launch_udp`), donc avec de vrais sockets et leurs cartes de
//! partie, à travers un relais local qui retarde, mélange, perd ou coupe les paquets. Les
//! transports en mémoire ne lisent pas les cartes : ils ne prouveraient pas la relance.
//!
//! GGRS compte ses renvois (200 ms) et ses coupures en temps réel : pendant le vote et la poignée de
//! main, une image dure ici autant que dans le jeu ; le match lui-même est joué plus vite.

use std::net::{SocketAddr, UdpSocket};
use std::time::Duration;

use sb_sim::{
    Button, Direction, Horizontal, LastStandArenaId, MatchPhase, MiniGame, SabreArenaId, Vertical,
};

use super::last_stand_online_tests::alone;
use super::*;
use crate::duel::{DUEL_SEED, UdpArgs};
use crate::match_end::end_step;
use crate::rematch::{KNOWN_AFTER, SETTLE_AFTER, Verdict, Vote, rematch_seed};
use crate::room::{ROOM_SEED, RoomUdpArgs};

const STEP: f64 = 1.0 / 60.0;
const REAL_FRAME: Duration = Duration::from_millis(16);

/// Le relais : `views[a][b]` est l'adresse de `b` vue par `a`.
struct Relay {
    views: Vec<Vec<UdpSocket>>,
    hosts: Vec<SocketAddr>,
    queue: Vec<(u32, usize, usize, Vec<u8>)>,
    tour: u32,
    random: u64,
    loss_percent: u64,
    /// Un paquet arrive `delay.0` tours plus tard, plus jusqu'à `delay.1` au hasard : l'ordre change.
    delay: (u32, u64),
    /// Paquets qui arrivent deux fois, à deux moments.
    double_percent: u64,
    /// `cut[a][b]` : rien de ce que `a` envoie n'arrive à `b`.
    cut: Vec<Vec<bool>>,
}

impl Relay {
    fn new(players: usize) -> Self {
        let bind = || {
            let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
            socket.set_nonblocking(true).unwrap();
            socket
        };
        let probes: Vec<UdpSocket> = (0..players).map(|_| bind()).collect();
        Self {
            views: (0..players)
                .map(|_| (0..players).map(|_| bind()).collect())
                .collect(),
            hosts: probes.iter().map(|s| s.local_addr().unwrap()).collect(),
            queue: Vec::new(),
            tour: 0,
            random: 0x9e37_79b9,
            loss_percent: 5,
            delay: (2, 2),
            double_percent: 0,
            cut: vec![vec![false; players]; players],
        }
    }

    /// Les adresses de tous, vues par `slot` : la sienne, et le relais pour les autres.
    fn peers(&self, slot: usize) -> Vec<SocketAddr> {
        (0..self.hosts.len())
            .map(|other| {
                if other == slot {
                    self.hosts[slot]
                } else {
                    self.views[slot][other].local_addr().unwrap()
                }
            })
            .collect()
    }

    fn draw(&mut self, below: u64) -> u64 {
        self.random = rematch_seed(self.random, 1);
        self.random % below
    }

    /// Un tour : prend ce qui est arrivé, rend ce qui est dû.
    fn turn(&mut self) {
        self.tour += 1;
        let mut buffer = [0; 2048];
        for from in 0..self.hosts.len() {
            for to in 0..self.hosts.len() {
                // Une erreur autre que « rien à lire » vient d'un port fermé : on continue.
                for _ in 0..256 {
                    match self.views[from][to].recv_from(&mut buffer) {
                        Ok((size, source)) => {
                            let lost = self.draw(100) < self.loss_percent;
                            let twice =
                                self.double_percent > 0 && self.draw(100) < self.double_percent;
                            for _ in 0..=u32::from(twice) {
                                let due =
                                    self.tour + self.delay.0 + self.draw(self.delay.1 + 1) as u32;
                                if source == self.hosts[from] && !lost && !self.cut[from][to] {
                                    self.queue.push((due, from, to, buffer[..size].to_vec()));
                                }
                            }
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                        Err(_) => {}
                    }
                }
            }
        }
        for (due, from, to, bytes) in std::mem::take(&mut self.queue) {
            if due > self.tour {
                self.queue.push((due, from, to, bytes));
            } else {
                let _ = self.views[to][from].send_to(&bytes, self.hosts[to]);
            }
        }
    }
}

/// Le pas de la fin du match affiché, s'il est fini.
fn end_of(host: &Host) -> Option<u32> {
    end_step(host.game()?)
}

/// Ce que chaque joueur fait pour que le match se termine : au Sabre, J1 va au contact et frappe ; au
/// Last Stand, tous sauf J1 marchent dans le vide.
fn to_the_end(host: &Host, slot: usize) -> StepInput {
    let mut input = StepInput::default();
    let horizontal = if let Some(sabre) = host.sabre() {
        let gap = sabre.player_view(1).pos.x - sabre.player_view(0).pos.x;
        match slot {
            0 if gap > 60 * 256 => Horizontal::Right,
            0 if gap < -60 * 256 => Horizontal::Left,
            0 => {
                let strike = sabre.step().is_multiple_of(30);
                input.action = Button {
                    pressed: strike,
                    held: strike,
                };
                Horizontal::None
            }
            _ => Horizontal::None,
        }
    } else if slot == 0 {
        Horizontal::None
    } else {
        Horizontal::Left
    };
    input.direction.horizontal = horizontal;
    input
}

/// Toutes les touches martelées, dont les combinaisons des votes.
fn mash(tour: u32, slot: usize) -> StepInput {
    let on = |period: u32| (tour + slot as u32).is_multiple_of(period);
    if (tour / 8).is_multiple_of(2) {
        let vote = if (tour / 16).is_multiple_of(2) {
            Vote::Rematch
        } else {
            Vote::Leave
        };
        return vote.input();
    }
    let button = |period| Button {
        pressed: on(period),
        held: on(period) || on(5),
    };
    StepInput {
        direction: Direction {
            horizontal: if on(2) {
                Horizontal::Left
            } else {
                Horizontal::Right
            },
            vertical: if on(3) { Vertical::Up } else { Vertical::Down },
        },
        jump: button(2),
        action: button(2),
        defense: button(3),
        parry: button(2),
    }
}

/// Une image d'un hôte. Une fois le match fini, le joueur martèle ses touches.
pub fn frame(host: &mut Host, slot: usize, tour: u32) {
    let input = if end_of(host).is_some() {
        mash(tour, slot)
    } else {
        to_the_end(host, slot)
    };
    host.update(STEP, || input).unwrap();
}

struct Group {
    relay: Relay,
    hosts: Vec<Option<Host>>,
}

impl Group {
    fn launch(players: usize, sabre: bool) -> Self {
        let setup = if sabre {
            Start::sabre().game
        } else {
            Start::last_stand(players).game
        };
        Self::launch_on(players, setup)
    }

    fn launch_on(players: usize, setup: GameSetup) -> Self {
        let mut last = String::new();
        // Un port sondé peut être repris par un autre test avant d'être lié.
        for _ in 0..5 {
            let relay = Relay::new(players);
            let launched: Result<Vec<_>, String> = (0..players)
                .map(|slot| {
                    let peers = relay.peers(slot);
                    let online = if let GameSetup::Sabre { arena } = setup {
                        let args = UdpArgs {
                            slot,
                            local: relay.hosts[slot],
                            peer: peers[1 - slot],
                        };
                        crate::duel::launch_udp(args, arena)?
                    } else {
                        crate::room::launch_udp(
                            &RoomUdpArgs {
                                slot,
                                local: relay.hosts[slot],
                                peers,
                            },
                            setup,
                        )?
                    };
                    let mut host = Host::default();
                    host.start_online(online)?;
                    host.keep_confirmed(true);
                    Ok(Some(host))
                })
                .collect();
            match launched {
                Ok(hosts) => return Self { relay, hosts },
                Err(error) => last = error,
            }
        }
        panic!("the group never launched: {last}");
    }

    fn host(&self, slot: usize) -> &Host {
        self.hosts[slot].as_ref().unwrap()
    }

    fn host_mut(&mut self, slot: usize) -> &mut Host {
        self.hosts[slot].as_mut().unwrap()
    }

    fn present(&self) -> Vec<usize> {
        (0..self.hosts.len())
            .filter(|&slot| self.hosts[slot].is_some())
            .collect()
    }

    fn states(&self) -> Vec<RematchState> {
        self.present()
            .into_iter()
            .map(|slot| self.host(slot).rematch_state())
            .collect()
    }

    fn turn(&mut self, real: Duration) {
        let tour = self.relay.tour;
        for (slot, host) in self.hosts.iter_mut().enumerate() {
            if let Some(host) = host {
                frame(host, slot, tour);
            }
        }
        self.relay.turn();
        std::thread::sleep(real);
    }

    /// Tourne au rythme du jeu jusqu'à `done`, au plus `seconds`.
    fn until(&mut self, seconds: u32, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        for _ in 0..seconds * 60 {
            if done(self) {
                return;
            }
            self.turn(REAL_FRAME);
        }
        panic!("{what}: never in {seconds} s, {:?}", self.states());
    }

    /// Joue jusqu'à ce que chacun puisse voter.
    fn play_the_match(&mut self) {
        for _ in 0..40_000 {
            if self.states().iter().all(|&s| s == RematchState::Vote) {
                return;
            }
            let running = self
                .present()
                .into_iter()
                .all(|slot| self.host(slot).online_status() == Some(OnlineStatus::Running));
            self.turn(Duration::from_millis(if running { 1 } else { 5 }));
        }
        panic!("the match never ended: {:?}", self.states());
    }

    fn all_accept(&mut self) {
        for slot in self.present() {
            assert!(self.host_mut(slot).accept_rematch());
        }
    }

    fn seeds(&self) -> Vec<Option<u64>> {
        self.present()
            .into_iter()
            .map(|slot| self.host(slot).online_seed())
            .collect()
    }

    /// Attend que chacun joue le match de graine `seed`, puis `steps` pas confirmés identiques.
    fn play_the_rematch(&mut self, seed: u64, steps: usize) {
        self.until(15, "the rematch starts", |group| {
            group.seeds().iter().all(|&s| s == Some(seed))
                && group.states().iter().all(|&s| s == RematchState::Off)
        });
        self.until(30, "the rematch runs", |group| {
            group
                .present()
                .into_iter()
                .all(|slot| group.host(slot).peek_confirmed().len() >= steps)
        });
        self.assert_same_steps(steps);
    }

    /// Les pas confirmés de chacun sont les mêmes, avec les mêmes sommes.
    fn assert_same_steps(&self, at_least: usize) {
        let all: Vec<_> = self
            .present()
            .into_iter()
            .map(|slot| self.host(slot).peek_confirmed())
            .collect();
        let common = all.iter().map(|steps| steps.len()).min().unwrap();
        assert!(common >= at_least, "{common} common steps");
        for steps in &all {
            for (a, b) in steps[..common].iter().zip(all[0]) {
                assert_eq!((a.step, a.checksum), (b.step, b.checksum));
            }
        }
    }

    /// L'en-tête du match enregistré, graine mise à part : ce que la revanche garde.
    fn setup(&self, slot: usize) -> (GameSetup, u8) {
        let replay = self.host(slot).recording().unwrap().replay().unwrap();
        (replay.header().game, replay.header().players)
    }

    fn replay(&self, slot: usize) -> Vec<u8> {
        let recording = self.host(slot).recording().unwrap();
        recording.replay().unwrap().to_bytes()
    }
}

/// Mène deux duels directement reliés au bout d'un Sabre, accepte la revanche des deux côtés, et
/// attend que la revanche confirme des pas (pour les autres modules de tests).
pub fn play_a_sabre_rematch(hosts: &mut [Host; 2]) {
    let run = |real: Duration, hosts: &mut [Host; 2], done: fn(&Host) -> bool| {
        for tour in 0..40_000 {
            if hosts.iter().all(done) {
                return;
            }
            for (slot, host) in hosts.iter_mut().enumerate() {
                frame(host, slot, tour);
            }
            std::thread::sleep(real);
        }
        panic!("never reached");
    };
    let fast = Duration::from_millis(1);
    run(fast, hosts, |h| h.rematch_state() == RematchState::Vote);
    for host in hosts.iter_mut() {
        assert!(host.accept_rematch());
    }
    run(REAL_FRAME, hosts, |h| {
        h.rematch_state() == RematchState::Off && h.online_confirmed_steps() > 30
    });
}

fn first_seed(sabre: bool) -> u64 {
    if sabre { DUEL_SEED } else { ROOM_SEED }
}

/// Un match, puis `rematches` revanches acceptées par tous ; les touches sont martelées à chaque fin.
fn matches_in_a_row(players: usize, sabre: bool, rematches: u32) {
    let _alone = alone();
    rematches_of(Group::launch(players, sabre), sabre, rematches);
}

fn rematches_of(mut group: Group, sabre: bool, rematches: u32) {
    let players = group.hosts.len();
    let arena = group.host(0).arena_number();
    let mut seed = first_seed(sabre);
    for number in 1..=rematches {
        group.play_the_match();
        assert!(group.seeds().iter().all(|&s| s == Some(seed)));
        // Au moins 0,5 s de martèlement : personne n'a rien choisi.
        for _ in 0..30 {
            group.turn(REAL_FRAME);
        }
        for slot in group.present() {
            let host = group.host(slot);
            assert_eq!(host.rematch_state(), RematchState::Vote);
            assert!(host.rematch_accepted().is_empty());
            assert_eq!(host.rematch_slots().len(), players - 1);
        }
        group.assert_same_steps(100);
        let setup = group.setup(0);
        let slots: Vec<_> = group
            .hosts
            .iter()
            .flatten()
            .map(|h| h.online().unwrap().local_slot())
            .collect();
        group.all_accept();
        let next = rematch_seed(seed, number);
        assert_ne!(next, seed);
        seed = next;
        group.play_the_rematch(seed, 60);
        for slot in group.present() {
            assert_eq!(group.setup(slot), setup, "same game, options and players");
            let host = group.host(slot);
            assert_eq!(host.online().unwrap().local_slot(), slots[slot]);
            assert_eq!(host.arena_number(), arena, "the arena never changes");
        }
    }
    // Le replay de la dernière revanche se rejoue à l'identique, sur la même arène.
    for slot in group.present() {
        let bytes = group.replay(slot);
        let run = sb_replay::verify_replay(&bytes, sb_replay::Limits::UNLIMITED).unwrap();
        assert_eq!(run.header.seed, seed);
        assert_eq!((run.header.game, run.header.players), group.setup(slot));
        assert!(run.steps >= 60, "{} steps", run.steps);
    }
}

// Spec 016 : l'arène du premier match est celle de toutes ses revanches, chez tous les joueurs, à 2
// comme à 3.
#[test]
fn the_rematches_stay_on_the_arena_of_the_first_match() {
    let _alone = alone();
    for (players, setup) in [
        (
            2,
            GameSetup::Sabre {
                arena: SabreArenaId::Ledges,
            },
        ),
        (
            3,
            GameSetup::LastStand {
                arena: LastStandArenaId::HangingRoof,
            },
        ),
    ] {
        let group = Group::launch_on(players, setup);
        assert_eq!(group.host(0).arena_number(), 1);
        assert_eq!(group.setup(players - 1), (setup, players as u8));
        rematches_of(group, players == 2, 2);
    }
}

// F5 écrit le match qui vient de finir pendant tout le vote, et encore pendant que la revanche
// s'ouvre ; puis la revanche, dès son premier pas.
#[test]
fn the_finished_match_can_be_saved_until_the_rematch_plays() {
    let _alone = alone();
    let mut group = Group::launch(2, true);
    group.play_the_match();
    group.until(5, "the recording is complete", |group| {
        let end = end_of(group.host(0)).unwrap();
        group.host(0).recording().unwrap().step_count() == end + KNOWN_AFTER - 1
    });
    let finished = group.replay(0);
    group.all_accept();
    let mut seen = [false; 2];
    group.until(15, "the rematch plays", |group| {
        let host = group.host(0);
        if host.rematch_state() == RematchState::Off {
            return true;
        }
        seen[usize::from(host.online_seed() != Some(DUEL_SEED))] = true;
        assert_eq!(host.recording_refusal(), None);
        assert!(group.replay(0) == finished, "still the finished match");
        false
    });
    assert_eq!(seen, [true, true], "before and after the session changed");
    let replay = group.host(0).recording().unwrap().replay().unwrap();
    assert_eq!(replay.header().seed, rematch_seed(DUEL_SEED, 1));
}

#[test]
fn three_sabre_rematches_in_a_row() {
    matches_in_a_row(2, true, 3);
}

#[test]
fn a_last_stand_rematch_starts_with_3_players() {
    matches_in_a_row(3, false, 2);
}

#[test]
fn a_last_stand_rematch_starts_with_8_players() {
    matches_in_a_row(8, false, 1);
}

/// L'état après la fin : tout sauf le compteur de pas.
fn picture(host: &Host) -> String {
    if let Some(sabre) = host.sabre() {
        assert_eq!(sabre.match_view().phase, MatchPhase::Over);
        return format!(
            "{:?} {:?}",
            sabre.match_view(),
            [0, 1].map(|s| (sabre.player_view(s).pos, sabre.player_view(s).facing))
        );
    }
    let game = host.last_stand().unwrap();
    format!(
        "{:?} {:?}",
        game.round_view(),
        (0..game.player_count())
            .map(|s| game.player_view(s).pos)
            .collect::<Vec<_>>()
    )
}

// La session avance après la fin, l'état ne change plus, et le replay s'arrête avant le vote.
#[test]
fn the_session_goes_on_after_a_frozen_end_and_the_replay_holds_no_vote() {
    let _alone = alone();
    for sabre in [true, false] {
        let mut group = Group::launch(2, sabre);
        group.play_the_match();
        let ends = [0, 1].map(|slot| end_of(group.host(slot)).unwrap());
        assert_eq!(ends[0], ends[1]);
        let end = ends[0];
        let before = [0, 1].map(|slot| picture(group.host(slot)));
        let confirmed = group.host(0).online_confirmed_steps();
        for host in group.hosts.iter_mut().flatten() {
            assert!(host.accept_rematch());
        }
        // Le dernier moment du match fini : l'accord est lu, la session est encore ouverte.
        group.until(5, "the agreement", |group| {
            (0..2).all(|slot| group.host(slot).rematch_state() == RematchState::Starting)
        });
        assert!(group.host(0).online_confirmed_steps() > confirmed);
        assert!(group.host(0).online_seed() == Some(first_seed(sabre)));
        let last = end + KNOWN_AFTER - 1;
        let replays = [0, 1].map(|slot| group.replay(slot));
        assert_eq!(replays[0], replays[1], "the same file on both machines");
        for slot in [0, 1] {
            let host = group.host(slot);
            assert_eq!(picture(host), before[slot]);
            assert!(host.online_confirmed_steps() > last);
            assert_eq!(host.recording().unwrap().step_count(), last);
        }
        let run = sb_replay::verify_replay(&replays[0], sb_replay::Limits::UNLIMITED).unwrap();
        assert_eq!((run.steps, run.header.seed), (last, first_seed(sabre)));
        group.play_the_rematch(rematch_seed(first_seed(sabre), 1), 30);
    }
}

// « Retour au menu » : l'autre lit qui est parti, celui qui part s'en va une fois lu.
#[test]
fn a_refusal_is_read_by_everyone() {
    let _alone = alone();
    let mut group = Group::launch(3, false);
    group.play_the_match();
    assert!(group.host_mut(0).accept_rematch());
    group.until(5, "J1 waits, J2 and J3 read it", |group| {
        group.host(1).rematch_accepted() == [0] && group.host(2).rematch_accepted() == [0]
    });
    assert_eq!(group.host(0).rematch_state(), RematchState::Waiting);
    assert_eq!(group.host(0).rematch_slots(), [1, 2]);
    assert!(group.host_mut(1).leave_rematch());
    assert!(!group.host_mut(1).accept_rematch(), "leaving is final");
    group.until(3, "J2 can go", |group| {
        group.host(1).rematch_state() == RematchState::Bye
    });
    group.hosts[1] = None;
    group.until(3, "the others read it", |group| {
        [0, 2].iter().all(|&slot| {
            group.host(slot).rematch_state() == RematchState::Left
                && group.host(slot).rematch_slots() == [1]
        })
    });
}

// Un joueur qui a accepté peut encore partir.
#[test]
fn a_player_who_accepted_can_still_leave() {
    let _alone = alone();
    let mut group = Group::launch(2, true);
    group.play_the_match();
    assert!(group.host_mut(0).accept_rematch());
    group.until(5, "J2 reads it", |group| {
        group.host(1).rematch_accepted() == [0]
    });
    assert!(group.host_mut(0).leave_rematch());
    group.until(5, "J2 reads the departure", |group| {
        group.host(1).rematch_state() == RematchState::Left
    });
    assert_eq!(group.host(1).rematch_slots(), [0]);
}

// Acceptation et départ au même moment : jamais l'un en revanche et l'autre parti sans le savoir.
#[test]
fn an_acceptance_and_a_departure_at_the_same_time_agree() {
    let _alone = alone();
    // Images entre l'acceptation et le départ ; `None` : juste après que J2 a lu l'accord.
    let mut read_before_leaving = [0; 2];
    for wait in [Some(0), Some(4), Some(8), Some(12), None] {
        let mut group = Group::launch(2, true);
        group.play_the_match();
        group.all_accept();
        match wait {
            Some(frames) => {
                for _ in 0..frames {
                    group.turn(REAL_FRAME);
                }
            }
            None => group.until(5, "J2 reads the agreement", |group| {
                group.host(1).rematch_state() == RematchState::Starting
            }),
        }
        // Tant que l'accord n'est pas lu chez lui, son départ compte chez tous.
        let before_the_agreement = group.host(1).rematch_state() == RematchState::Waiting;
        read_before_leaving[usize::from(!before_the_agreement)] += 1;
        assert!(group.host_mut(1).leave_rematch());
        if before_the_agreement {
            group.until(5, "J1 reads the departure", |group| {
                group.host(0).rematch_state() == RematchState::Left
            });
            assert_eq!(
                group.host(0).online_seed(),
                Some(DUEL_SEED),
                "wait {wait:?}"
            );
        } else {
            // Trop tard : il part tout de suite, J1 l'attend au match suivant puis le lit.
            assert_eq!(group.host(1).rematch_state(), RematchState::Bye);
            group.hosts[1] = None;
            group.until(16, "J1 stops waiting", |group| {
                group.host(0).rematch_state() == RematchState::Left
            });
        }
        assert_eq!(group.host(0).rematch_slots(), [1], "wait {wait:?}");
    }
    let [before, after] = read_before_leaving;
    assert!(
        before > 0 && after > 0,
        "{before} before the agreement, {after} after"
    );
}

/// Quand le jeu d'un joueur se fige.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Freeze {
    BeforeVoting,
    /// Il a accepté, son vote n'est pas encore parti.
    Accepted,
    /// Il a lu l'accord de tous, pas encore la décision.
    Agreed,
    /// Il connaît la décision, sa session est encore ouverte : ce qu'il a envoyé suffit aux autres
    /// pour décider aussi.
    Decided,
}

// Un jeu figé 6 s, puis de retour : les autres l'ont tenu pour parti, il doit lire qu'ils partent.
// S'il avait lu l'accord, soit tous jouent vraiment la revanche, soit personne ; s'il connaissait la
// décision, tous la jouent.
#[test]
fn a_player_back_from_a_freeze_agrees_with_the_others() {
    let _alone = alone();
    for (players, moment) in [
        (2, Freeze::BeforeVoting),
        (2, Freeze::Accepted),
        (2, Freeze::Agreed),
        (3, Freeze::Accepted),
        (3, Freeze::Agreed),
        (2, Freeze::Decided),
        (3, Freeze::Decided),
    ] {
        let what = format!("{players} players, {moment:?}");
        let sabre = players == 2;
        let last = players - 1;
        let next = rematch_seed(first_seed(sabre), 1);
        let mut group = Group::launch(players, sabre);
        group.play_the_match();
        for slot in 0..players {
            if slot != last || moment != Freeze::BeforeVoting {
                assert!(group.host_mut(slot).accept_rematch());
            }
        }
        let agreed = matches!(moment, Freeze::Agreed | Freeze::Decided);
        if agreed {
            group.until(5, "the agreement", |group| {
                group.host(last).rematch_state() == RematchState::Starting
            });
        }
        if moment == Freeze::Decided {
            group.until(5, "the decision", |group| decision(group, last).is_some());
            assert_eq!(group.host(last).online_seed(), Some(first_seed(sabre)));
        }
        let frozen = group.hosts[last].take();
        let start = std::time::Instant::now();
        group.until(15, &what, |group| {
            let gone = group.states().iter().all(|&s| s == RematchState::Left);
            start.elapsed() >= Duration::from_secs(6) && (gone || agreed)
        });
        if !agreed {
            for slot in 0..last {
                assert_eq!(group.host(slot).rematch_slots(), [last], "{what}");
            }
        }
        group.hosts[last] = frozen;
        group.until(30, &what, |group| {
            let states = group.states();
            let nobody = states.iter().all(|&s| s == RematchState::Left);
            let everybody = states.iter().all(|&s| s == RematchState::Off)
                && group.seeds().iter().all(|&s| s == Some(next));
            nobody || (everybody && agreed)
        });
        // `Off` est aussi l'état d'une session en erreur : seuls des pas joués prouvent la revanche.
        let played = group.states().iter().all(|&s| s == RematchState::Off);
        assert!(played || moment != Freeze::Decided, "{what}: nobody plays");
        if played {
            group.play_the_rematch(next, 60);
        }
        if !agreed {
            let left = group.host(last).rematch_slots();
            assert!(
                !left.is_empty() && !left.contains(&last),
                "{what}: {left:?}"
            );
            assert_eq!(group.host(last).online_seed(), Some(first_seed(sabre)));
        }
    }
}

// Panique pendant l'ouverture de la revanche : l'erreur, plus aucun écran de résultat, et cet hôte
// refuse tout (revanche, départ, changement d'arène). Les menus : `menu_panic_test.gd`.
#[test]
fn a_panic_while_the_rematch_opens_ends_everything() {
    let _alone = alone();
    let mut group = Group::launch(2, true);
    group.play_the_match();
    group.all_accept();
    group.until(12, "J1 opens the rematch", |group| {
        group.host(0).online_seed() != Some(DUEL_SEED)
    });
    let host = group.host_mut(0);
    assert_eq!(host.rematch_state(), RematchState::Starting);
    assert!(matches!(
        host.provoke_online_panic(),
        Err(StepError::Panicked(_))
    ));
    assert!(host.failure().is_some());
    // Pas l'exception de la synchronisation : un match a déjà été joué.
    assert!(host.online_refused() && host.panicked() && !host.start(Start::sabre()));
    assert_eq!(host.rematch_state(), RematchState::Off);
    assert!(!host.accept_rematch() && !host.leave_rematch());
    assert!(host.online_refusal().is_some() && host.switch_arena().is_err());
    // L'autre l'attend, puis lit qu'il est parti.
    group.hosts[0] = None;
    group.until(20, "J2 stops waiting", |group| {
        group.host(1).rematch_state() == RematchState::Left
    });
    assert_eq!(group.host(1).rematch_slots(), [0]);
}

// Critère 32 : en cours de partie, une panique arrête tout ; pendant la synchronisation d'une partie
// lancée par le menu, c'est un refus. L'autre hôte ne voit qu'un départ.
#[test]
fn a_panic_is_told_from_a_refusal_and_a_departure() {
    let _alone = alone();
    let mut group = Group::launch(2, true);
    let _ = group.host_mut(0).provoke_online_panic();
    assert!(group.host(0).online_refused() && !group.host(0).panicked());
    assert!(!group.host(1).panicked());

    let mut group = Group::launch(2, true);
    group.until(15, "the match runs", |group| {
        (0..2).all(|slot| group.host(slot).online_confirmed_steps() > 10)
    });
    assert!(!group.host(0).panicked());
    let _ = group.host_mut(0).provoke_online_panic();
    let host = group.host_mut(0);
    assert!(host.panicked() && !host.online_refused());
    assert!(!host.start(Start::sabre()), "nothing starts again");
    group.hosts[0] = None;
    // Le délai de déconnexion passe d'un coup (horloge manuelle).
    let clock = sb_net::SessionClock::manual();
    let online = group.host_mut(1).online.as_mut().unwrap();
    online.session_mut().unwrap().set_clock(clock.clone());
    for _ in 0..60 {
        group.turn(Duration::from_millis(1));
    }
    clock.advance(sb_net::SessionSettings::default().disconnect_timeout + Duration::from_secs(1));
    group.turn(Duration::from_millis(1));
    assert_eq!(
        group.host(1).online_status(),
        Some(OnlineStatus::Disconnected { slot: 0 })
    );
    assert!(!group.host(1).panicked());
    assert!(group.host_mut(1).start(Start::sabre()));
}

// Coupure pendant le vote (jeu fermé, câble débranché) : l'absent est nommé après 5 s environ.
#[test]
fn a_cut_during_the_vote_ends_it() {
    let _alone = alone();
    let mut group = Group::launch(3, false);
    group.play_the_match();
    for slot in [0, 1] {
        assert!(group.host_mut(slot).accept_rematch());
    }
    group.hosts[2] = None;
    let start = std::time::Instant::now();
    group.until(12, "the others give up", |group| {
        group.states().iter().all(|&s| s == RematchState::Left)
    });
    assert!(start.elapsed() > Duration::from_secs(4), "not on a hiccup");
    for slot in [0, 1] {
        assert_eq!(group.host(slot).rematch_slots(), [2]);
    }
}

// Coupure juste après la poignée de main de la revanche, sans aucun pas confirmé : `JOIN_LIMIT` ne
// compte plus chez qui l'a finie, et c'est le silence des autres qui l'arrête.
#[test]
fn a_cut_right_after_the_handshake_of_the_rematch_ends_it() {
    let _alone = alone();
    for (players, sabre) in [(2, true), (3, false)] {
        let next = rematch_seed(first_seed(sabre), 1);
        let mut group = Group::launch(players, sabre);
        group.play_the_match();
        group.all_accept();
        let runs = |group: &Group, slot: usize| {
            let host = group.host(slot);
            host.online_seed() == Some(next) && host.online_status() == Some(OnlineStatus::Running)
        };
        group.until(15, "a first handshake is over", |group| {
            (0..players).any(|slot| runs(group, slot))
        });
        let first = (0..players).find(|&slot| runs(&group, slot)).unwrap();
        group.relay.cut = vec![vec![true; players]; players];
        group.relay.queue.clear();
        assert_eq!(group.host(first).rematch_state(), RematchState::Starting);
        let start = group.relay.tour;
        let mut stopped = None;
        let mut silent = 0;
        group.until(20, "everybody stops waiting", |group| {
            for slot in 0..players {
                let host = group.host(slot);
                if host.online_seed() == Some(next) {
                    // Le match n'a pas commencé : ni forfait, ni fin de partie à annoncer.
                    let read = host.online_hud().unwrap().banner.text;
                    assert!(
                        !read.contains("orfait") && !read.contains("Fin de la partie"),
                        "{read}"
                    );
                    silent += u32::from(read.contains(". La revanche attend."));
                    assert_eq!(
                        group.host(slot).online_confirmed_steps(),
                        0,
                        "J{}",
                        slot + 1
                    );
                }
            }
            if group.host(first).rematch_state() == RematchState::Left {
                stopped.get_or_insert(group.relay.tour - start);
            }
            group.states().iter().all(|&s| s == RematchState::Left)
        });
        assert!(silent > 60, "read for {silent} frames");
        // Le silence, pas l'échéance de la poignée de main (`JOIN_LIMIT`, 600 images).
        let stopped = stopped.unwrap();
        assert!(stopped < 540, "{players} players: {stopped} frames");
        for slot in 0..players {
            let left = group.host(slot).rematch_slots();
            assert!(
                !left.is_empty() && !left.contains(&slot),
                "J{}: {left:?}",
                slot + 1
            );
        }
    }
}

// Un trou de réseau d'une seconde pendant le vote ne coûte pas la revanche.
#[test]
fn a_one_second_hole_during_the_vote_is_survived() {
    let _alone = alone();
    let mut group = Group::launch(2, true);
    group.play_the_match();
    group.all_accept();
    group.relay.cut = vec![vec![true; 2]; 2];
    for _ in 0..60 {
        group.turn(REAL_FRAME);
    }
    group.relay.cut = vec![vec![false; 2]; 2];
    group.play_the_rematch(rematch_seed(DUEL_SEED, 1), 60);
}

/// Pas de la décision chez `slot`, s'il la connaît.
fn decision(group: &Group, slot: usize) -> Option<u32> {
    let ballot = group.host(slot).online()?.ballot()?;
    match ballot.verdict()? {
        Verdict::Rematch { step } => Some(step),
        Verdict::Left { .. } => None,
    }
}

// Le cas délicat : J1 a tout lu et ferme sa session, ses derniers paquets se perdent. J2 connaît la
// décision mais n'aura jamais les pas suivants : il change de match après un court silence.
#[test]
fn the_last_packets_lost_do_not_split_the_group() {
    let _alone = alone();
    // Rien ne passe de J1 à J2 dès que J2 a confirmé ce nombre de pas après la décision, pas même
    // ce qui est en route. À 0, aucun des deux n'a les derniers pas ; ensuite, J1 seul les a.
    let mut left_behind = 0;
    for after in [0, 4, 8] {
        let mut group = Group::launch(2, true);
        group.play_the_match();
        group.all_accept();
        let mut switched_alone = false;
        group.until(12, "both are in the next match", |group| {
            let confirmed = group.host(1).online_confirmed_steps();
            if decision(group, 1).is_some_and(|step| confirmed >= step + after) {
                group.relay.cut[0][1] = true;
                group
                    .relay
                    .queue
                    .retain(|&(_, from, to, _)| (from, to) != (0, 1));
            }
            let next = [0, 1].map(|slot| group.host(slot).online_seed() != Some(DUEL_SEED));
            switched_alone |= next == [true, false];
            if next == [true, true] {
                group.relay.cut[0][1] = false;
            }
            next == [true, true]
        });
        left_behind += u32::from(switched_alone);
        group.play_the_rematch(rematch_seed(DUEL_SEED, 1), 60);
    }
    assert!(left_behind > 0, "J1 never closed its session before J2");
}

// Les paquets de l'ancien match, rejoués à la nouvelle session, ne la gênent pas.
#[test]
fn old_packets_do_not_disturb_the_rematch() {
    let _alone = alone();
    let mut group = Group::launch(2, true);
    group.play_the_match();
    group.all_accept();
    let mut old: Vec<(usize, usize, Vec<u8>)> = Vec::new();
    group.until(12, "both are in the next match", |group| {
        let seeds = group.seeds();
        if seeds.iter().all(|&s| s == Some(DUEL_SEED)) {
            old.extend(
                group
                    .relay
                    .queue
                    .iter()
                    .map(|(_, a, b, bytes)| (*a, *b, bytes.clone())),
            );
        }
        seeds.iter().all(|&s| s != Some(DUEL_SEED))
    });
    assert!(old.len() > 50, "{} old packets", old.len());
    let tour = group.relay.tour;
    for (index, (from, to, bytes)) in old.into_iter().enumerate() {
        // Étalés sur la poignée de main et le début du match.
        let due = tour + 1 + (index % 90) as u32;
        group.relay.queue.push((due, from, to, bytes));
    }
    group.play_the_rematch(rematch_seed(DUEL_SEED, 1), 120);
}

// La revanche ne peut pas s'ouvrir chez J1 (port pris) : il le dit, sans panique, et J2 aussi.
#[test]
fn a_rematch_that_cannot_open_says_so() {
    let _alone = alone();
    let mut group = Group::launch(2, true);
    group.play_the_match();
    let online = group.host_mut(0).online.as_mut().unwrap();
    let mut relaunch = online.take_relaunch().unwrap();
    relaunch.launch = Box::new(|_| Err("port pris".to_owned()));
    let online = group.host_mut(0).online.take().unwrap();
    group.host_mut(0).online = Some(online.with_relaunch(relaunch));
    group.all_accept();
    let shown = picture(group.host(0));
    group.until(20, "both stop", |group| {
        group.states().iter().all(|&s| s == RematchState::Left)
    });
    assert!(group.host(0).rematch_slots().is_empty());
    // Le match fini et son résultat restent à l'écran, et F5 l'écrit encore.
    assert!(!group.host(0).is_online());
    assert_eq!(picture(group.host(0)), shown);
    assert_eq!(crate::local_player::slot_at_end(group.host(0)), Some(0));
    let end = end_of(group.host(0)).unwrap();
    assert!(group.host(0).recording().unwrap().step_count() >= end);
    assert_eq!(group.host(1).rematch_slots(), [0]);
    let finished = group.host_mut(0).take_finished_match().unwrap();
    assert!(finished.report.contains("state running"));
    assert!(group.host_mut(0).take_finished_match().is_none());
}

/// Mène le match jusqu'à ce que `slot` en voie la fin sans qu'elle soit confirmée chez lui.
fn play_to_a_predicted_end(group: &mut Group, slot: usize) -> u32 {
    for _ in 0..40_000 {
        let host = group.host(slot);
        if let Some(end) = end_of(host) {
            assert!(host.online_confirmed_steps() < end, "already confirmed");
            return end;
        }
        group.turn(Duration::from_millis(1));
    }
    panic!("the match never ended");
}

// Une fin seulement prédite n'ouvre aucun vote, chez aucun joueur. Si l'adversaire part à ce moment,
// personne ne lit « victoire par forfait », ni le perdant ni le gagnant.
#[test]
fn a_predicted_end_opens_no_vote_and_announces_no_forfeit() {
    let _alone = alone();
    for slot in [0, 1] {
        let mut group = Group::launch(2, true);
        // Assez de retard pour que la fin soit vue plusieurs pas avant d'être confirmée.
        group.relay.delay = (7, 0);
        group.relay.loss_percent = 0;
        let end = play_to_a_predicted_end(&mut group, slot);
        assert_eq!(group.host(slot).rematch_state(), RematchState::Off);
        group.hosts[1 - slot] = None;
        group.relay.cut = vec![vec![true; 2]; 2];
        group.relay.queue.clear();
        // Le délai de déconnexion est d'une minute : une horloge à la main le fait passer.
        let clock = sb_net::SessionClock::manual();
        let online = group.host_mut(slot).online.as_mut().unwrap();
        online.session_mut().unwrap().set_clock(clock.clone());
        let mut read = Vec::new();
        for _ in 0..90 {
            group.turn(Duration::from_millis(1));
            clock.advance(Duration::from_secs(1));
            let host = group.host_mut(slot);
            assert!(host.online_confirmed_steps() < end, "never confirmed");
            assert_eq!(host.rematch_state(), RematchState::Off);
            assert!(!host.accept_rematch());
            let text = host.online_hud().unwrap().banner.text;
            if read.last() != Some(&text) {
                read.push(text);
            }
        }
        let who = 2 - slot;
        assert_eq!(
            read.iter().filter(|t| !t.is_empty()).collect::<Vec<_>>(),
            [
                &format!("J{who} ne répond plus. Le résultat n'est pas encore confirmé."),
                &format!("J{who} est parti avant la confirmation du résultat."),
            ]
        );
    }
}

// Une panique dans l'ouverture elle-même : gardée comme un pas, elle arrête la partie et pas Godot.
// Rien ne repart chez J1 ; J2 lit qu'il est parti.
#[test]
fn a_panic_while_launching_the_rematch_is_caught() {
    let _alone = alone();
    let mut group = Group::launch(2, true);
    group.play_the_match();
    let mut online = group.host_mut(0).online.take().unwrap();
    let mut relaunch = online.take_relaunch().unwrap();
    relaunch.launch = Box::new(|_| panic!("boom"));
    group.host_mut(0).online = Some(online.with_relaunch(relaunch));
    group.all_accept();
    let mut stopped = None;
    for _ in 0..12 * 60 {
        let tour = group.relay.tour;
        frame(group.host_mut(1), 1, tour);
        stopped = group.host_mut(0).update(STEP, StepInput::default).err();
        if stopped.is_some() {
            break;
        }
        group.relay.turn();
        std::thread::sleep(REAL_FRAME);
    }
    assert_eq!(stopped, Some(StepError::Panicked("boom".to_owned())));
    let host = group.host_mut(0);
    assert_eq!(host.failure(), Some("boom"));
    assert!(host.panicked() && !host.online_refused() && !host.start(Start::sabre()));
    assert_eq!(host.rematch_state(), RematchState::Off);
    assert!(!host.accept_rematch() && !host.leave_rematch());
    assert!(host.online_refusal().is_some() && host.switch_arena().is_err());
    assert_eq!(
        host.update(STEP, StepInput::default),
        Err(StepError::Stopped)
    );
    assert!(host.recording().is_some(), "F5 still writes the match");
    group.hosts[0] = None;
    group.until(20, "J2 stops waiting", |group| {
        group.host(1).rematch_state() == RematchState::Left
    });
    assert_eq!(group.host(1).rematch_slots(), [0]);
}

/// Ouvre la revanche de tous, jusqu'à ce que `moment` soit vrai.
fn open_the_rematch(group: &mut Group, what: &str, moment: impl Fn(&Group) -> bool) {
    group.play_the_match();
    group.all_accept();
    group.until(15, what, |group| moment(group));
}

/// Temps que chacun met à renoncer, avec les délais d'ouverture seulement : 10 s de poignée de main,
/// ou 5 s de silence, plus le temps qu'il a fallu aux autres.
fn everybody_gives_up(group: &mut Group, seconds: u32, what: &str) {
    group.until(seconds, what, |group| {
        group.states().iter().all(|&s| s == RematchState::Left)
    });
}

// J1 joue déjà (un pas confirmé, écran de résultat fermé) quand ses paquets se perdent : J2, qui n'a
// rien reçu, renonce. J1 renonce avec le même délai, au lieu d'attendre le forfait une minute.
#[test]
fn a_player_already_in_the_rematch_does_not_wait_for_the_forfeit() {
    let _alone = alone();
    let next = rematch_seed(DUEL_SEED, 1);
    let mut group = Group::launch(2, true);
    open_the_rematch(&mut group, "J1 is in the rematch", |group| {
        (0..2).all(|slot| {
            let host = group.host(slot);
            host.online_seed() == Some(next) && host.online_status() == Some(OnlineStatus::Running)
        })
    });
    group.relay.cut[0][1] = true;
    group
        .relay
        .queue
        .retain(|&(_, from, to, _)| (from, to) != (0, 1));
    let mut playing = false;
    group.until(8, "J2 gives up", |group| {
        let j1 = group.host(0);
        // Le premier pas confirmé ferme l'écran de résultat, sans attendre les suivants.
        assert_eq!(
            j1.rematch_state() == RematchState::Off,
            j1.online_confirmed_steps() > 0
        );
        playing |= j1.online_confirmed_steps() > 0;
        group.host(1).rematch_state() == RematchState::Left
    });
    assert!(playing, "J1 confirmed at least one step");
    group.relay.cut[0][1] = false;
    everybody_gives_up(&mut group, 8, "J1 gives up too");
    // Son écran de résultat était fermé : le bandeau le dit, jusqu'à ce qu'il se rouvre.
    let banner = |host: &Host| host.online_hud().unwrap().banner.text;
    let read = banner(group.host(0));
    assert!(
        read.contains("revanche") && !read.contains("orfait"),
        "{read}"
    );
    group.host_mut(0).set_menu_open(true);
    assert_eq!(banner(group.host(0)), "");
    // J2 parlait encore quand le jeu s'est bloqué chez J1 : il n'est nommé que si plus rien n'arrive.
    let left = group.host(0).rematch_slots();
    assert!(left.is_empty() || left == [1], "{left:?}");
    assert_eq!(group.host(1).rematch_slots(), [0]);
}

// À 3, le jeu de J3 se ferme pendant l'ouverture, à trois moments : J1 et J2 renoncent avec les
// délais d'ouverture, et ne nomment jamais l'autre, qui est là.
#[test]
fn a_crash_while_the_rematch_opens_names_nobody_else() {
    let _alone = alone();
    let next = rematch_seed(ROOM_SEED, 1);
    type Moment = fn(&Host) -> bool;
    let moments: [(&str, Moment); 3] = [
        ("the session is open", |_| true),
        ("the handshake is over", |host| {
            host.online_status() == Some(OnlineStatus::Running)
        }),
        ("a step is confirmed", |host| {
            host.online_confirmed_steps() > 0
        }),
    ];
    let mut named = 0;
    for (what, moment) in moments {
        let mut group = Group::launch(3, false);
        open_the_rematch(&mut group, what, |group| {
            (0..3).any(|slot| {
                let host = group.host(slot);
                host.online_seed() == Some(next) && moment(host)
            })
        });
        group.hosts[2] = None;
        let mut read = 0;
        group.until(18, what, |group| {
            for slot in [0, 1] {
                let host = group.host(slot);
                if host.online_seed() != Some(next) {
                    continue;
                }
                let text = host.online_hud().unwrap().banner.text;
                if text.contains("répond") || text.contains("parti") {
                    read += 1;
                    let other = format!("J{}", 2 - slot);
                    assert!(!text.contains(&other), "{what}, J{}: {text}", slot + 1);
                }
            }
            group.states().iter().all(|&s| s == RematchState::Left)
        });
        assert!(read > 0, "{what}: the banner was read");
        for slot in [0, 1] {
            let left = group.host(slot).rematch_slots();
            assert!(
                left.is_empty() || left == [2],
                "{what}, J{}: {left:?}",
                slot + 1
            );
            named += left.len();
        }
    }
    assert!(named >= 4, "J3 is named most of the time ({named} of 6)");
}

// À 8 : J3 choisit de partir, et le jeu de J5 se ferme au même moment ou un peu après. Les six autres
// lisent une fin, et personne de présent n'est nommé.
#[test]
fn a_departure_then_a_crash_at_8_end_the_vote_for_everyone() {
    let _alone = alone();
    for wait in [0, 12] {
        let mut group = Group::launch(8, false);
        group.play_the_match();
        for slot in [0, 1, 3, 4, 5] {
            assert!(group.host_mut(slot).accept_rematch());
        }
        assert!(group.host_mut(2).leave_rematch());
        for _ in 0..wait {
            group.turn(REAL_FRAME);
        }
        group.hosts[4] = None;
        group.until(5, "J3 goes", |group| {
            group.host(2).rematch_state() == RematchState::Bye
        });
        group.hosts[2] = None;
        everybody_gives_up(&mut group, 10, "the others");
        for slot in group.present() {
            let left = group.host(slot).rematch_slots();
            assert!(
                !left.is_empty() && left.iter().all(|gone| [2, 4].contains(gone)),
                "wait {wait}, J{}: {left:?}",
                slot + 1
            );
        }
    }
}

// Un mauvais réseau : 150 à 300 ms d'aller-retour, un paquet sur sept perdu, un sur dix en double, tous
// dans le désordre. Deux revanches de suite, à 2 et à 3.
#[test]
fn rematches_survive_a_bad_network() {
    let _alone = alone();
    for (players, sabre) in [(2, true), (3, false)] {
        let mut group = Group::launch(players, sabre);
        group.relay.delay = (4, 5);
        group.relay.loss_percent = 15;
        group.relay.double_percent = 10;
        rematches_of(group, sabre, 2);
    }
}

// Au bac à sable en ligne, qui ne finit jamais, et pendant la relecture d'un match fini, rien n'est
// proposé.
#[test]
fn neither_the_sandbox_nor_a_playback_opens_a_vote() {
    let _alone = alone();
    let mut group = Group::launch_on(
        2,
        GameSetup::Sandbox {
            arena: ArenaId::TestArena,
        },
    );
    group.until(20, "the sandbox runs", |group| {
        assert!(group.states().iter().all(|&s| s == RematchState::Off));
        (0..2).all(|slot| group.host(slot).online_confirmed_steps() > 240)
    });
    for host in group.hosts.iter_mut().flatten() {
        assert!(host.online().unwrap().ballot().is_none());
        assert!(!host.accept_rematch() && !host.leave_rematch());
    }

    let mut group = Group::launch(2, true);
    group.play_the_match();
    let dir = std::env::temp_dir().join(format!("sb_godot-rematch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    crate::recording::save(group.host(0).recording().unwrap(), &dir, 1000).unwrap();
    let mut host = Host::default();
    assert!(host.start(Start::sabre()));
    host.begin_playback(&dir).unwrap();
    let mut end_shown = false;
    for _ in 0..40_000 {
        if !host.is_replaying() {
            break;
        }
        end_shown |= end_of(&host).is_some();
        assert_eq!(host.rematch_state(), RematchState::Off);
        assert!(!host.accept_rematch() && !host.leave_rematch());
        host.update(STEP, StepInput::default).unwrap();
    }
    assert!(end_shown && !host.is_replaying(), "played to its end");
    let _ = std::fs::remove_dir_all(&dir);
}

// Hors ligne, au bac à sable en ligne ou pendant le match, rien n'est proposé.
#[test]
fn nothing_is_proposed_before_the_end() {
    let _alone = alone();
    let mut local = Host::default();
    assert!(local.start(Start::sabre()));
    assert!(!local.accept_rematch() && !local.leave_rematch());
    let mut group = Group::launch(2, true);
    for _ in 0..120 {
        group.turn(Duration::from_millis(5));
    }
    assert!(group.states().iter().all(|&s| s == RematchState::Off));
    assert!(!group.host_mut(0).accept_rematch() && !group.host_mut(0).leave_rematch());
    const { assert!(SETTLE_AFTER > KNOWN_AFTER) };
}
