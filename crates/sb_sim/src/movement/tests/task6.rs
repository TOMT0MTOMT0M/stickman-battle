//! Tests de la tâche 6 : critère 8 pour le dash-saut, critères 10 à 17 de la spec 001 et leurs
//! cas limites, par `advance` dans les vraies arènes. Numéros de pas de la convention : dash
//! déclenché au pas 300, il déplace le stickman aux pas 300 à 308 ; atterrissage détecté à la
//! fin du pas L, fenêtre de bunnyhop aux pas L + 1 à L + 5.
#![allow(
    clippy::needless_range_loop,
    reason = "states are indexed by step number, as in the convention of the spec"
)]

use super::*;
use crate::arena::TOP_EXIT_RESPAWNS;
use crate::math::integrate_axis;
use crate::player::{BODY_HEIGHT, BODY_WIDTH};

/// Speed of a dash on one axis of a diagonal: 1 600 × sin 45° px/s (ADR 0002).
const DIAG: i32 = 289_625;
const NO_V: Vertical = Vertical::None;
const UP: Vertical = Vertical::Up;
const DOWN: Vertical = Vertical::Down;

/// The 8 directions of the dash with their speed, y downwards.
const EIGHT: [(Horizontal, Vertical, (i32, i32)); 8] = [
    (R, NO_V, (DASH_SPEED, 0)),
    (R, DOWN, (DIAG, DIAG)),
    (N, DOWN, (0, DASH_SPEED)),
    (L, DOWN, (-DIAG, DIAG)),
    (L, NO_V, (-DASH_SPEED, 0)),
    (L, UP, (-DIAG, -DIAG)),
    (N, UP, (0, -DASH_SPEED)),
    (R, UP, (DIAG, -DIAG)),
];

fn dir(horizontal: Horizontal, vertical: Vertical) -> Direction {
    Direction {
        horizontal,
        vertical,
    }
}

fn act(horizontal: Horizontal, vertical: Vertical, jump: Button, dash: bool) -> StepInput {
    StepInput {
        direction: dir(horizontal, vertical),
        jump,
        defense: if dash { PRESS } else { NONE },
        ..StepInput::default()
    }
}

fn dash_to(horizontal: Horizontal, vertical: Vertical) -> StepInput {
    act(horizontal, vertical, NONE, true)
}

/// One player at step `step` of `arena`, put still at (`x_px`, `feet_px`), contacts detected.
fn at(arena: ArenaId, step: u32, x_px: i32, feet_px: i32) -> Sandbox {
    let mut game = Sandbox::new(1, 0, arena);
    idle_to(&mut game, step);
    game.place(
        0,
        Vec2 {
            x: x_px * PX,
            y: feet_px * PX,
        },
    );
    game
}

/// Distance covered in 9 dash steps from a remainder of 0, on an axis moving at `v` (ADR 0002,
/// verification table): 61 440 units straight, 43 443 forwards or 43 444 backwards along a
/// diagonal.
fn nine_steps(v: i32) -> i32 {
    [
        (0, 0),
        (DASH_SPEED, 61_440),
        (-DASH_SPEED, -61_440),
        (DIAG, 43_443),
        (-DIAG, -43_444),
    ]
    .into_iter()
    .find(|&(speed, _)| speed == v)
    .expect("a dash speed")
    .1
}

/// The x speed of the step is `v0` then `vel.x`: the position matches the integration.
fn left_at_speed(rec: &[PlayerState], s: usize, v0: i32) -> bool {
    let (before, after) = (&rec[s - 1], &rec[s]);
    integrate_axis(before.pos.x, before.rem_x, v0, after.vel.x) == (after.pos.x, after.rem_x)
}

// Critères 10 et 11 : 1 600 px/s pendant 9 images, 240 px (± 1) le long de la direction,
// gravité coupée, dans les 8 directions ; boîte de 28 × 96. Fenêtre : l'image 9 (pas 308)
// déplace encore à la vitesse du dash, l'image 10 (pas 309) non. En l'air au milieu de la
// piste, bouton de saut tenu : pas de gravité réduite après un dash seul (critère 8).
#[test]
fn dash_moves_240_px_in_9_images_in_8_directions() {
    let mut moved = Vec::new();
    for (h, v, vel) in EIGHT {
        let vel = Vec2 { x: vel.0, y: vel.1 };
        assert_eq!(dash_velocity(dir(h, v)), vel, "{h:?} {v:?}");
        let mut game = at(ArenaId::TestTrack, 299, 2000, 500);
        let start = game.player(0).pos;
        let rec = play(&mut game, 312, |s| {
            if s == 300 {
                act(h, v, HOLD, true)
            } else {
                inp(N, HOLD)
            }
        });
        for s in 300..=308 {
            let p = &rec[s];
            assert_eq!((p.pose, p.pose_since), (Pose::Dash, 300), "{h:?} {v:?} {s}");
            assert_eq!(p.dash_dir, dir(h, v));
            assert_eq!(usize::from(p.dash_left), 308 - s);
            assert_eq!(
                p.view().body_size,
                Vec2 {
                    x: BODY_WIDTH,
                    y: BODY_HEIGHT
                }
            );
            assert!(!p.on_ground && p.apex_left == 0);
            if s < 308 {
                // Gravity cut: the speed of the dash, unchanged.
                assert_eq!(p.vel, vel, "{h:?} {v:?} {s}");
            }
        }
        let d = Vec2 {
            x: rec[308].pos.x - start.x,
            y: rec[308].pos.y - start.y,
        };
        assert_eq!((d.x, d.y), (nine_steps(vel.x), nine_steps(vel.y)));
        let length2 = i64::from(d.x).pow(2) + i64::from(d.y).pow(2);
        let (low, high) = (i64::from(239 * PX), i64::from(241 * PX));
        assert!(low * low <= length2 && length2 <= high * high);
        // Image 9 still moves at the dash speed: the 9 steps are needed for the 240 px.
        let before_last = Vec2 {
            x: rec[307].pos.x - start.x,
            y: rec[307].pos.y - start.y,
        };
        assert_ne!(before_last, d);
        // Image 10: the dash is over (criterion 13), gravity is back, and it is the plain one.
        let end = Vec2 {
            x: vel.x.clamp(-RUN_SPEED, RUN_SPEED),
            y: 0,
        };
        assert_eq!(rec[308].vel, end);
        assert_eq!(rec[309].vel.y, GRAVITY);
        assert_eq!(rec[309].vel.x, approach(end.x, 0, AIR_ACCEL));
        assert_eq!((rec[309].pose, rec[309].dash_left), (Pose::Fall, 0));
        for s in 309..=312 {
            assert_eq!(gravity_at(&rec, s), GRAVITY, "{h:?} {v:?} {s}");
        }
        moved.push(d);
    }
    // Left and right to one unit: R / L, RD / LD, RU / LU.
    for (a, b) in [(0, 4), (1, 3), (7, 5)] {
        assert!((moved[a].x + moved[b].x).abs() <= 1);
        assert_eq!(moved[a].y, moved[b].y);
    }
}

