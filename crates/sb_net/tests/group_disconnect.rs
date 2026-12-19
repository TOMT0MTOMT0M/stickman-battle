//! Déconnexion à N joueurs et échéance de la poignée de main (spec 006, tâche 7 ; critère 26 ;
//! option 3 décidée par Tom le 19 décembre 2026 : une déconnexion finit la session de tout le
//! groupe). Sur le maillage en mémoire, conduite `common/group.rs`.
//!
//! Aucun résultat ne dépend de l'horloge réelle :
//!
//! - les liens n'ont aucune perte : rien n'attend un renvoi de GGRS (cadencé à 200 ms d'horloge
//!   réelle), la poignée de main et la partie avancent au tour ;
//! - chaque session mesure ses délais (blocage, échéance, temps restant) sur une horloge à la
//!   main (`SessionClock::manual`), que le test avance d'un coup ;
//! - les délais d'interruption et de déconnexion de GGRS, qui suivent l'horloge réelle, valent
//!   une demi-heure et une heure : GGRS ne déclare jamais rien lui-même pendant un test, seule la
//!   session le fait, à l'instant que le test choisit. Une machine assez lente pour atteindre
//!   ces délais ferait déclarer la même chose par GGRS (silence du coupé).
//!
//! Le joueur nommé est celui que la session attend vraiment (`Session::waiting_for`) : le coupé
//! pour les autres, et non le premier pair comme avant la tâche 7.

mod common;

use std::time::Duration;

use common::group::{GROUP_IDS, Group};
use common::{DRAWN_SEED, drawn_inputs};
use sb_net::transport::memory::LinkSettings;
use sb_net::{
    GROUP_SYNC_TIMEOUT, MAX_PREDICTION, NetError, PeerLink, Session, SessionClock, SessionSettings,
    SessionStatus,
};
use sb_sim::{ArenaId, MiniGame, Sandbox, StepInput};

const GAME_SEED: u64 = 0x5eed_0007;

/// Seed of the jitter of the mesh.
const MESH_SEED: u64 = 0x0006_0007;

/// Steps every side plays before the cut.
const CUT_STEP: u32 = 120;

/// Most tours a phase may take; everything advances by tours, this is far above what it needs.
const MAX_TOURS: usize = 2_000;

/// Delays of GGRS on the real clock, too long to be reached during a test.
const NOTIFY_DELAY: Duration = Duration::from_secs(1_800);
const DISCONNECT_TIMEOUT: Duration = Duration::from_secs(3_600);

/// No loss: nothing waits for a resend of GGRS. Jitter for real mispredictions.
const LINK: LinkSettings = LinkSettings {
    delay_tours: 2,
    jitter_tours: 1,
    loss_percent: 0,
};

/// The group settings, with the delays of GGRS out of reach.
fn settings() -> SessionSettings {
    SessionSettings {
        disconnect_notify_delay: NOTIFY_DELAY,
        disconnect_timeout: DISCONNECT_TIMEOUT,
        ..SessionSettings::group()
    }
}

/// `players` sides with `settings`, each measuring its delays on `clock`.
fn group(players: usize, settings: SessionSettings, clock: &SessionClock) -> Group<Sandbox> {
    let inputs = drawn_inputs(DRAWN_SEED, players, 4_000);
    let mut group = Group::with_settings(
        Sandbox::new(players, GAME_SEED, ArenaId::TestArena),
        players,
        inputs,
        LINK,
        MESH_SEED,
        settings,
    );
    for side in &mut group.sides {
        side.session.set_clock(clock.clone());
    }
    group
}

/// Tours until `done`, without moving any clock. Panics after `MAX_TOURS`.
fn tours_until(group: &mut Group<Sandbox>, done: impl Fn(&Group<Sandbox>) -> bool) {
    for _ in 0..MAX_TOURS {
        if done(group) {
            return;
        }
        group.tour(u32::MAX);
    }
    panic!(
        "not done after {MAX_TOURS} tours: steps {:?}, waiting for {:?}",
        group
            .sides
            .iter()
            .map(|side| side.step())
            .collect::<Vec<_>>(),
        group
            .sides
            .iter()
            .map(|side| side.session.waiting_for())
            .collect::<Vec<_>>()
    );
}

