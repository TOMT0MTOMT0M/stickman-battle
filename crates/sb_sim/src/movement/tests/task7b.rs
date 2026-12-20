//! Tests de la tâche 7b : critère 8 pour le saut mural, critères 21 à 23 de la spec 001 et cas
//! limites des murs et du plafond. Parmi des solides sur mesure par le pas sans les limites de
//! mort (`sandbox::move_player`), mur à gauche puis à droite (miroir exact), ou dans la vraie
//! arène par `advance`. Numéros de pas de la convention : saut mural au pas W (image 1), images
//! 1 à 8 aux pas W à W + 7, directions de retour au pas W + 8 ; accroche détectée à la fin du
//! pas H - 1, images 1 à 60 aux pas H à H + 59, chute au pas H + 60.
#![allow(
    clippy::needless_range_loop,
    reason = "states are indexed by step number, as in the convention of the spec"
)]

use alloc::vec;

use super::task7a::{HALF, act, among, left_at, oriented, play_among, px_rect};
use super::*;
use crate::collision::{CORNER_TOLERANCE, Obstacles, detect_surfaces};
use crate::math::integrate_axis;
use crate::player::BODY_HEIGHT;

const NO_V: Vertical = Vertical::None;
const UP: Vertical = Vertical::Up;
/// The wall jump moves 600 px/s × 256 / 60 = 2 560 units per step, with no remainder.
const WALL_JUMP_STEP: i32 = 2560;
/// Tall wall from x = 100 to 116 px, for y from 0 to 1 000 px.
const WALL: (i32, i32, i32, i32) = (100, 0, 116, 1000);
/// Floor at y = 1 000 px.
const FLOOR: (i32, i32, i32, i32) = (-2000, 1000, 2000, 1016);
/// Ceiling whose underside is at y = 500 px: a standing head touches it with the feet at 596.
const CEILING: (i32, i32, i32, i32) = (-1000, 484, 1000, 500);
const CEILING_FEET: i32 = 596;

fn r((x0, y0, x1, y1): (i32, i32, i32, i32)) -> Rect {
    px_rect(x0, y0, x1, y1)
}

/// `rects` given for a wall on the left of the player (`s` = 1), mirrored for `s` = -1.
fn world(rects: &[(i32, i32, i32, i32)], s: i32) -> Vec<Rect> {
    let solids: Vec<Rect> = rects.iter().map(|&t| r(t)).collect();
    oriented(&solids, s)
}

/// x of a player touching the wall: on its right (`s` = 1, wall on the left), or the mirror.
fn at_wall(s: i32) -> i32 {
    s * (WALL.2 * PX + HALF)
}

/// Standing box in the air at the wall, feet at `feet_px`, contacts detected.
fn touching(s: i32, feet_px: i32, solids: &[Rect]) -> PlayerState {
    let p = among(solids, at_wall(s), feet_px * PX);
    assert!(if s > 0 { p.wall_left } else { p.wall_right });
    assert!(!p.on_ground);
    p
}

/// The wall is on the side `-s`: pushing it is `towards(-s)`, outward is `towards(s)`.
fn facing_of(sign: i32) -> Facing {
    if sign > 0 {
        Facing::Right
    } else {
        Facing::Left
    }
}

fn touches_wall(p: &PlayerState) -> bool {
    p.wall_left || p.wall_right
}

// Critère 21 : en poussant vers le mur, en l'air, la chute est limitée à 260 px/s (66 560
// unités). Depuis l'arrêt : la gravité jusqu'à la limite, puis la limite, contre le mur, pose
// `WallSlide`, regard tourné vers le mur. Sans pousser (aucune direction, ou à l'opposé) :
// la chute ordinaire, pose `Fall`. Mur à gauche puis à droite.
#[test]
fn wall_slide_limits_the_fall_to_260_px_per_s() {
    assert_eq!(WALL_SLIDE_MAX_FALL, 66_560);
    for s in [1, -1] {
        let solids = world(&[WALL, FLOOR], s);
        let push = inp(towards(-s), NONE);
        let rec = play_among(touching(s, 300, &solids), &solids, 12, |_, _| push);
        for t in 1..=12 {
            let expected = (i32::try_from(t).unwrap() * GRAVITY).min(WALL_SLIDE_MAX_FALL);
            assert_eq!(rec[t].vel.y, expected, "{s} {t}");
            assert_eq!(rec[t].pos.x, at_wall(s));
            assert_eq!(rec[t].pose, Pose::WallSlide);
            assert_eq!(rec[t].facing, facing_of(-s));
        }
        assert_eq!(rec[1].pose_since, 1);
        for h in [N, towards(s)] {
            let rec = play_among(touching(s, 300, &solids), &solids, 12, |_, _| inp(h, NONE));
            assert_eq!(rec[12].vel.y, 12 * GRAVITY, "{s} {h:?}");
            assert_eq!(rec[12].pose, Pose::Fall);
        }
    }
}

// Critère 21, seuil à l'unité près : une chute qui atteint 260 px/s pile reste à 260 px/s,
// avec ou sans pousser ; une unité de plus est ramenée à 260 px/s en poussant, et pas sans.
// Une arrivée à 1 500 px/s est ramenée à 260 px/s dès le premier pas (H).
#[test]
fn wall_slide_limit_to_the_unit() {
    for s in [1, -1] {
        let solids = world(&[WALL, FLOOR], s);
        for (start, pushed, plain) in [
            (
                WALL_SLIDE_MAX_FALL - GRAVITY,
                WALL_SLIDE_MAX_FALL,
                WALL_SLIDE_MAX_FALL,
            ),
            (
                WALL_SLIDE_MAX_FALL - GRAVITY + 1,
                WALL_SLIDE_MAX_FALL,
                WALL_SLIDE_MAX_FALL + 1,
            ),
            (MAX_FALL, WALL_SLIDE_MAX_FALL, MAX_FALL),
        ] {
            for (h, expected) in [(towards(-s), pushed), (N, plain)] {
                let mut p = touching(s, 300, &solids);
                p.vel.y = start;
                let rec = play_among(p, &solids, 1, |_, _| inp(h, NONE));
                assert_eq!(rec[1].vel.y, expected, "{s} {start} {h:?}");
            }
        }
    }
}

// Critère 21 et convention : le contact sert au pas suivant. À une unité du mur, le pas 1
// pousse et touche le mur (pose `WallSlide` dès ce pas, contact lu à la fin du pas), mais la
// limite ne s'applique qu'au pas 2.
#[test]
fn wall_slide_starts_the_step_after_the_contact() {
    for s in [1, -1] {
        let solids = world(&[WALL, FLOOR], s);
        let mut p = among(&solids, at_wall(s) + s, 300 * PX);
        assert!(!touches_wall(&p));
        p.vel.y = WALL_SLIDE_MAX_FALL - GRAVITY + 1;
        let rec = play_among(p, &solids, 2, |_, _| inp(towards(-s), NONE));
        assert_eq!(rec[1].pos.x, at_wall(s));
        assert_eq!(rec[1].vel.x, 0);
        assert!(touches_wall(&rec[1]));
        assert_eq!(rec[1].vel.y, WALL_SLIDE_MAX_FALL + 1, "{s}");
        assert_eq!(rec[1].pose, Pose::WallSlide);
        assert_eq!(rec[2].vel.y, WALL_SLIDE_MAX_FALL, "{s}");
    }
}

