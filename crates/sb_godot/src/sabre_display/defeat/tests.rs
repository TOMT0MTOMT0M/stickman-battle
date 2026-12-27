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

/// Sens du dessin avant et après la chute : sans et avec demi-tour.
const SIDES: [(bool, bool); 4] = [(true, true), (false, false), (true, false), (false, true)];

fn flat(right: bool) -> Fall {
    Fall {
        right,
        shift: 0.0,
        planted: None,
    }
}

fn planted(right: bool) -> Fall {
    Fall {
        planted: Some(PLANTED_X),
        ..flat(right)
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
        assert_eq!(
            (start.drop, start.shift, start.landed),
            (0.0, 0.0, Some(0.0))
        );
        assert!(start.fall.is_some());
        // Entre deux pas simulés, l'âge avance avec l'affichage (144 et 240 Hz).
        assert_eq!(of(&game, loser, u32::MAX, 0.5).unwrap().landed, Some(0.5));
        let stands = of(&game, winner, u32::MAX, 0.5).unwrap();
        assert_eq!((stands.fall, stands.shift), (None, 0.0));
        assert_eq!(of(&game, 2, u32::MAX, 1.0), None);
        wait(&mut game, 300);
        assert!(of(&game, loser, u32::MAX, 1.0).unwrap().landed.unwrap() > 200.0);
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
            let solids = view::sabre_shown_solids(&game, 1.0);
            let gap = ground_gap(feet, &solids);
            in_the_air += u32::from(gap > 1.0);
            let mut last = 0.0;
            for _ in 0..120 {
                game.advance(&[StepInput::default(); 2]);
                let Some(end) = of(&game, loser, u32::MAX, 1.0) else {
                    continue;
                };
                assert!(end.drop >= last && end.drop <= gap, "it only goes down");
                last = end.drop;
                match end.landed {
                    None => assert!(game.step() < end.rest_at && end.shift == 0.0),
                    Some(_) => assert!(game.step() >= end.rest_at && end.drop == gap),
                }
            }
            assert_eq!(last, gap);
            assert!(of(&game, loser, u32::MAX, 1.0).unwrap().landed.is_some());
        }
    }
    assert!(in_the_air > 0, "no match ended with the loser in the air");
}

const ARENA: [PxRect; 3] = [
    PxRect {
        pos: Px { x: 0.0, y: 500.0 },
        size: Px { x: 1000.0, y: 20.0 },
    },
    PxRect {
        pos: Px { x: 0.0, y: 0.0 },
        size: Px { x: 16.0, y: 520.0 },
    },
    PxRect {
        pos: Px { x: 984.0, y: 0.0 },
        size: Px { x: 16.0, y: 520.0 },
    },
];

#[test]
fn close_to_the_winner_the_loser_falls_away_from_him() {
    let at = |x: f64, winner: f64, faces_right: bool| {
        let fall = fall_of(p(x, 500.0), p(winner, 500.0), faces_right, true, &ARENA);
        assert_eq!(fall.planted, None);
        (fall.right, fall.shift)
    };
    for faces_right in [true, false] {
        // Près : à l'opposé, un peu écarté ; plus l'écart est grand, moins il s'écarte.
        assert_eq!(at(508.0, 500.0, faces_right), (true, 12.0));
        assert_eq!(at(492.0, 500.0, faces_right), (false, -12.0));
        assert_eq!(at(520.0, 500.0, faces_right), (true, 4.0));
        assert_eq!(at(530.0, 500.0, faces_right), (true, 0.0));
        // Loin : devant lui, sans bouger.
        assert_eq!(at(583.0, 500.0, faces_right), (faces_right, 0.0));
        assert_eq!(at(417.0, 500.0, faces_right), (faces_right, 0.0));
        for dx in [45.0, 69.0, 70.0, 71.0, 81.0] {
            assert_eq!(at(500.0 + dx, 500.0, faces_right), (true, 0.0), "{dx}");
            assert_eq!(at(500.0 - dx, 500.0, faces_right), (false, 0.0), "{dx}");
        }
        // L'un sur l'autre : dans le dos du gagnant.
        assert_eq!(at(500.0, 500.0, faces_right), (false, -12.0));
    }
}

