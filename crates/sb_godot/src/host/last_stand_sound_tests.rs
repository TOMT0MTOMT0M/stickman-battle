//! Sons propres au Last Stand hors ligne (spec 012, critères 10 à 14) : de vraies parties, dont
//! toutes les entrées sont écrites ici, montrées à l'hôte pas à pas. Sous rollback :
//! `last_stand_online_tests.rs`.

use sb_sim::{Button, ContenderAction, Direction, Horizontal, MiniGame};

use super::*;

/// Ce que l'hôte a fait entendre, par joueur quand cela compte.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Heard {
    charges: Vec<usize>,
    full_charges: Vec<usize>,
    /// (joueur, coup chargé à moitié ou plus).
    strikes: Vec<(usize, bool)>,
    hits: Vec<usize>,
    parries: Vec<usize>,
    parries_missed: Vec<usize>,
    ledges: Vec<usize>,
    /// (joueur, chute due à un coup).
    eliminations: Vec<(usize, bool)>,
    victories: usize,
}

impl Heard {
    /// Une image : tout ce que `host` a à dire.
    fn listen(&mut self, host: &mut Host) {
        for slot in 0..host.sound_marks.len() {
            for (sound, list) in [
                (ContenderSound::Charge, &mut self.charges),
                (ContenderSound::FullCharge, &mut self.full_charges),
                (ContenderSound::Hit, &mut self.hits),
                (ContenderSound::Parry, &mut self.parries),
                (ContenderSound::ParryMissed, &mut self.parries_missed),
                (ContenderSound::Ledge, &mut self.ledges),
            ] {
                if host.take_contender_sound(slot, sound) {
                    list.push(slot);
                }
            }
            if host.take_contender_sound(slot, ContenderSound::Strike) {
                self.strikes.push((slot, host.strong_strike(slot)));
            }
            if host.take_contender_sound(slot, ContenderSound::Elimination) {
                self.eliminations
                    .push((slot, host.elimination_by_hit(slot)));
            }
        }
        self.victories += usize::from(host.take_match_sounds().victory);
    }
}

/// Une partie locale dont chaque joueur a ses entrées (l'hôte seul n'en donne qu'au premier).
struct Stage {
    game: LastStand,
    host: Host,
    heard: Heard,
}

impl Stage {
    fn new(players: usize) -> Self {
        let mut host = Host::default();
        assert!(host.start(Start::last_stand(players)));
        Self {
            game: LastStand::new(players, LOCAL_LAST_STAND_SEED),
            host,
            heard: Heard::default(),
        }
    }

    /// Un pas, montré à l'hôte, qui dit ce qu'il a à dire.
    fn step(&mut self, input: impl Fn(usize) -> StepInput) {
        let players = self.game.player_count();
        let inputs: Vec<_> = (0..players).map(input).collect();
        self.game.advance(&inputs);
        self.host.lp = Some(FrameLoop::new(Game::LastStand(self.game.clone()), players));
        self.heard.listen(&mut self.host);
    }

    fn until(&mut self, step: u32, input: impl Fn(u32, usize) -> StepInput) {
        while self.game.step() < step {
            let next = self.game.step() + 1;
            self.step(|slot| input(next, slot));
        }
    }

    fn x(&self, slot: usize) -> i32 {
        self.game.player_view(slot).pos.x / 256
    }
}

/// Action appuyée au pas `from` et tenue `held` pas.
fn holds(step: u32, from: u32, held: u32) -> Button {
    Button {
        pressed: step == from,
        held: (from..from + held).contains(&step),
    }
}

fn action(button: Button) -> StepInput {
    StepInput {
        action: button,
        ..StepInput::default()
    }
}

fn runs(horizontal: Horizontal) -> StepInput {
    StepInput {
        direction: Direction {
            horizontal,
            ..Direction::default()
        },
        ..StepInput::default()
    }
}

// Critères 10 et 11 : la charge s'entend à 10 pas tenus, est pleine à 36, une fois chacune ; le coup
// est « chargé » à partir de 21 pas tenus. Le bruit de charge n'a plus de raison d'être au pas même
// où Action est relâchée.
#[test]
fn a_charge_is_heard_from_10_steps_and_full_at_36() {
    for (held, charges, full, strong) in [
        (3, 0, 0, false),
        (9, 0, 0, false),
        (10, 1, 0, false),
        (20, 1, 0, false),
        (21, 1, 0, true),
        (35, 1, 0, true),
        (36, 1, 1, true),
        (300, 1, 1, true),
    ] {
        let mut stage = Stage::new(2);
        let from = 30;
        for step in 1..=from + held + 60 {
            stage.step(|slot| match slot {
                0 => action(holds(step, from, held)),
                _ => StepInput::default(),
            });
            let charging = (from + 6..from + held).contains(&step);
            assert_eq!(stage.host.contender_charging(0), charging, "{held}, {step}");
            // Au pas exact, pas seulement une fois.
            let at = |count: u32| usize::from(step + 1 >= from + count && held >= count);
            assert_eq!(stage.heard.charges.len(), at(10), "{held}, step {step}");
            assert_eq!(stage.heard.full_charges.len(), at(36), "{held}, {step}");
        }
        let heard = &stage.heard;
        assert_eq!(
            (heard.charges.len(), heard.full_charges.len()),
            (charges, full)
        );
        assert_eq!(heard.strikes, [(0, strong)], "{held} steps held");
    }
}

