use sb_sim::{Button, Direction, FighterAction, Horizontal, MiniGame, Pose, StepInput};

use super::*;
use crate::anim_kit::{ARM_OVERSHOOT, compose};
use crate::sabre_display::airborne;
use crate::skeleton::{ALL_POSES, Anim, HEAD_RADIUS, STROKE, anim_of};

/// Un match joué par la simulation : le joueur `winner` va au contact et frappe, l'autre reste
/// sur place (`jumps` : il saute sans arrêt). Rend le jeu au pas où le match vient de finir.
fn finished(winner: usize, jumps: bool, seed: u64) -> Sabre {
    let mut game = Sabre::new(2, seed);
    for i in 0..30_000_u32 {
        let gap = game.player_view(1 - winner).pos.x - game.player_view(winner).pos.x;
        let near = gap.abs() <= 60 * 256;
        let mut inputs = [StepInput::default(); 2];
        inputs[winner] = StepInput {
            direction: Direction {
                horizontal: match gap.signum() {
                    _ if near => Horizontal::None,
                    1 => Horizontal::Right,
                    _ => Horizontal::Left,
                },
                ..Direction::default()
            },
            action: Button {
                held: near && i.is_multiple_of(30),
                pressed: near && i.is_multiple_of(30),
            },
            ..StepInput::default()
        };
        inputs[1 - winner].jump = Button {
            held: jumps,
            pressed: jumps && i.is_multiple_of(7),
        };
        game.advance(&inputs);
        if game.match_view().phase == MatchPhase::Over {
            return game;
        }
        for slot in 0..2 {
            assert_eq!(of(&game, slot, u32::MAX, 1.0), None, "a round is no match");
        }
    }
    panic!("the match did not end");
}

fn wait(game: &mut Sabre, steps: u32) {
    for _ in 0..steps {
        game.advance(&[StepInput::default(); 2]);
    }
}

/// Le dessin en garde d'un joueur, dans la pose `a`.
fn guard(kit: Kit, a: &Anim) -> (Skeleton, Blade) {
    let f = sb_sim::Sabre::new(2, 1).fighter_view(0);
    assert_eq!(f.action, FighterAction::Neutral);
    let (sk, blade) = compose(kit, None, None, a, Some(&f), airborne(a.pose), 500);
    (sk, blade.unwrap())
}

fn anim(pose: Pose, right: bool) -> Anim {
    Anim {
        pose,
        right,
        age: 30,
        land_age: None,
        dash_forward: true,
        dash_vertical: 0,
    }
}

/// Le haut de la tête, en px au-dessus du sol.
fn top(sk: &Skeleton) -> f64 {
    -sk.head.y + HEAD_RADIUS
}

#[test]
fn only_the_loser_kneels_and_only_once_the_match_is_over() {
    for winner in 0..2 {
        let mut game = finished(winner, false, 3);
        let loser = 1 - winner;
        assert_eq!(of(&game, loser, u32::MAX, 1.0), None, "not at once");
        wait(&mut game, DELAY_STEPS + 1);
        let start = of(&game, loser, u32::MAX, 0.0).unwrap();
        assert_eq!((start.drop, start.kneel_age), (0.0, Some(0.0)));
        // Entre deux pas simulés, l'âge avance avec l'affichage (144 et 240 Hz).
        let half = of(&game, loser, u32::MAX, 0.5).unwrap();
        assert_eq!(half.kneel_age, Some(0.5));
        wait(&mut game, 300);
        assert!(of(&game, loser, u32::MAX, 1.0).unwrap().kneel_age.unwrap() > 200.0);
        assert_eq!(of(&game, winner, u32::MAX, 1.0), None, "the winner stands");
        assert_eq!(of(&game, 2, u32::MAX, 1.0), None);
    }
}