// Critère 22 : saut mural à 600 px/s vers l'extérieur et 1 050 px/s vers le haut, au contact
// (écart de 0), sans pousser, en poussant vers le mur ou à l'opposé. Il recharge le double
// saut, tourne le regard vers l'extérieur, et ouvre les 8 images (7 à la fin du pas, la baisse
// de ce pas comprise). Pose `WallJump` au pas de l'appui.
#[test]
fn wall_jump_leaves_at_600_out_and_1050_up() {
    assert_eq!((WALL_JUMP_OUT_SPEED, WALL_JUMP_SPEED), (153_600, 268_800));
    for s in [1, -1] {
        let solids = world(&[WALL, FLOOR], s);
        for h in [N, towards(-s), towards(s)] {
            let mut start = touching(s, 600, &solids);
            start.double_jump_ready = false;
            start.facing = facing_of(-s);
            let rec = play_among(start, &solids, 1, |_, _| inp(h, TAP));
            let p = &rec[1];
            assert_eq!((p.pose, p.pose_since), (Pose::WallJump, 1), "{s} {h:?}");
            assert_eq!(
                p.vel,
                Vec2 {
                    x: s * WALL_JUMP_OUT_SPEED,
                    y: -WALL_JUMP_SPEED + GRAVITY
                }
            );
            assert!(left_at(&rec, 1, s * WALL_JUMP_OUT_SPEED));
            let (y, _) = integrate_axis(
                rec[0].pos.y,
                0,
                -WALL_JUMP_SPEED,
                -WALL_JUMP_SPEED + GRAVITY,
            );
            assert_eq!(p.pos.y, y);
            assert_eq!(p.facing, facing_of(s));
            assert!(p.double_jump_ready);
            assert_eq!(p.wall_jump_left, WALL_JUMP_STEPS - 1);
            assert!(!touches_wall(p));
        }
    }
}

// Critère 22 : « il suffit de toucher le mur (écart de 0) ». À une unité du mur, pas de saut
// mural : le double saut s'il est disponible, rien sinon.
#[test]
fn no_wall_jump_one_unit_away() {
    for s in [1, -1] {
        let solids = world(&[WALL, FLOOR], s);
        for ready in [true, false] {
            let mut p = among(&solids, at_wall(s) + s, 600 * PX);
            p.double_jump_ready = ready;
            assert!(!touches_wall(&p));
            let rec = play_among(p, &solids, 1, |_, _| inp(N, TAP));
            if ready {
                assert_eq!(
                    (rec[1].pose, rec[1].vel),
                    (
                        Pose::DoubleJump,
                        Vec2 {
                            x: 0,
                            y: -DOUBLE_JUMP_SPEED + GRAVITY
                        }
                    )
                );
            } else {
                assert_eq!((rec[1].pose, rec[1].vel.y), (Pose::Fall, GRAVITY), "{s}");
            }
        }
    }
}

// Cas limites « 8 images du saut mural » et « sens du regard ». Saut mural au pas 1 : aux
// pas 1 à 8, la vitesse reste à 600 px/s vers l'extérieur et le regard ne bouge pas, quelle
// que soit la direction tenue ; au pas 9, la direction reprend (135 px/s par image en l'air,
// ou rien au-dessus de 540 dans le sens du mouvement) et le regard la suit.
#[test]
fn wall_jump_ignores_the_directions_for_8_images() {
    for s in [1, -1] {
        let solids = world(&[WALL, FLOOR], s);
        let out = s * WALL_JUMP_OUT_SPEED;
        for (h, at_9) in [
            (towards(-s), out - s * AIR_ACCEL),
            (N, out - s * AIR_ACCEL),
            (towards(s), out),
        ] {
            let rec = play_among(touching(s, 900, &solids), &solids, 9, |t, _| {
                if t == 1 { inp(N, TAP) } else { inp(h, NONE) }
            });
            for t in 1..=8 {
                assert_eq!(rec[t].vel.x, out, "{s} {h:?} {t}");
                assert_eq!(rec[t].facing, facing_of(s), "{s} {h:?} {t}");
                assert_eq!(rec[t].wall_jump_left, 8 - u8::try_from(t).unwrap());
                assert_eq!(rec[t].pose, Pose::WallJump);
            }
            assert_eq!(rec[9].vel.x, at_9, "{s} {h:?}");
            let facing_9 = if h == N {
                facing_of(s)
            } else {
                facing_of(h_sign(h))
            };
            assert_eq!(rec[9].facing, facing_9);
        }
    }
}

fn h_sign(h: Horizontal) -> i32 {
    match h {
        Horizontal::None => 0,
        Horizontal::Left => -1,
        Horizontal::Right => 1,
    }
}

// Cas limite « 8 images du saut mural » : un double saut n'y met pas fin. Double saut au pas
// 4 : vitesse vers l'extérieur et regard gardés jusqu'au pas 8, direction de retour au pas 9.
#[test]
fn a_double_jump_does_not_end_the_8_images() {
    for s in [1, -1] {
        let solids = world(&[WALL, FLOOR], s);
        let back = towards(-s);
        let rec = play_among(touching(s, 900, &solids), &solids, 9, |t, _| match t {
            1 | 4 => inp(back, TAP),
            _ => inp(back, NONE),
        });
        assert_eq!(rec[4].pose, Pose::DoubleJump);
        assert_eq!(rec[4].vel.y, -DOUBLE_JUMP_SPEED + GRAVITY);
        for t in 4..=8 {
            assert_eq!(rec[t].vel.x, s * WALL_JUMP_OUT_SPEED, "{s} {t}");
            assert_eq!(rec[t].facing, facing_of(s));
        }
        assert_eq!(rec[9].vel.x, s * (WALL_JUMP_OUT_SPEED - AIR_ACCEL));
        assert_eq!(rec[9].facing, facing_of(-s));
    }
}

/// The wall, the floor, and a second wall on the outward side, whose face is exactly 4 steps
/// of wall jump away from the box: the move of step 4 ends exactly in contact.
fn shaft(s: i32) -> Vec<Rect> {
    let face = WALL.2 * PX + 2 * HALF + 4 * WALL_JUMP_STEP;
    let second = Rect {
        min: Vec2 { x: face, y: 0 },
        max: Vec2 {
            x: face + 16 * PX,
            y: 1000 * PX,
        },
    };
    oriented(&[r(WALL), r(FLOOR), second], s)
}

