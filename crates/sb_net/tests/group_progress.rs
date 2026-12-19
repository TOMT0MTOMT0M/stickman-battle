//! Lectures par pair d'une `Session` à N (spec 006, critères 26 et 27 ; tâche 8), sur le
//! maillage en mémoire : progression de la synchronisation, état et ping de chaque pair,
//! déconnectés, compteurs et relevé en texte. Conduite : `common/group.rs`.
//!
//! N'est affirmé que ce qui ne dépend pas de l'horloge réelle :
//!
//! - **Synchronisation** : un bout coupé en entier (ou un lien coupé) ne peut jamais finir sa
//!   poignée de main ; tant qu'il l'est, chaque machine dit exactement qui manque. Le nombre de
//!   tours n'est pas affirmé (GGRS relance ses demandes toutes les 200 ms d'horloge), seulement
//!   l'état atteint et le fait que la progression ne recule jamais ;
//! - **Compteurs** : les messages et octets comptés par la session pour chaque pair sont
//!   exactement ceux que le maillage a portés sur le lien correspondant ; pas nouveaux, pas
//!   rejoués et rollbacks sont ceux que les appels ont rendus. Le ping, la plus longue attente
//!   en temps réel et les interruptions ne sont que bornés largement ou pas affirmés ;
//! - **Déconnexion** : quel emplacement est déclaré dépend de l'horloge (ADR 0010, expérience de
//!   la tâche 6) ; n'est affirmé que l'accord entre `status`, `disconnected` et `peers`.

mod common;

use std::time::{Duration, Instant};

use common::group::{GROUP_IDS, Group};
use common::{DRAWN_SEED, drawn_inputs};
use sb_net::transport::memory::LinkSettings;
use sb_net::{
    MAX_PREDICTION, PeerLink, SYNC_ROUNDTRIPS, SessionSettings, SessionStatus, SyncProgress,
};
use sb_sim::{ArenaId, MiniGame, Sandbox};

const GAME_SEED: u64 = 0x5eed_0008;

/// Seed of the losses and jitter of the mesh.
const MESH_SEED: u64 = 0x0006_0008;

/// Steps each side simulates in the counter tests.
const TARGET_STEPS: u32 = 600 + MAX_PREDICTION as u32;

/// Real time after which a test is declared stuck.
const DEADLINE: Duration = Duration::from_secs(120);

/// Links during a handshake: no loss, so that only cuts keep a peer out.
const CLEAN: LinkSettings = LinkSettings {
    delay_tours: 2,
    jitter_tours: 2,
    loss_percent: 0,
};

/// Every link in game but the slow one (as `group_session.rs`).
const LINK: LinkSettings = LinkSettings {
    delay_tours: 2,
    jitter_tours: 2,
    loss_percent: 5,
};

/// The link from the last slot to slot 0: slot 0 waits for it, its window fills.
const SLOW_LINK: LinkSettings = LinkSettings {
    delay_tours: 8,
    jitter_tours: 2,
    loss_percent: 5,
};

fn group(players: usize, link: LinkSettings, settings: SessionSettings) -> Group<Sandbox> {
    let inputs = drawn_inputs(DRAWN_SEED, players, TARGET_STEPS as usize + 1);
    Group::with_settings(
        Sandbox::new(players, GAME_SEED, ArenaId::TestArena),
        players,
        inputs,
        link,
        MESH_SEED,
        settings,
    )
}

/// Slots of the group but `slot`, ascending.
fn others(players: usize, slot: usize) -> Vec<usize> {
    (0..players).filter(|&other| other != slot).collect()
}