// Critère 10 au sol, et dash vers le bas : à droite et à gauche, 240 px sur le sol ; vers le
// bas, le sol bloque la composante verticale (cas limite « dash contre une surface »), le
// stickman ne bouge pas mais dashe 9 images et consomme la recharge ; en diagonale vers le bas,
// seule la composante horizontale reste. Ce n'est pas un refus faute de place : la boîte debout
// passe (`dash_refused_at` à 0, tâche 7a).
#[test]
fn dash_on_the_ground() {
    for (h, v, vel) in EIGHT.into_iter().filter(|(_, v, _)| *v != UP) {
        let mut game = at(ArenaId::TestTrack, 299, 2000, FLOOR_TOP_PX);
        let start = game.player(0).pos;
        let rec = play(&mut game, 309, |s| {
            if s == 300 { dash_to(h, v) } else { idle() }
        });
        for s in 300..=308 {
            let p = &rec[s];
            assert_eq!(p.pose, Pose::Dash, "{h:?} {v:?} {s}");
            assert!(p.on_ground);
            assert_eq!(p.pos.y, FLOOR_Y);
            if s < 308 {
                assert_eq!(p.vel, Vec2 { x: vel.0, y: 0 }, "{h:?} {v:?} {s}");
            }
        }
        assert_eq!(rec[308].pos.x - start.x, nine_steps(vel.0), "{h:?} {v:?}");
        assert_eq!(rec[300].dash_cooldown, DASH_COOLDOWN_STEPS - 1);
        assert_eq!(
            rec[308].vel,
            Vec2 {
                x: vel.0.clamp(-RUN_SPEED, RUN_SPEED),
                y: 0
            }
        );
        assert!(rec.iter().all(|p| p.dash_refused_at == 0));
        assert_ne!(rec[309].pose, Pose::Dash);
    }
}

// Critère 12 et cas limite « dash pressé pendant la recharge » : dash au pas 300, appui
// pendant le dash (305) et au pas 389, refusés (`dash_early_at`, sans effet sur le
// mouvement) ; le pas 390 est accepté. À droite puis à gauche.
#[test]
fn dash_cooldown_lasts_90_images_from_the_trigger() {
    for s in [1, -1] {
        let (fore, back) = (towards(s), towards(-s));
        let mut game = at(ArenaId::TestTrack, 299, 2000, FLOOR_TOP_PX);
        let rec = play(&mut game, 391, |step| match step {
            300 => dash_to(fore, NO_V),
            305 | 390 => dash_to(back, NO_V),
            // Without a direction: towards `back`, where the stickman faces since step 305.
            389 => dash_to(N, NO_V),
            _ => idle(),
        });
        assert_eq!(rec[300].dash_cooldown, 89);
        // During the dash: refused, the dash goes on.
        let p = &rec[305];
        assert_eq!((p.dash_early_at, p.dash_dir), (305, dir(fore, NO_V)));
        assert_eq!((p.pose, p.vel.x), (Pose::Dash, s * DASH_SPEED));
        assert_eq!(rec[304].dash_early_at, 0);
        assert_eq!(rec[388].dash_cooldown, 1);
        // Step 389: still one step of cooldown.
        let p = &rec[389];
        assert_eq!((p.dash_early_at, p.dash_cooldown), (389, 0));
        assert_eq!(
            (p.pose, p.vel, p.pos),
            (Pose::Idle, Vec2::default(), rec[388].pos)
        );
        assert_eq!(p.dash_dir, dir(fore, NO_V));
        // Step 390: accepted.
        let p = &rec[390];
        assert_eq!(
            (p.pose, p.pose_since, p.vel.x),
            (Pose::Dash, 390, -s * DASH_SPEED)
        );
        assert_eq!((p.dash_cooldown, p.dash_dir), (89, dir(back, NO_V)));
        assert_eq!(p.dash_early_at, 389);
        assert!(rec.iter().all(|p| p.dash_refused_at == 0));
    }
}

