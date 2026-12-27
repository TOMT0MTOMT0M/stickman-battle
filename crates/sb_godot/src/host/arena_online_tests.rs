//! Sons et flashs en ligne sur les deux arènes à étages (spec 016 ; ADR 0011) :
//! `last_stand_online_tests.rs` et `online_loop.rs` ne les comparent aux événements réels que sur
//! l'arène plate. Des hôtes reliés en mémoire, avec du retard, de la gigue et des pertes ; ce que
//! chacun fait entendre et montre est comparé à la partie rejouée d'une traite avec ses pas
//! confirmés, sur la même arène.
//!
//! Le script amène les joueurs à l'étage : chaque test exige de vraies touches et de vrais
//! atterrissages là-haut, sinon il ne dirait rien de plus que l'arène plate.
//! Aucun réseau, aucun Godot.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use sb_net::transport::memory::LinkSettings;
use sb_net::transport::mesh::MemoryMesh;
use sb_net::{PeerId, Session, SessionSettings};
use sb_sim::{Button, Horizontal, LastStandArenaId, MiniGame, Pose, SabreArenaId};

use super::*;
use crate::smoothing::SIGNAL_WINDOW_STEPS;

const STEP: f64 = 1.0 / 60.0;
const PX: i32 = 256;

const LINK: LinkSettings = LinkSettings {
    delay_tours: 3,
    jitter_tours: 2,
    loss_percent: 5,
};

/// Une partie simulée à la fois, comme dans `last_stand_online_tests.rs`.
fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Un son d'un joueur, ou de la manche (joueur 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Sound {
    Strike,
    Hit,
    Parry,
    Elimination,
    Jump,
    Landing,
    Ready,
    Start,
    End,
    Over,
    Shrink,
}

/// Ce qu'un hôte a fait entendre.
type Heard = BTreeMap<Sound, usize>;
/// Les événements réels : `(son, joueur, pas)`.
type Real = BTreeSet<(Sound, usize, u32)>;

