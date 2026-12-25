//! Flash blanc de la touche vu par l'hôte (ADR 0011) : en ligne, une touche découverte par une
//! correction de rollback flashe quand même, une fois ; hors ligne et en relecture, un pas exact.
//! Hôtes reliés en mémoire avec un retard fixe, sans perte : les corrections sont réelles et
//! toujours les mêmes. Aucun réseau, aucun Godot.

use std::collections::BTreeSet;
use std::time::Duration;

use sb_net::transport::memory::LinkSettings;
use sb_net::transport::mesh::MemoryMesh;
use sb_net::{PeerId, Session, SessionSettings};
use sb_sim::{Button, Direction, Horizontal, MiniGame};

use super::*;

const STEP: f64 = 1.0 / 60.0;

/// Retard des liens, en tours : au-delà du délai d'entrée (2 pas), donc des prédictions.
const DELAY_TOURS: u32 = 5;

/// Ce qu'un hôte a montré d'un joueur.
#[derive(Clone, Debug, Default)]
struct Seen {
    /// Pas affichés où le joueur était blanc.
    lit: BTreeSet<u32>,
    /// Nombre de flashs : passages de non blanc à blanc.
    flashes: usize,
    on: bool,
    /// Pas affiché et `hit_at` à chaque nouvelle touche vue.
    found: Vec<(u32, u32)>,
    hit_at: u32,
}

fn hit_at(game: &Game, slot: usize) -> u32 {
    match game {
        Game::Sabre(sabre) => sabre.fighter_view(slot).hit_at,
        Game::LastStand(last_stand) => last_stand.contender_view(slot).hit_at,
        Game::Sandbox(_) => 0,
    }
}