// Critère 13 : fin du dash sans saut, vitesse horizontale ramenée à 540 px/s au plus et
// verticale à 0, même à 864 px/s avant le dash (J15). Au sol, direction tenue : la course
// reprend à 540. En l'air, en diagonale vers le haut : 540 et 0 ; tout droit vers le haut : 0.
#[test]
fn dash_end_brings_the_speed_back_to_540() {
    for s in [1, -1] {
        let h = towards(s);
        let mut game = at(ArenaId::TestTrack, 299, 2000, FLOOR_TOP_PX);
        game.player_mut(0).vel.x = s * BUNNYHOP_CAP;
        let rec = play(&mut game, 312, |step| {
            if step == 300 {
                dash_to(h, NO_V)
            } else {
                inp(h, NONE)
            }
        });
        assert_eq!(rec[307].vel.x, s * DASH_SPEED);
        for step in 308..=312 {
            assert_eq!(
                rec[step].vel,
                Vec2 {
                    x: s * RUN_SPEED,
                    y: 0
                },
                "{step}"
            );
        }

        // In the air at 864 px/s: diagonally up, then straight up.
        for (h, end) in [(h, s * RUN_SPEED), (N, 0)] {
            let v = UP;
            let mut game = at(ArenaId::TestTrack, 299, 2000, 500);
            game.player_mut(0).vel.x = s * BUNNYHOP_CAP;
            let rec = play(&mut game, 309, |step| {
                if step == 300 {
                    dash_to(h, v)
                } else {
                    inp(h, NONE)
                }
            });
            assert_eq!(rec[308].vel, Vec2 { x: end, y: 0 }, "{h:?}");
            assert_eq!(rec[309].vel.y, GRAVITY);
        }
    }
}

// Critère 14 et cas limites « dash et saut au même pas », « saut pressé pendant un dash » :
// un saut aux pas 300 à 308 met fin au dash, part à la vitesse horizontale du dash et à
// l'élan du saut (le pas du saut compte comme l'air pour l'excès : 1 600 - 20 px/s). Au pas
// 309, le dash est fini : saut ordinaire à 540. À droite et à gauche.
#[test]
fn dash_jump_keeps_the_dash_speed() {
    for s in [1, -1] {
        let h = towards(s);
        for k in [300, 301, 304, 308, 309] {
            let mut game = at(ArenaId::TestTrack, 299, 2000, FLOOR_TOP_PX);
            let rec = play(&mut game, k + 1, |step| {
                let jump = if step == k { TAP } else { NONE };
                act(h, NO_V, jump, step == 300)
            });
            let since_dash = u8::try_from(k - 300).unwrap();
            let step = k;
            let k = usize::try_from(k).unwrap();
            let p = &rec[k];
            assert_eq!((p.pose, p.pose_since), (Pose::Jump, step), "{s} {k}");
            assert_eq!((p.vel.y, p.dash_left), (-JUMP_SPEED + GRAVITY, 0));
            assert_eq!(p.dash_cooldown, DASH_COOLDOWN_STEPS - 1 - since_dash);
            if k <= 308 {
                assert!(left_at_speed(&rec, k, s * DASH_SPEED), "{s} {k}");
                assert_eq!(p.vel.x, s * (DASH_SPEED - AIR_EXCESS_DECEL));
                assert_eq!(rec[k + 1].vel.x, s * (DASH_SPEED - 2 * AIR_EXCESS_DECEL));
            } else {
                assert!(left_at_speed(&rec, k, s * RUN_SPEED));
                assert_eq!(p.vel.x, s * RUN_SPEED);
            }
            assert_eq!(rec[k + 1].pose, Pose::Jump);
        }
    }
}

// Critère 8 pour le dash-saut : bouton maintenu, gravité réduite au sommet pendant 6 images,
// une fois, au sol (saut) comme en l'air (double saut). Le dash-saut en l'air montre la boule
// du double saut jusqu'au sommet, puis la chute (J21).
#[test]
fn dash_jump_has_the_reduced_gravity_at_the_apex() {
    for (feet, pose, speed) in [
        (FLOOR_TOP_PX, Pose::Jump, JUMP_SPEED),
        (500, Pose::DoubleJump, DOUBLE_JUMP_SPEED),
    ] {
        let mut game = at(ArenaId::TestTrack, 299, 2000, feet);
        let rec = play(&mut game, 360, |step| {
            let jump = match step {
                302 => PRESS,
                303.. => HOLD,
                _ => NONE,
            };
            act(R, NO_V, jump, step == 300)
        });
        assert_eq!((rec[302].pose, rec[302].vel.y), (pose, -speed + GRAVITY));
        assert_eq!(rec[302].apex_left, APEX_STEPS);
        let start = apex_start(&rec, 302);
        for step in 303..start + 8 {
            let expected = if (start..start + 6).contains(&step) {
                APEX_GRAVITY
            } else {
                GRAVITY
            };
            assert_eq!(gravity_at(&rec, step), expected, "{pose:?} {step}");
        }
        // The pose lasts until the apex, then Fall.
        for step in 302..start - 1 {
            assert_eq!((rec[step].pose, rec[step].pose_since), (pose, 302));
        }
        assert_eq!(rec[start - 1].pose, Pose::Fall);
        if pose == Pose::DoubleJump {
            assert!(!rec[302].double_jump_ready);
        }
    }
}

