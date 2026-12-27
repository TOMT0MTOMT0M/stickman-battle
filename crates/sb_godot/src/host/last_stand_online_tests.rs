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
pub(super) fn alone() -> std::sync::MutexGuard<'static, ()> {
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
    charges: usize,
    full_charges: usize,
    parries_missed: usize,
    ledges: usize,
    victories: usize,
    dings: usize,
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
                heard.charges += take(ContenderSound::Charge);
                heard.full_charges += take(ContenderSound::FullCharge);
                heard.parries_missed += take(ContenderSound::ParryMissed);
                heard.ledges += take(ContenderSound::Ledge);
                if take(ContenderSound::Elimination) == 1 {
                    heard.dings += usize::from(host.elimination_by_hit(player));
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
            if round.victory {
                heard.victories += 1;
                let over_at = host.last_stand().unwrap().round_view().over_at;
                assert!((1..=confirmed).contains(&over_at), "{over_at}, {confirmed}");
            }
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

/// Nombre de sortes d'événements comparées. Dans l'ordre : coups, touches, parades, éliminations,
/// annonces, morts subites, charges, charges pleines, parades ratées, accroches, victoires, dings.
const KINDS: usize = 12;

/// Les événements réels de la partie de cet hôte : chaque numéro de pas distinct, d'après les pas
/// confirmés, par sorte (`KINDS`).
fn real(host: &Host, players: usize, seed: u64) -> [usize; KINDS] {
    real_events(host, players, seed).map(|set| set.len())
}

/// Les mêmes événements, chacun `(joueur, pas)`.
fn real_events(host: &Host, players: usize, seed: u64) -> [BTreeSet<(usize, u32)>; KINDS] {
    let mut game = LastStand::new(players, seed);
    let mut seen: [BTreeSet<(usize, u32)>; KINDS] = Default::default();
    let mut announced = 0;
    let pushes = |game: &LastStand, slot| game.contender_view(slot).pushes;
    for step in host.peek_confirmed() {
        let before: Vec<_> = (0..players).map(|s| pushes(&game, s)).collect();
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
            // Le ding d'après la poussée que la simulation vient de donner à un auteur du coup.
            let pushed =
                (0..players).any(|s| c.hit_by & (1 << s) != 0 && pushes(&game, s) > before[s]);
            if c.eliminated_at == game.step() && pushed {
                seen[11].insert((slot, c.eliminated_at));
            }
            let round = game.round_view();
            let numbers = [
                last_stand_display::charge_signal(c, &round),
                last_stand_display::full_charge_signal(c, &round),
                last_stand_display::parry_missed_signal(c),
                c.ledge_since,
            ];
            for (set, number) in seen[6..].iter_mut().zip(numbers) {
                if number != 0 {
                    set.insert((slot, number));
                }
            }
        }
        if game.round_view().over_at != 0 {
            seen[10].insert((0, game.round_view().over_at));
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
    /// Touches réelles reçues au pas même de la chute : le joueur n'est plus dessiné, rien ne flashe.
    undrawn: usize,
    /// Secondes allumages d'une touche annulée puis rétablie.
    relit: usize,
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
    let events = real_events(host, players, seed);
    let (real, eliminated) = (&events[1], &events[3]);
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
            } else if eliminated.contains(&(player, at)) {
                sorted.undrawn += 1;
            } else {
                sorted
                    .unexplained
                    .push(format!("J{player} hit at {at}: never lit"));
            }
            continue;
        }
        sorted.exact += 1;
        // Rallumé : le repère doit être redescendu quand la touche était encore prédite.
        for pair in lightings.windows(2) {
            let cancelled = changes[pair[0] + 1..pair[1]].iter().any(|c| {
                c.player == player && c.mark < at && !near(c.mark, at) && c.confirmed < at
            });
            if cancelled {
                sorted.relit += 1;
            } else {
                sorted
                    .unexplained
                    .push(format!("J{player} hit at {at}: lit twice"));
            }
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

/// Des charges et des parades à l'écart des autres, puis la fin de la manche (spec 012, critère 18).
/// Chacun gagne sa place, loin des coups des autres, et enchaîne des charges nettes de 5, 20 et 45
/// pas, loin des seuils de 10 et de 36, et des parades dans le vide. J2 puis J3 sortent de la
/// plateforme, s'accrochent au rebord, lâchent et tombent.
fn soloist(seed: u64) -> impl FnMut(usize, &LastStand) -> StepInput {
    #[derive(Clone, Copy, Default)]
    struct Plan {
        /// Images pendant lesquelles Action reste tenue.
        hold: u32,
        /// Images libres avant le geste suivant.
        rest: u32,
        /// Gestes déjà faits.
        done: usize,
    }
    let mut plans = [Plan::default(); 3];
    move |slot, game| {
        let step = game.step() + 1;
        let v = game.player_view(slot);
        let platform = game.platform_view();
        let side = [0, -1, 1][slot];
        let half = v.body_size.x / 2;
        let outside = v.pos.x + half < platform.left || v.pos.x - half > platform.right;
        let gap = (platform.left + platform.right) / 2 + side * 300 * 256 - v.pos.x;
        // Assez tôt pour que la manche finisse avant l'annonce du pas 1140.
        let leaves = step >= [u32::MAX, 750, 900][slot];
        let way = match (leaves, outside) {
            (true, true) => -side,
            (true, false) => side,
            (false, _) => gap / (20 * 256),
        };
        let mut input = StepInput::default();
        input.direction.horizontal = match way.signum() {
            1 => Horizontal::Right,
            -1 => Horizontal::Left,
            _ => Horizontal::None,
        };
        let plan = &mut plans[slot];
        let neutral = game.contender_view(slot).action == sb_sim::ContenderAction::Neutral;
        if plan.hold > 0 {
            plan.hold -= 1;
            input.action.held = true;
        } else if neutral && step > 100 && !leaves {
            if plan.rest > 0 {
                plan.rest -= 1;
                return input;
            }
            let press = Button {
                pressed: true,
                held: true,
            };
            match [5, 20, 45, 0][plan.done % 4] {
                0 => input.parry = press,
                hold => {
                    input.action = press;
                    plan.hold = hold - 1;
                }
            }
            plan.done += 1;
            // Plus que le retard des entrées : l'état affiché montre alors le geste.
            plan.rest = 8 + (seed as u32 * 7 + slot as u32 * 5 + plan.done as u32 * 3) % 11;
        }
        input
    }
}

/// Ce que des manches à 3 ont fait entendre, et ce qui s'y est vraiment passé, tous hôtes et toutes
/// graines ensemble.
#[derive(Default)]
struct Compared {
    heard: [usize; KINDS],
    truth: [usize; KINDS],
    sorted: Sorted,
    replayed: u64,
    /// Plus long retard d'une élimination entendue sur son pas.
    latest: u32,
}

/// Joue quatre manches à 3, et vérifie ce qui est exact chez chaque hôte : éliminations, dings,
/// victoires et annonces, qui attendent un pas confirmé.
fn compared<S: FnMut(usize, &LastStand) -> StepInput>(script: impl Fn(u64) -> S) -> Compared {
    let players = 3;
    let mut all = Compared::default();
    for seed in 1..=4 {
        let mut room = room(players, seed);
        room.synchronize();
        room.play_to(1500, &mut script(seed));
        for (host, changes) in room.hosts.iter().zip(&room.marks) {
            sort_flashes(host, changes, players, seed, &mut all.sorted);
        }
        for (host, one) in room.hosts.iter().zip(&room.heard) {
            assert_eq!(host.online_status(), Some(OnlineStatus::Running));
            all.replayed += host.online().unwrap().replayed_total();
            let events = real(host, players, seed);
            assert_eq!(one.eliminations.len(), events[3], "seed {seed}: {one:?}");
            assert_eq!(one.dings, events[11], "seed {seed}: {one:?}");
            assert_eq!(one.victories, events[10], "seed {seed}: {one:?}");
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
                all.latest = all.latest.max(step - at);
            }
            let counts = [
                one.strikes,
                one.hits,
                one.parries,
                events[3],
                one.shrinks,
                0,
                one.charges,
                one.full_charges,
                one.parries_missed,
                one.ledges,
                one.victories,
                one.dings,
            ];
            for i in 0..KINDS {
                all.heard[i] += counts[i];
                all.truth[i] += events[i];
            }
        }
    }
    println!(
        "heard {:?}, real {:?}, {} steps replayed, latest {}",
        all.heard, all.truth, all.replayed, all.latest
    );
    assert_sorted(&all.sorted, all.truth[1]);
    assert!(all.replayed > 0, "real rollbacks");
    assert!(
        all.latest <= 9,
        "an elimination waits for its confirmed step only: {}",
        all.latest
    );
    all
}

// Coups, touches, parades, charges, charges pleines, parades ratées et accroches suivent la règle de
// l'ADR 0011 (à la prédiction, un son par événement, à ses deux risques acceptés près) ;
// éliminations, dings, annonces de rétrécissement et victoire, sur des pas confirmés, sonnent
// exactement une fois par événement réel, sur chaque hôte.
#[test]
fn last_stand_sounds_follow_the_real_events_under_rollback() {
    let _alone = alone();
    // Une mêlée, puis des charges à l'écart : à elles deux, elles atteignent chaque événement.
    let melee = compared(|_| fighter);
    let solo = compared(soloist);
    assert!(
        melee.truth[..4].iter().all(|&count| count > 0) && melee.truth[11] > 0,
        "the melee strikes, hits, parries and makes fall: {:?}",
        melee.truth
    );
    assert!(
        solo.truth[6..11].iter().all(|&count| count > 0) && solo.truth[4] > 0,
        "the solo reaches the other events: {:?}",
        solo.truth
    );
    assert_eq!(solo.truth[10], 12, "every round ends, on every host");
    assert!(solo.truth[11] < solo.truth[3], "a fall without a hit");
    // Le réseau d'essai est dur (retard, gigue, perte) : jusqu'à 15 % de touches prédites à tort
    // ont été mesurées sur 20 passages, d'où la borne d'un quart (et deux de plus,
    // pour les événements rares).
    for (name, i) in [("strikes", 0), ("hits", 1), ("parries", 2)] {
        assert_follows(name, melee.heard[i], melee.truth[i]);
    }
    // Les charges nettes de `soloist`, mesurées sur 20 passages : 8 à 16 charges entendues en trop
    // pour 276 réelles (3 à 6 %), d'où la borne d'un dixième ; aucun écart pour les 132 charges
    // pleines, les 120 parades ratées et les 24 accroches, d'où deux au plus. Le réseau prédit un
    // bouton toujours tenu : un appui relâché avant 10 pas peut faire un faux départ. Dans la mêlée,
    // où Action est tenue et lâchée au hasard, c'est deux à cinq bruits par vraie charge : rien n'y est
    // borné.
    for (name, i, allowed) in [
        ("charges", 6, solo.truth[6] / 10),
        ("full charges", 7, 2),
        ("missed parries", 8, 2),
        ("ledge grabs", 9, 2),
    ] {
        let (shown, real) = (solo.heard[i], solo.truth[i]);
        assert!(
            shown.abs_diff(real) <= allowed,
            "{name}: {shown} for {real} real, {allowed} allowed"
        );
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
        sorted.exact + sorted.moved + sorted.within_window + sorted.undrawn,
        truth,
        "{sorted:?}"
    );
    assert!(truth == 0 || sorted.exact > 0, "{sorted:?}");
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
        assert_eq!(events[4..6], [5, 1], "the whole round was played");
        assert_eq!((heard.shrinks, heard.sudden_deaths), (5, 1));
        assert!(heard.eliminations.is_empty());
    }
}

