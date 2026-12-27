//! Relancer après un refus d'arène (spec 016, critère 18), au-delà de ce que couvrent
//! `duel_steam.rs` (à 2) et `room.rs` (à 3) :
//!
//! - à 4 et à 8 joueurs, avec les cartes de la partie refusée qui attendent chez les autres ;
//! - une vieille carte encore en route au moment du lancement, qui arrive **après** : `discard_waiting`
//!   ne jette que ce qui est déjà lisible. Ces tests figent ce qui se passe aujourd'hui : un refus à
//!   tort, puis une relance qui marche ; jamais une partie avec deux arènes.
//!
//! Le relais est `FakeRelay`, sur la boucle locale : le vrai Steam n'est pas prouvé ici.

use sb_net::DuelSession;
use sb_net::transport::steam::SteamPairing;
use sb_sim::SabreArenaId;

use super::*;
use crate::duel_steam::fake_relay::FakeRelay;
use crate::duel_steam::{self, SteamRequest, SteamSide};

const FLAT: i64 = 0;
const NEW_ARENA: i64 = 1;

/// La machine `me` d'un `FakeRelay`, pour un groupe comme pour un duel.
struct Machine<'a> {
    relay: &'a FakeRelay,
    me: usize,
}

impl RoomSide for Machine<'_> {
    fn local_id(&self) -> PeerId {
        self.relay.id(self.me)
    }

    fn session(
        &self,
        game: Game,
        pairing: &RoomPairing,
        card: MatchCard,
    ) -> Result<Session<Game>, String> {
        let socket = self.relay.open(self.me);
        card_session(game, pairing.local_slot, &pairing.peers, socket, card)
    }
}

impl SteamSide for Machine<'_> {
    fn local_id(&self) -> PeerId {
        self.relay.id(self.me)
    }

    fn session(
        &self,
        game: Game,
        pairing: &SteamPairing,
        card: MatchCard,
    ) -> Result<DuelSession<Game>, String> {
        let socket = self.relay.open(self.me);
        crate::duel::card_session(game, pairing.local_slot, pairing.peer, socket, card)
    }
}

/// Identifiants de forme Steam, inventés pour le test, triés : la machine `i` est à l'emplacement `i`.
fn ids(players: usize) -> Vec<PeerId> {
    (1..=players as u64)
        .map(|n| PeerId(0x0110_0001_0000_0000 + n))
        .collect()
}

/// Des machines reliées par un faux relais, et leurs jeux.
struct Table {
    relay: FakeRelay,
    ids: Vec<PeerId>,
    hosts: Vec<Host>,
    /// Le Sabre à 2, sinon Last Stand.
    duel: bool,
}

impl Table {
    fn new(players: usize, duel: bool) -> Self {
        let ids = ids(players);
        Table {
            relay: FakeRelay::new(&ids),
            hosts: ids.iter().map(|_| Host::default()).collect(),
            ids,
            duel,
        }
    }

    fn everyone(&self) -> Vec<usize> {
        (0..self.ids.len()).collect()
    }

    /// Lance le jeu de la machine `me` sur l'arène de numéro `arena`, avec un hôte neuf, comme le
    /// jeu relancé.
    fn launch(&mut self, me: usize, arena: i64) {
        self.hosts[me] = Host::default();
        let machine = Machine {
            relay: &self.relay,
            me,
        };
        let host = &mut self.hosts[me];
        let started = if self.duel {
            let arena = SabreArenaId::from_u8(u8::try_from(arena).unwrap()).unwrap();
            let request = SteamRequest::Duel(self.ids[1 - me]);
            duel_steam::start_with(host, request, arena, || Ok(machine))
        } else {
            let ids: Vec<String> = self.ids.iter().map(|id| id.0.to_string()).collect();
            let texts = [ids.join(",").as_str(), "", ""].map(str::to_owned);
            let texts = texts.each_ref().map(String::as_str);
            read_and_start(host, texts, arena, || Ok(machine))
        };
        assert_eq!(started.unwrap().arena.map(i64::from), Some(arena));
    }

    fn run(&mut self, who: &[usize], done: impl Fn(&FakeRelay, &[Host]) -> bool) {
        let relay = &self.relay;
        relay.run(&mut self.hosts, who, |hosts| done(relay, hosts));
    }

