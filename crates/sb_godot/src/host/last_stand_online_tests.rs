//! Last Stand en ligne vu par l'hôte (spec 006, tâche 20) : N hôtes reliés en mémoire, avec du
//! retard, de la gigue et des pertes, donc de vraies prédictions fausses. Ce que chaque hôte fait
//! entendre est comparé aux événements réels, ceux de la partie rejouée d'une traite avec les
//! pas confirmés. Aucun réseau, aucun Godot.

use std::collections::BTreeSet;
use std::time::Duration;

use sb_net::transport::memory::LinkSettings;
use sb_net::transport::mesh::MemoryMesh;
use sb_net::{PeerId, Session, SessionSettings};
use sb_sim::{Button, Direction, Horizontal, MiniGame, Vertical};

use super::*;

const STEP: f64 = 1.0 / 60.0;

const LINK: LinkSettings = LinkSettings {
    delay_tours: 3,
    jitter_tours: 2,
    loss_percent: 5,
};

/// Une partie simulée à la fois : elles prennent chacune un cœur pendant des secondes, et d'autres
/// tests de la crate mesurent du temps réel.
fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Ce qu'un hôte a joué, son par son.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Heard {
    strikes: usize,
    hits: usize,
    parries: usize,
    /// Pas affiché de chaque élimination entendue, par joueur.
    eliminations: Vec<(usize, u32)>,
    shrinks: usize,
    sudden_deaths: usize,
}

struct Room {
    mesh: MemoryMesh,
    hosts: Vec<Host>,
    heard: Vec<Heard>,
    /// Flashs de touche montrés par chaque hôte, et les joueurs blancs à sa dernière image.
    flashes: Vec<usize>,
    lit: Vec<[bool; sb_sim::MAX_PLAYERS]>,
}

fn room(players: usize, seed: u64) -> Room {
    let ids: Vec<PeerId> = (0..players as u64).map(PeerId).collect();
    let quick = LinkSettings {
        loss_percent: 0,
        ..LINK
    };
    let (mesh, sockets) = MemoryMesh::new(&ids, quick, seed).unwrap();
    let header = Header {
        game: GameSetup::LastStand,
        players: players as u8,
        seed,
        checkpoint_interval: sb_replay::DEFAULT_CHECKPOINT_INTERVAL,
    };
    let hosts = sockets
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
            let online = OnlineLoop::new(session)
                .with_recording(Recording::new(header).unwrap())
                .with_smoothing(crate::duel::game_tracks);
            host.start_online(online).unwrap();
            host.keep_confirmed(true);
            host
        })
        .collect();
    Room {
        mesh,
        hosts,
        heard: vec![Heard::default(); players],
        flashes: vec![0; players],
        lit: vec![Default::default(); players],
    }
}

impl Room {
    /// Une image pour chaque hôte de `who`, avec l'entrée que `script` donne à son joueur.
    fn frame(&mut self, who: usize, script: &mut impl FnMut(usize, &LastStand) -> StepInput) {
        for (slot, host) in self.hosts.iter_mut().enumerate().take(who) {
            let input = script(slot, host.last_stand().unwrap());
            host.update(STEP, || input).unwrap();
            let heard = &mut self.heard[slot];
            for player in 0..host.sound_marks.len() {
                let mut take = |sound| usize::from(host.take_contender_sound(player, sound));
                heard.strikes += take(ContenderSound::Strike);
                heard.hits += take(ContenderSound::Hit);
                heard.parries += take(ContenderSound::Parry);
                if take(ContenderSound::Elimination) == 1 {
                    let step = host.last_stand().unwrap().step();
                    heard.eliminations.push((player, step));
                }
            }
            for (player, lit) in self.lit[slot].iter_mut().enumerate() {
                let on = host.player_hit_flash(player);
                self.flashes[slot] += usize::from(on && !*lit);
                *lit = on;
            }
            let round = host.take_match_sounds();
            heard.shrinks += usize::from(round.shrink);
            heard.sudden_deaths += usize::from(round.sudden_death);
        }
        self.mesh.next_tour();
    }