fn count(real: &Real, sound: Sound) -> usize {
    real.iter().filter(|event| event.0 == sound).count()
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

struct Table {
    header: Header,
    mesh: MemoryMesh,
    hosts: Vec<Host>,
    heard: Vec<Heard>,
    /// Repères des sons que `display.rs` lit par `signal_due`, `[hôte][joueur]`.
    marks: Vec<Vec<BTreeMap<Sound, u32>>>,
    flashes: Vec<Vec<MarkChange>>,
}

/// Les numéros des sons d'un joueur que `display.rs` donne à `signal_due` : les déplacements dans
/// les deux jeux, les actions au Sabre seulement (Last Stand passe par `take_contender_sound`).
fn signals(game: &Game, slot: usize) -> Vec<(Sound, u32)> {
    let view = game.view(slot);
    let mut signals = vec![
        (Sound::Jump, crate::view::jump_signal(&view)),
        (Sound::Landing, crate::view::landing_signal(&view)),
    ];
    if let Some(sabre) = game.as_sabre() {
        let f = sabre.fighter_view(slot);
        let elimination = crate::view::elimination_signal(&f, &sabre.match_view());
        signals.extend([
            (Sound::Strike, crate::view::attack_signal(&f)),
            (Sound::Hit, f.hit_at),
            (Sound::Parry, f.parried_at),
            (Sound::Elimination, elimination),
        ]);
    }
    signals
}

impl Table {
    fn new(game: GameSetup, players: usize, seed: u64) -> Self {
        let ids: Vec<PeerId> = (0..players as u64).map(PeerId).collect();
        let quick = LinkSettings {
            loss_percent: 0,
            ..LINK
        };
        let (mesh, sockets) = MemoryMesh::new(&ids, quick, seed).unwrap();
        let header = Header {
            game,
            players: players as u8,
            seed,
            checkpoint_interval: sb_replay::DEFAULT_CHECKPOINT_INTERVAL,
        };
        let host = |(slot, socket)| {
            let peers: Vec<(usize, PeerId)> = (0..players)
                .filter(|&other| other != slot)
                .map(|other| (other, ids[other]))
                .collect();
            let game = Game::from_header(&header).unwrap();
            let settings = SessionSettings::default();
            let session = Session::new(game, players, slot, &peers, socket, settings).unwrap();
            let mut host = Host::default();
            let online = OnlineLoop::new(session).with_smoothing(crate::duel::game_tracks);
            host.start_online(online).unwrap();
            host.keep_confirmed(true);
            host
        };
        let mut table = Table {
            hosts: sockets.into_iter().enumerate().map(host).collect(),
            header,
            mesh,
            heard: vec![Heard::default(); players],
            marks: vec![vec![BTreeMap::new(); players]; players],
            flashes: vec![Vec::new(); players],
        };
        for _ in 0..20_000 {
            table.frame(&|_, _| StepInput::default());
            let running = |host: &Host| host.online_status() == Some(OnlineStatus::Running);
            if table.hosts.iter().all(running) {
                table.mesh.set_defaults(LINK).unwrap();
                return table;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("the group never synchronized");
    }

    /// Une image pour chaque hôte, avec l'entrée que `script` donne à son joueur.
    fn frame(&mut self, script: &impl Fn(usize, &Game) -> StepInput) {
        for (slot, host) in self.hosts.iter_mut().enumerate() {
            let input = script(slot, host.game().unwrap());
            let before: Vec<_> = host.hit_flashes.iter().map(HitFlash::probe).collect();
            host.update(STEP, || input).unwrap();

            let heard = &mut self.heard[slot];
            let mut hear = |sound, due: bool| {
                *heard.entry(sound).or_default() += usize::from(due);
            };
            for player in 0..self.marks.len() {
                for (sound, number) in signals(host.game().unwrap(), player) {
                    let mark = self.marks[slot][player].entry(sound).or_default();
                    hear(sound, host.signal_due(mark, number));
                }
                for (sound, contender) in [
                    (Sound::Strike, ContenderSound::Strike),
                    (Sound::Hit, ContenderSound::Hit),
                    (Sound::Parry, ContenderSound::Parry),
                    (Sound::Elimination, ContenderSound::Elimination),
                ] {
                    hear(sound, host.take_contender_sound(player, contender));
                }
            }
            let round = host.take_match_sounds();
            hear(Sound::Ready, round.ready);
            hear(Sound::Start, round.round_start);
            hear(Sound::End, round.round_end);
            hear(Sound::Over, round.over);
            hear(Sound::Shrink, round.shrink);

            let confirmed = host.online().unwrap().confirmed_step();
            for (player, (flash, old)) in host.hit_flashes.iter().zip(before).enumerate() {
                let (mark, from) = flash.probe();
                let lit = from != 0 && from != old.1;
                assert!(
                    !lit || host.player_hit_flash(player),
                    "host {slot}: J{} is not white on the image where the hit is found",
                    player + 1
                );
                if lit || mark != old.0 {
                    self.flashes[slot].push(MarkChange {
                        player,
                        before: old.0,
                        mark,
                        lit,
                        confirmed,
                    });
                }
            }
        }
        self.mesh.next_tour();
        // GGRS relance ses envois sur l'horloge réelle : une boucle rapide n'attendrait pas assez.
        if self.hosts.iter().any(Host::online_waiting) {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Images jusqu'à `steps` pas confirmés chez tous.
    fn play_to(&mut self, steps: u32, script: &impl Fn(usize, &Game) -> StepInput) {
        for _ in 0..steps * 3 {
            let reached = |host: &Host| host.online().unwrap().confirmed_step() >= steps;
            if self.hosts.iter().all(reached) {
                for host in &self.hosts {
                    assert_eq!(host.online_status(), Some(OnlineStatus::Running));
                    assert!(host.online().unwrap().replayed_total() > 0, "rollbacks");
                }
                return;
            }
            self.frame(script);
        }
        panic!("{steps} steps are not confirmed in {} frames", steps * 3);
    }

    /// La partie de l'hôte `slot` rejouée d'une traite : `see` reçoit le jeu avant et après chaque
    /// pas confirmé.
    fn straight(&self, slot: usize, mut see: impl FnMut(&Game, &Game)) {
        let mut game = Game::from_header(&self.header).unwrap();
        for step in self.hosts[slot].peek_confirmed() {
            let before = game.clone();
            game.advance(&step.inputs);
            assert_eq!(game.checksum(), step.checksum, "step {}", step.step);
            see(&before, &game);
        }
    }

    /// Les événements réels de la partie de l'hôte `slot`.
    fn real(&self, slot: usize) -> Real {
        let mut real = Real::new();
        // Le Sabre commence en `Neutral` : un « Prêts ? » dès le premier pas.
        if matches!(self.header.game, GameSetup::Sabre { .. }) {
            real.insert((Sound::Ready, 0, 1));
        }
        let mut announced = 0;
        self.straight(slot, |before, game| {
            let mut add = |sound, player, step: u32| {
                if step != 0 {
                    real.insert((sound, player, step));
                }
            };
            for player in 0..usize::from(self.header.players) {
                for (sound, number) in signals(game, player) {
                    add(sound, player, number);
                }
            }
            let now = game.step();
            match (before, game) {
                (Game::Sabre(before), Game::Sabre(sabre)) => {
                    use sb_sim::MatchPhase::{Fighting, HitStop, Neutral, Over};
                    let (old, new) = (before.match_view().phase, sabre.match_view().phase);
                    if matches!(old, Fighting | HitStop) && matches!(new, Neutral | Over) {
                        add(Sound::End, 0, now);
                    }
                    if old != new && old == Neutral {
                        add(Sound::Start, 0, now);
                    }
                    if old != new && new == Neutral {
                        add(Sound::Ready, 0, now);
                    }
                    if old != new && new == Over {
                        add(Sound::Over, 0, now);
                    }
                }
                (_, Game::LastStand(last_stand)) => {
                    let contenders: Vec<_> = (0..last_stand.player_count())
                        .map(|s| last_stand.contender_view(s))
                        .collect();
                    for (player, c) in contenders.iter().enumerate() {
                        let strike = last_stand_display::strike_signal(c, false);
                        add(Sound::Strike, player, strike);
                        if c.hit_at == now
                            && !last_stand_display::knocked_by_parry(&contenders, player)
                        {
                            add(Sound::Hit, player, now);
                        }
                        add(Sound::Parry, player, c.parried_at);
                        add(Sound::Elimination, player, c.eliminated_at);
                    }
                    // Une annonce coupée par la fin avant d'être confirmée n'a pas de son.
                    let change_at = last_stand.platform_view().change_at;
                    announced = if change_at == 0 { 0 } else { announced + 1 };
                    if announced == 10 {
                        add(Sound::Shrink, 0, change_at);
                    }
                }
                _ => panic!("two different games"),
            }
        });
        real
    }
}

fn near(a: u32, b: u32) -> bool {
    a.abs_diff(b) <= SIGNAL_WINDOW_STEPS
}

/// Chaque touche réelle s'allume une fois chez l'hôte, et rien d'autre ne s'allume, aux exceptions de
/// l'ADR 0011 : une touche à 8 pas au plus de la précédente ou de sa première prédiction n'a pas son
/// propre flash, et une touche prédite puis annulée a flashé. Rend le nombre de touches allumées à
/// leur pas exact.
fn check_flashes(host: &Host, changes: &[MarkChange], real: &Real, context: &str) -> usize {
    let last = host.peek_confirmed().last().unwrap().step;
    let is_real = |c: &MarkChange| real.contains(&(Sound::Hit, c.player, c.mark));
    let mut exact = 0;
    for &(_, player, at) in real.iter().filter(|event| event.0 == Sound::Hit) {
        let own: Vec<(usize, &MarkChange)> = changes
            .iter()
            .enumerate()
            .filter(|(_, c)| c.player == player)
            .collect();
        let lit: Vec<usize> = own
            .iter()
            .filter(|(_, c)| c.lit && c.mark == at)
            .map(|&(index, _)| index)
            .collect();
        exact += usize::from(!lit.is_empty());
        assert!(
            !lit.is_empty()
                || own.iter().any(|(_, c)| {
                    (c.lit && near(c.mark, at)) || (c.mark == at && near(c.before, at))
                }),
            "{context}: J{} hit at {at}, never lit: {own:?}",
            player + 1
        );
        for pair in lit.windows(2) {
            let cancelled = own.iter().any(|&(index, c)| {
                (pair[0]..pair[1]).contains(&index) && c.mark < at && c.confirmed < at
            });
            assert!(cancelled, "{context}: J{} lit twice at {at}", player + 1);
        }
    }
    for c in changes.iter().filter(|c| c.lit && !is_real(c)) {
        assert!(
            c.mark > last || c.mark > c.confirmed,
            "{context}: lit for a confirmed step without a hit: {c:?}"
        );
    }
    exact
}

/// Totaux de tous les hôtes d'un test.
#[derive(Default)]
struct Totals {
    heard: Heard,
    real: BTreeMap<Sound, usize>,
    exact_flashes: usize,
}

impl Totals {
    fn add(&mut self, table: &Table, context: &str) {
        for (slot, host) in table.hosts.iter().enumerate() {
            let context = format!("{context}, host {slot}");
            let real = table.real(slot);
            self.exact_flashes += check_flashes(host, &table.flashes[slot], &real, &context);
            for (&sound, &heard) in &table.heard[slot] {
                *self.heard.entry(sound).or_default() += heard;
                *self.real.entry(sound).or_default() += count(&real, sound);
            }
        }
    }

    fn of(&self, sound: Sound) -> (usize, usize) {
        (self.heard[&sound], self.real[&sound])
    }

    /// Sons partis à la prédiction : la même borne que sur l'arène plate
    /// (`last_stand_sounds_follow_the_real_events_under_rollback`).
    fn assert_follows(&self, sounds: &[Sound]) {
        for &sound in sounds {
            let (heard, real) = self.of(sound);
            assert!(real > 0, "the script reaches {sound:?}");
            assert!(
                heard.abs_diff(real) <= real / 4 + 2,
                "{sound:?}: {heard} for {real} real"
            );
        }
    }
}

fn go(horizontal: Horizontal) -> StepInput {
    let mut input = StepInput::default();
    input.direction.horizontal = horizontal;
    input
}

fn toward(gap: i32, margin: i32) -> Horizontal {
    match gap {
        g if g > margin => Horizontal::Right,
        g if g < -margin => Horizontal::Left,
        _ => Horizontal::None,
    }
}

/// Un étage, en px : ses bouts, son dessus, et le sol d'où l'on saute.
#[derive(Clone, Copy)]
struct Upper {
    left: i32,
    right: i32,
    top: i32,
    floor: i32,
}

/// Le chemin du joueur vers l'étage, ou `None` s'il y est (ou au-dessus).
fn climb(game: &Game, slot: usize, upper: Upper) -> Option<StepInput> {
    let view = game.view(slot);
    let (x, y) = (view.pos.x / PX, view.pos.y / PX);
    let over = x > upper.left - 14 && x < upper.right + 14;
    if y <= upper.top && over {
        return None;
    }
    // Le côté qui a de la place : celui des corniches donne sur le vide de l'arène.
    let sides = [upper.left - 55, upper.right + 55];
    let takeoff = sides
        .into_iter()
        .filter(|&at| at > 40)
        .min_by_key(|&at| (at - x).abs())
        .unwrap();
    let mut input = go(toward(takeoff - x, 15));
    if y == upper.floor {
        input.jump = Button {
            pressed: (takeoff - x).abs() <= 30 && game.step().is_multiple_of(7),
            held: true,
        };
    } else {
        if y < upper.top {
            input = go(toward((upper.left + upper.right) / 2 - x, 10));
        }
        input.jump.held = true;
    }
    Some(input)
}

/// Le combat contre le joueur `other`, entre `low` et `high` (px) : on approche, on frappe et on pare
/// à des rythmes différents d'un joueur et d'un pas à l'autre. `threat` : l'autre prépare un coup.
fn fight(game: &Game, slot: usize, other: usize, [low, high]: [i32; 2], threat: bool) -> StepInput {
    let x = game.view(slot).pos.x / PX;
    let (mine, theirs) = (game.view(slot).pos, game.view(other).pos);
    let gap = (theirs.x - mine.x) / PX;
    let level = (theirs.y - mine.y).abs() < 40 * PX;
    let step = game.step() + 1;
    let mix = step.wrapping_mul(2_654_435_761).rotate_left(9) ^ (slot as u32 * 977);
    let mut input = go(if x < low {
        Horizontal::Right
    } else if x > high {
        Horizontal::Left
    } else if gap.abs() > 55 || step.is_multiple_of(11) {
        toward(gap, 0)
    } else {
        Horizontal::None
    });
    let close = level && gap.abs() < 85;
    input.action.pressed = close && mix.is_multiple_of(29);
    input.action.held = input.action.pressed;
    input.parry.pressed = close && threat && mix.is_multiple_of(3);
    input.jump.pressed = mix.is_multiple_of(151);
    input.jump.held = !mix.is_multiple_of(13);
    input
}

/// La corniche de gauche des Corniches.
const LEDGE: Upper = Upper {
    left: 16,
    right: 216,
    top: 440,
    floor: 616,
};

/// Les deux joueurs se battent sur la corniche de gauche, et y remontent après chaque manche.
fn on_the_ledge(slot: usize, game: &Game) -> StepInput {
    let sabre = game.as_sabre().unwrap();
    let other = 1 - slot;
    if let Some(input) = climb(game, slot, LEDGE) {
        return input;
    }
    let threat = sabre.fighter_view(other).action == sb_sim::FighterAction::Preparation;
    let left = sabre.walls_view().left / PX;
    fight(game, slot, other, [left + 30, 185], threat)
}

/// Touches et atterrissages réels à l'étage de dessus `top` (px), chez l'hôte 0.
fn upstairs(table: &Table, top: impl Fn(&Game) -> Option<i32>) -> [usize; 2] {
    let mut seen = [0; 2];
    table.straight(0, |before, game| {
        let Some(top) = top(before) else { return };
        for slot in 0..usize::from(table.header.players) {
            let hit = match game {
                Game::Sabre(sabre) => sabre.fighter_view(slot).hit_at,
                Game::LastStand(last_stand) => last_stand.contender_view(slot).hit_at,
                _ => 0,
            };
            let step = game.step();
            seen[0] += usize::from(hit == step && before.view(slot).pos.y == top * PX);
            let view = game.view(slot);
            let landed = view.landed_at == step && view.pose != Pose::Ceiling;
            seen[1] += usize::from(landed && view.pos.y == top * PX);
        }
    });
    seen
}

// Les Corniches : mêmes exigences que `online_loop.rs` sur l'arène plate pour la manche (une fois
// par événement réel), et la borne de l'ADR 0011 pour ce qui part à la prédiction.
#[test]
fn sabre_sounds_and_flashes_follow_the_real_events_on_the_ledges() {
    let _alone = alone();
    let mut totals = Totals::default();
    let mut up = [0; 2];
    for seed in 1..=3 {
        let arena = SabreArenaId::Ledges;
        let mut table = Table::new(GameSetup::Sabre { arena }, 2, seed);
        table.play_to(3_000, &on_the_ledge);
        totals.add(&table, &format!("Ledges, seed {seed}"));
        let seen = upstairs(&table, |_| Some(LEDGE.top));
        up = [up[0] + seen[0], up[1] + seen[1]];
    }
    println!(
        "Ledges: heard {:?}, real {:?}, {} flashes at the exact step; on the ledge, hits and \
         landings: {up:?}",
        totals.heard, totals.real, totals.exact_flashes
    );
    assert!(up.iter().all(|&seen| seen >= 3), "{up:?}");
    assert!(totals.exact_flashes > 0);
    use Sound::{Elimination, End, Hit, Jump, Landing, Over, Parry, Ready, Start, Strike};
    totals.assert_follows(&[Strike, Hit, Parry, Jump, Landing]);
    for sound in [Ready, Start, End, Elimination] {
        let (heard, real) = totals.of(sound);
        assert!(real > 0, "the script reaches {sound:?}");
        assert_eq!(heard, real, "{sound:?}: once per real event");
    }
    let (heard, real) = totals.of(Over);
    assert_eq!(heard, real, "one victory per match end");
}

/// Le toit, tant qu'il est là.
fn roof(game: &Game) -> Option<Upper> {
    let roof = game.as_last_stand()?.upper_floor_view(0)?;
    Some(Upper {
        left: roof.left / PX,
        right: roof.right / PX,
        top: 380,
        floor: 560,
    })
}

/// Tout le monde se bat sur le toit, y remonte, puis se bat sur la plateforme.
fn on_the_roof(slot: usize, game: &Game) -> StepInput {
    let last_stand = game.as_last_stand().unwrap();
    let x = |s: usize| game.view(s).pos.x;
    let nearest = (0..last_stand.player_count())
        .filter(|&s| s != slot && last_stand.contender_view(s).eliminated_at == 0)
        .min_by_key(|&s| (x(s) - x(slot)).abs());
    let Some(other) = nearest else {
        return StepInput::default();
    };
    let threat = last_stand.contender_view(other).action == sb_sim::ContenderAction::Preparation;
    let platform = last_stand.platform_view();
    // Projeté au-delà du bord : revenir d'abord.
    if x(slot) < platform.left + 60 * PX {
        return go(Horizontal::Right);
    }
    if x(slot) > platform.right - 60 * PX {
        return go(Horizontal::Left);
    }
    match roof(game) {
        Some(roof) => climb(game, slot, roof).unwrap_or_else(|| {
            let zone = [roof.left + 35, roof.right - 35];
            fight(game, slot, other, zone, threat)
        }),
        None => {
            let zone = [platform.left / PX + 90, platform.right / PX - 90];
            fight(game, slot, other, zone, threat)
        }
    }
}

// Le Toit suspendu, jusqu'après sa disparition : éliminations et annonces une fois par événement
// réel, sur chaque hôte ; coups, touches, parades et déplacements dans la borne de l'ADR 0011.
#[test]
fn last_stand_sounds_and_flashes_follow_the_real_events_on_the_hanging_roof() {
    let _alone = alone();
    let mut totals = Totals::default();
    let mut up = [0; 2];
    for seed in 1..=3 {
        let arena = LastStandArenaId::HangingRoof;
        let mut table = Table::new(GameSetup::LastStand { arena }, 3, seed);
        table.play_to(3_200, &on_the_roof);
        for (slot, host) in table.hosts.iter().enumerate() {
            let context = format!("seed {seed}, host {slot}");
            let real = table.real(slot);
            let heard = &table.heard[slot];
            assert_eq!(
                heard[&Sound::Elimination],
                count(&real, Sound::Elimination),
                "{context}"
            );
            // Une annonce que la fin de la manche coupe peut avoir sonné sans compter ici.
            let shrinks = count(&real, Sound::Shrink);
            assert!(
                (shrinks..=shrinks + 1).contains(&heard[&Sound::Shrink]),
                "{context}: {shrinks}, {heard:?}"
            );
            assert!(host.last_stand().unwrap().step() >= 3_200);
        }
        totals.add(&table, &format!("Hanging roof, seed {seed}"));
        let seen = upstairs(&table, |game| roof(game).map(|roof| roof.top));
        up = [up[0] + seen[0], up[1] + seen[1]];
    }
    println!(
        "Hanging roof: heard {:?}, real {:?}, {} flashes at the exact step; on the roof, hits and \
         landings: {up:?}",
        totals.heard, totals.real, totals.exact_flashes
    );
    assert!(up.iter().all(|&seen| seen >= 3), "{up:?}");
    assert!(totals.exact_flashes > 0);
    assert!(totals.real[&Sound::Elimination] > 0);
    assert!(totals.real[&Sound::Shrink] > 0);
    use Sound::{Hit, Jump, Landing, Parry, Strike};
    totals.assert_follows(&[Strike, Hit, Parry, Jump, Landing]);
}