/// Synchronizes the group and plays it to `CUT_STEP` on every side.
fn play_to_the_cut(group: &mut Group<Sandbox>) {
    group.synchronize(MAX_TOURS);
    tours_until(group, |group| {
        group.sides.iter().all(|side| side.step() >= CUT_STEP)
    });
}

/// Once every side is blocked: moves the clock past the interruption delay, checks what each
/// side then says through `interrupted`, then past the disconnection delay, and plays one tour.
/// Returns, for each side, the slot its status names and its list of disconnected slots.
fn interrupt_then_disconnect(
    group: &mut Group<Sandbox>,
    clock: &SessionClock,
) -> Vec<(usize, Vec<usize>)> {
    clock.advance(NOTIFY_DELAY);
    for (slot, side) in group.sides.iter().enumerate() {
        let session = &side.session;
        let waited = session.waiting_for();
        assert_eq!(session.interrupted(), waited, "side {slot}");
        assert_eq!(
            session.status(),
            SessionStatus::Interrupted {
                slot: waited[0],
                remaining: DISCONNECT_TIMEOUT - NOTIFY_DELAY,
            },
            "side {slot}"
        );
        for peer in session.peers() {
            assert_eq!(
                matches!(peer.link, PeerLink::Interrupted { .. }),
                waited.contains(&peer.slot),
                "side {slot}: {peer:?}"
            );
        }
        assert!(session.disconnected().is_empty(), "side {slot}");
    }
    clock.advance(DISCONNECT_TIMEOUT - NOTIFY_DELAY);
    let steps: Vec<u32> = group.sides.iter().map(|side| side.step()).collect();
    group.tour(u32::MAX);
    let ends: Vec<(usize, Vec<usize>)> = group
        .sides
        .iter()
        .enumerate()
        .map(|(slot, side)| {
            let session = &side.session;
            let SessionStatus::Disconnected { slot: named } = session.status() else {
                panic!("side {slot}: {:?}", session.status());
            };
            let disconnected = session.disconnected().to_vec();
            assert_eq!(disconnected.first(), Some(&named), "side {slot}");
            assert!(disconnected.windows(2).all(|pair| pair[0] < pair[1]));
            for peer in session.peers() {
                assert_eq!(
                    peer.link == PeerLink::Disconnected,
                    disconnected.contains(&peer.slot),
                    "side {slot}: {peer:?}"
                );
            }
            assert!(session.waiting_for().is_empty(), "side {slot}");
            assert!(session.interrupted().is_empty(), "side {slot}");
            (named, disconnected)
        })
        .collect();
    // Final : plus rien ne bouge, aucune erreur (`Side::play` panique sur une erreur).
    for _ in 0..20 {
        group.tour(u32::MAX);
    }
    for (slot, side) in group.sides.iter().enumerate() {
        assert_eq!(side.step(), steps[slot], "side {slot}");
        assert_eq!(
            side.session.status(),
            SessionStatus::Disconnected { slot: ends[slot].0 }
        );
    }
    assert_confirmed_steps_agree(group);
    ends
}

/// The steps every side took from `take_confirmed` are the same on their common part, which
/// reaches the cut, give or take the inputs on their way then.
fn assert_confirmed_steps_agree(group: &Group<Sandbox>) {
    let common = group
        .sides
        .iter()
        .map(|side| side.confirmed.len())
        .min()
        .unwrap();
    assert!(
        common + MAX_PREDICTION >= CUT_STEP as usize,
        "{common} steps in common"
    );
    for (slot, side) in group.sides.iter().enumerate().skip(1) {
        assert_eq!(
            side.confirmed[..common],
            group.sides[0].confirmed[..common],
            "confirmed steps of sides 0 and {slot}"
        );
    }
}