// Spec 012, critère 14 : une fin de manche encore prédite ne joue pas la victoire et n'arrête pas la
// musique ; une fois confirmée, une seule victoire. Une session ouverte ensuite dans le même hôte,
// comme pour une revanche, repart avec des repères neufs.
#[test]
fn a_predicted_end_waits_for_its_confirmed_step() {
    let _alone = alone();
    let mut room = room(2, 1);
    room.synchronize();
    // J1 court dans le vide ; J2 ne bouge pas.
    let mut falls = |slot: usize, _: &LastStand| StepInput {
        direction: Direction {
            horizontal: if slot == 0 {
                Horizontal::Left
            } else {
                Horizontal::None
            },
            ..Direction::default()
        },
        ..StepInput::default()
    };
    // Juste avant la chute, J2 se tait : J1 la voit sans pouvoir la confirmer.
    let feet = |host: &Host| host.last_stand().unwrap().player_view(0).pos.y / 256;
    while feet(&room.hosts[0]) < 960 {
        assert!(room.hosts[0].last_stand().unwrap().step() < 590);
        room.frame(2, &mut falls);
    }
    for _ in 0..12 {
        room.frame(1, &mut falls);
    }
    let host = &room.hosts[0];
    let over_at = host.last_stand().unwrap().round_view().over_at;
    assert!(over_at > host.online_confirmed_steps(), "only predicted");
    assert!(!host.last_stand_over_settled());
    assert_eq!(room.heard[0].victories, 0);
    assert!(room.heard[0].eliminations.is_empty());
    room.play_to(over_at + 30, &mut falls);
    for (host, heard) in room.hosts.iter().zip(&room.heard) {
        assert!(host.last_stand_over_settled());
        assert_eq!((heard.victories, heard.eliminations.len()), (1, 1));
    }

    let other = room.hosts[1].online.take().unwrap();
    let host = &mut room.hosts[0];
    super::last_stand_sound_tests::wear_marks(host);
    host.install_online(other);
    super::last_stand_sound_tests::assert_fresh_marks(host, "an online rematch");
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