// Cas limite « 8 images du saut mural » : une collision horizontale y met fin. Le déplacement
// du pas 4 finit pile au contact du second mur : la vitesse reste à 600 px/s un pas (ADR
// 0002), mais le contact est lu et les 8 images finissent là. Au pas 5, la direction reprend
// et le regard la suit : la vitesse (465 px/s, encore vers le mur) bute, puis repart à
// 135 px/s dans la direction tenue au pas 6. Ou un appui au pas 5 fait un autre saut mural,
// qui les relance.
#[test]
fn a_horizontal_collision_ends_the_8_images() {
    for s in [1, -1] {
        let solids = shaft(s);
        let back = towards(-s);
        for press_at_5 in [false, true] {
            let rec = play_among(touching(s, 900, &solids), &solids, 6, |t, _| match t {
                1 => inp(N, TAP),
                5 if press_at_5 => inp(back, TAP),
                _ => inp(back, NONE),
            });
            assert_eq!(rec[3].wall_jump_left, 5);
            let p = &rec[4];
            assert_eq!(p.pos.x, at_wall(s) + s * 4 * WALL_JUMP_STEP);
            assert_eq!(p.vel.x, s * WALL_JUMP_OUT_SPEED, "speed kept one step");
            assert!(if s > 0 { p.wall_right } else { p.wall_left });
            assert_eq!(p.wall_jump_left, 0, "{s}");
            let p = &rec[5];
            assert_eq!(p.facing, facing_of(-s));
            if press_at_5 {
                assert_eq!((p.pose, p.pose_since), (Pose::WallJump, 5));
                assert_eq!(p.vel.x, -s * WALL_JUMP_OUT_SPEED);
                assert_eq!(p.wall_jump_left, WALL_JUMP_STEPS - 1);
            } else {
                assert_eq!((p.pos.x, p.vel.x), (rec[4].pos.x, 0), "{s}");
                assert_eq!(rec[6].vel.x, -s * AIR_ACCEL, "{s}");
            }
        }
    }
}

// Cas limite « 8 images du saut mural » : une accroche au plafond y met fin. Saut mural
// maintenu sous un plafond : dès l'accroche, la vitesse est ramenée à 380 px/s et la direction
// tenue (vers le mur) s'applique avec les accélérations de l'air ; le regard la suit (H).
#[test]
fn a_hang_ends_the_8_images() {
    for s in [1, -1] {
        let solids = world(&[WALL, FLOOR, CEILING], s);
        let back = towards(-s);
        let rec = play_among(
            touching(s, CEILING_FEET + 40, &solids),
            &solids,
            8,
            |t, _| inp(back, if t == 1 { PRESS } else { HOLD }),
        );
        let hang = (1..=8).find(|&t| rec[t].hanging).unwrap();
        assert!(hang >= 2, "{hang}");
        assert!(rec[hang - 1].on_ceiling && rec[hang - 1].wall_jump_left > 0);
        assert_eq!(rec[hang - 1].vel.x, s * WALL_JUMP_OUT_SPEED);
        let p = &rec[hang];
        assert_eq!((p.pose, p.wall_jump_left), (Pose::Ceiling, 0));
        assert!(left_at(&rec, hang, s * HANG_SPEED), "{s}");
        assert_eq!(
            p.vel,
            Vec2 {
                x: s * (HANG_SPEED - AIR_ACCEL),
                y: 0
            }
        );
        assert_eq!(p.facing, facing_of(-s));
    }
}

// Cas limite « dash pendant les 8 images du saut mural » : il y met fin. Dash au pas 3 en
// diagonale, vers le haut et vers le mur : il part dans sa direction, le regard la suit
// aussitôt (H), et la vitesse du dash remplace celle du saut mural.
#[test]
fn a_dash_ends_the_8_images() {
    for s in [1, -1] {
        let solids = world(&[WALL, FLOOR], s);
        let back = towards(-s);
        let rec = play_among(touching(s, 900, &solids), &solids, 3, |t, _| match t {
            1 => inp(N, TAP),
            3 => act(back, UP, NONE, true),
            _ => idle(),
        });
        let p = &rec[3];
        assert_eq!((p.pose, p.wall_jump_left), (Pose::Dash, 0));
        // 1 600 × sin 45° px/s on each axis (ADR 0002), not blocked by the wall 20 px away.
        let diag = 289_625;
        assert_eq!(
            p.vel,
            Vec2 {
                x: -s * diag,
                y: -diag
            }
        );
        assert!(left_at(&rec, 3, -s * diag), "{s}");
        assert_eq!(p.facing, facing_of(-s));
    }
}

// Critère 8 pour le saut mural : bouton maintenu, gravité réduite pendant 6 images à partir
// du premier pas qui débute avec une vitesse nulle ou vers le bas, normale à la 7e ; bouton
// tapé, jamais réduite. La pose `WallJump` dure jusqu'au sommet (H), puis `Fall`.
#[test]
fn wall_jump_has_the_reduced_gravity_at_the_apex() {
    for s in [1, -1] {
        let solids = world(&[WALL, FLOOR], s);
        for held in [true, false] {
            let rec = play_among(touching(s, 900, &solids), &solids, 50, |t, _| {
                let jump = match (t, held) {
                    (1, true) => PRESS,
                    (1, false) => TAP,
                    (_, true) => HOLD,
                    (_, false) => NONE,
                };
                inp(N, jump)
            });
            let start = (2..rec.len()).find(|&t| rec[t - 1].vel.y >= 0).unwrap();
            assert!(rec[1..start - 1].iter().all(|p| p.vel.y < 0));
            // (H) The WallJump pose lasts until the apex, then Fall.
            assert!(rec[1..start - 1].iter().all(|p| p.pose == Pose::WallJump));
            assert_eq!(rec[start - 1].pose, Pose::Fall);
            for t in 2..=start + 7 {
                let reduced = held && (start..start + 6).contains(&t);
                let expected = if reduced { APEX_GRAVITY } else { GRAVITY };
                assert_eq!(gravity_at(&rec, t), expected, "{s} {held} {t}");
            }
        }
    }
}

// Cas limite « plusieurs sauts possibles à la fois » : sol ou coyote time, puis mur, puis
// buffer si le sol arrive, puis double saut. Contre le mur : au sol, un saut du sol ; pendant
// le coyote time, un saut du sol ; en descente vers le sol proche, un saut mural et pas un
// appui gardé (qui part à une unité du mur) ; double saut disponible, un saut mural.
#[test]
fn jump_priority_against_a_wall() {
    for s in [1, -1] {
        let solids = world(&[WALL, FLOOR], s);
        let jump_of = |p: PlayerState| play_among(p, &solids, 1, |_, _| inp(N, TAP))[1].clone();
        // On the ground.
        let p = jump_of(touching_ground(s, &solids));
        assert_eq!(
            (p.pose, p.vel.y),
            (Pose::Jump, -JUMP_SPEED + GRAVITY),
            "{s}"
        );
        // Coyote time.
        let mut p = touching(s, 600, &solids);
        p.coyote_left = COYOTE_STEPS;
        let p = jump_of(p);
        assert_eq!(
            (p.pose, p.vel.y),
            (Pose::Jump, -JUMP_SPEED + GRAVITY),
            "{s}"
        );
        // Ground foreseen within 6 images, double jump available.
        let mut p = touching(s, 970, &solids);
        p.vel.y = MAX_FALL;
        let mut away = p.clone();
        away.pos.x += s;
        detect_surfaces(&mut away, &Obstacles { solids: &solids });
        let p = jump_of(p);
        assert_eq!((p.pose, p.buffer_left), (Pose::WallJump, 0), "{s}");
        let away = jump_of(away);
        assert_eq!(
            (away.pose, away.buffer_left),
            (Pose::Fall, BUFFER_STEPS),
            "{s}"
        );
        // Double jump available, nothing else.
        let mut p = touching(s, 600, &solids);
        p.double_jump_ready = true;
        let p = jump_of(p);
        assert_eq!(p.pose, Pose::WallJump);
        assert!(p.double_jump_ready);
    }
}