/// A player cut off whole (nothing in, nothing out) after `CUT_STEP` steps: every other side
/// waits for it alone, says it interrupted, then disconnected, and its session ends naming it.
/// The player cut off ends too, without an error, naming players it waited for.
fn a_player_cut_off_is_named_by_everyone(players: usize, cut: usize) {
    let clock = SessionClock::manual();
    let mut group = group(players, settings(), &clock);
    play_to_the_cut(&mut group);
    group.mesh.set_end_cut(GROUP_IDS[cut], true).unwrap();
    tours_until(&mut group, |group| {
        group
            .sides
            .iter()
            .all(|side| !side.session.waiting_for().is_empty())
    });
    for (slot, side) in group.sides.iter().enumerate() {
        let session = &side.session;
        let waited = session.waiting_for();
        if slot == cut {
            assert!(
                waited.iter().all(|other| *other != cut),
                "side {slot}: {waited:?}"
            );
        } else {
            assert_eq!(waited, [cut], "side {slot}");
        }
        assert_eq!(session.status(), SessionStatus::Running, "side {slot}");
        assert!(session.interrupted().is_empty(), "side {slot}");
    }
    let ends = interrupt_then_disconnect(&mut group, &clock);
    for (slot, (named, disconnected)) in ends.iter().enumerate() {
        if slot == cut {
            assert!(
                !disconnected.contains(&cut) && disconnected.len() < players,
                "side {slot}: {disconnected:?}"
            );
        } else {
            assert_eq!((*named, disconnected.as_slice()), (cut, &[cut][..]));
        }
    }
}

// Critère 26 et option 3, à 3 joueurs : l'emplacement 1 coupé. Avant la tâche 7, l'emplacement
// 2 accusait l'emplacement 0, son premier pair.
#[test]
fn three_players_name_the_one_cut_off() {
    a_player_cut_off_is_named_by_everyone(3, 1);
}

#[test]
fn five_players_name_the_one_cut_off() {
    a_player_cut_off_is_named_by_everyone(5, 3);
}

#[test]
fn eight_players_name_the_one_cut_off() {
    a_player_cut_off_is_named_by_everyone(8, 5);
}

/// The link between `a` and `b` cut both ways, everything else sound: `a` waits for `b` alone
/// and `b` for `a`, and each names the other; every other side waits for `a`, `b` or both (it
/// really needs the inputs of both) and names one of them. Nobody names a sound player.
fn a_cut_link_is_named_by_its_ends(players: usize, a: usize, b: usize) {
    let clock = SessionClock::manual();
    let mut group = group(players, settings(), &clock);
    play_to_the_cut(&mut group);
    group
        .mesh
        .set_pair_cut(GROUP_IDS[a], GROUP_IDS[b], true)
        .unwrap();
    tours_until(&mut group, |group| {
        group
            .sides
            .iter()
            .all(|side| !side.session.waiting_for().is_empty())
    });
    let ends_of = |slot: usize| -> Vec<usize> {
        if slot == a {
            vec![b]
        } else if slot == b {
            vec![a]
        } else {
            vec![a, b]
        }
    };
    for (slot, side) in group.sides.iter().enumerate() {
        let waited = side.session.waiting_for();
        if slot == a || slot == b {
            assert_eq!(waited, ends_of(slot), "side {slot}");
        } else {
            assert!(
                waited.iter().all(|other| ends_of(slot).contains(other)),
                "side {slot}: {waited:?}"
            );
        }
    }
    let ends = interrupt_then_disconnect(&mut group, &clock);
    for (slot, (named, disconnected)) in ends.iter().enumerate() {
        assert!(ends_of(slot).contains(named), "side {slot}: {named}");
        if slot == a || slot == b {
            assert_eq!(*disconnected, ends_of(slot), "side {slot}");
        } else {
            assert!(
                disconnected
                    .iter()
                    .all(|other| ends_of(slot).contains(other)),
                "side {slot}: {disconnected:?}"
            );
        }
    }
}