#[test]
fn online_the_pose_waits_for_the_confirmed_end_and_never_starts_late() {
    let mut game = finished(0, false, 3);
    let over = game.match_view().phase_since;
    for _ in 0..60 {
        game.advance(&[StepInput::default(); 2]);
        assert_eq!(of(&game, 1, over - 1, 1.0), None, "still a prediction");
        // Le pire retard de GGRS : la fenêtre de prédiction pleine. La pose commence alors au
        // même pas que hors ligne, sans rien sauter.
        let settled = game.step() - sb_net::MAX_PREDICTION as u32;
        for alpha in [0.0, 0.4, 1.0] {
            assert_eq!(
                of(&game, 1, settled, alpha),
                of(&game, 1, u32::MAX, alpha),
                "step {}",
                game.step()
            );
        }
    }
}

#[test]
fn a_loser_hit_in_the_air_lands_before_it_kneels() {
    let mut in_the_air = 0;
    for seed in 0..6 {
        for winner in 0..2 {
            let mut game = finished(winner, true, seed);
            let loser = 1 - winner;
            let feet = view::interpolated_pos(&game.player_view(loser), 1.0);
            let solids = game.solids().map(view::rect_to_px);
            let gap = ground_gap(feet, &solids);
            in_the_air += u32::from(gap > 1.0);
            let mut last = 0.0;
            for _ in 0..120 {
                game.advance(&[StepInput::default(); 2]);
                let Some(d) = of(&game, loser, u32::MAX, 1.0) else {
                    continue;
                };
                assert!(d.drop >= last && d.drop <= gap, "it only goes down");
                last = d.drop;
                assert!(
                    d.kneel_age.is_none() || d.drop == gap,
                    "it kneels on the ground"
                );
            }
            assert_eq!(last, gap);
            assert!(of(&game, loser, u32::MAX, 1.0).unwrap().kneel_age.is_some());
        }
    }
    assert!(in_the_air > 0, "no match ended with the loser in the air");
}

#[test]
fn the_ground_is_the_first_solid_under_the_body() {
    let solid = |x: f64, y: f64, w: f64| PxRect {
        pos: p(x, y),
        size: p(w, 20.0),
    };
    let solids = [
        solid(0.0, 500.0, 1000.0),
        solid(100.0, 300.0, 50.0),
        solid(0.0, 0.0, 1000.0),
    ];
    assert_eq!(ground_gap(p(400.0, 450.0), &solids), 50.0);
    assert_eq!(ground_gap(p(90.0, 250.0), &solids), 50.0);
    assert_eq!(ground_gap(p(400.0, 500.0), &solids), 0.0);
    assert_eq!(ground_gap(p(400.0, 900.0), &solids), 0.0);
}

#[test]
fn the_fall_starts_on_the_guard_and_ends_low_without_the_sword_in_hand() {
    for kit in Kit::ALL {
        for right in [true, false] {
            let a = anim(Pose::Idle, right);
            let (sk, blade) = guard(kit, &a);
            let (first, held) = kneel(kit, &sk, &blade, right, 0.0);
            for (x, y) in first.points().iter().zip(sk.points()) {
                assert!((x.x - y.x).hypot(x.y - y.y) < 1e-6, "{kit:?}: no jump");
            }
            assert!((held.tip.x - blade.tip.x).hypot(held.tip.y - blade.tip.y) < 1e-6);

            let (end, dropped) = kneel(kit, &sk, &blade, right, kneel_steps(kit));
            assert_eq!(
                (end, dropped),
                kneel(kit, &sk, &blade, right, 5_000.0),
                "it stays down"
            );
            // Lisible en miniature : un tiers de moins qu'un stickman debout, la tête basse.
            assert!(top(&end) < 0.67 * top(&sk), "{kit:?}: {}", top(&end));
            let sign = if right { 1.0 } else { -1.0 };
            assert!((end.head.x - end.torso[1].x) * sign > 5.0, "bowed head");
            // L'épée est à terre, plus dans une main.
            for q in [dropped.hilt, dropped.tip] {
                assert!(q.y > -10.0 && q.y < 0.0, "{q:?}");
                for arm in end.arms {
                    assert!((arm[2].x - q.x).hypot(arm[2].y - q.y) > 8.0);
                }
            }
        }
    }
}