// Deux charges de suite : deux bruits, deux crans.
#[test]
fn each_charge_is_heard_again() {
    let mut stage = Stage::new(2);
    stage.until(200, |step, slot| match slot {
        0 if step < 90 => action(holds(step, 30, 40)),
        0 => action(holds(step, 100, 40)),
        _ => StepInput::default(),
    });
    assert_eq!(stage.heard.charges, [0, 0]);
    assert_eq!(stage.heard.full_charges, [0, 0]);
    assert_eq!(stage.heard.strikes, [(0, true), (0, true)]);
}

/// J1 court dans le vide, et appuie sur Action au pas `press`, tenue jusqu'au bout. À 3 joueurs, la
/// manche continue après sa chute.
fn falls_charging(press: u32) -> Stage {
    let mut stage = Stage::new(3);
    while stage.game.contender_view(0).eliminated_at == 0 {
        let step = stage.game.step() + 1;
        assert!(step < 590, "J1 falls before the platform changes");
        stage.step(|slot| match slot {
            0 => StepInput {
                action: holds(step, press, 1000),
                ..runs(Horizontal::Left)
            },
            _ => StepInput::default(),
        });
    }
    stage
}

// Cas limite : la simulation fige `action` à `Charging` pour un éliminé. Ni bruit, ni cran.
#[test]
fn a_player_eliminated_while_charging_is_silent() {
    let end = falls_charging(1000).game.step();
    for (held, charges) in [(9, 0), (20, 1), (35, 1)] {
        let mut stage = falls_charging(end + 1 - held);
        let c = stage.game.contender_view(0);
        assert_eq!((c.eliminated_at, c.held_steps), (end, held));
        assert_eq!(c.action, ContenderAction::Charging, "frozen");
        assert!(!stage.host.contender_charging(0));
        // Au pas de la chute, le joueur ne charge déjà plus.
        stage.until(end + 100, |_, _| StepInput::default());
        assert_eq!(stage.game.round_view().over_at, 0);
        assert_eq!(stage.heard.charges.len(), charges, "{held} steps held");
        assert!(stage.heard.full_charges.is_empty(), "{held} steps held");
        assert_eq!(stage.heard.eliminations, [(0, false)], "nobody hit J1");
        assert_eq!(stage.heard.victories, 0, "the round goes on");
    }
}

/// À 2 : J1 court dans le vide, ce qui finit la manche ; J2 appuie sur Action au pas `press`.
fn ends_while_the_other_charges(press: u32) -> Stage {
    let mut stage = Stage::new(2);
    while stage.game.round_view().over_at == 0 {
        let step = stage.game.step() + 1;
        assert!(step < 590, "the round ends before the platform changes");
        assert_eq!(stage.heard.victories, 0);
        assert!(!stage.host.last_stand_over_settled());
        stage.step(|slot| match slot {
            0 => runs(Horizontal::Left),
            _ => action(holds(step, press, 1000)),
        });
    }
    stage
}

// Critères 10 et 14 : la fin de la manche fige une charge. Le cran ne part pas après, ne se répète
// pas s'il est déjà parti ; la victoire part une fois, avec l'élimination.
#[test]
fn the_end_of_the_round_silences_a_charge_and_plays_one_victory() {
    let end = ends_while_the_other_charges(1000).game.step();
    for (held, charges, full) in [(9, 0, 0), (20, 1, 0), (35, 1, 0), (50, 1, 1)] {
        let mut stage = ends_while_the_other_charges(end + 1 - held);
        let c = stage.game.contender_view(1);
        assert_eq!((c.action, c.held_steps), (ContenderAction::Charging, held));
        assert_eq!((c.eliminated_at, stage.game.step()), (0, end));
        assert!(!stage.host.contender_charging(1));
        assert!(stage.host.last_stand_over_settled());
        assert_eq!(stage.heard.victories, 1, "with the elimination");
        assert_eq!(stage.heard.eliminations, [(0, false)]);
        stage.until(end + 100, |_, _| StepInput::default());
        assert_eq!(stage.heard.charges.len(), charges, "{held} steps held");
        assert_eq!(stage.heard.full_charges.len(), full, "{held} steps held");
        assert_eq!(
            (stage.heard.victories, stage.heard.eliminations.len()),
            (1, 1)
        );
    }
}

