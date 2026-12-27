//! Last Stand en ligne vu par l'hôte (spec 006, tâche 20) : N hôtes reliés en mémoire, avec du
//! retard, de la gigue et des pertes, donc de vraies prédictions fausses. Ce que chaque hôte fait
//! entendre est comparé aux événements réels, ceux de la partie rejouée d'une traite avec les
//! pas confirmés. Aucun réseau, aucun Godot.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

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
pub(super) fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Temps réel laissé à une partie simulée, large : seule une partie vraiment arrêtée l'atteint.
pub(super) const DEADLINE: Duration = Duration::from_secs(120);

/// Plus long arrêt admis d'une partie : bien plus que la relance de GGRS (200 ms).
const LONGEST_WAIT: Duration = Duration::from_secs(5);

/// Aucun hôte n'est resté arrêté longtemps, même si la partie est repartie ensuite.
pub(super) fn assert_never_frozen(hosts: &[Host]) {
    for (slot, host) in hosts.iter().enumerate() {
        let wait = host.online().unwrap().counters().unwrap().longest_wait;
        assert!(wait < LONGEST_WAIT, "host {slot} was frozen for {wait:?}");
    }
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
    /// Chez chaque hôte, chaque changement du repère de flash, dans l'ordre.
    marks: Vec<Vec<MarkChange>>,
}

/// Le repère de flash d'un joueur a changé chez un hôte.
#[derive(Clone, Copy, Debug)]
struct MarkChange {
    player: usize,
    before: u32,
    mark: u32,
    /// Le joueur s'est allumé à ce changement.
    lit: bool,
    /// Dernier pas confirmé de l'hôte à ce moment.
    confirmed: u32,
}

fn room(players: usize, seed: u64) -> Room {
    room_in(players, seed, sb_sim::LastStandArenaId::Flat)
}

fn room_in(players: usize, seed: u64, arena: sb_sim::LastStandArenaId) -> Room {
    let ids: Vec<PeerId> = (0..players as u64).map(PeerId).collect();
    let quick = LinkSettings {
        loss_percent: 0,
        ..LINK
    };
    let (mesh, sockets) = MemoryMesh::new(&ids, quick, seed).unwrap();
    let header = Header {
        game: GameSetup::LastStand { arena },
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
        marks: vec![Vec::new(); players],
    }
}

impl Room {
    /// Une image pour chaque hôte de `who`, avec l'entrée que `script` donne à son joueur.
    fn frame(&mut self, who: usize, script: &mut impl FnMut(usize, &LastStand) -> StepInput) {
        for (slot, host) in self.hosts.iter_mut().enumerate().take(who) {
            let input = script(slot, host.last_stand().unwrap());
            let before: Vec<_> = host.hit_flashes.iter().map(HitFlash::probe).collect();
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
            let confirmed = host.online().unwrap().confirmed_step();
            for (player, (flash, old)) in host.hit_flashes.iter().zip(before).enumerate() {
                let (mark, from) = flash.probe();
                let lit = from != 0 && from != old.1;
                if lit || mark != old.0 {
                    self.marks[slot].push(MarkChange {
                        player,
                        before: old.0,
                        mark,
                        lit,
                        confirmed,
                    });
                }
            }
            let round = host.take_match_sounds();
            heard.shrinks += usize::from(round.shrink);
            heard.sudden_deaths += usize::from(round.sudden_death);
        }
        self.mesh.next_tour();
    }