    /// Une partie que `wrong`, seul sur l'arène plate, fait refuser partout. Les autres ne lisent
    /// plus rien après leur refus : ce que `wrong` envoie encore les attend.
    fn refused_everywhere(&mut self, wrong: usize) {
        for me in self.everyone() {
            self.launch(me, if me == wrong { FLAT } else { NEW_ARENA });
        }
        let others: Vec<usize> = self
            .everyone()
            .into_iter()
            .filter(|&m| m != wrong)
            .collect();
        self.run(&[wrong], |relay, _| {
            others.iter().all(|&me| relay.waiting(me) > 0)
        });
        self.run(&others, |_, hosts| {
            others.iter().all(|&me| hosts[me].online_refused())
        });
        self.run(&[wrong], |_, hosts| hosts[wrong].online_refused());
        for host in &self.hosts {
            assert_eq!(sb_sim::MiniGame::step(host.game().unwrap()), 0);
        }
        for &me in &others {
            assert!(self.relay.waiting(me) > 0, "the cards of the refused game");
        }
    }

    /// Tout le monde relance sur la même arène, dans l'ordre `order` : chacun attend, avant de
    /// lancer, d'avoir reçu quelque chose de ceux d'avant.
    fn launch_all(&mut self, order: &[usize]) {
        for (rank, &me) in order.iter().enumerate() {
            self.launch(me, NEW_ARENA);
            if let Some(&next) = order.get(rank + 1) {
                let before = self.relay.waiting(next);
                self.run(&order[..=rank], |relay, _| relay.waiting(next) > before + 1);
            }
        }
    }

    /// Fait tourner tout le monde jusqu'à ce que chacun joue ou soit refusé.
    fn settle(&mut self) {
        self.run(&self.everyone(), |_, hosts| {
            hosts
                .iter()
                .all(|h| h.failure().is_some() || h.online_confirmed_steps() > 60)
        });
    }

    fn assert_playing_together(&self, context: &str) {
        for (me, host) in self.hosts.iter().enumerate() {
            assert_eq!(host.failure(), None, "{context}: J{}", me + 1);
            assert_eq!(i64::from(host.arena_number()), NEW_ARENA, "{context}");
            assert!(host.online_confirmed_steps() > 60, "{context}");
        }
    }
}

// Comme `a_room_starts_again_after_a_refusal` (à 3), à 4 et à 8, celui qui s'était trompé au bord ou
// au milieu de la liste.
#[test]
fn a_big_room_starts_again_after_a_refusal() {
    for (players, wrong) in [(4, 0), (4, 2), (8, 5)] {
        for backwards in [false, true] {
            let mut table = Table::new(players, false);
            table.refused_everywhere(wrong);
            for me in table.everyone() {
                if me != wrong {
                    // Plus que ce qu'un seul appel lit.
                    table.relay.repeat_last(me, 200);
                }
            }
            let mut order = table.everyone();
            if backwards {
                order.reverse();
            }
            table.launch_all(&order);
            table.settle();
            let context = format!("{players} players, J{} was wrong, {order:?}", wrong + 1);
            table.assert_playing_together(&context);
        }
    }
}

/// Une partie refusée à cause de `wrong`, puis tout le monde relance sur la même arène ; les cartes
/// de la partie refusée n'arrivent chez `late` qu'une fois son jeu lancé. `text` : le refus à tort.
fn a_late_card(players: usize, duel: bool, wrong: usize, late: usize, text: &str) {
    let context = format!("{players} players, duel {duel}, late at J{}", late + 1);
    let mut table = Table::new(players, duel);
    table.refused_everywhere(wrong);
    assert!(
        table.relay.hold_back(late, wrong) > 0,
        "{context}: an old card"
    );
    // Les autres vieilles cartes attendent déjà : jetées au lancement.
    for me in table.everyone() {
        table.launch(me, NEW_ARENA);
    }
    table.relay.arrive(late);

    // Aujourd'hui : `late` refuse à tort, avant le premier pas, et dit l'arène de la partie d'avant.
    table.run(&[late], |_, hosts| !hosts[late].online_active());
    assert_eq!(table.hosts[late].failure(), Some(text), "{context}");
    assert!(table.hosts[late].online_refused(), "{context}");
    // Les autres ne sont pas refusés, puisqu'ils ont la même carte : ils attendent, sans un pas.
    let others: Vec<usize> = table
        .everyone()
        .into_iter()
        .filter(|&m| m != late)
        .collect();
    let start = std::time::Instant::now();
    while start.elapsed().as_millis() < 500 {
        let frames = std::cell::Cell::new(0);
        table.run(&others, |_, _| frames.replace(frames.get() + 1) == 10);
    }
    for (me, host) in table.hosts.iter().enumerate() {
        assert_eq!(
            sb_sim::MiniGame::step(host.game().unwrap()),
            0,
            "{context}: J{} plays without everyone",
            me + 1
        );
        assert_eq!(host.failure().is_some(), me == late, "{context}");
    }

    // `late` relance seul, sur la même arène : la partie part pour tout le monde.
    table.launch(late, NEW_ARENA);
    table.settle();
    table.assert_playing_together(&context);
}