// Critère 14 : les deux derniers tombés au même pas, une victoire. À 2, chacun à son bord, ils
// courent dans le vide en même temps.
#[test]
fn the_last_two_falling_together_make_one_victory() {
    let mut stage = Stage::new(2);
    let left = usize::from(stage.x(0) > stage.x(1));
    stage.until(400, |_, slot| {
        runs(if slot == left {
            Horizontal::Left
        } else {
            Horizontal::Right
        })
    });
    let fallen = [0, 1].map(|slot| stage.game.contender_view(slot).eliminated_at);
    assert!(fallen[0] != 0 && fallen[0] == fallen[1], "{fallen:?}");
    assert_eq!(stage.heard.victories, 1);
    assert_eq!(stage.heard.eliminations, [(0, false), (1, false)]);
}

// Critère 12 : une parade dans le vide, un son.
#[test]
fn a_missed_parry_is_heard_once() {
    let mut stage = Stage::new(2);
    stage.until(120, |step, slot| StepInput {
        parry: holds(step, if slot == 0 { 30 } else { 1000 }, 1),
        ..StepInput::default()
    });
    assert_eq!(stage.heard.parries_missed, [0]);
    assert!(stage.heard.parries.is_empty() && stage.heard.strikes.is_empty());
}

// Critère 12 : une accroche, un son, même tenue jusqu'au bout. Une charge commencée avant l'accroche
// et tenue pendant : le coup est perdu, sans bruit de coup.
#[test]
fn a_ledge_grab_is_heard_once() {
    let mut stage = Stage::new(2);
    let mut grabbed = 0;
    while stage.game.contender_view(0).eliminated_at == 0 {
        let v = stage.game.player_view(0);
        let platform = stage.game.platform_view();
        // Il sort à gauche, puis revient vers le flanc.
        let out = v.pos.x + v.body_size.x / 2 < platform.left;
        let hanging = stage.game.contender_view(0).ledge_since != 0;
        grabbed += u32::from(hanging);
        assert!(stage.game.step() < 590);
        stage.step(|slot| match slot {
            0 if grabbed > 0 => StepInput::default(),
            0 if out => runs(Horizontal::Right),
            0 => runs(Horizontal::Left),
            _ => StepInput::default(),
        });
    }
    assert_eq!(grabbed, 60, "held to the end");
    assert_eq!(stage.heard.ledges, [0]);
}

/// J2 frappe J1 une fois au milieu de la plateforme ; J1 attend `wait` pas, puis court dans le vide.
/// Le pas de la touche, et la partie juste après la chute.
fn falls_after_a_hit(wait: u32, parry: bool) -> (u32, Stage) {
    let mut stage = Stage::new(2);
    let mut order = [0, 1];
    order.sort_by_key(|&slot| stage.x(slot));
    let [left, right] = order;
    // J1 et J2 vont l'un vers l'autre, chacun s'arrête à portée.
    while stage.x(right) - stage.x(left) > 70 {
        stage.step(|slot| match slot {
            s if s == left => runs(Horizontal::Right),
            s if s == right => runs(Horizontal::Left),
            _ => StepInput::default(),
        });
    }
    // Ils se font face, puis s'arrêtent. Celui de droite frappe celui de gauche.
    let from = stage.game.step() + 20;
    stage.until(from + 30, |step, slot| match slot {
        s if s == right => action(holds(step, from, 1)),
        s if s == left && parry => StepInput {
            parry: holds(step, from + 4, 1),
            ..StepInput::default()
        },
        _ => StepInput::default(),
    });
    // Paré, c'est l'attaquant qui recule, et qui tombe.
    let (victim, away) = if parry {
        (right, Horizontal::Right)
    } else {
        (left, Horizontal::Left)
    };
    let hit = stage.game.contender_view(victim).hit_at;
    assert_ne!(hit, 0, "the strike lands");
    stage.until(from + 30 + wait, |_, _| StepInput::default());
    while stage.game.contender_view(victim).eliminated_at == 0 {
        assert!(stage.game.step() < 590, "before the platform changes");
        stage.step(|slot| {
            if slot == victim {
                runs(away)
            } else {
                StepInput::default()
            }
        });
    }
    (hit, stage)
}