    /// Images jusqu'à `steps` pas confirmés chez tous, sans limite en images : fenêtres pleines des
    /// deux côtés, plus rien ne part avant la relance de GGRS, 200 ms d'horloge réelle, et une boucle
    /// rapide y passe des centaines d'images (876 mesurées). La limite est donc en temps réel.
    fn play_to(&mut self, steps: u32, script: &mut impl FnMut(usize, &LastStand) -> StepInput) {
        let all = self.hosts.len();
        let start = Instant::now();
        while start.elapsed() < DEADLINE {
            let reached = |host: &Host| host.online().unwrap().confirmed_step() >= steps;
            if self.hosts.iter().all(reached) {
                assert_never_frozen(&self.hosts);
                return;
            }
            self.frame(all, script);
            if self.hosts.iter().any(Host::online_waiting) {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        panic!("{steps} steps are not confirmed in {DEADLINE:?}");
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
    real_events(host, players, seed).map(|set| set.len())
}

/// Les mêmes événements, chacun `(joueur, pas)`.
fn real_events(host: &Host, players: usize, seed: u64) -> [BTreeSet<(usize, u32)>; 6] {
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
    seen
}

/// Chaque allumage et chaque touche réelle rangés dans une catégorie.
#[derive(Debug, Default)]
struct Sorted {
    /// Touches réelles allumées à leur pas exact.
    exact: usize,
    /// Touches réelles allumées sous un autre numéro, à 8 pas au plus, avant sa correction.
    moved: usize,
    /// Touches réelles sans flash à elles : à 8 pas ou moins de la précédente (limite de la règle).
    within_window: usize,
    /// Allumages d'un numéro encore prédit, ensuite annulé par une correction.
    cancelled: usize,
    /// Allumages d'un numéro au-delà du dernier pas confirmé de la partie : non jugeables.
    unsettled: usize,
    /// Ce que rien n'explique.
    unexplained: Vec<String>,
}

fn near(a: u32, b: u32) -> bool {
    a.abs_diff(b) <= crate::smoothing::SIGNAL_WINDOW_STEPS
}

fn sort_flashes(
    host: &Host,
    changes: &[MarkChange],
    players: usize,
    seed: u64,
    sorted: &mut Sorted,
) {
    let real = &real_events(host, players, seed)[1];
    let last = host.peek_confirmed().last().map_or(0, |s| s.step);
    let lit = || changes.iter().filter(|c| c.lit);
    for &(player, at) in real {
        let lightings: Vec<usize> = (0..changes.len())
            .filter(|&i| {
                let c = changes[i];
                c.lit && c.player == player && c.mark == at
            })
            .collect();
        if lightings.is_empty() {
            let close = |c: &&MarkChange| c.player == player && near(c.mark, at);
            if lit()
                .filter(close)
                .any(|c| !real.contains(&(player, c.mark)))
            {
                sorted.moved += 1;
            } else if lit().any(|c| close(&c))
                || changes.iter().any(|c| {
                    c.player == player && c.mark == at && c.before != 0 && near(c.before, at)
                })
            {
                sorted.within_window += 1;
            } else {
                sorted
                    .unexplained
                    .push(format!("J{player} hit at {at}: never lit"));
            }
            continue;
        }
        sorted.exact += 1;
        // Annulée puis rétablie, elle ne se rallume pas : le repère reste (ADR 0011).
        if lightings.len() > 1 {
            sorted.unexplained.push(format!(
                "J{player} hit at {at}: lit {} times",
                lightings.len()
            ));
        }
    }
    for c in lit().filter(|c| !real.contains(&(c.player, c.mark))) {
        if c.mark > last {
            sorted.unsettled += 1;
        } else if c.mark > c.confirmed {
            sorted.cancelled += 1;
        } else {
            sorted
                .unexplained
                .push(format!("lit for a confirmed step without a hit: {c:?}"));
        }
    }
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
    let mut sorted = Sorted::default();
    let (mut replayed, mut latest) = (0, 0);
    for seed in 1..=4 {
        let mut room = room(players, seed);
        room.synchronize();
        room.play_to(1500, &mut fighter);
        for (host, changes) in room.hosts.iter().zip(&room.marks) {
            sort_flashes(host, changes, players, seed, &mut sorted);
        }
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
    assert_sorted(&sorted, truth[1]);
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

/// Chaque touche réelle est dans une catégorie, et rien n'est inexpliqué.
fn assert_sorted(sorted: &Sorted, truth: usize) {
    println!("{truth} real hits: {sorted:?}");
    assert!(sorted.unexplained.is_empty(), "{sorted:#?}");
    assert_eq!(
        sorted.exact + sorted.moved + sorted.within_window,
        truth,
        "{sorted:?}"
    );
    assert!(sorted.exact > 0, "{sorted:?}");
}

// Le même tri des flashs à 8 joueurs.
#[test]
fn last_stand_flashes_follow_the_real_hits_at_8_players() {
    let _alone = alone();
    let (players, seed) = (8, 1);
    let mut room = room(players, seed);
    room.synchronize();
    room.play_to(900, &mut fighter);
    let mut sorted = Sorted::default();
    let mut truth = 0;
    for (host, changes) in room.hosts.iter().zip(&room.marks) {
        sort_flashes(host, changes, players, seed, &mut sorted);
        truth += real(host, players, seed)[1];
    }
    assert!(truth > 0, "the script hits");
    assert_sorted(&sorted, truth);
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

// La limite en temps réel de `play_to` est large : une partie figée 6 s puis repartie la respecte,
// et doit échouer quand même. J2 se tait, la fenêtre de J1 se remplit, l'horloge de J1 avance.
#[test]
#[should_panic(expected = "host 0 was frozen for 6")]
fn a_game_frozen_then_resumed_does_not_pass() {
    let _alone = alone();
    let mut room = room(2, 1);
    room.synchronize();
    room.play_to(60, &mut fighter);
    let clock = sb_net::SessionClock::manual();
    let online = room.hosts[0].online.as_mut().unwrap();
    online.session_mut().unwrap().set_clock(clock.clone());
    for _ in 0..30 {
        room.frame(1, &mut fighter);
    }
    clock.advance(Duration::from_secs(6));
    room.play_to(120, &mut fighter);
}

// Critère 38 : l'enregistrement d'un hôte est exactement ses pas confirmés, se vérifie, et la
// relecture (F6) le rejoue une fois la partie en ligne finie par un départ. Pendant la partie,
// F6 est refusé.
#[test]
fn an_online_last_stand_is_saved_then_played_back_after_a_departure() {
    saved_then_played_back(sb_sim::LastStandArenaId::Flat, None);
}

// Spec 016 : sur une autre arène, le relevé la nomme, et la partie locale relancée après la
// relecture la garde.
#[test]
fn an_online_arena_is_named_in_the_report_and_kept_after_the_playback() {
    saved_then_played_back(sb_sim::LastStandArenaId::HangingRoof, Some("hanging_roof"));
}

fn saved_then_played_back(arena: sb_sim::LastStandArenaId, name: Option<&str>) {
    let _alone = alone();
    let dir = std::env::temp_dir().join(format!(
        "sb-last-stand-online-{}-{}",
        arena as u8,
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut room = room_in(2, 3, arena);
    room.synchronize();
    room.play_to(400, &mut fighter);
    let report = room.hosts[0].online_report().unwrap();
    let line = report.lines().find(|line| line.starts_with("arena "));
    assert_eq!(line, name.map(|n| format!("arena {n}")).as_deref());
    assert!(report.starts_with("game last_stand\n"), "{report}");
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
    assert_eq!(run.header.game, GameSetup::LastStand { arena });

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
    // La fin de la relecture relance une partie locale du même jeu, sur la même arène.
    assert!(!host.is_replaying() && !host.is_online());
    assert_eq!(host.game_id(), Some(sb_replay::LAST_STAND_GAME_ID));
    assert_eq!(host.arena_number(), arena as u8);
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

/// Les vues de 3 joueurs où J2 a reculé au pas `hit_at` par l'action de `by`, et où J1 a paré pour
/// la dernière fois au pas `parried_at`.
fn knocked(hit_at: u32, by: usize, parried_at: u32) -> Vec<sb_sim::ContenderView> {
    let game = LastStand::new(3, 1);
    let mut contenders: Vec<_> = (0..3).map(|slot| game.contender_view(slot)).collect();
    contenders[1].hit_at = hit_at;
    contenders[1].hit_by = 1 << by;
    contenders[0].parried_at = parried_at;
    contenders
}

/// À quelles images J2 fait entendre une touche, d'après les vues affichées l'une après l'autre.
fn hits_heard(host: &Host, shown: &[Vec<sb_sim::ContenderView>]) -> Vec<usize> {
    let mut mark = 0;
    (0..shown.len())
        .filter(|&i| host.hit_due(&mut mark, &shown[i], 1))
        .collect()
}

// Un recul de parade n'a pas de son de touche et ne retient pas le repère : prédit puis annulé, il
// ne rend pas muette la vraie touche qui le suit de près (J1 est le pareur, J3 l'autre attaquant).
#[test]
fn a_cancelled_parry_knockback_does_not_silence_the_real_hit_after_it() {
    let room = room(3, 1);
    let first = || knocked(129, 2, 0);
    let shown = [first(), knocked(189, 0, 189), first(), knocked(195, 2, 0)];
    assert_eq!(hits_heard(&room.hosts[0], &shown), [0, 3]);
}

#[test]
fn a_parry_knockback_never_sounds_like_a_hit() {
    let room = room(3, 1);
    let mut local = Host::default();
    assert!(local.start(Start::last_stand(3)));
    for host in [&room.hosts[0], &local] {
        // Le recul reste affiché, puis J1 pare de nouveau, contre quelqu'un d'autre.
        let parry = || knocked(189, 0, 189);
        let shown = [parry(), parry(), knocked(189, 0, 240), knocked(189, 0, 240)];
        assert_eq!(hits_heard(host, &shown), [] as [usize; 0]);
        // Une vraie touche sonne une fois, même si son auteur pare ensuite.
        let shown = [knocked(189, 0, 0), knocked(189, 0, 0), knocked(189, 0, 240)];
        assert_eq!(hits_heard(host, &shown), [0]);
    }
}

// En ligne, une correction change la nature du même recul : la touche sonne quand elle apparaît,
// une seule fois, et la parade jamais.
#[test]
fn a_requalified_knockback_sounds_once_and_only_as_a_hit() {
    let room = room(3, 1);
    let (parry, hit) = (|| knocked(189, 0, 189), || knocked(189, 0, 0));
    let heard = |shown: &[_]| hits_heard(&room.hosts[0], shown);
    assert_eq!(heard(&[parry(), hit(), hit()]), [1]);
    assert_eq!(heard(&[hit(), parry(), parry()]), [0]);
    assert_eq!(heard(&[parry(), hit(), parry(), hit()]), [1]);
}