// Cas limite « dash-saut en l'air » : il utilise le double saut ; impossible s'il est déjà
// dépensé : l'appui est sans effet, le dash continue, et aucun saut ne part ensuite. (Que
// l'appui ne soit jamais gardé en mémoire est prouvé par le test suivant, en descente.)
#[test]
fn dash_jump_in_the_air_needs_the_double_jump() {
    for s in [1, -1] {
        let h = towards(s);
        let mut game = at(ArenaId::TestTrack, 299, 2000, 400);
        game.player_mut(0).double_jump_ready = false;
        let rec = play(&mut game, 330, |step| {
            let jump = if step == 303 { TAP } else { NONE };
            act(h, NO_V, jump, step == 300)
        });
        let p = &rec[303];
        assert_eq!((p.pose, p.dash_left), (Pose::Dash, 5));
        assert_eq!(
            p.vel,
            Vec2 {
                x: s * DASH_SPEED,
                y: 0
            }
        );
        assert!(
            rec[303..]
                .iter()
                .all(|p| !matches!(p.pose, Pose::Jump | Pose::DoubleJump))
        );
        assert_eq!(
            rec[308].vel,
            Vec2 {
                x: s * RUN_SPEED,
                y: 0
            }
        );
    }
}

// Cas limite « saut pressé pendant un dash : jamais gardé en mémoire ». Dash vers le bas,
// 60 px au-dessus du sol, double saut dépensé : l'appui au pas 301, sol à moins de 6 images,
// ne remplit pas le buffer ; le sol est atteint au pas 302 et aucun saut ne part. Sans dash,
// le même appui en descente attendrait le sol et sauterait.
#[test]
fn a_jump_during_a_dash_is_never_kept_in_memory() {
    for dash in [true, false] {
        let mut game = at(ArenaId::TestTrack, 299, 2000, FLOOR_TOP_PX - 60);
        game.player_mut(0).double_jump_ready = false;
        if !dash {
            game.player_mut(0).vel.y = MAX_FALL;
        }
        let rec = play(&mut game, 315, |step| match step {
            300 => act(N, DOWN, NONE, dash),
            301 => inp(N, TAP),
            _ => idle(),
        });
        let jumped = rec[301..].iter().any(|p| p.pose == Pose::Jump);
        assert_eq!(jumped, !dash);
        if dash {
            assert_eq!(rec[301].buffer_left, 0);
            assert!(rec[302].on_ground && rec[302].landed_at == 302);
            assert!(rec[302..].iter().all(|p| p.pos.y == FLOOR_Y));
        } else {
            assert_eq!(rec[301].buffer_left, BUFFER_STEPS);
        }
    }
}

// Cas limite « dash contre une surface » : la composante bloquée s'annule, le dash garde sa
// durée. Contre le mur isolé, des deux côtés ; en diagonale vers le haut le long du mur, la
// composante horizontale reste nulle même une fois le haut du mur dépassé ; en diagonale vers
// le bas sur le sol, la composante horizontale continue ses 9 images.
#[test]
fn dash_against_a_surface_keeps_its_duration() {
    // Lone wall from x = 1 180 to 1 196 px: contact at 1 166 on its left, 1 210 on its right.
    for (s, x, contact, blocked_at) in [(1, 1100, 1166, 302), (-1, 1250, 1210, 301)] {
        let mut game = at(ArenaId::TestArena, 299, x, FLOOR_TOP_PX);
        let rec = play(&mut game, 309, |step| {
            if step == 300 {
                dash_to(towards(s), NO_V)
            } else {
                idle()
            }
        });
        assert_eq!(rec[blocked_at - 1].vel.x, s * DASH_SPEED);
        for step in blocked_at..=308 {
            let p = &rec[step];
            assert_eq!((p.pos.x, p.vel.x), (contact * PX, 0), "{s} {step}");
            assert_eq!((p.pose, usize::from(p.dash_left)), (Pose::Dash, 308 - step));
            assert!(if s > 0 { p.wall_right } else { p.wall_left });
        }
        assert_eq!(rec[308].vel, Vec2::default());

        // Up the wall, diagonally: the top of the wall (461 px) is passed at step 303.
        let mut game = at(ArenaId::TestArena, 299, contact, 520);
        let rec = play(&mut game, 308, |step| {
            if step == 300 {
                dash_to(towards(s), UP)
            } else {
                idle()
            }
        });
        for step in 300..=308 {
            let p = &rec[step];
            assert_eq!((p.pos.x, p.vel.x), (contact * PX, 0), "{s} {step}");
            assert_eq!(p.pose, Pose::Dash);
        }
        assert!(rec[303].pos.y < 461 * PX && rec[302].pos.y > 461 * PX);
        assert_eq!(rec[307].vel.y, -DIAG);
    }

    // Down onto the floor, diagonally: landing at step 301, then 9 images along the floor.
    for (s, x) in [(1, 600), (-1, 900)] {
        let mut game = at(ArenaId::TestArena, 299, x, FLOOR_TOP_PX - 21);
        let start = game.player(0).pos.x;
        let rec = play(&mut game, 309, |step| {
            if step == 300 {
                dash_to(towards(s), DOWN)
            } else {
                idle()
            }
        });
        assert!(!rec[300].on_ground && rec[301].on_ground);
        assert_eq!(rec[301].landed_at, 301);
        for step in 301..=307 {
            assert_eq!(rec[step].vel, Vec2 { x: s * DIAG, y: 0 }, "{s} {step}");
            assert_eq!(rec[step].pose, Pose::Dash);
        }
        assert_eq!(rec[308].pos.x - start, nine_steps(s * DIAG));
        assert_eq!(
            rec[308].vel,
            Vec2 {
                x: s * RUN_SPEED,
                y: 0
            }
        );
    }
}