#[test]
fn three_players_with_a_cut_link() {
    a_cut_link_is_named_by_its_ends(3, 0, 2);
}

// Comme la tâche 6, cas (c) : le lien entre 2 et 5. Avant la tâche 7, les 6 autres accusaient
// l'emplacement 0 ou 1, et 2 et 5 l'emplacement 0.
#[test]
fn eight_players_with_a_cut_link() {
    a_cut_link_is_named_by_its_ends(8, 2, 5);
}

/// One call to `advance` on every side, with the empty input, then a tour of the mesh. Returns
/// the error of each side, if any.
fn call_all(group: &mut Group<Sandbox>) -> Vec<Result<(), NetError>> {
    let results = group
        .sides
        .iter_mut()
        .map(|side| side.session.advance(StepInput::default()).map(|_| ()))
        .collect();
    group.mesh.next_tour();
    results
}

// Critère 26 : à 3 joueurs, l'emplacement 2 coupé dès le départ. Jusqu'à 30 s de poignée de
// main (horloge de la session), tous restent en synchronisation ; à 30 s, chacun s'arrête sur
// `SyncTimeout`, qui nomme ceux qui lui manquent, sans que la partie ait commencé. Ensuite,
// chaque appel rend la même erreur et rien ne bouge.
#[test]
fn the_handshake_stops_at_its_limit_naming_who_is_missing() {
    let clock = SessionClock::manual();
    let mut group = group(3, settings(), &clock);
    group.mesh.set_end_cut(GROUP_IDS[2], true).unwrap();
    let missing = |slot: usize| {
        if slot == 2 { vec![0, 1] } else { vec![2] }
    };
    let tick = Duration::from_millis(100);
    let mut elapsed = Duration::ZERO;
    while elapsed + tick < GROUP_SYNC_TIMEOUT {
        for result in call_all(&mut group) {
            assert_eq!(result, Ok(()));
        }
        clock.advance(tick);
        elapsed += tick;
    }
    clock.advance(GROUP_SYNC_TIMEOUT - elapsed - Duration::from_millis(1));
    for (slot, side) in group.sides.iter_mut().enumerate() {
        assert_eq!(
            side.session.advance(StepInput::default()),
            Ok(Default::default())
        );
        assert_eq!(side.session.status(), SessionStatus::Synchronizing);
        assert_eq!(side.session.sync_progress().missing, missing(slot));
    }
    clock.advance(Duration::from_millis(1));
    for (slot, result) in call_all(&mut group).into_iter().enumerate() {
        assert_eq!(
            result,
            Err(NetError::SyncTimeout {
                missing: missing(slot)
            }),
            "side {slot}"
        );
    }
    clock.advance(Duration::from_secs(60));
    for (slot, side) in group.sides.iter_mut().enumerate() {
        let session = &mut side.session;
        session.poll();
        assert_eq!(
            session.advance(StepInput::default()),
            Err(NetError::SyncTimeout {
                missing: missing(slot)
            })
        );
        assert_eq!(session.status(), SessionStatus::Failed);
        assert_eq!(session.sync_progress().missing, missing(slot));
        assert_eq!(session.game().step(), 0, "the game never started");
        assert!(session.disconnected().is_empty());
        assert_eq!(session.take_confirmed(), Vec::new());
    }
    let error = NetError::SyncTimeout {
        missing: vec![0, 1],
    };
    assert!(error.to_string().contains("[0, 1]"), "{error}");
}