fn touching_ground(s: i32, solids: &[Rect]) -> PlayerState {
    let p = among(solids, at_wall(s), FLOOR.1 * PX);
    assert!(p.on_ground && touches_wall(&p));
    p
}

// Cas limites « saut pressé pendant un dash » et « dash et saut au même pas » contre un mur :
// toujours un dash-saut, jamais un saut mural (la règle du dash passe avant la priorité du
// mur, critère 14). En l'air, il utilise le double saut et garde la vitesse horizontale du
// dash. Dash vers le haut le long du mur, appui au pas 3 : vitesse horizontale du dash (0) ;
// dash horizontal vers l'extérieur et saut au même pas : départ à 1 600 px/s.
#[test]
fn a_jump_during_a_dash_against_a_wall_is_a_dash_jump() {
    for s in [1, -1] {
        let solids = world(&[WALL, FLOOR], s);
        let rec = play_among(touching(s, 900, &solids), &solids, 3, |t, _| match t {
            1 => act(N, UP, NONE, true),
            3 => inp(N, TAP),
            _ => idle(),
        });
        assert_eq!((rec[2].pose, rec[2].dash_left), (Pose::Dash, 7));
        assert!(touches_wall(&rec[2]) && rec[2].double_jump_ready);
        let p = &rec[3];
        assert_eq!((p.pose, p.dash_left), (Pose::DoubleJump, 0), "{s}");
        assert_eq!(
            p.vel,
            Vec2 {
                x: 0,
                y: -DOUBLE_JUMP_SPEED + GRAVITY
            }
        );
        // Spent by the dash-jump, recharged at once by the wall still touched at the end.
        assert!(p.double_jump_ready && touches_wall(p) && p.wall_jump_left == 0);

        // Dash outwards and jump at the same step, in the air against the wall.
        let rec = play_among(touching(s, 900, &solids), &solids, 1, |_, _| {
            act(towards(s), NO_V, TAP, true)
        });
        let p = &rec[1];
        assert_eq!((p.pose, p.dash_left), (Pose::DoubleJump, 0), "{s}");
        assert!(left_at(&rec, 1, s * DASH_SPEED), "{s}");
        assert_eq!(p.vel.y, -DOUBLE_JUMP_SPEED + GRAVITY);
        assert_eq!(p.dash_cooldown, DASH_COOLDOWN_STEPS - 1);
        assert!(!p.double_jump_ready && p.wall_jump_left == 0);
        assert_eq!(p.facing, facing_of(s));
    }
}

// (H) Un mur de chaque côté (puits de 28 px pile) : le saut mural part vers la droite, et la
// collision immédiate met fin aux 8 images.
#[test]
fn a_wall_on_each_side_jumps_to_the_right() {
    let solids = [px_rect(-16, 0, 0, 1000), px_rect(28, 0, 44, 1000), r(FLOOR)];
    let p = among(&solids, HALF, 600 * PX);
    assert!(p.wall_left && p.wall_right);
    let rec = play_among(p, &solids, 1, |_, _| inp(N, TAP));
    assert_eq!(rec[1].pose, Pose::WallJump);
    assert_eq!(rec[1].facing, Facing::Right);
    assert_eq!((rec[1].pos.x, rec[1].vel.x), (HALF, 0));
    assert_eq!(rec[1].wall_jump_left, 0);
}

// Critère 23 : saut maintenu contre le plafond, gravité coupée, course à 380 px/s avec les
// accélérations de l'air (135, 270, puis 380), freinage de 135 par image sans direction. Le
// stickman reste au contact, pose `Ceiling`, sans gravité réduite ensuite (critère 8).
#[test]
fn hang_cuts_gravity_and_runs_at_380() {
    assert_eq!(HANG_SPEED, 97_280);
    for s in [1, -1] {
        let solids = world(&[CEILING, FLOOR], s);
        let start = among(&solids, 0, CEILING_FEET * PX);
        assert!(start.on_ceiling);
        let rec = play_among(start, &solids, 12, |t, _| {
            inp(if t <= 6 { towards(s) } else { N }, HOLD)
        });
        let vx: Vec<i32> = rec[1..=12].iter().map(|p| p.vel.x / PX).collect();
        assert_eq!(
            vx,
            [135, 270, 380, 380, 380, 380, 245, 110, 0, 0, 0, 0].map(|v| s * v)
        );
        for p in &rec[1..=12] {
            assert_eq!((p.pos.y, p.vel.y), (CEILING_FEET * PX, 0));
            assert_eq!((p.pose, p.pose_since), (Pose::Ceiling, 1));
            assert!(p.hanging && p.on_ceiling && p.apex_left == 0);
        }
    }
}

// Critère 23 : 60 images. Accroche détectée avant le pas 1 : pas 1 à 60 accrochés (dernière
// image au pas 60), chute au pas 61 avec la gravité normale, bouton toujours tenu, vitesse
// horizontale gardée. Le sol recharge les 60 images.
#[test]
fn hang_lasts_60_images() {
    assert_eq!(HANG_STEPS, 60);
    for s in [1, -1] {
        let solids = world(&[CEILING, FLOOR], s);
        let mut start = among(&solids, 0, CEILING_FEET * PX);
        start.vel.x = s * 100 * PX;
        let rec = play_among(start, &solids, 120, |t, _| {
            inp(if t <= 5 { towards(s) } else { N }, HOLD)
        });
        for t in 1..=60 {
            assert_eq!(rec[t].pose, Pose::Ceiling, "{s} {t}");
            assert_eq!(rec[t].vel.y, 0);
            assert_eq!(usize::from(rec[t].hang_left), 60 - t);
        }
        assert_eq!(rec[61].pose, Pose::Fall);
        assert_eq!(rec[61].vel.y, GRAVITY, "plain gravity, no reduced one");
        assert!(rec[60].on_ceiling && !rec[61].hanging);
        let landing = (61..).find(|&t| rec[t].on_ground).unwrap();
        assert!(rec[61..landing].iter().all(|p| p.hang_left == 0));
        assert_eq!(rec[landing].hang_left, HANG_STEPS);
    }
}

// Critère 23 : les 60 images se partagent entre toutes les accroches. 30 images (pas 1 à 30),
// lâché au pas 31, double saut au pas 32 qui ramène la tête au plafond, accroche de nouveau
// du pas 33 au pas 62 (les 30 images restantes), chute au pas 63.
#[test]
fn hang_images_are_shared_between_hangs() {
    for s in [1, -1] {
        let solids = world(&[CEILING, FLOOR], s);
        let start = among(&solids, 0, CEILING_FEET * PX);
        let rec = play_among(start, &solids, 70, |t, _| match t {
            31 => idle(),
            32 => inp(N, PRESS),
            _ => inp(N, HOLD),
        });
        assert_eq!((rec[30].pose, rec[30].hang_left), (Pose::Ceiling, 30));
        assert_eq!((rec[31].pose, rec[31].vel.y), (Pose::Fall, GRAVITY));
        assert_eq!(rec[32].pose, Pose::DoubleJump);
        assert!(rec[32].on_ceiling && rec[32].vel.y == 0, "head bump");
        assert_eq!((rec[33].pose, rec[33].pose_since), (Pose::Ceiling, 33));
        assert_eq!((rec[62].pose, rec[62].hang_left), (Pose::Ceiling, 0), "{s}");
        assert_eq!(rec[63].pose, Pose::Fall);
        assert_eq!(rec[63].vel.y, GRAVITY);
    }
}