// Cas limites « dash sans direction » et « sens du regard » : il part du côté où regarde le
// stickman, c'est-à-dire la dernière direction horizontale reçue. Haut seul : tout droit.
#[test]
fn dash_without_direction_goes_where_the_stickman_faces() {
    // Left at step 298, then `turn` at step 299: no direction keeps the left.
    for (turn, facing) in [(N, Facing::Left), (L, Facing::Left), (R, Facing::Right)] {
        let mut game = at(ArenaId::TestTrack, 297, 2000, FLOOR_TOP_PX);
        adv(&mut game, inp(L, NONE));
        adv(&mut game, inp(turn, NONE));
        assert_eq!(game.player(0).facing, facing);
        let p = adv(&mut game, dash_to(N, NO_V));
        let side = facing.horizontal();
        assert_eq!(p.dash_dir, dir(side, NO_V));
        assert_eq!(p.vel, dash_velocity(dir(side, NO_V)));
        assert_eq!(p.facing, facing);
    }
    // Up alone, looking left: straight up, the facing is kept.
    let mut game = at(ArenaId::TestTrack, 298, 2000, FLOOR_TOP_PX);
    adv(&mut game, inp(L, NONE));
    let p = adv(&mut game, dash_to(N, UP));
    assert_eq!((p.dash_dir, p.facing), (dir(N, UP), Facing::Left));
    assert_eq!(
        p.vel,
        Vec2 {
            x: 0,
            y: -DASH_SPEED
        }
    );
    // Untouched since the start: facing right.
    let mut game = at(ArenaId::TestTrack, 299, 2000, FLOOR_TOP_PX);
    let p = adv(&mut game, dash_to(N, NO_V));
    assert_eq!(p.dash_dir, dir(R, NO_V));
}

// Critère 6 : le coyote time ne s'ouvre pas après un dash vers le haut, diagonales comprises :
// un appui au pas suivant est un dash-saut en l'air, avec le double saut. Un dash horizontal
// qui quitte un rebord l'ouvre : sol perdu à la fin du pas 300, saut du sol jusqu'au pas 305,
// double saut au 306. Rebord : le haut du mur isolé, des deux côtés.
#[test]
fn coyote_time_after_a_dash() {
    for h in [N, L, R] {
        let mut game = at(ArenaId::TestTrack, 299, 2000, FLOOR_TOP_PX);
        let rec = play(&mut game, 301, |step| match step {
            300 => dash_to(h, UP),
            _ => inp(N, TAP),
        });
        assert!(!rec[300].on_ground && rec[300].coyote_left == 0, "{h:?}");
        assert_eq!(
            (rec[301].pose, rec[301].vel.y),
            (Pose::DoubleJump, -DOUBLE_JUMP_SPEED + GRAVITY)
        );
    }
    for s in [1, -1] {
        for (press, pose, speed) in [
            (305, Pose::Jump, JUMP_SPEED),
            (306, Pose::DoubleJump, DOUBLE_JUMP_SPEED),
        ] {
            let mut game = at(ArenaId::TestArena, 299, 1188, 461);
            assert!(game.player(0).on_ground);
            let rec = play(&mut game, press, |step| {
                let h = if step == 300 { towards(s) } else { N };
                act(h, NO_V, if step == press { TAP } else { NONE }, step == 300)
            });
            assert!(!rec[300].on_ground);
            assert_eq!(rec[300].coyote_left, COYOTE_STEPS);
            let p = &rec[usize::try_from(press).unwrap()];
            assert_eq!((p.pose, p.vel.y), (pose, -speed + GRAVITY), "{s} {press}");
        }
    }
}

// Critère 15, direction tenue au-dessus de 540 px/s. Au sol (sans atterrissage récent),
// l'excès retombe de 4 000 px/s² : 864 → 797 → … → 540. En l'air, il retombe de 1 200 px/s²
// (5 120 par pas) jusqu'à 864, et ne bouge pas entre 540 et 864. À droite et à gauche, au
// même nombre près.
#[test]
fn speed_above_540_with_the_direction_held() {
    assert_eq!((GROUND_EXCESS_DECEL, AIR_EXCESS_DECEL), (17_067, 5_120));
    for s in [1, -1] {
        let h = towards(s);
        let mut game = at(ArenaId::TestTrack, 0, 2000, FLOOR_TOP_PX);
        game.player_mut(0).vel.x = s * BUNNYHOP_CAP;
        let rec = play(&mut game, 6, |_| inp(h, NONE));
        let vx: Vec<i32> = rec[1..].iter().map(|p| p.vel.x).collect();
        assert_eq!(
            vx,
            [204_117, 187_050, 169_983, 152_916, 138_240, 138_240].map(|v| s * v)
        );

        for (start, expected) in [
            (1600 * PX, [404_480, 399_360, 394_240, 389_120]),
            (900 * PX, [225_280, 221_184, 221_184, 221_184]),
            (864 * PX, [221_184; 4]),
            (700 * PX, [179_200; 4]),
            (541 * PX, [138_496; 4]),
        ] {
            let mut game = at(ArenaId::TestTrack, 0, 2000, 300);
            game.player_mut(0).vel.x = s * start;
            let rec = play(&mut game, 4, |_| inp(h, NONE));
            let vx: Vec<i32> = rec[1..].iter().map(|p| p.vel.x).collect();
            assert_eq!(vx, expected.map(|v| s * v), "{start}");
            assert!(rec[1..].iter().all(|p| !p.on_ground));
        }
    }
}