#[test]
fn the_dropped_sword_never_ends_at_the_winners_feet() {
    let half = BOX_WIDTH / 2.0;
    for tenths in 0..=1_500 {
        for behind in [-1.0, 1.0] {
            for faces_right in [true, false] {
                let ground = p(500.0, 500.0);
                let winner = 500.0 + behind * f64::from(tenths) / 10.0;
                let fall = fall_of(ground, p(winner, 500.0), faces_right, true, &ARENA);
                let (sk, blade) = guard(Kit::Souple, &anim(Pose::Idle, faces_right));
                let (_, sword) = kneel(Kit::Souple, &sk, &blade, faces_right, &fall, 100.0);
                for q in [sword.hilt, sword.tip] {
                    let gap = (ground.x + fall.shift + q.x - winner).abs();
                    assert!(gap >= half - 0.5, "winner at {winner}: {gap}");
                }
                // La lame entière d'un seul côté du gagnant.
                let x = |q: Px| ground.x + fall.shift + q.x - winner;
                assert!(x(sword.hilt) * x(sword.tip) > 0.0, "winner at {winner}");
            }
        }
    }
}

#[test]
fn the_side_never_changes_once_the_fall_can_be_seen() {
    for seed in 0..4 {
        for winner in 0..2 {
            for jumps in [false, true] {
                let mut game = finished(winner, jumps, seed);
                let over = game.match_view().phase_since;
                let mut seen: Option<End> = None;
                for _ in 0..150 {
                    game.advance(&[StepInput::default(); 2]);
                    // Le pire retard en ligne : tant que l'écart peut encore changer, rien.
                    let settled = game.step() - sb_net::MAX_PREDICTION as u32;
                    for alpha in [0.0, 0.5, 1.0] {
                        let now = of(&game, 1 - winner, settled, alpha);
                        assert!(settled >= over || now.is_none());
                        let (Some(now), before) = (now, seen) else {
                            assert_eq!(seen, None, "it never goes away");
                            continue;
                        };
                        if let Some(before) = before {
                            assert_eq!(now.fall, before.fall);
                            assert!(now.shift.abs() >= before.shift.abs());
                            assert!((now.shift - before.shift).abs() < 2.0, "no jump");
                        }
                        seen = Some(now);
                    }
                }
                assert!(seen.is_some());
            }
        }
    }
}

#[test]
fn the_dropped_sword_never_ends_in_a_wall() {
    let mut turned = 0;
    for x in 30..=970 {
        for gap in [-300.0, -60.0, -20.0, 0.0, 9.0, 39.0, 200.0] {
            for faces_right in [true, false] {
                let ground = p(f64::from(x), 500.0);
                let winner = p(ground.x + gap, 500.0);
                let fall = fall_of(ground, winner, faces_right, true, &ARENA);
                turned += u32::from(fall.right != faces_right);
                for kit in Kit::ALL {
                    let (sk, blade) = guard(kit, &anim(Pose::Idle, faces_right));
                    let (_, sword) = kneel(kit, &sk, &blade, faces_right, &fall, 100.0);
                    for q in [sword.hilt, sword.tip] {
                        let q = ground.x + fall.shift + q.x;
                        assert!(
                            q - BLADE_WIDTH / 2.0 > 16.0 && q + BLADE_WIDTH / 2.0 < 984.0,
                            "x {x}, winner at {gap}, facing right: {faces_right}: {q}"
                        );
                    }
                }
            }
        }
    }
    assert!(turned > 0);
}

#[test]
fn the_loser_is_drawn_first_so_the_winner_stays_in_front() {
    assert_eq!(draw_order(&[false, false]), [0, 1]);
    assert_eq!(draw_order(&[true, false]), [0, 1]);
    assert_eq!(draw_order(&[false, true]), [1, 0]);
    assert_eq!(draw_order(&[false; 8]), [0, 1, 2, 3, 4, 5, 6, 7]);
}