    /// Images jusqu'à `steps` pas confirmés chez tous. Une image n'est pas toujours un pas (attente
    /// conseillée, fenêtre pleine) : compter les images dépendrait de la charge de la machine.
    fn play_to(&mut self, steps: u32, script: &mut impl FnMut(usize, &LastStand) -> StepInput) {
        let all = self.hosts.len();
        for _ in 0..steps * 2 {
            let reached = |host: &Host| host.online().unwrap().confirmed_step() >= steps;
            if self.hosts.iter().all(reached) {
                return;
            }
            self.frame(all, script);
        }
        panic!("{steps} steps are not confirmed in {} frames", steps * 2);
    }

    fn synchronize(&mut self) {
        for _ in 0..20_000 {
            let all = self.hosts.len();
            self.frame(all, &mut |_, _| StepInput::default());
            let running = |host: &Host| host.online_status() == Some(OnlineStatus::Running);
            if self.hosts.iter().all(running) {
                self.mesh.set_defaults(LINK).unwrap();
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("the group never synchronized");
    }
}

/// Les événements réels de la partie de cet hôte : chaque numéro de pas distinct, d'après les pas
/// confirmés. `(coups, touches, parades, éliminations, annonces, morts subites)`.
fn real(host: &Host, players: usize, seed: u64) -> [usize; 6] {
    let mut game = LastStand::new(players, seed);
    let mut seen: [BTreeSet<(usize, u32)>; 6] = Default::default();
    let mut announced = 0;
    for step in host.peek_confirmed() {
        game.advance(&step.inputs);
        assert_eq!(game.checksum(), step.checksum);
        let contenders: Vec<_> = (0..players).map(|s| game.contender_view(s)).collect();
        for (slot, c) in contenders.iter().enumerate() {
            let hit = match last_stand_display::knocked_by_parry(&contenders, slot) {
                false if c.hit_at == game.step() => c.hit_at,
                _ => 0,
            };
            let numbers = [
                last_stand_display::strike_signal(c, false),
                hit,
                c.parried_at,
                c.eliminated_at,
            ];
            for (set, number) in seen.iter_mut().zip(numbers) {
                if number != 0 {
                    set.insert((slot, number));
                }
            }
        }
        // Une annonce que la fin de la manche coupe avant d'être confirmée (moins de 10 pas) n'a
        // pas de son : la manche est finie, rien ne rétrécira.
        let change_at = game.platform_view().change_at;
        announced = if change_at == 0 { 0 } else { announced + 1 };
        if announced == 10 {
            seen[4].insert((0, change_at));
        }
        if game.round_view().sudden_death {
            seen[5].insert((0, 1));
        }
    }
    seen.map(|set| set.len())
}

/// Chaque joueur va vers le plus proche, reste loin des bords, et frappe, charge ou pare en
/// réponse, à un rythme qui change d'un joueur à l'autre et d'un pas à l'autre.
fn fighter(slot: usize, game: &LastStand) -> StepInput {
    let step = game.step() + 1;
    let x = |s: usize| game.player_view(s).pos.x / 256;
    let near = (0..game.player_count())
        .filter(|&s| s != slot && game.contender_view(s).eliminated_at == 0)
        .min_by_key(|&s| (x(s) - x(slot)).abs());
    let Some(near) = near else {
        return StepInput::default();
    };
    let gap = x(near) - x(slot);
    let platform = game.platform_view();
    let toward = |gap: i32| {
        if gap > 0 {
            Horizontal::Right
        } else {
            Horizontal::Left
        }
    };
    let horizontal = if x(slot) < platform.left / 256 + 120 {
        Horizontal::Right
    } else if x(slot) > platform.right / 256 - 120 {
        Horizontal::Left
    } else if gap.abs() > 60 || step.is_multiple_of(11) {
        toward(gap)
    } else {
        Horizontal::None
    };
    let mix = step.wrapping_mul(2_654_435_761).rotate_left(9) ^ (slot as u32 * 977);
    let close = gap.abs() < 85;
    let threat = close && game.contender_view(near).action == sb_sim::ContenderAction::Preparation;
    let strike = close && mix.is_multiple_of(19);
    StepInput {
        direction: Direction {
            horizontal,
            vertical: match mix % 7 {
                0 => Vertical::Up,
                1 => Vertical::Down,
                _ => Vertical::None,
            },
        },
        action: Button {
            pressed: strike,
            held: strike || !mix.is_multiple_of(5),
        },
        parry: Button {
            pressed: threat && mix.is_multiple_of(3),
            held: false,
        },
        ..StepInput::default()
    }
}

// Coups, touches et parades suivent la règle de l'ADR 0011 (à la prédiction, un son par
// événement, à ses deux risques acceptés près) ; éliminations et annonces de rétrécissement, sur
// des pas confirmés, sonnent exactement une fois par événement réel, sur chaque hôte.
#[test]
fn last_stand_sounds_follow_the_real_events_under_rollback() {
    let _alone = alone();
    let players = 3;
    let (mut heard, mut truth) = ([0usize; 6], [0usize; 6]);
    let mut flashes = 0;
    let (mut replayed, mut latest) = (0, 0);
    for seed in 1..=4 {
        let mut room = room(players, seed);
        room.synchronize();
        room.play_to(1500, &mut fighter);
        flashes += room.flashes.iter().sum::<usize>();
        for (host, one) in room.hosts.iter().zip(&room.heard) {
            assert_eq!(host.online_status(), Some(OnlineStatus::Running));
            replayed += host.online().unwrap().replayed_total();
            let events = real(host, players, seed);
            assert_eq!(one.eliminations.len(), events[3], "seed {seed}: {one:?}");
            assert!(
                (events[4]..=events[4] + 1).contains(&one.shrinks),
                "seed {seed}: {events:?}, {one:?}"
            );
            for &(player, step) in &one.eliminations {
                let at = host
                    .last_stand()
                    .unwrap()
                    .contender_view(player)
                    .eliminated_at;
                assert!(step >= at, "heard at {step}, eliminated at {at}");
                latest = latest.max(step - at);
            }
            let counts = [
                one.strikes,
                one.hits,
                one.parries,
                events[3],
                one.shrinks,
                0,
            ];
            for i in 0..6 {
                heard[i] += counts[i];
                truth[i] += events[i];
            }
        }
    }
    println!("heard {heard:?}, real {truth:?}, {replayed} steps replayed, latest {latest}");
    println!("{flashes} flashes for {} real hits", truth[1]);
    assert_follows("flashes", flashes, truth[1]);
    assert!(replayed > 0, "real rollbacks");
    assert!(
        latest <= 9,
        "an elimination waits for its confirmed step only: {latest}"
    );
    assert!(
        truth[..4].iter().all(|&count| count > 0),
        "the script reaches every event: {truth:?}"
    );
    // Le réseau d'essai est dur (retard, gigue, perte) : jusqu'à 15 % de touches prédites à tort
    // ont été mesurées sur 20 passages, d'où la borne d'un quart (et deux de plus,
    // pour les événements rares).
    for (name, i) in [("strikes", 0), ("hits", 1), ("parries", 2)] {
        assert_follows(name, heard[i], truth[i]);
    }
}

fn assert_follows(name: &str, shown: usize, real: usize) {
    assert!(
        shown.abs_diff(real) <= real / 4 + 2,
        "{name}: {shown} for {real} real"
    );
}

// La même comparaison pour les flashs à 8 joueurs.
#[test]
fn last_stand_flashes_follow_the_real_hits_at_8_players() {
    let _alone = alone();
    let (players, seed) = (8, 1);
    let mut room = room(players, seed);
    room.synchronize();
    room.play_to(900, &mut fighter);
    let truth: usize = room
        .hosts
        .iter()
        .map(|host| real(host, players, seed)[1])
        .sum();
    let flashes: usize = room.flashes.iter().sum();
    println!("{flashes} flashes for {truth} real hits");
    assert!(truth > 0, "the script hits");
    assert_follows("flashes", flashes, truth);
}

// Une manche où personne ne bouge : les cinq rétrécissements et la mort subite s'annoncent une
// fois chacun, sur chaque hôte.
#[test]
fn every_shrink_and_the_sudden_death_are_announced_once() {
    let _alone = alone();
    let mut room = room(2, 1);
    room.synchronize();
    // Les deux joueurs rejoignent le milieu et y restent.
    let mut to_the_middle = |slot: usize, game: &LastStand| {
        let platform = game.platform_view();
        let gap = (platform.left + platform.right) / 2 - game.player_view(slot).pos.x;
        let horizontal = match gap / (20 * 256) {
            0 => Horizontal::None,
            n if n > 0 => Horizontal::Right,
            _ => Horizontal::Left,
        };
        StepInput {
            direction: Direction {
                horizontal,
                vertical: Vertical::None,
            },
            ..StepInput::default()
        }
    };
    room.play_to(4_260, &mut to_the_middle);
    for (host, heard) in room.hosts.iter().zip(&room.heard) {
        let events = real(host, 2, 1);
        assert_eq!(events[4..], [5, 1], "the whole round was played");
        assert_eq!((heard.shrinks, heard.sudden_deaths), (5, 1));
        assert!(heard.eliminations.is_empty());
    }
}

// Critère 38 : l'enregistrement d'un hôte est exactement ses pas confirmés, se vérifie, et la
// relecture (F6) le rejoue une fois la partie en ligne finie par un départ. Pendant la partie,
// F6 est refusé.
#[test]
fn an_online_last_stand_is_saved_then_played_back_after_a_departure() {
    let _alone = alone();
    let dir = std::env::temp_dir().join(format!("sb-last-stand-online-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut room = room(2, 3);
    room.synchronize();
    room.play_to(400, &mut fighter);
    // J2 se tait trois images : J1 a des pas prédits, pas encore confirmés.
    for _ in 0..3 {
        room.frame(1, &mut fighter);
    }
    let host = &mut room.hosts[0];
    assert!(host.begin_playback(&dir).unwrap_err().contains("F6"));
    let recording = host.recording().unwrap();
    let confirmed = host.peek_confirmed().len();
    assert_eq!(recording.step_count() as usize, confirmed);
    assert!(
        confirmed < host.game().unwrap().step() as usize,
        "predicted steps are not recorded"
    );
    let saved = crate::recording::save(recording, &dir, 1).unwrap();
    let last = host.peek_confirmed().last().unwrap().checksum;
    // La vérification de `replay-check`, points de contrôle compris.
    let run = sb_replay::verify_replay(
        &std::fs::read(&saved.path).unwrap(),
        sb_replay::Limits::UNLIMITED,
    )
    .unwrap();
    assert_eq!((run.steps as usize, run.final_state), (confirmed, last));
    assert_eq!(run.header.game, GameSetup::LastStand);

    // L'autre joueur part : la session finit après son délai (horloge manuelle ici).
    let clock = sb_net::SessionClock::manual();
    let online = host.online.as_mut().unwrap();
    online.session_mut().unwrap().set_clock(clock.clone());
    for _ in 0..60 {
        room.frame(1, &mut fighter);
    }
    clock.advance(sb_net::SessionSettings::default().disconnect_timeout + Duration::from_secs(1));
    room.frame(1, &mut fighter);
    let host = &mut room.hosts[0];
    assert_eq!(
        host.online_status(),
        Some(OnlineStatus::Disconnected { slot: 1 })
    );
    host.begin_playback(&dir).unwrap();
    assert!(host.is_replaying() && !host.is_online());
    assert_eq!(host.game_id(), Some(sb_replay::LAST_STAND_GAME_ID));
    for _ in 0..2_000 {
        if !host.is_replaying() {
            break;
        }
        host.update(STEP * 5.0, StepInput::default).unwrap();
    }
    // La fin de la relecture relance une partie locale du même jeu.
    assert!(!host.is_replaying() && !host.is_online());
    assert_eq!(host.game_id(), Some(sb_replay::LAST_STAND_GAME_ID));
    std::fs::remove_dir_all(&dir).unwrap();
}

// Spec 008, critère 29, à Last Stand : le menu ouvert ne met pas la partie en ligne en pause, ni
// chez celui qui l'ouvre, ni chez les autres.
#[test]
fn an_open_menu_never_pauses_an_online_last_stand() {
    let _alone = alone();
    let mut room = room(3, 2);
    room.synchronize();
    room.hosts[0].set_menu_open(true);
    assert!(!room.hosts[0].can_pause() && !room.hosts[0].is_paused());
    room.play_to(120, &mut |_, _| StepInput::default());
    for host in &room.hosts {
        assert_eq!(host.online_status(), Some(OnlineStatus::Running));
    }
}