// Cas limites « aucune direction » et « direction inverse » au-dessus de 540 px/s :
// freinage normal, 180 px/s par image au sol et 135 en l'air ; au sol, aucun freinage
// pendant la fenêtre de bunnyhop sans direction, mais le même freinage avec la direction
// inverse, et un bunnyhop part alors de la vitesse du moment.
#[test]
fn braking_above_540() {
    for s in [1, -1] {
        let v = s * BUNNYHOP_CAP;
        // Ground, no recent landing, then just landed at the end of step 299.
        for (landed_at, expected) in [
            (0, [175_104, 129_024, 82_944, 36_864, 0, 0]),
            (299, [221_184, 221_184, 221_184, 221_184, 221_184, 175_104]),
        ] {
            let mut game = at(ArenaId::TestTrack, 299, 2000, FLOOR_TOP_PX);
            (game.player_mut(0).vel.x, game.player_mut(0).landed_at) = (v, landed_at);
            let rec = play(&mut game, 305, |_| idle());
            let vx: Vec<i32> = rec[300..].iter().map(|p| p.vel.x).collect();
            assert_eq!(vx, expected.map(|e| s * e), "{s} {landed_at}");
        }
        // Air.
        let mut game = at(ArenaId::TestTrack, 0, 2000, 300);
        game.player_mut(0).vel.x = v;
        let rec = play(&mut game, 2, |_| idle());
        assert_eq!((rec[1].vel.x, rec[2].vel.x), (s * 186_624, s * 152_064));
        // Opposite direction in the window: braking, then a bunnyhop from 684 px/s.
        let mut game = at(ArenaId::TestTrack, 299, 2000, FLOOR_TOP_PX);
        (game.player_mut(0).vel.x, game.player_mut(0).landed_at) = (v, 299);
        let back = towards(-s);
        let rec = play(&mut game, 301, |step| {
            inp(back, if step == 301 { TAP } else { NONE })
        });
        assert_eq!(rec[300].vel.x, s * 175_104);
        // 684 px/s + 8 % = 189 112, then the braking of the ground jump step.
        assert!(left_at_speed(&rec, 301, s * 189_112));
        assert_eq!(rec[301].vel.x, s * (189_112 - GROUND_ACCEL));
        assert_eq!(rec[301].pose, Pose::Jump);
    }
}

/// On the track, moving at `v` (units per second, its sign gives the side) with the
/// direction held: a tapped jump at step 1, then `press(step, landing)` for the button.
/// Returns the step at whose end the landing is detected, and the states to `landing + 12`.
fn hop_run(v: i32, press: impl Fn(u32, u32) -> Button) -> (usize, Vec<PlayerState>) {
    let h = towards(v.signum());
    let launch = || {
        let mut game = at(ArenaId::TestTrack, 0, 2000, FLOOR_TOP_PX);
        game.player_mut(0).vel.x = v;
        game
    };
    let mut dry = launch();
    adv(&mut dry, inp(h, TAP));
    while dry.player(0).landed_at == 0 {
        adv(&mut dry, inp(h, NONE));
    }
    let landing = dry.player(0).landed_at;
    let mut game = launch();
    let rec = play(&mut game, landing + 12, |step| {
        inp(h, if step == 1 { TAP } else { press(step, landing) })
    });
    assert_eq!(rec[usize::try_from(landing).unwrap()].landed_at, landing);
    (usize::try_from(landing).unwrap(), rec)
}

// Critère 16 et convention : atterrissage à la fin du pas L, à 700 px/s, direction tenue. Un
// saut aux pas L + 1 à L + 5 part à 700 + 8 % = 756 px/s (193 536 unités, critère 25) ; au
// pas L + 6, sans bonus, à la vitesse du moment (retombée à la fin de l'image 5, critère 17).
// Un appui gardé en mémoire avant l'atterrissage compte aussi. À droite et à gauche.
#[test]
fn bunnyhop_window_lasts_5_images() {
    assert_eq!(percent(700 * PX, BUNNYHOP_PERCENT), 193_536);
    for s in [1, -1] {
        let v = s * 700 * PX;
        let (landing, alone) = hop_run(v, |_, _| NONE);
        // The take-off of step 1 and the flight keep 700 px/s: no bonus without a landing.
        assert!(alone[1..=landing].iter().all(|p| p.vel.x == v));
        for k in 1..=6 {
            let (_, rec) = hop_run(v, |step, l| if step == l + k { TAP } else { NONE });
            let at = landing + usize::try_from(k).unwrap();
            let take_off = if k <= 5 { s * 193_536 } else { s * 162_133 };
            assert_eq!(rec[at].pose, Pose::Jump, "{s} {k}");
            assert!(left_at_speed(&rec, at, take_off), "{s} {k}");
            assert_eq!(rec[at].vel.x, take_off);
        }
        // Pressed 2 steps before the landing, while falling: kept, then a bunnyhop at L + 1.
        let (_, rec) = hop_run(v, |step, l| if step == l - 1 { TAP } else { NONE });
        assert_eq!(rec[landing - 1].buffer_left, BUFFER_STEPS);
        assert_eq!(rec[landing + 1].pose, Pose::Jump);
        assert!(left_at_speed(&rec, landing + 1, s * 193_536));
    }
}

// Critère 17 : bunnyhop raté, direction tenue, arrivé à 864 px/s. Au sol sans sauter, la
// vitesse reste aux images 1 à 4, puis retombe de 4 000 px/s² à partir de l'image 5. Un saut à
// l'image 5 est encore un bunnyhop (864, plafond) ; à l'image 6 il part à 797 px/s sans
// bonus ; à l'image 9 à 597 ; à 540 à partir de l'image 10.
#[test]
fn missed_bunnyhop_loses_speed_from_the_end_of_image_5() {
    for s in [1, -1] {
        let v = s * BUNNYHOP_CAP;
        let (landing, alone) = hop_run(v, |_, _| NONE);
        let vx: Vec<i32> = alone[landing + 1..=landing + 11]
            .iter()
            .map(|p| p.vel.x)
            .collect();
        assert_eq!(
            vx,
            [
                221_184, 221_184, 221_184, 221_184, 204_117, 187_050, 169_983, 152_916, 138_240,
                138_240, 138_240
            ]
            .map(|e| s * e)
        );
        for (k, take_off) in [
            (5, 221_184),
            (6, 204_117),
            (9, 152_916),
            (10, 138_240),
            (11, 138_240),
        ] {
            let (_, rec) = hop_run(v, |step, l| if step == l + k { TAP } else { NONE });
            let at = landing + usize::try_from(k).unwrap();
            assert_eq!(rec[at].pose, Pose::Jump, "{s} {k}");
            assert!(left_at_speed(&rec, at, s * take_off), "{s} {k}");
        }
        assert_eq!(204_117 / PX, 797);
    }
}