#[test]
fn nobody_keeps_running_or_floating_after_the_end() {
    let end = End {
        drop: 30.0,
        shift: 0.0,
        landed: None,
        rest_at: 110,
        fall: None,
    };
    let run = anim(Pose::Run, true);
    assert_eq!(resting(run, &end, 109), run, "not before the ground");
    let rest = resting(run, &end, 113);
    assert_eq!(
        (rest.pose, rest.age, rest.land_age),
        (Pose::Idle, 3, Some(3))
    );
    let flat = End { drop: 0.0, ..end };
    assert_eq!(resting(run, &flat, 113).land_age, None, "he did not fall");
    // Debout : la respiration en cours continue, sans repartir de zéro.
    let idle = anim(Pose::Idle, false);
    assert_eq!(resting(idle, &end, 113), idle);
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
        for (from, to) in SIDES {
            let (sk, blade) = guard(kit, &anim(Pose::Idle, from));
            let (first, held) = kneel(kit, &sk, &blade, from, &flat(to), 0.0);
            for (x, y) in first.points().iter().zip(sk.points()) {
                let gap = (x.x - y.x).hypot(x.y - y.y);
                assert!(gap < 1e-6, "{kit:?} {from} {to}: a jump of {gap}");
            }
            assert!((held.tip.x - blade.tip.x).hypot(held.tip.y - blade.tip.y) < 1e-6);
            assert!((held.hilt.x - blade.hilt.x).hypot(held.hilt.y - blade.hilt.y) < 1e-6);

            let last = kneel_steps(kit).max(BLADE_TOSS_STEPS);
            let (end, dropped) = kneel(kit, &sk, &blade, from, &flat(to), last);
            assert_eq!(
                (end, dropped),
                kneel(kit, &sk, &blade, from, &flat(to), 5_000.0),
                "it stays down"
            );
            // Lisible en miniature : un tiers de moins qu'un stickman debout, la tête basse.
            assert!(top(&end) < 0.67 * top(&sk), "{kit:?}: {}", top(&end));
            let sign = if to { 1.0 } else { -1.0 };
            assert!((end.head.x - end.torso[1].x) * sign > 5.0, "bowed head");
            for leg in end.legs {
                assert!((leg[1].x - leg[0].x) * sign > 10.0, "knees in front");
            }
            // L'épée est à terre, du côté de la chute, plus dans une main.
            for q in [dropped.hilt, dropped.tip] {
                assert!(q.y > -10.0 && q.y < 0.0 && q.x * sign > 15.0, "{q:?}");
                for arm in end.arms {
                    assert!((arm[2].x - q.x).hypot(arm[2].y - q.y) > 8.0);
                }
            }
        }
    }
}

/// Distance de `q` au segment `a`-`b`.
fn to_segment(q: Px, a: Px, b: Px) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let along = ((q.x - a.x) * dx + (q.y - a.y) * dy) / (dx * dx + dy * dy);
    let along = along.clamp(0.0, 1.0);
    (q.x - a.x - along * dx).hypot(q.y - a.y - along * dy)
}

/// Vide entre la lame et le corps (tête, cou, torse, jambes), épaisseurs comprises.
fn blade_gap(sk: &Skeleton, sword: &Blade) -> f64 {
    let far = |q: Px| to_segment(q, sword.hilt, sword.tip) - BLADE_WIDTH / 2.0;
    let mut gap = far(sk.head) - HEAD_RADIUS;
    let mut lines = vec![sk.neck.to_vec(), sk.torso.to_vec()];
    lines.extend(sk.legs.iter().map(|leg| leg.to_vec()));
    for line in lines {
        for w in line.windows(2) {
            for i in 0..=8 {
                let k = f64::from(i) / 8.0;
                let q = p(lerp(w[0].x, w[1].x, k), lerp(w[0].y, w[1].y, k));
                gap = gap.min(far(q) - STROKE / 2.0);
            }
        }
    }
    gap
}