// Critère 23 : un mur touché recharge aussi les 60 images (H). Après 50 images, lâché, puis
// poussé contre un mur, en l'air : 60 de nouveau, et l'accroche suivante en a 60.
#[test]
fn a_wall_contact_recharges_the_hang() {
    for s in [1, -1] {
        let solids = world(&[WALL, CEILING, FLOOR], s);
        let start = among(&solids, at_wall(s) + s * 3 * PX, CEILING_FEET * PX);
        assert!(start.on_ceiling && !touches_wall(&start));
        let rec = play_among(start, &solids, 60, |t, _| match t {
            1..=50 => inp(N, HOLD),
            _ => inp(towards(-s), NONE),
        });
        assert_eq!(rec[50].hang_left, 10);
        let touch = (51..=60).find(|&t| touches_wall(&rec[t])).unwrap();
        assert!(rec[51..touch].iter().all(|p| p.hang_left == 10));
        assert_eq!(rec[touch].hang_left, HANG_STEPS, "{s}");
    }
}

// Réponse 94 de Hugo (spec 009, critère 7) : sous un plafond qui touche un mur, le mur touché
// pendant l'accroche ne la recharge plus. L'accroche dans le coin dure 60 images (pas 1 à 60),
// comme ailleurs, puis le stickman tombe le long du mur, bouton et direction tenus, sans jamais
// se raccrocher. Hors accroche, le mur recharge toujours (J5) : 60 de nouveau dès le pas 61.
#[test]
fn a_hang_in_a_wall_corner_lasts_60_images() {
    for s in [1, -1] {
        let solids = world(&[WALL, CEILING, FLOOR], s);
        let start = among(&solids, at_wall(s), CEILING_FEET * PX);
        let rec = play_among(start.clone(), &solids, 200, |_, _| inp(towards(-s), HOLD));
        // Determinism: the same start and inputs give the same states, step by step.
        let again = play_among(start, &solids, 200, |_, _| inp(towards(-s), HOLD));
        assert_eq!(rec, again, "{s}");
        for t in 1..=60 {
            assert_eq!(rec[t].pose, Pose::Ceiling, "{s} {t}");
            assert!(touches_wall(&rec[t]), "{s} {t}");
            assert_eq!(usize::from(rec[t].hang_left), 60 - t, "{s} {t}");
        }
        assert!(!rec[61].hanging, "{s}");
        assert!(touches_wall(&rec[61]));
        assert_eq!(
            rec[61].hang_left, HANG_STEPS,
            "{s}: the wall recharges out of a hang"
        );
        assert!(rec[61..].iter().all(|p| p.pose != Pose::Ceiling), "{s}");
        assert!(rec[200].on_ground, "{s}: it fell");

        // Rollback: saved at the end of step 30, another branch (the button let go, a jump
        // away), restored with `clone_from`: the hang still ends at step 60, as without the
        // branch, state for state.
        let obstacles = Obstacles { solids: &solids };
        let saved = rec[30].clone();
        let mut p = saved.clone();
        for t in 31..=50 {
            let input = act(towards(s), NO_V, if t == 33 { PRESS } else { NONE }, false);
            crate::sandbox::move_player(&mut p, &input, t, &obstacles, SHEET_TUNING);
        }
        assert!(!p.hanging, "{s}: the branch let go");
        p.clone_from(&saved);
        for t in 31..=70 {
            crate::sandbox::move_player(
                &mut p,
                &inp(towards(-s), HOLD),
                t,
                &obstacles,
                SHEET_TUNING,
            );
            assert_eq!(p, rec[usize::try_from(t).unwrap()], "{s} step {t}");
            assert_eq!(p.pose == Pose::Ceiling, t <= 60, "{s} step {t}");
        }
    }
}

// Cas limite « arrivée au plafond à plus de 380 px/s » : ramené à 380 px/s au premier pas
// accroché. À l'unité près : 380 px/s pile ne change pas, une unité de plus est ramenée à
// 380 px/s ; 540 et 864 px/s aussi. Des deux côtés.
#[test]
fn arriving_above_380_is_brought_back_to_380() {
    for s in [1, -1] {
        let solids = world(&[CEILING, FLOOR], s);
        for (arrival, v0) in [
            (HANG_SPEED - 1, HANG_SPEED - 1),
            (HANG_SPEED, HANG_SPEED),
            (HANG_SPEED + 1, HANG_SPEED),
            (RUN_SPEED, HANG_SPEED),
            (BUNNYHOP_CAP, HANG_SPEED),
        ] {
            let mut start = among(&solids, 0, CEILING_FEET * PX);
            start.vel.x = s * arrival;
            let rec = play_among(start, &solids, 1, |_, _| inp(towards(s), HOLD));
            assert!(left_at(&rec, 1, s * v0), "{s} {arrival}");
            assert_eq!(rec[1].vel.x, s * HANG_SPEED, "{s} {arrival}");
            assert_eq!(rec[1].pose, Pose::Ceiling);
        }
    }
}

// Critère 23 : en lâchant, la vitesse horizontale est gardée, sans perte ni remise à 0 ; les
// règles de l'air s'appliquent dès ce pas (H) : vers 540 px/s avec la direction, freinage de
// 135 par image sans. La gravité normale reprend.
#[test]
fn letting_go_keeps_the_horizontal_speed() {
    for s in [1, -1] {
        let solids = world(&[CEILING, FLOOR], s);
        for (h, after) in [
            (towards(s), HANG_SPEED + AIR_ACCEL),
            (N, HANG_SPEED - AIR_ACCEL),
        ] {
            let start = among(&solids, 0, CEILING_FEET * PX);
            let rec = play_among(start, &solids, 6, |t, _| match t {
                1..=5 => inp(towards(s), HOLD),
                _ => inp(h, NONE),
            });
            assert_eq!((rec[5].vel.x, rec[5].pose), (s * HANG_SPEED, Pose::Ceiling));
            assert!(left_at(&rec, 6, s * HANG_SPEED), "{s} {h:?}");
            assert_eq!(
                rec[6].vel,
                Vec2 {
                    x: s * after,
                    y: GRAVITY
                }
            );
            assert_eq!(rec[6].pose, Pose::Fall);
        }
    }
}

// Cas limite « dash pendant une accroche » : il y met fin, sans consommer d'image ; un dash
// horizontal garde la tête au plafond, et l'accroche reprend après le dash si le bouton est
// encore tenu, avec les images qui restaient.
#[test]
fn a_dash_ends_the_hang() {
    for s in [1, -1] {
        let solids = world(&[CEILING, FLOOR], s);
        let start = among(&solids, 0, CEILING_FEET * PX);
        let rec = play_among(start, &solids, 15, |t, _| {
            act(N, NO_V, HOLD, t == 5).with_h(if t == 5 { towards(s) } else { N })
        });
        assert_eq!((rec[4].pose, rec[4].hang_left), (Pose::Ceiling, 56));
        for t in 5..=13 {
            assert_eq!(rec[t].pose, Pose::Dash, "{s} {t}");
            assert!(!rec[t].hanging && rec[t].hang_left == 56);
            assert_eq!(rec[t].pos.y, CEILING_FEET * PX);
        }
        assert_eq!((rec[14].pose, rec[14].pose_since), (Pose::Ceiling, 14));
        assert_eq!(rec[14].hang_left, 55);
    }
}

