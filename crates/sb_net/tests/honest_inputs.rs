//! Spec 013, tâche 3b, première moitié : les garde-fous des messages d'entrées ne touchent à rien
//! dans une partie honnête. De 2 à 8 joueurs, avec retard, gigue (donc désordre), pertes, doublons,
//! une machine figée de 1 à 2 s et un départ en retard : aucun message refusé ni réécrit, aucune
//! erreur, et les pas confirmés, entrées et sommes, sont ceux de la partie jouée d'une traite.
//!
//! Le nombre de pas rejoués est affiché (`--nocapture`), pour le comparer à la main avant et après
//! une règle : il dépend un peu de l'horloge réelle, par les renvois de GGRS (200 ms).

mod common;

use std::time::{Duration, Instant};

use common::duel::in_game;
use common::group::{FRAME, GROUP_IDS, Group};
use common::sync::{delayed, straight_sums};
use common::{DRAWN_SEED, drawn_inputs};
use ggrs::{Message, NonBlockingSocket};
use sb_net::transport::memory::LinkSettings;
use sb_net::transport::mesh::{MemoryMesh, MeshSocket};
use sb_net::{INPUT_DELAY, MAX_PREDICTION, PeerId, SessionSettings};
use sb_replay::GameSetup;
use sb_sim::{ArenaId, Sandbox};

const GAME_SEED: u64 = 0x5eed_0013;
const ARENA: ArenaId = ArenaId::TestArena;
const MESH_SEED: u64 = 0x0013_0004;

/// Steps every machine simulates.
const STEPS: u32 = 600;

/// Real time after which a game is declared stuck: a guard, not a measure.
const DEADLINE: Duration = Duration::from_secs(120);

/// Sends every message twice, when `twice`: the mesh draws the delay of each copy.
struct Doubled {
    inner: MeshSocket,
    twice: bool,
}

impl NonBlockingSocket<PeerId> for Doubled {
    fn send_to(&mut self, message: &Message, to: &PeerId) {
        self.inner.send_to(message, to);
        if self.twice {
            self.inner.send_to(message, to);
        }
    }

    fn receive_all_messages(&mut self) -> Vec<(PeerId, Message)> {
        self.inner.receive_all_messages()
    }
}

/// What happens to a game.
#[derive(Clone, Copy, Debug, Default)]
struct Trouble {
    link: LinkSettings,
    twice: bool,
    /// Tours the last machine only polls once in game, before it starts to play.
    late: u32,
    /// Tours, of 1/60 s then, the last machine is not called at all, from step 150 on.
    frozen: u32,
}

const ROUGH: LinkSettings = LinkSettings {
    delay_tours: 3,
    jitter_tours: 3,
    loss_percent: 8,
};

/// Plays an honest game and checks everything.
fn an_honest_game(players: usize, trouble: Trouble) {
    let context = format!("{players} players, {trouble:?}");
    let inputs = drawn_inputs(DRAWN_SEED, players, STEPS as usize + 200);
    let expected = delayed(&inputs, INPUT_DELAY);
    let game = Sandbox::new(players, GAME_SEED, ARENA);
    let sums = straight_sums(&mut game.clone(), &expected);
    let ids = &GROUP_IDS[..players];
    let (mesh, sockets) = MemoryMesh::new(ids, trouble.link, MESH_SEED).unwrap();
    let doubled = |inner| Doubled {
        inner,
        twice: trouble.twice,
    };
    let sockets: Vec<Doubled> = sockets.into_iter().map(doubled).collect();
    let settings = SessionSettings::default();
    let mut group = Group::from_sockets_with_settings(game, inputs, mesh, sockets, settings);
    let last = players - 1;
    let start = Instant::now();
    if trouble.late > 0 {
        while !group
            .sides
            .iter()
            .all(|side| in_game(side.session.status()))
        {
            let progress = group.tour(u32::MAX);
            if !progress && group.mesh.in_flight() == 0 {
                std::thread::sleep(FRAME);
            }
            assert!(start.elapsed() < DEADLINE, "{context}");
        }
        group.start_late(last, trouble.late);
    }
    if trouble.frozen > 0 {
        group.play_until(150, DEADLINE);
        // Les autres jouent, à la cadence du jeu, puis se bloquent ; tout s'accumule dans le
        // maillage, et la machine figée le lit d'un coup.
        for _ in 0..trouble.frozen {
            for slot in 0..last {
                let side = &mut group.sides[slot];
                let next = group.inputs[side.cursor][slot];
                side.play(slot, next);
            }
            group.mesh.next_tour();
            std::thread::sleep(FRAME);
        }
        assert!(
            !group.sides[0].session.waiting_for().is_empty(),
            "{context}"
        );
    }
    group.play_until(STEPS, DEADLINE);
    group.assert_confirmed_steps(
        GameSetup::Sandbox { arena: ARENA },
        GAME_SEED,
        (&expected, &sums),
        STEPS as usize - MAX_PREDICTION,
        &context,
    );
    let mut replayed = 0;
    for side in &group.sides {
        let counters = side.session.counters();
        replayed += counters.replayed_steps;
        for peer in counters.peers {
            assert_eq!(
                (peer.refused, peer.rewritten),
                (0, 0),
                "{context}: {peer:?}"
            );
            assert_eq!(peer.dropped, 0, "{context}: {peer:?}");
            assert!(peer.received > 0, "{context}: {peer:?}");
        }
    }
    let lost = group.link_totals().lost;
    assert_eq!(lost > 0, trouble.link.loss_percent > 0, "{context}");
    println!("honest-inputs: {context}: {replayed} steps replayed, {lost} messages lost");
}

#[test]
fn nothing_is_refused_on_even_links() {
    for players in 2..=8 {
        an_honest_game(
            players,
            Trouble {
                link: LinkSettings {
                    delay_tours: 3,
                    jitter_tours: 0,
                    loss_percent: 0,
                },
                ..Trouble::default()
            },
        );
    }
}

#[test]
fn nothing_is_refused_with_losses_disorder_and_duplicates() {
    for players in 2..=8 {
        an_honest_game(
            players,
            Trouble {
                link: ROUGH,
                twice: true,
                ..Trouble::default()
            },
        );
    }
}

// Un départ en retard d'une seconde : les autres remplissent leur fenêtre avant sa première entrée.
#[test]
fn nothing_is_refused_with_a_late_start() {
    for players in [2, 3, 8] {
        an_honest_game(
            players,
            Trouble {
                link: ROUGH,
                late: 60,
                ..Trouble::default()
            },
        );
    }
}

// Une machine figée 1 s puis 2 s, sans aucun appel.
#[test]
fn nothing_is_refused_after_a_frozen_machine() {
    for (players, frozen) in [(2, 60), (2, 120), (3, 120), (8, 120)] {
        an_honest_game(
            players,
            Trouble {
                link: ROUGH,
                twice: true,
                late: 0,
                frozen,
            },
        );
    }
}