#[test]
fn the_fall_stays_in_the_strict_box_from_any_pose_and_the_blade_stays_off_the_body() {
    let half = BOX_WIDTH / 2.0;
    for kit in Kit::ALL {
        for pose in ALL_POSES {
            let falls = SIDES.map(|(from, to)| (from, flat(to)));
            let planted = SIDES.map(|(from, to)| (from, planted(to)));
            for (from, fall) in falls.into_iter().chain(planted) {
                let (sk, blade) = guard(kit, &anim(pose, from));
                let mut before: Option<Skeleton> = None;
                for i in 0..=120 {
                    let age = f64::from(i) * 0.25;
                    let what = format!("{kit:?} {pose:?} {from} {fall:?} {age}");
                    let (now, sword) = kneel(kit, &sk, &blade, from, &fall, age);
                    assert!(now.body_inside_box(HEIGHT), "{what}");
                    for q in now.arms.iter().flatten() {
                        assert!(q.x.abs() <= half + ARM_OVERSHOOT + 1e-6, "{what}");
                        assert!(q.y <= 0.0, "{what}: a hand in the ground");
                    }
                    for q in [sword.hilt, sword.tip] {
                        assert!(q.y < 0.0, "{what}: the blade in the ground");
                    }
                    let length = (sword.tip.x - sword.hilt.x).hypot(sword.tip.y - sword.hilt.y);
                    assert!((length - crate::sabre_display::BLADE_LENGTH).abs() < 1e-6);
                    // Rien ne saute d'un quart de pas à l'autre, genoux compris.
                    if let Some(last) = before.replace(now) {
                        for (a, b) in now.points().iter().zip(last.points()) {
                            let gap = (a.x - b.x).hypot(a.y - b.y);
                            assert!(gap < 5.0, "{what}: {gap}");
                        }
                    }
                    // Le corps au repos, d'où part toute chute (`resting`).
                    if pose == Pose::Idle {
                        let gap = blade_gap(&now, &sword);
                        assert!(gap > 0.0, "{what}: the blade crosses the body ({gap})");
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
        let end = of(game, 1, u32::MAX, 0.3)?;
        let (fall, age) = end.fall.zip(end.landed)?;
        Some(kneel(Kit::Souple, &sk, &blade, a.right, &fall, age))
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
        for turns in [false, true] {
            let (r, rs) = kneel(Kit::Sec, &ra, &rb, true, &flat(!turns), age);
            let (l, ls) = kneel(Kit::Sec, &la, &lb, false, &flat(turns), age);
            for (x, y) in r.points().iter().zip(l.points()) {
                assert!((x.x + y.x).abs() < 1e-9 && (x.y - y.y).abs() < 1e-9);
            }
            assert!((rs.tip.x + ls.tip.x).abs() < 1e-9);
        }
    }
}

/// Les Corniches : le sol, les murs, deux corniches (y 440) et la poutre (y 280).
fn ledges() -> Vec<PxRect> {
    let game = Sabre::in_arena(2, 1, sb_sim::SabreArenaId::Ledges);
    view::sabre_shown_solids(&game, 1.0)
}

/// Un joueur arrêté en (x, y), en px, tourné vers la droite ou non.
fn stopped(x: f64, y: f64, right: bool) -> PlayerView {
    let pos = sb_sim::Vec2 {
        x: (x * 256.0) as i32,
        y: (y * 256.0) as i32,
    };
    PlayerView {
        pos,
        prev_pos: pos,
        facing: if right { Facing::Right } else { Facing::Left },
        ..Sabre::new(2, 1).player_view(0)
    }
}

#[test]
fn on_a_ledge_or_on_the_beam_both_land_there_and_not_on_the_floor() {
    let solids = ledges();
    for (x, y) in [(150.0, 440.0), (1150.0, 440.0), (650.0, 280.0)] {
        for up in [0.0, 30.0] {
            let players = [stopped(x, y - up, true), stopped(x + 40.0, y - up, false)];
            for slot in 0..2 {
                let end = end_of(&players, slot, slot == 1, 100, 60.0, &solids);
                assert_eq!(end.drop, up, "slot {slot} from ({x}, {y})");
                assert!(end.landed.is_some());
            }
        }
    }
}

/// Le dessin final est-il sur ce qui porte le perdant, sans mur ? Rend le bout de l'épée le plus
/// proche du gagnant, en px devant lui (négatif : derrière lui).
fn assert_sound(ground: Px, winner: Px, faces_right: bool, solids: &[PxRect]) -> f64 {
    let fall = fall_of(ground, winner, faces_right, true, solids);
    let what = format!("{ground:?}, winner {winner:?}, {faces_right}: {fall:?}");
    let floor = ground_under(ground, solids).unwrap();
    let mut near = f64::INFINITY;
    for kit in Kit::ALL {
        let (sk, blade) = guard(kit, &anim(Pose::Idle, faces_right));
        let (_, sword) = kneel(kit, &sk, &blade, faces_right, &fall, 100.0);
        let x = |q: Px| ground.x + fall.shift + q.x;
        for q in [
            sword.hilt,
            sword.tip,
            sword.crossguard[0],
            sword.crossguard[1],
        ] {
            // Ce qui touche le sol est sur le sol ; rien n'est dans un mur.
            if q.y > -12.0 {
                let on = x(q) > floor.pos.x && x(q) < floor.pos.x + floor.size.x;
                assert!(on, "{what}: the sword over the void at {}", x(q));
            }
            for s in solids {
                let inside = x(q) > s.pos.x
                    && x(q) < s.pos.x + s.size.x
                    && ground.y + q.y > s.pos.y
                    && ground.y + q.y < s.pos.y + s.size.y;
                assert!(!inside, "{what}: the sword in {s:?}");
            }
            let ahead = (x(q) - winner.x) * if fall.right { 1.0 } else { -1.0 };
            near = near.min(ahead);
        }
    }
    near
}

#[test]
fn near_an_edge_the_sword_and_the_loser_stay_on_the_platform() {
    let solids = ledges();
    let half = BOX_WIDTH / 2.0;
    // Le bord droit de la corniche de gauche, et les deux de la poutre.
    for (edge, y, out) in [
        (216.0, 440.0, 1.0),
        (756.0, 280.0, 1.0),
        (556.0, 280.0, -1.0),
    ] {
        for before in -13..=100 {
            let before = f64::from(before);
            let ground = p(edge - out * before, y);
            for dx in [24.0, 45.0, 60.0, 81.0, 95.0] {
                for faces_right in [true, false] {
                    let winner = p(ground.x - out * dx, y);
                    let near = assert_sound(ground, winner, faces_right, &solids);
                    let fall = fall_of(ground, winner, faces_right, true, &solids);
                    // Le corps entier reste sur la plateforme, dès que le gagnant laisse la place.
                    if dx >= 60.0 {
                        let left = before - fall.shift * out;
                        assert!(left >= half - 1e-9, "{before} px from {edge}: {fall:?}");
                    }
                    if dx >= 45.0 && before >= half && fall.right == (out > 0.0) {
                        assert!(
                            near >= half,
                            "{before}, {dx}: at the winner's feet ({near})"
                        );
                    }
                }
            }
        }
    }
    // Loin du gagnant et tourné vers le vide : il se tourne vers l'intérieur.
    let fall = fall_of(p(190.0, 440.0), p(80.0, 440.0), true, true, &solids);
    assert_eq!((fall.right, fall.planted), (false, None));
    // Le gagnant est sur le sol, en dessous : il ne compte pas.
    let fall = fall_of(p(100.0, 440.0), p(90.0, 600.0), false, true, &solids);
    assert!(!fall.right && fall.shift == 0.0);
}

#[test]
fn near_a_wall_the_loser_still_turns_away_from_a_close_winner() {
    let half = BOX_WIDTH / 2.0;
    let mut planted = 0;
    for from_wall in 14..=120 {
        for dx in 1..=81 {
            let (from_wall, dx) = (f64::from(from_wall), f64::from(dx));
            for faces_right in [true, false] {
                let ground = p(984.0 - from_wall, 500.0);
                let winner = p(ground.x - dx, 500.0);
                let near = assert_sound(ground, winner, faces_right, &ARENA);
                let fall = fall_of(ground, winner, faces_right, true, &ARENA);
                if from_wall < FLAT_ROOM && dx <= SHIFT_MAX_PX {
                    // Presque l'un sur l'autre : il est passé de l'autre côté, l'épée devant lui.
                    assert_eq!((fall.right, fall.planted), (false, None));
                    assert!(near >= half, "{from_wall}, {dx}: {near}");
                    continue;
                }
                assert!(fall.right, "{from_wall}, {dx}: towards the winner");
                // Il s'écarte moins avant de planter l'épée, et ne recule jamais sur le gagnant.
                assert_eq!(fall.planted.is_some(), from_wall < FLAT_ROOM);
                assert!(
                    dx + fall.shift >= dx.min(CLEAR_PX),
                    "{from_wall}, {dx}: {fall:?}"
                );
                if dx >= 45.0 {
                    assert!(near >= half, "{from_wall}, {dx}: {near}");
                }
                planted += u32::from(fall.planted.is_some());
            }
        }
    }
    assert!(planted > 0);
    // Exactement l'un sur l'autre contre le mur : devant le gagnant, où il y a la place.
    let fall = fall_of(p(30.0, 500.0), p(30.0, 500.0), false, true, &ARENA);
    assert_eq!((fall.right, fall.shift, fall.planted), (true, 12.0, None));
}

mod played;