impl StepInput {
    fn with_h(mut self, horizontal: Horizontal) -> Self {
        self.direction.horizontal = horizontal;
        self
    }
}

// Cas limite « dash pendant une glissade murale » : il y met fin. Glissade murale aux pas 1
// à 10, dash vers le haut au pas 11 : pose `Dash`, la vitesse du dash ; la glissade murale
// reprend après le dash, en poussant toujours.
#[test]
fn a_dash_ends_the_wall_slide() {
    for s in [1, -1] {
        let solids = world(&[WALL, FLOOR], s);
        let push = towards(-s);
        let rec = play_among(touching(s, 600, &solids), &solids, 25, |t, _| {
            if t == 11 {
                act(N, UP, NONE, true)
            } else {
                inp(push, NONE)
            }
        });
        assert_eq!(rec[10].pose, Pose::WallSlide);
        for t in 11..=19 {
            assert_eq!(rec[t].pose, Pose::Dash, "{s} {t}");
        }
        assert_eq!(
            rec[11].vel,
            Vec2 {
                x: 0,
                y: -DASH_SPEED
            }
        );
        assert_eq!(rec[19].vel.y, 0);
        assert_eq!(rec[20].pose, Pose::WallSlide);
        assert_eq!(rec[25].vel.y, WALL_SLIDE_MAX_FALL);
    }
}

// Cas limite « coin et plafond touchés ensemble, saut maintenu » : correction de coin d'abord,
// même quand l'accroche existe. Une montée qui finit pile au contact d'un coin (pas 1) n'est
// pas corrigée et voit le plafond ; au pas 2, bouton tenu, le stickman n'accroche pas : la
// montée continue et le coin le décale (1 à 1 024 unités). À 1 025 unités, ce n'est plus un
// coin : il accroche. Des deux côtés de la plateforme, à l'unité près.
#[test]
fn corner_correction_comes_before_the_hang() {
    let platform = px_rect(100, 84, 200, 100);
    let contact = 100 * PX + BODY_HEIGHT;
    let (rise, _) = integrate_axis(0, 0, -JUMP_SPEED, -JUMP_SPEED + GRAVITY);
    for s in [1, -1] {
        let solids = oriented(&[platform], s);
        for overlap in [1, 512, CORNER_TOLERANCE, CORNER_TOLERANCE + 1] {
            let x = s * (200 * PX - overlap + HALF);
            let mut start = among(&solids, x, contact - rise);
            start.vel.y = -JUMP_SPEED;
            let rec = play_among(start, &solids, 2, |_, _| inp(N, HOLD));
            let p = &rec[1];
            assert_eq!((p.pos.x, p.pos.y), (x, contact), "exactly in contact");
            assert_eq!(p.vel.y, -JUMP_SPEED + GRAVITY, "speed kept one step");
            assert!(p.on_ceiling && !p.hanging);
            let p = &rec[2];
            if overlap <= CORNER_TOLERANCE {
                assert_eq!(p.pos.x, x + s * overlap, "{s} {overlap}");
                assert!(p.pos.y < contact && !p.hanging && !p.on_ceiling);
                assert_ne!(p.pose, Pose::Ceiling);
            } else {
                assert_eq!((p.pos.x, p.pos.y), (x, contact), "{s} {overlap}");
                assert_eq!((p.pose, p.vel.y), (Pose::Ceiling, 0));
            }
        }
    }
}

// Boîte basse (glissade sortie d'un rebord) : ses contacts ne servent jamais à une boîte
// debout. La boîte se relève au début du pas, et les contacts sont relus pour la boîte
// debout : un mur qui ne touche que le haut de la boîte debout permet le saut mural dès ce pas,
// un plafond qui touche la tête debout permet l'accroche dès ce pas.
#[test]
fn contacts_are_those_of_the_standing_box_once_it_stands_up() {
    for s in [1, -1] {
        // Wall beside the upper half of the standing box only (y = 404 to 440 px, feet at 500).
        let solids = world(&[(100, 404, 116, 440), FLOOR], s);
        let mut start = among(&solids, at_wall(s), 500 * PX);
        start.low_box = true;
        start.pose = Pose::Slide;
        detect_surfaces(&mut start, &Obstacles { solids: &solids });
        assert!(!touches_wall(&start), "the low box does not touch it");
        let rec = play_among(start, &solids, 1, |_, _| inp(N, TAP));
        assert!(!rec[1].low_box);
        assert_eq!(rec[1].pose, Pose::WallJump, "{s}");

        // Ceiling at the standing head (feet at 500 px), far above the low head.
        let solids = world(&[(-1000, 384, 1000, 404), FLOOR], s);
        let mut start = among(&solids, 0, 500 * PX);
        start.low_box = true;
        start.pose = Pose::Slide;
        detect_surfaces(&mut start, &Obstacles { solids: &solids });
        assert!(!start.on_ceiling);
        let rec = play_among(start, &solids, 1, |_, _| inp(N, HOLD));
        assert_eq!((rec[1].pose, rec[1].vel.y), (Pose::Ceiling, 0), "{s}");
    }
}

// Point 3 de la tâche : avec la boîte basse sans place (plafond bas juste au-dessus), ni
// glissade murale, ni accroche, ni saut. La chute n'est pas limitée, la pose reste `Slide`.
#[test]
fn no_wall_slide_hang_nor_jump_with_a_low_box_without_room() {
    for s in [1, -1] {
        let solids = world(&[WALL, (-1000, 430, 1000, 452), FLOOR], s);
        for jump in [HOLD, PRESS] {
            let mut start = among(&solids, at_wall(s), 500 * PX);
            start.low_box = true;
            start.pose = Pose::Slide;
            start.vel.y = WALL_SLIDE_MAX_FALL - GRAVITY + 1;
            detect_surfaces(&mut start, &Obstacles { solids: &solids });
            assert!(touches_wall(&start) && start.on_ceiling);
            let rec = play_among(start, &solids, 1, |_, _| inp(towards(-s), jump));
            let p = &rec[1];
            assert!(p.low_box && !p.hanging, "{s}");
            assert_eq!((p.pose, p.vel.y), (Pose::Slide, WALL_SLIDE_MAX_FALL + 1));
        }
    }
}