// Cas limite « bunnyhop au-dessus de 864 px/s » : ni gain ni perte au départ. À 864, le
// plafond ne fait pas perdre non plus.
#[test]
fn bunnyhop_above_864_neither_gains_nor_loses() {
    for s in [1, -1] {
        for v in [864 * PX, 1000 * PX, DASH_SPEED] {
            let mut game = at(ArenaId::TestTrack, 299, 2000, FLOOR_TOP_PX);
            (game.player_mut(0).vel.x, game.player_mut(0).landed_at) = (s * v, 299);
            let rec = play(&mut game, 300, |_| inp(towards(s), TAP));
            assert_eq!(rec[300].pose, Pose::Jump);
            assert!(left_at_speed(&rec, 300, s * v), "{s} {v}");
        }
    }
}

// Critères 16 et 32 : sur la vraie piste, en partant de l'arrêt, direction tenue. Course à
// 540 px/s en 3 images, saut au pas 4, puis un saut à l'image 1 de chaque atterrissage. Les
// départs : 540, puis + 8 % à chaque bunnyhop ; le 7e bunnyhop (8e saut) atteint 864 px/s,
// après environ 3 400 px. À droite depuis le départ, à gauche depuis l'autre bout, au même
// nombre près pour les vitesses et à 1 unité près pour les positions.
#[test]
fn bunnyhops_reach_864_on_the_track_from_rest() {
    let mut runs = Vec::new();
    for (s, x) in [(1, 200), (-1, 3800)] {
        let h = towards(s);
        let mut game = at(ArenaId::TestTrack, 0, x, FLOOR_TOP_PX);
        let start = game.player(0).pos.x;
        let mut take_offs = Vec::new();
        while take_offs.len() < 8 {
            let p = game.player(0).clone();
            let step = game.step() + 1;
            let jump = if step == 4 || (p.landed_at != 0 && p.landed_at + 1 == step) {
                TAP
            } else {
                NONE
            };
            let after = adv(&mut game, inp(h, jump));
            // Always forwards: never back to the start.
            assert!(s * (after.pos.x - p.pos.x) >= 0, "step {step}");
            if after.pose == Pose::Jump && after.pose_since == step {
                take_offs.push((after.vel.x, after.pos.x - start));
            }
            assert!(step < 1000);
        }
        let speeds: Vec<i32> = take_offs.iter().map(|t| t.0).collect();
        assert_eq!(
            speeds,
            [
                138_240, 149_299, 161_242, 174_141, 188_072, 203_117, 219_366, 221_184
            ]
            .map(|v| s * v)
        );
        let distance = s * take_offs[7].1 / PX;
        std::println!("864 px/s reached after {distance} px, step {}", game.step());
        assert!((3200..=3600).contains(&distance), "{distance}");
        runs.push(take_offs);
    }
    for (right, left) in runs[0].iter().zip(&runs[1]) {
        assert_eq!(right.0, -left.0);
        assert!((right.1 + left.1).abs() <= 1, "{right:?} {left:?}");
    }
}

// Cas limite « sortie des limites » par le haut, avec le réglage `TOP_EXIT_RESPAWNS` : un
// dash vers le haut fait sortir la boîte au pas 303. Avec le réglage actuel (vrai), retour
// au départ ; avec faux, le dash va au bout et le stickman retombe.
#[test]
fn leaving_through_the_top_follows_the_setting() {
    let mut game = at(ArenaId::TestArena, 299, 300, 100);
    let rec = play(&mut game, 303, |step| {
        if step == 300 { dash_to(N, UP) } else { idle() }
    });
    assert!(rec[302].pos.y > 0);
    let spawned = rec[303] == game.spawned_state(303);
    assert_eq!(spawned, TOP_EXIT_RESPAWNS);
    if !TOP_EXIT_RESPAWNS {
        assert!(rec[303].pos.y <= 0 && rec[303].pose == Pose::Dash);
    }
}

// Cas limite « sortie des limites » pendant un dash : retour au départ comme au premier pas,
// dash arrêté et recharge prête. Bout droit de la piste, au pas 304.
#[test]
fn leaving_the_bounds_during_a_dash_stops_it() {
    let mut game = at(ArenaId::TestTrack, 299, 3900, FLOOR_TOP_PX);
    let rec = play(&mut game, 304, |step| {
        if step == 300 {
            dash_to(R, NO_V)
        } else {
            idle()
        }
    });
    assert_eq!((rec[303].pose, rec[303].dash_left), (Pose::Dash, 5));
    assert_eq!(rec[304], game.spawned_state(304));
    assert_eq!((rec[304].dash_left, rec[304].dash_cooldown), (0, 0));
}

// Critère 8 : pas de gravité réduite après un dash seul, même lancé pendant la montée d'un
// saut maintenu : le dash au pas 305 coupe celle du saut du pas 300, et le pas 314, qui
// débute à l'arrêt après la fin du dash, a la gravité normale.
#[test]
fn no_reduced_gravity_after_a_dash_alone() {
    let mut game = at(ArenaId::TestTrack, 299, 2000, FLOOR_TOP_PX);
    let rec = play(&mut game, 320, |step| match step {
        300 => inp(N, PRESS),
        305 => act(R, NO_V, HOLD, true),
        _ => inp(N, HOLD),
    });
    assert_eq!(rec[304].apex_left, APEX_STEPS);
    assert_eq!((rec[305].pose, rec[305].apex_left), (Pose::Dash, 0));
    assert_eq!(rec[313].vel.y, 0);
    for step in 314..=320 {
        assert_eq!(gravity_at(&rec, step), GRAVITY, "{step}");
    }
}