// Spec 016, critère 18, au Sabre. L'adversaire s'était trompé d'arène ; tout le monde joue
// maintenant sur Les Corniches.
#[test]
fn an_old_card_that_comes_after_the_launch_refuses_a_duel_wrongly_then_it_plays() {
    let text = "Duel refusé : ton adversaire joue sur l'arène plate, tu joues sur Les Corniches. \
                Choisis la même arène sur les deux PC, puis relance le duel.";
    for (wrong, late) in [(0, 1), (1, 0)] {
        a_late_card(2, true, wrong, late, text);
    }
}

// Le même retard dans un groupe de 4 : un seul joueur reçoit la vieille carte de J1.
#[test]
fn an_old_card_that_comes_after_the_launch_refuses_a_room_wrongly_then_it_plays() {
    let text = "Partie en ligne refusée : J1 joue sur l'arène plate, tu joues sur Le Toit \
                suspendu. Choisis la même arène sur tous les PC, puis relance la partie.";
    a_late_card(4, false, 0, 2, text);
}

/// Une partie refusée à cause de J1, puis tout le monde relance sur la même arène et joue ; ce que
/// `from` avait envoyé à J2 dans la partie refusée n'arrive qu'à ce moment-là. La partie doit
/// continuer.
fn an_old_message_during_the_game(players: usize, duel: bool, from: usize) {
    let context = format!("{players} players, duel {duel}, from J{}", from + 1);
    let mut table = Table::new(players, duel);
    table.refused_everywhere(0);
    assert!(table.relay.hold_back(1, from) > 0, "{context}: nothing old");
    for me in table.everyone() {
        table.launch(me, NEW_ARENA);
    }
    plays_on_when_it_arrives(table, &context);
}

/// Tout le monde joue ; les messages retenus arrivent alors chez J2, et la partie doit continuer.
fn plays_on_when_it_arrives(mut table: Table, context: &str) {
    table.settle();
    table.assert_playing_together(context);
    table.relay.arrive(1);
    plays_on(&mut table, context);
}

/// Sans un pas gagné par tout le monde pendant ce temps, la partie est bloquée. Bien plus que les
/// 200 ms de la relance de GGRS ; 0,22 s au plus mesuré sur une machine chargée (396 parties).
const FROZEN: std::time::Duration = std::time::Duration::from_secs(3);

/// La partie en cours continue, longtemps, pour tout le monde, sans un arrêt de `FROZEN`.
fn plays_on(table: &mut Table, context: &str) {
    let steps = table.hosts[1].online_confirmed_steps();
    let everyone = table.everyone();
    let slowest = |hosts: &[Host]| hosts.iter().map(Host::online_confirmed_steps).min();
    let start = std::time::Instant::now();
    // Le dernier pas gagné par tout le monde, quand, et la plus longue attente entre deux.
    let last = std::cell::Cell::new((slowest(&table.hosts), start));
    let longest = std::cell::Cell::new(std::time::Duration::ZERO);
    // Pas de limite sur la durée totale, sauf les 30 s de `FakeRelay::run` : à 8, une machine
    // chargée prend 15 s.
    table.run(&everyone, |_, hosts| {
        let (now, step) = (std::time::Instant::now(), slowest(hosts));
        longest.set(longest.get().max(now - last.get().1));
        if step != last.get().0 {
            last.set((step, now));
        }
        longest.get() >= FROZEN
            || hosts
                .iter()
                .all(|h| h.failure().is_some() || h.online_confirmed_steps() > steps + 300)
    });
    let after: Vec<u32> = table
        .hosts
        .iter()
        .map(Host::online_confirmed_steps)
        .collect();
    assert!(
        longest.get() < FROZEN && after.iter().all(|&after| after > steps + 300),
        "{context}: at {after:?}, {steps} steps before the old message; {:?} at most without a step",
        longest.get()
    );
    table.assert_playing_together(context);
}