// Point 1 de la tâche, ce qui reste possible contre un mur. Un appui contre le mur est
// toujours un saut mural, vers l'extérieur : on ne grimpe plus sur place à coups de double
// saut. Mais en revenant vers le mur après les 8 images, puis en sautant de nouveau, on monte
// le long d'un seul mur : chaque cycle gagne de la hauteur (valeur notée dans
// docs/decisions-nuit.md, « Effets à connaître »).
#[test]
fn what_remains_possible_against_a_single_wall() {
    for s in [1, -1] {
        let solids = world(&[(100, -4000, 116, 1000), FLOOR], s);
        // Pressing at every step against the wall: one wall jump, then a double jump, then
        // nothing; never twice the same jump in place.
        let rec = play_among(touching(s, 900, &solids), &solids, 12, |_, _| {
            inp(towards(-s), TAP)
        });
        assert_eq!(rec[1].pose, Pose::WallJump);
        assert_eq!((rec[2].pose, rec[2].pose_since), (Pose::DoubleJump, 2));
        assert!(
            rec[3..=12]
                .iter()
                .all(|p| p.pose_since == 2 && !touches_wall(p))
        );

        // Wall jump, back to the wall after the 8 images, wall jump again on contact.
        let rec = play_among(touching(s, 900, &solids), &solids, 400, |_, p| {
            inp(towards(-s), if touches_wall(p) { TAP } else { NONE })
        });
        let jumps: Vec<usize> = (1..rec.len())
            .filter(|&t| {
                rec[t].pose == Pose::WallJump && rec[t].pose_since == u32::try_from(t).unwrap()
            })
            .collect();
        assert!(jumps.len() >= 8, "{jumps:?}");
        assert!(
            rec.iter()
                .all(|p| p.pose != Pose::DoubleJump && !p.on_ground)
        );
        let feet: Vec<i32> = jumps.iter().map(|&t| rec[t - 1].pos.y / PX).collect();
        let gains: Vec<i32> = feet.windows(2).map(|w| w[0] - w[1]).collect();
        std::println!("single wall: wall jumps at {jumps:?}, gains {gains:?} px");
        assert!(gains.iter().all(|&g| g > 0), "{gains:?}");
    }
}

// Parcours par `advance` dans la vraie arène : montée entre le mur de gauche et le mur
// proche, par sauts muraux seuls, en tenant la direction vers l'autre mur. Chaque saut mural
// part à 600 px/s vers l'extérieur et 1 050 px/s vers le haut ; les pieds finissent au-dessus
// du haut du mur proche (221 px).
#[test]
fn climbing_between_the_close_walls_of_the_arena() {
    let mut game = standing(ArenaId::TestArena, 30);
    assert!(game.player(0).wall_left && game.player(0).on_ground);
    let mut wall_jumps = Vec::new();
    while game.step() < 200 && game.player(0).pos.y >= 221 * PX {
        let p = game.player(0).clone();
        let input = if game.step() == 0 {
            inp(L, TAP)
        } else if touches_wall(&p) && !p.on_ground {
            inp(N, TAP)
        } else {
            inp(if p.facing == Facing::Right { R } else { L }, NONE)
        };
        let after = adv(&mut game, input);
        assert!(!after.on_ground && after.pose != Pose::DoubleJump);
        if after.pose == Pose::WallJump && after.pose_since == game.step() {
            let out = if p.wall_left { 1 } else { -1 };
            assert_eq!(after.facing, facing_of(out));
            assert_eq!(after.vel.y, -WALL_JUMP_SPEED + GRAVITY);
            assert_eq!(after.vel.x, out * WALL_JUMP_OUT_SPEED);
            wall_jumps.push((game.step(), out, after.pos.y / PX));
        }
    }
    std::println!(
        "close walls: {wall_jumps:?}, feet at {} px",
        game.player(0).pos.y / PX
    );
    assert!(game.player(0).pos.y < 221 * PX, "{wall_jumps:?}");
    assert!(wall_jumps.len() >= 3);
    for pair in wall_jumps.windows(2) {
        assert_eq!(pair[0].1, -pair[1].1, "alternating walls: {wall_jumps:?}");
    }
}

// Parcours par `advance` dans la vraie arène : saut maintenu sous le plafond accrochable, puis
// accroche d'un bout à l'autre des 60 images, en courant à droite puis à gauche, tête au
// plafond à chaque pas ; chute à l'image 61, puis le sol recharge l'accroche.
#[test]
fn hanging_under_the_arena_ceiling_for_60_images() {
    let mut game = standing(ArenaId::TestArena, 800);
    let mut rec = vec![game.player(0).clone()];
    while !game.player(0).on_ceiling {
        let jump = if game.step() == 0 { PRESS } else { HOLD };
        rec.push(adv(&mut game, inp(N, jump)));
        assert!(game.step() < 30);
    }
    let first = game.step() + 1;
    for image in 1..=61 {
        let h = if image <= 20 { R } else { L };
        let p = adv(&mut game, inp(h, HOLD));
        if image <= 60 {
            assert_eq!((p.pose, p.pose_since), (Pose::Ceiling, first), "{image}");
            assert!(p.on_ceiling && p.vel.y == 0);
            assert!(p.vel.x.abs() <= HANG_SPEED);
            assert_eq!(p.pos.y, rec.last().unwrap().pos.y);
        } else {
            assert_eq!((p.pose, p.vel.y), (Pose::Fall, GRAVITY));
        }
        if image == 20 {
            assert_eq!(p.vel.x, HANG_SPEED);
        }
        if image == 60 {
            assert_eq!(p.vel.x, -HANG_SPEED);
        }
        rec.push(p);
    }
    while !game.player(0).on_ground {
        adv(&mut game, idle());
        assert!(game.step() < 200);
    }
    assert_eq!(game.player(0).hang_left, HANG_STEPS);
}

// Cas limite « sortie des limites » : retour au départ avec le plafond rechargé et les 8
// images du saut mural vidées, comme au premier pas. Le stickman sort au pas 1, avec encore
// des images de saut mural en cours et presque plus d'accroche juste avant.
#[test]
fn leaving_the_bounds_recharges_the_hang() {
    let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
    let x = (VOID_PX.0 + VOID_PX.1) / 2 * PX;
    // Box from 796 to 892 px: one pixel still inside the bounds (bottom at 797 px).
    game.place(0, Vec2 { x, y: 892 * PX });
    let p = game.player_mut(0);
    (p.hang_left, p.wall_jump_left, p.vel.y) = (3, 5, MAX_FALL);
    let mut still = game.clone();
    still.player_mut(0).vel.y = 0;
    let after = adv(&mut still, idle());
    assert_eq!(
        (after.wall_jump_left, after.hang_left),
        (4, 3),
        "kept without the respawn"
    );
    let p = adv(&mut game, idle());
    assert_eq!(p, game.spawned_state(1));
    assert_eq!(
        (p.hang_left, p.wall_jump_left, p.hanging),
        (HANG_STEPS, 0, false)
    );
}

// Effet à connaître : le flanc du sol au bord du vide (16 px de haut) est un mur. En tombant
// dans le vide contre lui, on peut faire un saut mural.
#[test]
fn the_side_of_the_floor_at_the_void_is_a_wall() {
    for (x, out) in [(VOID_PX.0 * PX + HALF, 1), (VOID_PX.1 * PX - HALF, -1)] {
        let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
        game.place(0, Vec2 { x, y: 800 * PX });
        game.player_mut(0).vel.y = MAX_FALL;
        let p = game.player(0);
        assert!(if out > 0 { p.wall_left } else { p.wall_right });
        let p = adv(&mut game, inp(N, TAP));
        assert_eq!(p.pose, Pose::WallJump);
        assert_eq!(p.vel.x, out * WALL_JUMP_OUT_SPEED);
    }
}

