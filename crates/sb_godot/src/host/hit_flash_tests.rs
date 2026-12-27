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
        Game::Sandbox(_) | Game::Parkour(_) | Game::Hop(_) => 0,
    }
}

/// Des hôtes reliés en mémoire et ce que chacun a montré, `seen[hôte][joueur]`.
struct Table {
    mesh: MemoryMesh,
    hosts: Vec<Host>,
    seen: Vec<Vec<Seen>>,
}

fn table(setup: GameSetup, players: usize, settings: SessionSettings) -> Table {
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
    let hosts: Vec<Host> = sockets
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
                settings,
            )
            .unwrap();
            let mut host = Host::default();
            host.start_online(OnlineLoop::new(session)).unwrap();
            host.keep_confirmed(true);
            host
        })
        .collect();
    Table {
        mesh,
        hosts,
        seen: vec![vec![Seen::default(); players]; players],
    }
}

impl Table {
    /// Une image de `steps` pas pour l'hôte `slot`, puis la lecture de ses flashs.
    fn update(&mut self, slot: usize, steps: u32, script: &impl Fn(usize, &Game) -> StepInput) {
        let host = &mut self.hosts[slot];
        let input = script(slot, host.game().unwrap());
        host.update(f64::from(steps) * STEP, || input).unwrap();
        let step = host.game().unwrap().step();
        for (player, one) in self.seen[slot].iter_mut().enumerate() {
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

    /// Une image d'un pas pour chaque hôte.
    fn frame(&mut self, script: &impl Fn(usize, &Game) -> StepInput) {
        for slot in 0..self.hosts.len() {
            self.update(slot, 1, script);
        }
        self.next_tour();
    }

    /// GGRS relance ses envois sur l'horloge réelle (200 ms au plus) : tant qu'un hôte attend,
    /// le tour dure 1 ms, sinon une boucle rapide (`--release`) épuise ses images avant la
    /// relance et la partie paraît bloquée.
    fn next_tour(&mut self) {
        self.mesh.next_tour();
        if self.hosts.iter().any(Host::online_waiting) {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn confirmed(&self, steps: u32) -> bool {
        let reached = |h: &Host| h.online().unwrap().confirmed_step() >= steps;
        self.hosts.iter().all(reached)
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
    let mut table = table(setup, players, SessionSettings::default());
    let mut frames = 0;
    while !table.confirmed(steps) {
        frames += 1;
        assert!(frames < 20_000, "{steps} steps are never confirmed");
        table.frame(&script);
    }
    for host in &table.hosts {
        assert_eq!(host.online_status(), Some(OnlineStatus::Running));
    }
    (table.hosts, table.seen)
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
    let (_, seen) = play(
        GameSetup::LastStand {
            arena: sb_sim::LastStandArenaId::Flat,
        },
        2,
        420,
        charged_strike,
    );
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
    let (_, seen) = play(
        GameSetup::LastStand {
            arena: sb_sim::LastStandArenaId::Flat,
        },
        3,
        420,
        charged_strike,
    );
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
            let (_, seen) = play(
                GameSetup::Sabre {
                    arena: sb_sim::SabreArenaId::Flat,
                },
                2,
                330,
                walk_into_the_blade(reach, start),
            );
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
    let (mut hosts, _) = play(
        GameSetup::LastStand {
            arena: sb_sim::LastStandArenaId::Flat,
        },
        2,
        420,
        charged_strike,
    );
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

/// Last Stand : J1 (« P ») au milieu pare J2, venu de la gauche, puis se retourne et pare J3, qui
/// attendait loin à droite, hors de portée du premier coup, et s'est approché ensuite.
fn two_parries(slot: usize, game: &Game) -> StepInput {
    let step = game.step() + 1;
    let last_stand = game.as_last_stand().unwrap();
    let platform = last_stand.platform_view();
    let middle = (platform.left + platform.right) / 2 / 256;
    let x = |s: usize| last_stand.player_view(s).pos.x / 256;
    let target = middle + [0, -70, 250][slot];
    let press = Button {
        pressed: true,
        held: true,
    };
    let parry = StepInput {
        parry: press,
        ..StepInput::default()
    };
    match (slot, step) {
        (_, 0..240) => walk(toward((target - x(slot)) / 8), Button::default()),
        (0, 240..242) => walk(Horizontal::Left, Button::default()),
        (1, 240..242) => walk(Horizontal::Right, Button::default()),
        (1, 260) | (2, 360) => walk(Horizontal::None, press),
        (0, 264) | (0, 364) => parry,
        (0, 290..292) => walk(Horizontal::Right, Button::default()),
        (2, 290..350) if x(2) - x(0) > 75 => walk(Horizontal::Left, Button::default()),
        _ => StepInput::default(),
    }
}

// Un recul de parade reste un recul de parade quand le pareur pare de nouveau : le joueur paré
// n'a jamais été touché, il n'est jamais blanc.
#[test]
fn a_second_parry_never_flashes_the_first_parried_player() {
    let (hosts, seen) = play(
        GameSetup::LastStand {
            arena: sb_sim::LastStandArenaId::Flat,
        },
        3,
        460,
        two_parries,
    );
    for host in &hosts {
        let last_stand = host.last_stand().unwrap();
        let view = |slot| last_stand.contender_view(slot);
        let (parrier, first, second) = (view(0), view(1), view(2));
        assert_eq!(
            parrier.hit_at, 0,
            "the parrier is never touched: {parrier:?}"
        );
        assert!(
            first.hit_at != 0 && second.hit_at > first.hit_at,
            "two parries"
        );
        assert_eq!(parrier.parried_at, second.hit_at);
    }
    for (host, players) in seen.iter().enumerate() {
        for slot in [1, 2] {
            let one = &players[slot];
            assert!(one.lit.is_empty(), "host {host}, player {slot}: {one:?}");
        }
    }
}

/// La victime du coup chargé vient d'être vue blanche chez elle : la table à cet instant.
fn lit_victim(settings: SessionSettings) -> Table {
    let mut table = table(
        GameSetup::LastStand {
            arena: sb_sim::LastStandArenaId::Flat,
        },
        2,
        settings,
    );
    for _ in 0..20_000 {
        table.frame(&charged_strike);
        if table.hosts[1].player_hit_flash(1) {
            return table;
        }
    }
    panic!("the victim never flashes");
}

/// Coupe le lien, attend `silence` en temps réel (GGRS mesure ses délais sur l'horloge réelle)
/// puis donne `images` images à l'hôte `slot`.
fn silence(table: &mut Table, silence: Duration, slot: usize, images: usize) {
    table.mesh.set_end_cut(PeerId(0), true).unwrap();
    std::thread::sleep(silence);
    for _ in 0..images {
        table.update(slot, 1, &charged_strike);
    }
}

/// Lien rétabli : images jusqu'à `steps` pas confirmés.
fn restore(table: &mut Table, steps: u32) {
    table.mesh.set_end_cut(PeerId(0), false).unwrap();
    for _ in 0..2_000 {
        if table.confirmed(steps) {
            return;
        }
        table.frame(&charged_strike);
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("the group never resumed");
}

fn interrupted(host: &Host) -> bool {
    matches!(host.online_status(), Some(OnlineStatus::Interrupted { .. }))
}

// Partie interrompue (l'autre ne répond plus) : le flash se coupe, même si ses 3 pas ne sont pas
// écoulés, sinon le joueur figé resterait blanc. Au retour, la touche déjà montrée ne reflashe
// pas. Le forfait est ici à 60 s : la machine peut être lente.
#[test]
fn an_interrupted_game_cuts_the_flash_and_never_lights_it_again() {
    let mut table = lit_victim(SessionSettings::default());
    let from = *table.seen[1][1].lit.first().unwrap();
    let wait = SessionSettings::default().disconnect_notify_delay * 2;
    silence(&mut table, wait, 1, 1);
    let host = &table.hosts[1];
    assert!(interrupted(host), "{:?}", host.online_status());
    assert!(host.game().unwrap().step() < from + 3, "not merely over");
    assert!(!host.player_hit_flash(1));
    restore(&mut table, 420);
    assert_eq!(table.hosts[1].online_status(), Some(OnlineStatus::Running));
    assert_eq!(table.seen[1][1].flashes, 1, "{:?}", table.seen[1][1]);
}

// Partie finie par forfait : plus de flash.
#[test]
fn an_ended_game_cuts_the_flash() {
    let settings = SessionSettings {
        disconnect_timeout: Duration::from_secs(3),
        ..SessionSettings::default()
    };
    let mut table = lit_victim(settings);
    let from = *table.seen[1][1].lit.first().unwrap();
    // Bien au-delà du délai ; la déconnexion peut demander une seconde image.
    silence(&mut table, settings.disconnect_timeout * 2, 1, 2);
    let host = &table.hosts[1];
    assert!(
        matches!(
            host.online_status(),
            Some(OnlineStatus::Disconnected { .. })
        ),
        "{:?}",
        host.online_status()
    );
    assert!(host.game().unwrap().step() < from + 3, "not merely over");
    assert!(!host.player_hit_flash(1));
}

// Coupure juste après le relâchement : chez l'attaquant la touche arrive pendant l'interruption
// (il la prédit), chez la victime après elle (par correction). Chacun la montre une fois.
#[test]
fn a_hit_found_during_or_after_an_interruption_flashes_once() {
    let mut table = table(
        GameSetup::LastStand {
            arena: sb_sim::LastStandArenaId::Flat,
        },
        2,
        SessionSettings::default(),
    );
    for _ in 0..20_000 {
        if table.hosts[0].game().unwrap().step() >= 320 {
            break;
        }
        table.frame(&charged_strike);
    }
    let reached = table.hosts[0].game().unwrap().step();
    assert!(reached >= 320, "stopped before the strike: {reached}");
    for seen in &table.seen {
        assert!(seen[1].found.is_empty(), "cut before the hit: {seen:?}");
    }
    let wait = SessionSettings::default().disconnect_notify_delay * 2;
    silence(&mut table, wait, 0, 4);
    assert!(interrupted(&table.hosts[0]));
    assert_eq!(table.seen[0][1].found.len(), 1, "hit while interrupted");
    assert_eq!(table.seen[0][1].flashes, 0);
    restore(&mut table, 420);
    for (host, seen) in table.seen.iter().enumerate() {
        assert_eq!(seen[1].flashes, 1, "host {host}: {:?}", seen[1]);
    }
    let (found, at) = the_hit(&table.seen[1][1]);
    assert!(found > at, "the victim learns it late: {at} at {found}");
}

// Un hôte dont les images font 4 pas : la touche est déjà derrière le pas affiché quand il la
// lit, il la montre quand même, une fois.
#[test]
fn several_steps_in_one_frame_still_show_the_hit_once() {
    let mut table = table(
        GameSetup::LastStand {
            arena: sb_sim::LastStandArenaId::Flat,
        },
        2,
        SessionSettings::default(),
    );
    let mut tour = 0;
    while !table.confirmed(420) {
        tour += 1;
        assert!(tour < 20_000, "never confirmed");
        table.update(0, 1, &charged_strike);
        if tour % 4 == 0 {
            table.update(1, 4, &charged_strike);
        }
        table.next_tour();
    }
    let one = &table.seen[1][1];
    let (found, at) = the_hit(one);
    assert!(found > at + 1, "{at} seen at {found}");
    assert!(one.lit.contains(&found), "{one:?}");
    assert_eq!(one.flashes, 1, "{one:?}");
}

// La première touche d'une manche suivante flashe : le repère de la manche d'avant ne la tait pas.
#[test]
fn the_first_hit_of_the_next_round_flashes_at_the_sabre() {
    let strikes = |slot: usize, game: &Game| {
        let step = game.step() + 1;
        let sabre = game.as_sabre().unwrap();
        let gap = (sabre.player_view(1 - slot).pos.x - sabre.player_view(slot).pos.x) / 256;
        if slot != 0 {
            StepInput::default()
        } else if gap.abs() > 100 {
            walk(toward(gap), Button::default())
        } else {
            let action = Button {
                pressed: step.is_multiple_of(40),
                held: false,
            };
            walk(Horizontal::None, action)
        }
    };
    let (hosts, seen) = play(
        GameSetup::Sabre {
            arena: sb_sim::SabreArenaId::Flat,
        },
        2,
        1500,
        strikes,
    );
    // La manche de chaque touche, sur la partie rejouée avec les pas confirmés.
    let mut game = Sabre::new(2, 1);
    let mut rounds = std::collections::BTreeMap::new();
    for step in hosts[0].peek_confirmed() {
        game.advance(&step.inputs);
        let at = game.fighter_view(1).hit_at;
        if at == game.step() {
            rounds.entry(game.match_view().round).or_insert(at);
        }
    }
    assert!(rounds.len() >= 2, "two rounds with a hit: {rounds:?}");
    for (host, players) in seen.iter().enumerate() {
        let one = &players[1];
        for &first in rounds.values() {
            let found = one.found.iter().find(|&&(_, at)| at == first).unwrap().0;
            assert!(one.lit.contains(&found), "host {host}, {first}: {one:?}");
        }
    }
}