// Critère 13 : le ding suit la règle de la poussée, dans une vraie partie. 180 n'est pas exposé par
// la simulation : si elle le change, `pushes` ne dit plus la même chose et ce test casse. Une chute
// due au recul d'une parade compte aussi.
#[test]
fn the_ding_follows_the_pushes_of_a_real_round() {
    for parry in [false, true] {
        let (hit, stage) = falls_after_a_hit(0, parry);
        let shortest = stage.game.step() - hit;
        assert!(shortest <= 179, "{shortest}");
        for (after, ding) in [(179, true), (180, true), (181, false)] {
            let (hit, stage) = falls_after_a_hit(after - shortest, parry);
            assert_eq!(stage.game.step() - hit, after);
            let pushes: u8 = (0..2).map(|s| stage.game.contender_view(s).pushes).sum();
            assert_eq!(pushes, u8::from(ding), "{after} steps after, {parry}");
            let [(_, heard)] = stage.heard.eliminations[..] else {
                panic!("one elimination: {:?}", stage.heard);
            };
            assert_eq!(heard, ding, "{after} steps after, {parry}");
            // Paré : le son de la parade, sans touche ni parade ratée ; le coup s'entend.
            assert_eq!(stage.heard.parries.len(), usize::from(parry));
            assert_eq!(stage.heard.hits.len(), usize::from(!parry));
            assert!(stage.heard.parries_missed.is_empty());
            assert_eq!(stage.heard.strikes.len(), 1);
        }
    }
}

// Le Sabre garde son ding à chaque élimination, et rien d'autre n'y répond.
#[test]
fn the_sabre_keeps_its_sounds() {
    let mut host = Host::default();
    assert!(!host.elimination_by_hit(0), "no game");
    assert!(host.start(Start::sabre()));
    assert!(host.elimination_by_hit(0) && host.elimination_by_hit(1));
    assert!(!host.elimination_by_hit(2));
    host.update(1.0 / 60.0, || action(holds(1, 1, 1))).unwrap();
    let mut heard = Heard::default();
    heard.listen(&mut host);
    assert_eq!(heard, Heard::default());
    assert!(!host.contender_charging(0) && !host.strong_strike(0));
    assert!(!host.last_stand_over_settled());
}

/// Des repères tous neufs : rien n'a encore été joué.
pub(super) fn assert_fresh_marks(host: &Host, what: &str) {
    let fresh = |m: &SoundMarks| *m == SoundMarks::default();
    assert!(host.sound_marks.iter().all(fresh), "{what}: {host:?}");
    assert_eq!(host.round_marks, RoundMarks::default(), "{what}");
}

/// Tous les repères propres au Last Stand comme après une longue partie.
pub(super) fn wear_marks(host: &mut Host) {
    for marks in &mut host.sound_marks {
        marks.charge = 4000;
        marks.full_charge = 4000;
        marks.ledge = 4000;
        marks.parry_missed = 4000;
        marks.attack = 4000;
        marks.elimination = 4000;
    }
    host.round_marks.victory = 4000;
}

// Cas limite « nouvelle partie, relecture, changement de jeu » : une partie qui repart au pas 0
// s'entend comme la première. La relecture d'une charge la fait entendre encore une fois.
#[test]
fn every_new_game_and_playback_starts_from_silence() {
    let dir = std::env::temp_dir().join(format!("sb-last-stand-sounds-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut host = Host::default();
    host.toggle_last_stand(2).unwrap();
    let charge = |host: &mut Host| {
        let mut heard = Heard::default();
        let mut step = 0;
        for _ in 0..100 {
            host.update(1.0 / 60.0, || {
                step += 1;
                action(holds(step, 10, 40))
            })
            .unwrap();
            heard.listen(host);
        }
        (heard.charges.len(), heard.full_charges.len(), heard.strikes)
    };
    let once = (1, 1, vec![(0, true)]);
    assert_eq!(charge(&mut host), once);
    crate::recording::save(host.recording().unwrap(), &dir, 1).unwrap();

    wear_marks(&mut host);
    host.begin_playback(&dir).unwrap();
    assert_fresh_marks(&host, "a playback starts");
    let mut heard = Heard::default();
    for _ in 0..90 {
        host.update(1.0 / 60.0, StepInput::default).unwrap();
        heard.listen(&mut host);
    }
    assert!(host.is_replaying());
    assert_eq!((heard.charges.len(), heard.full_charges.len()), (1, 1));

    wear_marks(&mut host);
    assert!(host.end_playback());
    assert_fresh_marks(&host, "a playback ends");
    assert_eq!(charge(&mut host), once, "the round played again");

    wear_marks(&mut host);
    assert!(host.start(Start::last_stand(2)));
    assert_fresh_marks(&host, "a local rematch");
    wear_marks(&mut host);
    host.toggle_last_stand(2).unwrap();
    assert_fresh_marks(&host, "the sandbox");
    std::fs::remove_dir_all(&dir).unwrap();
}