// La vieille carte de l'arène plate arrive une fois la partie commencée : elle n'arrête rien.
#[test]
fn an_old_card_of_another_arena_during_the_game_changes_nothing() {
    an_old_message_during_the_game(2, true, 0);
    an_old_message_during_the_game(4, false, 0);
}

// J3 avait déjà la bonne arène dans la partie refusée : sa vieille poignée de main porte donc la
// même carte que la partie en cours. Elle bloquait la partie : « Connexion interrompue »
// au bout de 1 s, puis un forfait contre un joueur présent (spec 006, critère 41).
#[test]
fn an_old_handshake_of_the_same_arena_during_the_game_changes_nothing() {
    an_old_message_during_the_game(4, false, 2);
}

// La même chose en duel, sans aucun refus : J1 lance son jeu, le ferme et le relance avant que J2
// n'arrive. La poignée de main de son premier lancement porte la même carte, et n'arrive chez J2
// qu'une fois le duel commencé.
#[test]
fn an_old_handshake_of_a_first_launch_during_the_duel_changes_nothing() {
    let mut table = Table::new(2, true);
    table.launch(0, NEW_ARENA);
    table.run(&[0], |relay, _| relay.waiting(1) > 0);
    assert!(table.relay.hold_back(1, 0) > 0, "nothing old");
    table.launch(0, NEW_ARENA);
    table.launch(1, NEW_ARENA);
    plays_on_when_it_arrives(table, "duel, J1 launched twice");
}

/// Quand les poignées de main des parties quittées arrivent chez les autres.
#[derive(Clone, Copy, Debug)]
enum Arrival {
    /// Toutes, avant la première de la partie en cours.
    First,
    /// Une par image, à partir du lancement : pendant la poignée de main, puis en jeu.
    OneByOne,
    /// Toutes, une fois la partie commencée.
    InGame,
}

/// J1 lance puis ferme son jeu `launches` fois avant que les autres n'arrivent, puis tout le monde
/// lance la même partie : les poignées de main d'avant, répétées, portent la même carte.
fn old_handshakes_from_j1(players: usize, launches: usize, arrival: Arrival) {
    let context = format!("{players} players, {launches} old launches, {arrival:?}");
    let mut table = Table::new(players, players == 2);
    let others: Vec<usize> = (1..players).collect();
    for _ in 0..launches {
        table.launch(0, NEW_ARENA);
        table.run(&[0], |relay, _| {
            others.iter().all(|&me| relay.waiting(me) > 0)
        });
        for &me in &others {
            table.relay.repeat_last(me, 20);
            assert!(table.relay.hold_back(me, 0) > 20, "{context}: nothing old");
        }
    }
    // Les autres d'abord : rien de la nouvelle partie de J1 ne les attend encore.
    for me in table.everyone().into_iter().rev() {
        table.launch(me, NEW_ARENA);
    }
    match arrival {
        Arrival::First => others.iter().for_each(|&me| table.relay.arrive(me)),
        Arrival::OneByOne => loop {
            let came = others.iter().filter(|&&me| table.relay.arrive_one(me));
            if came.count() == 0 {
                break;
            }
            let calls = std::cell::Cell::new(0);
            table.run(&table.everyone(), |_, _| {
                calls.replace(calls.get() + 1) == 1
            });
        },
        Arrival::InGame => {}
    }
    table.settle();
    table.assert_playing_together(&context);
    if matches!(arrival, Arrival::InGame) {
        others.iter().for_each(|&me| table.relay.arrive(me));
    }
    plays_on(&mut table, &context);
}

// Spec 006, critère 41 : une ou deux relances de suite, dans tous les ordres d'arrivée.
#[test]
fn old_handshakes_never_stop_a_duel() {
    old_handshakes_in_every_order(2);
}

#[test]
fn old_handshakes_never_stop_a_room_of_4() {
    old_handshakes_in_every_order(4);
}

#[test]
fn old_handshakes_never_stop_a_room_of_8() {
    old_handshakes_in_every_order(8);
}

fn old_handshakes_in_every_order(players: usize) {
    for launches in [1, 2] {
        for arrival in [Arrival::First, Arrival::OneByOne, Arrival::InGame] {
            old_handshakes_from_j1(players, launches, arrival);
        }
    }
}