// Critère 26, plusieurs manquants selon la machine : à 3 joueurs, le lien entre 0 et 1 coupé
// dès le départ. 2 finit sa poignée de main avec les deux et passe en jeu, mais n'en reçoit
// aucune entrée : sa fenêtre se remplit, il attend les deux. 0 et 1 s'arrêtent à 30 s, chacun
// sans l'autre ; 2, bloqué, finit au délai de déconnexion en les déclarant tous les deux.
#[test]
fn a_link_cut_at_the_handshake_stops_its_ends_and_the_third_waits_for_both() {
    let clock = SessionClock::manual();
    let mut group = group(3, settings(), &clock);
    group
        .mesh
        .set_pair_cut(GROUP_IDS[0], GROUP_IDS[1], true)
        .unwrap();
    for _ in 0..200 {
        call_all(&mut group);
    }
    assert_eq!(group.sides[2].session.status(), SessionStatus::Running);
    assert_eq!(group.sides[2].session.waiting_for(), [0, 1]);
    clock.advance(GROUP_SYNC_TIMEOUT);
    let results = call_all(&mut group);
    assert_eq!(
        results[..2],
        [
            Err(NetError::SyncTimeout { missing: vec![1] }),
            Err(NetError::SyncTimeout { missing: vec![0] }),
        ]
    );
    assert_eq!(results[2], Ok(()));
    assert_eq!(group.sides[2].session.status(), SessionStatus::Running);
    clock.advance(NOTIFY_DELAY);
    call_all(&mut group);
    assert_eq!(
        group.sides[2].session.status(),
        SessionStatus::Interrupted {
            slot: 0,
            remaining: DISCONNECT_TIMEOUT - GROUP_SYNC_TIMEOUT - NOTIFY_DELAY,
        }
    );
    assert_eq!(group.sides[2].session.interrupted(), [0, 1]);
    clock.advance(DISCONNECT_TIMEOUT);
    call_all(&mut group);
    let session = &group.sides[2].session;
    assert_eq!(session.status(), SessionStatus::Disconnected { slot: 0 });
    assert_eq!(session.disconnected(), [0, 1]);
    assert_eq!(session.game().step(), MAX_PREDICTION as u32);
}

// Critère 26 : l'échéance ne vaut que pour la poignée de main. Un groupe en jeu dont l'horloge
// passe les 30 s continue sans erreur.
#[test]
fn a_handshake_over_in_time_is_never_stopped() {
    let clock = SessionClock::manual();
    let mut group = group(3, settings(), &clock);
    group.synchronize(MAX_TOURS);
    clock.advance(GROUP_SYNC_TIMEOUT * 2);
    tours_until(&mut group, |group| {
        group.sides.iter().all(|side| side.step() >= CUT_STEP)
    });
    for side in &group.sides {
        assert!(common::duel::in_game(side.session.status()));
    }
}

// Critère 31 : le duel garde une poignée de main sans fin (`sync_timeout: None` par défaut).
// Seule, une session de duel reste en synchronisation après dix heures d'horloge, sans erreur.
#[test]
fn the_duel_handshake_has_no_limit() {
    assert_eq!(SessionSettings::default().sync_timeout, None);
    let clock = SessionClock::manual();
    let (mesh, mut sockets) =
        sb_net::transport::mesh::MemoryMesh::new(&GROUP_IDS[..2], LINK, MESH_SEED).unwrap();
    let _other = sockets.pop().unwrap();
    let socket = sockets.pop().unwrap();
    let mut session = Session::new(
        Sandbox::new(2, GAME_SEED, ArenaId::TestArena),
        2,
        0,
        &[(1, GROUP_IDS[1])],
        socket,
        SessionSettings::default(),
    )
    .unwrap();
    session.set_clock(clock.clone());
    for _ in 0..10 {
        session.poll();
        assert_eq!(
            session.advance(StepInput::default()),
            Ok(Default::default())
        );
        mesh.next_tour();
        clock.advance(Duration::from_secs(3_600));
    }
    assert_eq!(session.status(), SessionStatus::Synchronizing);
    assert_eq!(session.game().step(), 0);
}