#[test]
fn the_fall_stays_in_the_strict_box_from_any_pose_and_the_blade_stays_off_the_body() {
    let half = BOX_WIDTH / 2.0;
    for kit in Kit::ALL {
        for pose in ALL_POSES {
            for right in [true, false] {
                let (sk, blade) = guard(kit, &anim(pose, right));
                let mut before = None;
                for i in 0..=120 {
                    let age = f64::from(i) * 0.25;
                    let (now, sword) = kneel(kit, &sk, &blade, right, age);
                    assert!(now.body_inside_box(HEIGHT), "{kit:?} {pose:?} {age}");
                    for q in now.arms.iter().flatten() {
                        assert!(q.x.abs() <= half + ARM_OVERSHOOT + 1e-6);
                        assert!(q.y <= 0.0, "{kit:?} {pose:?} {age}: a hand in the ground");
                    }
                    for q in [sword.hilt, sword.tip] {
                        assert!(q.y < 0.0, "{kit:?} {pose:?} {age}: the blade in the ground");
                    }
                    let length = (sword.tip.x - sword.hilt.x).hypot(sword.tip.y - sword.hilt.y);
                    assert!((length - crate::sabre_display::BLADE_LENGTH).abs() < 1e-6);
                    // Pas de saut entre deux quarts de pas.
                    if let Some(last) = before.replace(now) {
                        let last: Skeleton = last;
                        for (a, b) in now.points().iter().zip(last.points()) {
                            let gap = (a.x - b.x).hypot(a.y - b.y);
                            assert!(gap < 5.0, "{kit:?} {pose:?} {age}: {gap}");
                        }
                    }
                    if pose == Pose::Idle {
                        let sign = if right { 1.0 } else { -1.0 };
                        let front = now
                            .legs
                            .iter()
                            .flatten()
                            .chain(&now.torso)
                            .map(|q| q.x * sign)
                            .fold(now.head.x * sign + HEAD_RADIUS - STROKE / 2.0, f64::max);
                        let back = (sword.hilt.x * sign).min(sword.tip.x * sign);
                        assert!(
                            back - BLADE_WIDTH / 2.0 >= front + STROKE / 2.0 - 1e-6,
                            "{kit:?} {age}: the blade at {back} crosses the body at {front}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn the_final_pose_fits_the_box_by_itself() {
    let sk = skeleton_of_rig(&kneel_rig(), true, 0.0, 1.0);
    assert!(sk.body_inside_box(HEIGHT));
}

#[test]
fn both_sides_mirror_each_other_and_a_replayed_step_gives_the_same_picture() {
    let picture = |game: &Sabre| {
        let v = game.player_view(1);
        let a = anim_of(&v, game.step());
        let (sk, blade) = guard(Kit::Souple, &a);
        let age = of(game, 1, u32::MAX, 0.3)?.kneel_age?;
        Some(kneel(Kit::Souple, &sk, &blade, a.right, age))
    };
    let (mut one, mut two) = (finished(0, false, 9), finished(0, false, 9));
    let mut drawn = 0;
    for _ in 0..40 {
        wait(&mut one, 1);
        wait(&mut two, 1);
        assert_eq!(picture(&one), picture(&two));
        drawn += u32::from(picture(&one).is_some());
    }
    assert!(drawn > 20);

    let (a, b) = (anim(Pose::Idle, true), anim(Pose::Idle, false));
    let ((ra, rb), (la, lb)) = (guard(Kit::Sec, &a), guard(Kit::Sec, &b));
    for age in [0.0, 3.0, 6.5, 12.0] {
        let (r, rs) = kneel(Kit::Sec, &ra, &rb, true, age);
        let (l, ls) = kneel(Kit::Sec, &la, &lb, false, age);
        for (x, y) in r.points().iter().zip(l.points()) {
            assert!((x.x + y.x).abs() < 1e-9 && (x.y - y.y).abs() < 1e-9);
        }
        assert!((rs.tip.x + ls.tip.x).abs() < 1e-9);
    }
}