// Critère 6, coyote time déjà ouvert : sol perdu à la fin du pas 100 en marchant, dash vers le
// haut (diagonales comprises) au pas 101, appui au pas 102 : double saut, comme après le même
// dash depuis le sol (H). Contre-épreuve : un dash horizontal au pas 101 garde le coyote
// time, l'appui au pas 102 est un saut du sol. Aux deux bords du vide.
#[test]
fn an_upward_dash_closes_the_coyote_time() {
    for (x, h) in [(1240, R), (1360, L)] {
        let back = if h == R { L } else { R };
        for (dash_h, dash_v, pose, speed) in [
            (N, UP, Pose::DoubleJump, DOUBLE_JUMP_SPEED),
            (h, UP, Pose::DoubleJump, DOUBLE_JUMP_SPEED),
            (back, UP, Pose::DoubleJump, DOUBLE_JUMP_SPEED),
            (h, NO_V, Pose::Jump, JUMP_SPEED),
        ] {
            let mut game = walk_off(x, h, 100);
            let p = adv(&mut game, dash_to(dash_h, dash_v));
            assert_eq!(p.pose, Pose::Dash);
            let expected_coyote = if dash_v == UP { 0 } else { COYOTE_STEPS - 1 };
            assert_eq!(
                p.coyote_left, expected_coyote,
                "{h:?} {dash_h:?} {dash_v:?}"
            );
            let p = adv(&mut game, inp(N, TAP));
            assert_eq!(
                (p.pose, p.vel.y),
                (pose, -speed + GRAVITY),
                "{h:?} {dash_h:?} {dash_v:?}"
            );
            assert_eq!(p.double_jump_ready, pose == Pose::Jump);
        }
    }
}

// Cas limite « saut pressé pendant un dash », buffer déjà rempli : appui en descente au pas
// 300 (le sol est prévu), dash vers le bas au pas 301, qui vide le buffer (H). Le sol est
// atteint au pas 302 et aucun saut ne part, alors que le buffer seul aurait fait sauter.
#[test]
fn a_dash_empties_the_jump_buffer() {
    for h in [N, L, R] {
        let mut game = at(ArenaId::TestTrack, 299, 2000, FLOOR_TOP_PX - 60);
        game.player_mut(0).vel.y = MAX_FALL;
        let rec = play(&mut game, 312, |step| match step {
            300 => inp(N, TAP),
            301 => dash_to(h, DOWN),
            _ => idle(),
        });
        assert_eq!(rec[300].buffer_left, BUFFER_STEPS, "{h:?}");
        assert_eq!((rec[301].pose, rec[301].buffer_left), (Pose::Dash, 0));
        assert!(rec[302].on_ground && rec[302].landed_at == 302);
        assert!(
            rec[301..]
                .iter()
                .all(|p| !matches!(p.pose, Pose::Jump | Pose::DoubleJump)),
            "{h:?}"
        );
    }
}

// Cas limite « direction inverse au-dessus de 540 px/s », en l'air : le freinage normal de
// 135 px/s par image (34 560 unités), sans la règle de l'excès. À droite et à gauche.
#[test]
fn opposite_direction_above_540_in_the_air() {
    for s in [1, -1] {
        for (start, expected) in [
            (864 * PX, [186_624, 152_064, 117_504, 82_944]),
            (DASH_SPEED, [375_040, 340_480, 305_920, 271_360]),
        ] {
            let mut game = at(ArenaId::TestTrack, 0, 2000, 300);
            game.player_mut(0).vel.x = s * start;
            let rec = play(&mut game, 4, |_| inp(towards(-s), NONE));
            let vx: Vec<i32> = rec[1..].iter().map(|p| p.vel.x).collect();
            assert_eq!(vx, expected.map(|v| s * v), "{s} {start}");
            assert!(rec[1..].iter().all(|p| !p.on_ground));
        }
    }
}

// Critère 16 sous 540 px/s (H) : le bonus porte sur la vitesse du moment, pas sur celle de
// l'atterrissage. Atterrissage à 300 px/s, direction tenue : un saut à l'image 1 part à 324
// (300 + 8 %), un saut à l'image 3, après deux images de course (480, puis 540), part à 583.
#[test]
fn bunnyhop_below_540_uses_the_speed_of_the_moment() {
    for s in [1, -1] {
        for (image, take_off) in [(1, 82_944), (3, 149_299)] {
            let mut game = at(ArenaId::TestTrack, 299, 2000, FLOOR_TOP_PX);
            (game.player_mut(0).vel.x, game.player_mut(0).landed_at) = (s * 300 * PX, 299);
            let press = 299 + image;
            let rec = play(&mut game, press, |step| {
                inp(towards(s), if step == press { TAP } else { NONE })
            });
            let at = usize::try_from(press).unwrap();
            if image == 3 {
                assert_eq!(
                    (rec[300].vel.x, rec[301].vel.x),
                    (s * 480 * PX, s * RUN_SPEED)
                );
            }
            assert_eq!(rec[at].pose, Pose::Jump);
            assert!(left_at_speed(&rec, at, s * take_off), "{s} {image}");
            assert_eq!(take_off / PX, if image == 1 { 324 } else { 583 });
        }
    }
}