/// Joue `steps` pas confirmés à `players` hôtes et rend ce que chacun a montré, `[hôte][joueur]`,
/// avec les hôtes.
fn play(
    setup: GameSetup,
    players: usize,
    steps: u32,
    script: impl Fn(usize, &Game) -> StepInput,
) -> (Vec<Host>, Vec<Vec<Seen>>) {
    let ids: Vec<PeerId> = (0..players as u64).map(PeerId).collect();
    let quick = LinkSettings {
        delay_tours: DELAY_TOURS,
        jitter_tours: 0,
        loss_percent: 0,
    };
    let (mesh, sockets) = MemoryMesh::new(&ids, quick, 1).unwrap();
    let header = Header {
        game: setup,
        players: players as u8,
        seed: 1,
        checkpoint_interval: sb_replay::DEFAULT_CHECKPOINT_INTERVAL,
    };
    let mut hosts: Vec<Host> = sockets
        .into_iter()
        .enumerate()
        .map(|(slot, socket)| {
            let peers: Vec<(usize, PeerId)> = (0..players)
                .filter(|&other| other != slot)
                .map(|other| (other, ids[other]))
                .collect();
            let session = Session::new(
                Game::from_header(&header).unwrap(),
                players,
                slot,
                &peers,
                socket,
                SessionSettings::default(),
            )
            .unwrap();
            let mut host = Host::default();
            host.start_online(OnlineLoop::new(session)).unwrap();
            host.keep_confirmed(true);
            host
        })
        .collect();
    let mut seen = vec![vec![Seen::default(); players]; players];
    let mut frames = 0;
    while hosts
        .iter()
        .any(|h| h.online().unwrap().confirmed_step() < steps)
    {
        frames += 1;
        assert!(frames < 20_000, "{steps} steps are never confirmed");
        for (slot, host) in hosts.iter_mut().enumerate() {
            let input = script(slot, host.game().unwrap());
            host.update(STEP, || input).unwrap();
            let step = host.game().unwrap().step();
            for (player, one) in seen[slot].iter_mut().enumerate() {
                let on = host.player_hit_flash(player);
                assert_eq!(
                    on,
                    host.player_hit_flash(player),
                    "reading consumes nothing"
                );
                if on {
                    one.lit.insert(step);
                    one.flashes += usize::from(!one.on);
                }
                one.on = on;
                let at = hit_at(host.game().unwrap(), player);
                if at != one.hit_at && at != 0 {
                    one.found.push((step, at));
                }
                one.hit_at = at;
            }
        }
        mesh.next_tour();
        if hosts.iter().any(|h| h.game().unwrap().step() == 0) {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    for host in &hosts {
        assert_eq!(host.online_status(), Some(OnlineStatus::Running));
    }
    (hosts, seen)
}

fn toward(gap: i32) -> Horizontal {
    match gap {
        0 => Horizontal::None,
        g if g > 0 => Horizontal::Right,
        _ => Horizontal::Left,
    }
}

fn walk(horizontal: Horizontal, action: Button) -> StepInput {
    StepInput {
        direction: Direction {
            horizontal,
            ..Direction::default()
        },
        action,
        ..StepInput::default()
    }
}

/// Last Stand : J1 se place à gauche du milieu, les autres tous au même point à droite, puis J1
/// charge et relâche. Le coup chargé est actif dès le relâchement : chez les autres hôtes, qui
/// prédisent que J1 tient toujours, la touche n'est connue que par une correction.
fn charged_strike(slot: usize, game: &Game) -> StepInput {
    let step = game.step() + 1;
    let last_stand = game.as_last_stand().unwrap();
    let platform = last_stand.platform_view();
    let middle = (platform.left + platform.right) / 2 / 256;
    let x = last_stand.player_view(slot).pos.x / 256;
    let target = if slot == 0 { middle - 60 } else { middle + 30 };
    let gap = target - x;
    if step < 240 {
        walk(toward(gap / 8), Button::default())
    } else if slot == 0 && step < 243 {
        // Se tourner vers les autres avant de frapper.
        let other = last_stand.player_view(1).pos.x / 256;
        walk(toward(other - x), Button::default())
    } else if slot == 0 && (260..320).contains(&step) {
        let action = Button {
            pressed: step == 260,
            held: true,
        };
        walk(Horizontal::None, action)
    } else {
        StepInput::default()
    }
}

fn three_from(step: u32) -> BTreeSet<u32> {
    (step..step + 3).collect()
}

/// La touche de `seen`, unique, découverte au pas `.0` pour un `hit_at` `.1`.
fn the_hit(seen: &Seen) -> (u32, u32) {
    assert_eq!(seen.found.len(), 1, "one hit: {seen:?}");
    seen.found[0]
}

#[test]
fn a_charged_hit_found_late_flashes_once_for_three_steps_at_last_stand() {
    let (_, seen) = play(GameSetup::LastStand, 2, 420, charged_strike);
    let (found, at) = the_hit(&seen[1][1]);
    assert!(
        found > at,
        "the victim's host learns the hit late: {at} at {found}"
    );
    assert_eq!(seen[1][1].lit, three_from(found), "{:?}", seen[1][1]);
    assert_eq!(seen[1][1].flashes, 1);
    // Chez l'attaquant la touche est prédite à son pas, puis confirmée : un seul flash.
    let (found, at) = the_hit(&seen[0][1]);
    assert_eq!(found, at, "the local hit is predicted on time");
    assert_eq!(seen[0][1].lit, three_from(at), "{:?}", seen[0][1]);
    assert_eq!(seen[0][1].flashes, 1);
    assert_eq!((seen[0][0].flashes, seen[1][0].flashes), (0, 0), "striker");
}

#[test]
fn two_players_hit_at_the_same_step_both_flash() {
    let (_, seen) = play(GameSetup::LastStand, 3, 420, charged_strike);
    for (host, players) in seen.iter().enumerate() {
        let (first, second) = (the_hit(&players[1]), the_hit(&players[2]));
        assert_eq!(first, second, "one strike, two victims");
        for one in &players[1..] {
            assert_eq!(one.lit, three_from(first.0), "host {host}: {one:?}");
            assert_eq!(one.flashes, 1);
        }
    }
}

/// Sabre : les deux se rapprochent à `reach` px et s'arrêtent, J1 frappe, J2 avance dans la lame
/// pendant la préparation. J1, qui prédit J2 immobile, n'apprend la touche que par correction.
fn walk_into_the_blade(reach: i32, start: u32) -> impl Fn(usize, &Game) -> StepInput {
    move |slot, game| {
        let step = game.step() + 1;
        let sabre = game.as_sabre().unwrap();
        let gap = (sabre.player_view(1 - slot).pos.x - sabre.player_view(slot).pos.x) / 256;
        if (30..200).contains(&step) && gap.abs() > reach {
            walk(toward(gap), Button::default())
        } else if slot == 0 && step == 240 {
            let action = Button {
                pressed: true,
                held: true,
            };
            walk(Horizontal::None, action)
        } else if slot == 1 && (start..start + 6).contains(&step) {
            walk(toward(gap), Button::default())
        } else {
            StepInput::default()
        }
    }
}

#[test]
fn a_hit_found_late_flashes_once_for_three_steps_at_the_sabre() {
    let mut late = 0;
    for reach in [105, 115, 125, 135, 145] {
        for start in [240, 242, 244] {
            let (_, seen) = play(GameSetup::Sabre, 2, 330, walk_into_the_blade(reach, start));
            let one = &seen[0][1];
            let [(found, at)] = one.found[..] else {
                continue;
            };
            if found > at {
                late += 1;
                assert_eq!(one.lit, three_from(found), "{reach} {start}: {one:?}");
                assert_eq!(one.flashes, 1, "{reach} {start}: {one:?}");
            }
        }
    }
    assert!(late > 0, "no scripted case discovers a Sabre hit late");
}

#[test]
fn a_new_game_forgets_the_flash_marks() {
    let (mut hosts, _) = play(GameSetup::LastStand, 2, 420, charged_strike);
    let host = &mut hosts[0];
    assert!(host.hit_flashes[1] != HitFlash::default(), "it has flashed");
    host.online = None;
    assert!(host.start(Start::last_stand(2)));
    assert_eq!(host.hit_flashes, vec![HitFlash::default(); 2]);
    assert!(!host.player_hit_flash(1));
}

// Hors ligne et en relecture : rien ne change, blanc au seul pas de la touche.
#[test]
fn offline_and_in_playback_the_flash_is_the_exact_step_only() {
    let dir = std::env::temp_dir().join(format!("sb-hit-flash-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut host = Host::default();
    assert!(host.start(Start::last_stand(2)));
    // J2 ne reçoit pas d'entrée en local : J1 marche jusqu'à lui et frappe par à-coups.
    let strike = |game: &Game| {
        let step = game.step() + 1;
        let last_stand = game.as_last_stand().unwrap();
        let gap = (last_stand.player_view(1).pos.x - last_stand.player_view(0).pos.x) / 256;
        let close = gap.abs() < 70;
        let action = Button {
            pressed: close && step.is_multiple_of(40),
            held: false,
        };
        let horizontal = if close { Horizontal::None } else { toward(gap) };
        walk(horizontal, action)
    };
    let watch = |host: &Host| {
        let game = host.game().unwrap();
        let at = hit_at(game, 1);
        assert_eq!(host.player_hit_flash(1), at != 0 && at == game.step());
        usize::from(host.player_hit_flash(1))
    };
    let mut lit = 0;
    for _ in 0..600 {
        let input = strike(host.game().unwrap());
        host.update(STEP, || input).unwrap();
        lit += watch(&host);
    }
    assert!(lit > 0, "the script hits");
    crate::recording::save(host.recording().unwrap(), &dir, 1).unwrap();
    host.begin_playback(&dir).unwrap();
    let mut replayed = 0;
    for _ in 0..599 {
        host.update(STEP, StepInput::default).unwrap();
        replayed += watch(&host);
    }
    assert_eq!(replayed, lit);
    std::fs::remove_dir_all(&dir).unwrap();
}