// Cas limite « 8 images du saut mural » : une collision horizontale y met fin même si la
// montée du même pas passe le haut du mur court et ne laisse aucun contact à la fin du pas
// (l'axe x est résolu avant l'axe y). Dans l'arène : contre la face gauche du mur isolé, pieds
// à 630 px, saut mural vers la gauche au pas 1. Au pas 4, la boîte bute contre le flanc droit
// du bloc du coin (x = 1 120 px, y de 569 à 585) et la montée met les pieds au-dessus de 569 :
// plus de contact, mais les 8 images sont finies, et la direction tenue répond au pas 5.
#[test]
fn a_collision_without_a_contact_left_ends_the_8_images_in_the_arena() {
    let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
    game.place(
        0,
        Vec2 {
            x: 1166 * PX,
            y: 630 * PX,
        },
    );
    assert!(game.player(0).wall_right);
    let rec = play(&mut game, 5, |t| inp(R, if t == 1 { TAP } else { NONE }));
    assert_eq!(rec[1].pose, Pose::WallJump);
    assert_eq!(rec[3].vel.x, -WALL_JUMP_OUT_SPEED);
    let p = &rec[4];
    assert_eq!(
        (p.pos.x, p.vel.x),
        ((1120 + 14) * PX, 0),
        "blocked by the corner block"
    );
    assert!(p.pos.y < 569 * PX && !p.wall_left, "no contact left");
    assert_eq!(p.wall_jump_left, 0);
    assert_eq!(rec[5].vel.x, AIR_ACCEL);
    assert_eq!(rec[5].facing, Facing::Right);
}

// La même chose contre un mur court sur mesure, des deux côtés : mur de 8 px de haut à 3 pas de
// saut mural, que la boîte quitte par le haut au pas même où x bute.
#[test]
fn a_collision_without_a_contact_left_ends_the_8_images() {
    for s in [1, -1] {
        // Outward face 3 steps of wall jump away from the box; the short wall stands from 594 to
        // 602 px, so that the box (feet near 597 px at step 3) overlaps it before rising.
        let face = WALL.2 * PX + 2 * HALF + 3 * WALL_JUMP_STEP - 100;
        let short = Rect {
            min: Vec2 {
                x: face,
                y: 594 * PX,
            },
            max: Vec2 {
                x: face + 16 * PX,
                y: 602 * PX,
            },
        };
        let solids = oriented(&[r(WALL), r(FLOOR), short], s);
        let rec = play_among(touching(s, 630, &solids), &solids, 4, |t, _| {
            inp(towards(-s), if t == 1 { TAP } else { NONE })
        });
        let p = &rec[3];
        assert_eq!(p.pos.x, s * (face - HALF), "{s}: blocked at step 3");
        assert_eq!(p.vel.x, 0);
        assert!(
            p.pos.y <= 594 * PX && !touches_wall(p),
            "{s}: no contact left"
        );
        assert_eq!(p.wall_jump_left, 0, "{s}");
        assert_eq!(rec[4].vel.x, -s * AIR_ACCEL, "{s}");
        assert_eq!(rec[4].facing, facing_of(-s));
    }
}

// Cas limite « coin et plafond touchés ensemble » (H) : c'est le déplacement vertical réel du
// pas qui décide, pas le signe de la vitesse. Tête pile au contact d'un coin de 512 unités, bouton
// tenu : à -6 827 unités/s, le pas monte d'une unité (2 × -6 827 + 13 653 = -1) et le coin le
// décale ; à -6 826, le pas ne monte pas, et le stickman s'accroche, comme à 0 ou à -5 000.
#[test]
fn a_rise_too_slow_to_move_up_hangs_at_a_corner() {
    let platform = px_rect(100, 84, 200, 100);
    let contact = 100 * PX + BODY_HEIGHT;
    for s in [1, -1] {
        let solids = oriented(&[platform], s);
        let x = s * (200 * PX - 512 + HALF);
        for (vy, corrected) in [
            (-JUMP_SPEED, true),
            (-6827, true),
            (-6826, false),
            (-5000, false),
            (0, false),
        ] {
            let mut start = among(&solids, x, contact);
            assert!(start.on_ceiling);
            start.vel.y = vy;
            let rec = play_among(start, &solids, 1, |_, _| inp(N, HOLD));
            let p = &rec[1];
            if corrected {
                assert_eq!(p.pos.x, x + s * 512, "{s} {vy}");
                assert!(p.pos.y < contact && !p.hanging);
            } else {
                assert_eq!((p.pos.x, p.pos.y), (x, contact), "{s} {vy}");
                assert_eq!((p.pose, p.vel.y), (Pose::Ceiling, 0), "{s} {vy}");
            }
        }
    }
}

// Double saut gardé en réserve contre un mur (H, comportement fixé) : appui en descente à une
// unité du mur au pas 1, le sol est prévu à l'image 6. Le stickman pousse vers le mur, le touche,
// et la glissade murale ralentit la chute : le sol n'est pas atteint. Au pas 7, contre le mur,
// c'est le double saut gardé qui part, pas un saut mural.
#[test]
fn the_double_jump_kept_in_reserve_goes_off_against_a_wall() {
    for s in [1, -1] {
        let solids = world(&[WALL, FLOOR], s);
        let mut start = among(&solids, at_wall(s) + s, FLOOR.1 * PX - 6 * 6400);
        start.vel.y = MAX_FALL;
        let rec = play_among(start, &solids, 7, |t, _| {
            inp(towards(-s), if t == 1 { TAP } else { NONE })
        });
        assert_eq!(rec[1].buffer_left, BUFFER_STEPS, "{s}");
        assert!(touches_wall(&rec[1]));
        assert!(rec[1..=6].iter().all(|p| !p.on_ground));
        assert!(touches_wall(&rec[6]));
        assert_eq!(rec[7].pose, Pose::DoubleJump, "{s}");
        assert_eq!(rec[7].vel.y, -DOUBLE_JUMP_SPEED + GRAVITY);
    }
}

// Critère 23 à l'unité : tête à une unité du plafond, bouton tenu, pas d'accroche.
#[test]
fn no_hang_one_unit_below_the_ceiling() {
    for s in [1, -1] {
        let solids = world(&[CEILING, FLOOR], s);
        let start = among(&solids, 0, CEILING_FEET * PX + 1);
        assert!(!start.on_ceiling);
        let rec = play_among(start, &solids, 1, |_, _| inp(N, HOLD));
        assert!(!rec[1].hanging);
        assert_eq!((rec[1].pose, rec[1].vel.y), (Pose::Fall, GRAVITY));
    }
}

// Critère 21 : la limite ne vaut qu'en descente. Saut du sol contre le mur, en poussant vers
// lui : la montée garde la gravité ordinaire, pose `Jump` jusqu'au sommet ; puis la glissade
// murale limite la chute à 260 px/s.
#[test]
fn no_wall_slide_limit_while_rising() {
    for s in [1, -1] {
        let solids = world(&[WALL, FLOOR], s);
        let rec = play_among(touching_ground(s, &solids), &solids, 40, |t, _| {
            inp(towards(-s), if t == 1 { TAP } else { NONE })
        });
        let apex = (1..=40).find(|&t| rec[t].vel.y >= 0).unwrap();
        for t in 1..apex {
            let expected = -JUMP_SPEED + i32::try_from(t).unwrap() * GRAVITY;
            assert_eq!(rec[t].vel.y, expected, "{s} {t}");
            assert_eq!(rec[t].pose, Pose::Jump);
            assert!(touches_wall(&rec[t]));
        }
        assert_eq!(rec[apex].pose, Pose::WallSlide);
        assert_eq!(rec[40].vel.y, WALL_SLIDE_MAX_FALL, "{s}");
    }
}