/// Tours with every side playing until `done` holds, checking after each tour that no side's
/// handshake goes back. Sleeps 1 ms per tour without anything on its way (GGRS resends on its
/// clock). Panics after `DEADLINE`.
fn tours_until(group: &mut Group<Sandbox>, mut done: impl FnMut(&Group<Sandbox>) -> bool) {
    let start = Instant::now();
    let mut seen = vec![0; group.players()];
    while !done(group) {
        group.tour(u32::MAX);
        for (slot, side) in group.sides.iter().enumerate() {
            let progress = side.session.sync_progress();
            assert_eq!(progress.total, group.players() - 1);
            assert_eq!(
                progress.synchronized + progress.missing.len(),
                progress.total
            );
            assert!(
                progress.synchronized >= seen[slot],
                "side {slot}: {progress:?} after {} synchronized",
                seen[slot]
            );
            seen[slot] = progress.synchronized;
        }
        if group.mesh.in_flight() == 0 {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(
            start.elapsed() < DEADLINE,
            "{:?}",
            group
                .sides
                .iter()
                .map(|side| side.session.sync_progress())
                .collect::<Vec<_>>()
        );
    }
}

fn missing(group: &Group<Sandbox>, slot: usize) -> Vec<usize> {
    group.sides[slot].session.sync_progress().missing
}

/// While the ends in `cut` are cut whole: each other side has finished the handshake with every
/// side but those, and says so; each cut side with none. Nobody is in game. Then the cut ends
/// are restored and every side gets in game.
fn handshake_with_cut_ends(players: usize, cut: &[usize]) {
    let mut group = group(players, CLEAN, SessionSettings::default());
    for &slot in cut {
        group.mesh.set_end_cut(GROUP_IDS[slot], true).unwrap();
    }
    let expected = |slot: usize| -> Vec<usize> {
        if cut.contains(&slot) {
            others(players, slot)
        } else {
            cut.to_vec()
        }
    };
    tours_until(&mut group, |group| {
        (0..players).all(|slot| missing(group, slot) == expected(slot))
    });
    // Quelques tours de plus : rien ne bouge tant que la coupure dure.
    for _ in 0..50 {
        group.tour(u32::MAX);
    }
    for (slot, side) in group.sides.iter().enumerate() {
        let session = &side.session;
        let missing = expected(slot);
        assert_eq!(
            session.sync_progress(),
            SyncProgress {
                synchronized: players - 1 - missing.len(),
                total: players - 1,
                missing: missing.clone(),
            },
            "side {slot}"
        );
        assert_eq!(session.status(), SessionStatus::Synchronizing);
        let peers = session.peers();
        assert_eq!(
            peers.iter().map(|peer| peer.slot).collect::<Vec<_>>(),
            others(players, slot)
        );
        for peer in peers {
            let link = if missing.contains(&peer.slot) {
                PeerLink::Synchronizing {
                    count: 0,
                    total: SYNC_ROUNDTRIPS,
                }
            } else {
                PeerLink::Running
            };
            // Un arrêt de la machine de plus d'une seconde ferait passer un lien sain en
            // `Interrupted` : toléré, pour ne pas dépendre de l'horloge réelle.
            if !missing.contains(&peer.slot) && matches!(peer.link, PeerLink::Interrupted { .. }) {
                continue;
            }
            assert_eq!(peer.link, link, "side {slot}, peer {}", peer.slot);
            assert_eq!((peer.ping_ms, peer.frames_behind), (None, None));
        }
        assert!(session.disconnected().is_empty());
        assert_eq!(side.step(), 0);
    }

    for &slot in cut {
        group.mesh.set_end_cut(GROUP_IDS[slot], false).unwrap();
    }
    tours_until(&mut group, |group| {
        group
            .sides
            .iter()
            .all(|side| common::duel::in_game(side.session.status()))
    });
    for (slot, side) in group.sides.iter().enumerate() {
        assert_eq!(
            side.session.sync_progress(),
            SyncProgress {
                synchronized: players - 1,
                total: players - 1,
                missing: Vec::new(),
            },
            "side {slot}"
        );
        for peer in side.session.peers() {
            assert!(
                matches!(peer.link, PeerLink::Running | PeerLink::Interrupted { .. }),
                "side {slot}: {peer:?}"
            );
        }
    }
}

// Critère 26 : à 3 joueurs, le dernier coupé en entier. Les deux autres se synchronisent entre
// eux et disent « 1 sur 2, il manque 2 » ; le coupé, « 0 sur 2 ». Rétabli : tous en jeu.
#[test]
fn three_players_say_who_is_missing() {
    handshake_with_cut_ends(3, &[2]);
}

// Critère 26 : à 8 joueurs, les emplacements 5 et 7 coupés en entier. Les 6 autres disent « 5
// sur 7, il manque 5 et 7 » ; chaque coupé, « 0 sur 7 ».
#[test]
fn eight_players_say_who_is_missing() {
    handshake_with_cut_ends(8, &[5, 7]);
}

// Critère 26 : chaque machine voit sa propre progression. Le lien entre 0 et 1 coupé, à 3
// joueurs : 0 et 1 s'attendent l'un l'autre, 2 est synchronisé avec les deux et passe en jeu.
#[test]
fn a_cut_link_leaves_only_its_two_ends_waiting() {
    let mut group = group(3, CLEAN, SessionSettings::default());
    group
        .mesh
        .set_pair_cut(GROUP_IDS[0], GROUP_IDS[1], true)
        .unwrap();
    tours_until(&mut group, |group| {
        missing(group, 0) == [1] && missing(group, 1) == [0] && missing(group, 2).is_empty()
    });
    assert_eq!(
        group.sides[0].session.status(),
        SessionStatus::Synchronizing
    );
    assert_eq!(
        group.sides[1].session.status(),
        SessionStatus::Synchronizing
    );
    assert!(common::duel::in_game(group.sides[2].session.status()));
    group
        .mesh
        .set_pair_cut(GROUP_IDS[0], GROUP_IDS[1], false)
        .unwrap();
    tours_until(&mut group, |group| {
        (0..3).all(|slot| missing(group, slot).is_empty())
    });
}

/// Plays `players` sides to `TARGET_STEPS` over the network of `group_session.rs` (slow link
/// from the last slot to slot 0, 5 % loss once synchronized), then checks the counters of every
/// side against its calls and against the mesh.
fn counters_match_the_calls_and_the_mesh(players: usize) {
    let mut group = group(players, CLEAN, SessionSettings::default());
    let (first, last) = (GROUP_IDS[0], GROUP_IDS[players - 1]);
    // Sans perte pendant la poignée de main : une demande perdue n'est relancée qu'après
    // 200 ms d'horloge (comme `group_session.rs`).
    let slow = |loss_percent| LinkSettings {
        loss_percent,
        ..SLOW_LINK
    };
    group
        .mesh
        .set_link_settings(last, first, Some(slow(0)))
        .unwrap();
    group.synchronize(1_000);
    group.mesh.set_defaults(LINK).unwrap();
    group
        .mesh
        .set_link_settings(last, first, Some(SLOW_LINK))
        .unwrap();
    group.play_until(TARGET_STEPS, DEADLINE);
    let blocked: u64 = group
        .sides
        .iter()
        .map(|side| side.session.counters().blocked_calls)
        .sum();
    assert!(
        blocked > 0,
        "{players} players: no prediction window was full"
    );

    for (slot, side) in group.sides.iter().enumerate() {
        let session = &side.session;
        let counters = session.counters();
        let context = format!("{players} players, side {slot}");
        assert_eq!((counters.players, counters.local_slot), (players, slot));
        assert_eq!(
            counters.new_steps,
            u64::from(session.game().step()),
            "{context}"
        );
        assert_eq!(counters.new_steps, side.stats.new_steps as u64, "{context}");
        assert_eq!(
            counters.replayed_steps, side.stats.replayed as u64,
            "{context}"
        );
        assert_eq!(counters.rollbacks, side.stats.rollbacks as u64, "{context}");
        assert!(counters.rollbacks > 0, "{context}: no rollback");
        assert!(
            (1..=MAX_PREDICTION as u64).contains(&counters.deepest_rollback),
            "{context}: {counters:?}"
        );
        assert!(
            counters.blocked_calls >= side.stats.blocked as u64,
            "{context}: {counters:?}, {:?}",
            side.stats
        );
        assert!(counters.longest_wait_calls <= counters.blocked_calls);
        assert_eq!(
            counters.longest_wait_calls > 0,
            counters.blocked_calls > 0,
            "{context}"
        );
        assert_eq!(counters.unknown_received, 0, "{context}");
        assert_eq!(
            counters
                .peers
                .iter()
                .map(|peer| peer.slot)
                .collect::<Vec<_>>(),
            others(players, slot),
            "{context}"
        );
        for peer in &counters.peers {
            let (me, them) = (GROUP_IDS[slot], GROUP_IDS[peer.slot]);
            let out = group.mesh.link_stats(me, them).unwrap();
            let back = group.mesh.link_stats(them, me).unwrap();
            assert_eq!(
                (peer.sent, peer.sent_bytes),
                (out.sent, out.sent_bytes),
                "{context}, to {}",
                peer.slot
            );
            assert_eq!(
                (peer.received, peer.received_bytes),
                (back.delivered, back.delivered_bytes),
                "{context}, from {}",
                peer.slot
            );
            assert!(peer.sent > 0 && peer.received > 0, "{context}: {peer:?}");
            if let (Some(last), Some(max)) = (peer.last_ping_ms, peer.max_ping_ms) {
                assert!(last <= max && max < 60_000, "{context}: {peer:?}");
            }
            assert_eq!(peer.last_ping_ms.is_some(), peer.max_ping_ms.is_some());
        }
        for peer in session.peers() {
            if let Some(behind) = peer.frames_behind {
                assert!(behind.unsigned_abs() <= TARGET_STEPS, "{context}: {peer:?}");
            }
            assert_eq!(peer.ping_ms.is_some(), peer.frames_behind.is_some());
        }
        assert_eq!(
            session.sync_progress(),
            SyncProgress {
                synchronized: players - 1,
                total: players - 1,
                missing: Vec::new(),
            }
        );

        // Le relevé : un compteur par ligne, emplacements seulement, aucun identifiant.
        let text = counters.to_string();
        for line in text.lines() {
            assert_eq!(line.split(' ').count(), 2, "{context}: {line:?}");
        }
        assert!(
            text.lines()
                .any(|line| line == format!("new_steps {}", counters.new_steps)),
            "{context}: {text}"
        );
        for id in GROUP_IDS {
            assert!(!text.contains(&id.0.to_string()), "{context}: {text}");
        }
    }
    eprintln!(
        "{players} players: {:?}",
        group
            .sides
            .iter()
            .map(|side| side.session.counters())
            .collect::<Vec<_>>()
    );
}

// Critère 27 à 3 joueurs.
#[test]
fn three_players_count_their_calls_and_traffic() {
    counters_match_the_calls_and_the_mesh(3);
}

// Critère 27 à 8 joueurs.
#[test]
fn eight_players_count_their_calls_and_traffic() {
    counters_match_the_calls_and_the_mesh(8);
}

// Critère 26 : après une coupure, chaque session finit déconnectée (comportement du duel,
// inchangé) et l'emplacement que nomme son état est dans `disconnected` et vu `Disconnected`
// dans `peers`, sans ping. Lequel est nommé dépend de l'horloge : non affirmé.
#[test]
fn a_disconnection_reads_the_same_in_status_list_and_peers() {
    let settings = SessionSettings {
        disconnect_timeout: Duration::from_secs(1),
        disconnect_notify_delay: Duration::from_millis(500),
        ..SessionSettings::default()
    };
    // Liens égaux, sans gigue : les deux survivants ont reçu les mêmes entrées du coupé
    // (expérience de la tâche 6, cas a).
    let equal = LinkSettings {
        jitter_tours: 0,
        ..CLEAN
    };
    let mut group = group(3, equal, settings);
    group.synchronize(1_000);
    group.play_until(120, DEADLINE);
    group.mesh.set_end_cut(GROUP_IDS[2], true).unwrap();
    let start = Instant::now();
    while !group
        .sides
        .iter()
        .all(|side| matches!(side.session.status(), SessionStatus::Disconnected { .. }))
    {
        group.tour(u32::MAX);
        if group.mesh.in_flight() == 0 {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(start.elapsed() < DEADLINE);
    }
    for (slot, side) in group.sides.iter().enumerate() {
        let session = &side.session;
        let SessionStatus::Disconnected { slot: named } = session.status() else {
            unreachable!()
        };
        assert_ne!(named, slot);
        let disconnected = session.disconnected();
        assert!(
            disconnected.contains(&named),
            "side {slot}: {disconnected:?}"
        );
        assert!(disconnected.windows(2).all(|pair| pair[0] < pair[1]));
        for peer in session.peers() {
            assert_eq!(
                peer.link == PeerLink::Disconnected,
                disconnected.contains(&peer.slot),
                "side {slot}: {peer:?}"
            );
            assert_eq!((peer.ping_ms, peer.frames_behind), (None, None));
        }
        let counters = session.counters();
        assert_eq!(counters.new_steps, u64::from(session.game().step()));
    }
}
