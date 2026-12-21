//! Tests de la tâche 5 : critères 1 à 8 de la spec 001 et leurs cas limites, par `advance`
//! dans les vraies arènes. Numéros de pas de la convention : le pas n porte le numéro n, le
//! contact détecté à la fin du pas n sert au pas n + 1.

extern crate std;

use alloc::vec::Vec;

use super::*;
use crate::MiniGame;
use crate::arena::{ArenaId, FLOOR_TOP_PX, VOID_PX};
use crate::geom::Rect;
use crate::input::{Button, Direction, Vertical};
use crate::player::Facing;
use crate::sandbox::Sandbox;

const NONE: Button = Button {
    pressed: false,
    held: false,
};
/// Pressed and let go before the step: no reduced gravity.
const TAP: Button = Button {
    pressed: true,
    held: false,
};
const PRESS: Button = Button {
    pressed: true,
    held: true,
};
const HOLD: Button = Button {
    pressed: false,
    held: true,
};
const N: Horizontal = Horizontal::None;
const L: Horizontal = Horizontal::Left;
const R: Horizontal = Horizontal::Right;
const FLOOR_Y: i32 = FLOOR_TOP_PX * PX;

fn inp(horizontal: Horizontal, jump: Button) -> StepInput {
    StepInput {
        direction: Direction {
            horizontal,
            vertical: Vertical::None,
        },
        jump,
        ..StepInput::default()
    }
}

fn idle() -> StepInput {
    inp(N, NONE)
}

/// `R` for +1, `L` for -1.
fn towards(sign: i32) -> Horizontal {
    if sign > 0 { R } else { L }
}

/// One player standing still on the floor of `arena`, at `x_px`.
fn standing(arena: ArenaId, x_px: i32) -> Sandbox {
    let mut game = Sandbox::new(1, 0, arena);
    game.place(
        0,
        Vec2 {
            x: x_px * PX,
            y: FLOOR_Y,
        },
    );
    assert!(game.player(0).on_ground);
    game
}

fn adv(game: &mut Sandbox, input: StepInput) -> PlayerState {
    game.advance(&[input]);
    game.player(0).clone()
}

fn idle_to(game: &mut Sandbox, step: u32) {
    while game.step() < step {
        adv(game, idle());
    }
}

/// Plays `script(step)` from the next step to `last` included. `rec[step]` is the state at the
/// end of `step`, `rec[start]` the state before.
fn play(game: &mut Sandbox, last: u32, script: impl Fn(u32) -> StepInput) -> Vec<PlayerState> {
    let start = usize::try_from(game.step()).unwrap();
    let mut rec = Vec::new();
    rec.resize(start + 1, game.player(0).clone());
    while game.step() < last {
        let next = game.step() + 1;
        rec.push(adv(game, script(next)));
    }
    rec
}

/// Gravity applied during step `s`: vertical speed change, in units per second per step.
fn gravity_at(rec: &[PlayerState], s: usize) -> i32 {
    rec[s].vel.y - rec[s - 1].vel.y
}

// Critère 1 : 180, 360 puis 540 px/s aux images 1, 2 et 3 ; arrêt en 3 images sans
// direction ; 6 images pour passer de 540 à -540. À droite et à gauche, à l'unité près.
#[test]
fn running_on_the_ground() {
    for s in [1, -1] {
        let mut game = standing(ArenaId::TestTrack, 2000);
        let (fore, back) = (towards(s), towards(-s));
        let rec = play(&mut game, 4, |_| inp(fore, NONE));
        let vx: Vec<i32> = rec[1..].iter().map(|p| p.vel.x).collect();
        assert_eq!(vx, [180, 360, 540, 540].map(|v| s * v * PX));
        // Average of the speeds before and after each step (ADR 0002), then 2 304 per step.
        let dx: Vec<i32> = rec[1..].iter().map(|p| p.pos.x - p.prev_pos.x).collect();
        assert_eq!(dx, [384, 1152, 1920, 2304].map(|d| s * d));

        let rec = play(&mut game, 8, |_| idle());
        let vx: Vec<i32> = rec[5..].iter().map(|p| p.vel.x).collect();
        assert_eq!(vx, [360, 180, 0, 0].map(|v| s * v * PX));

        play(&mut game, 11, |_| inp(fore, NONE));
        let rec = play(&mut game, 18, |_| inp(back, NONE));
        let vx: Vec<i32> = rec[12..].iter().map(|p| p.vel.x).collect();
        assert_eq!(
            vx,
            [360, 180, 0, -180, -360, -540, -540].map(|v| s * v * PX)
        );
        assert!(rec[12..].iter().all(|p| p.on_ground && p.pose == Pose::Run));
    }
}

// Critère 2 : en l'air, 135 px/s par image : 4 images de 0 à 540, 4 pour s'arrêter sans
// direction, 8 pour inverser. À droite et à gauche.
#[test]
fn air_control() {
    for s in [1, -1] {
        let mut game = standing(ArenaId::TestTrack, 2000);
        let (fore, back) = (towards(s), towards(-s));
        // Straight jump at step 1, then the direction from step 2, in the air.
        adv(&mut game, inp(N, TAP));
        let rec = play(&mut game, 23, |step| match step {
            2..=6 => inp(fore, NONE),
            7..=10 => idle(),
            11..=14 => inp(fore, NONE),
            _ => inp(back, NONE),
        });
        assert!(rec[1..].iter().all(|p| !p.on_ground));
        let vx = |from: usize, to: usize| -> Vec<i32> {
            rec[from..=to].iter().map(|p| p.vel.x / PX).collect()
        };
        assert_eq!(vx(2, 6), [135, 270, 405, 540, 540].map(|v| s * v));
        assert_eq!(vx(7, 10), [405, 270, 135, 0].map(|v| s * v));
        assert_eq!(vx(14, 14), [s * 540]);
        assert_eq!(
            vx(15, 23),
            [405, 270, 135, 0, -135, -270, -405, -540, -540].map(|v| s * v)
        );
        assert!(rec[2..].iter().all(|p| p.vel.x % (135 * PX) == 0));
    }
}

// Critère 3 : gravité de 3 200 px/s² (13 653 par pas), chute plafonnée à 1 500 px/s. Chute
// libre au-dessus du vide de l'arène, depuis l'arrêt, comme au sommet d'un saut.
#[test]
fn gravity_and_fall_cap() {
    let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
    let x = (VOID_PX.0 + VOID_PX.1) / 2 * PX;
    game.place(0, Vec2 { x, y: 100 * PX });
    let spawn = game.arena().spawn;
    let (mut expected, mut capped) = (0, 0);
    loop {
        let p = adv(&mut game, idle());
        if p.pos == spawn {
            // Out of the bounds, back to the start.
            break;
        }
        expected = (expected + GRAVITY).min(MAX_FALL);
        assert_eq!(p.vel.y, expected, "step {}", game.step());
        assert_eq!(p.pose, Pose::Fall);
        capped += u32::from(p.vel.y == MAX_FALL);
    }
    assert!(capped >= 5, "{capped} steps at the cap");
    // 28 × 13 653 = 382 284 < 384 000 = 1 500 px/s.
    assert_eq!(GRAVITY, 13_653);
    assert_eq!(MAX_FALL, 384_000);

    // The cap is reached at step 29 exactly.
    let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
    game.place(0, Vec2 { x, y: 100 * PX });
    let rec = play(&mut game, 30, |_| idle());
    assert_eq!(rec[28].vel.y, 28 * GRAVITY);
    assert_eq!((rec[29].vel.y, rec[30].vel.y), (MAX_FALL, MAX_FALL));
}

/// A jump from the floor at the start of the arena at step 1, `button` held or not until the
/// landing, nothing else. States indexed by step.
fn jump_flight(button: Button, hold: Button) -> Vec<PlayerState> {
    let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
    play(&mut game, 60, |step| {
        inp(N, if step == 1 { button } else { hold })
    })
}

/// Highest point of `rec` above `from` (feet position), and the step where it is reached.
fn peak(rec: &[PlayerState], from: i32) -> (i32, usize) {
    let (step, p) = rec
        .iter()
        .enumerate()
        .min_by_key(|(step, p)| (p.pos.y, *step))
        .unwrap();
    (from - p.pos.y, step)
}

// Critère 4 : départ à 1 131 px/s, sommet à 200 px (± 1) en 21 images (± 1), la même
// hauteur bouton tapé ou maintenu. ADR 0002 : 199,85 px au pas 21. Par `advance`, dans
// l'arène de test.
#[test]
fn jump_reaches_200_px_in_21_images() {
    let spawn = ArenaId::TestArena.data().spawn;
    let tapped = jump_flight(TAP, NONE);
    let held = jump_flight(PRESS, HOLD);
    for rec in [&tapped, &held] {
        // Take-off: v0 = -1 131 px/s, then gravity during the step.
        assert_eq!(rec[1].vel.y, -JUMP_SPEED + GRAVITY);
        assert_eq!(
            rec[1].pos.y - spawn.y,
            (-JUMP_SPEED - JUMP_SPEED + GRAVITY).div_euclid(120)
        );
        let (height, step) = peak(rec, spawn.y);
        assert_eq!((height, step), (51_163, 21));
        assert!((199 * PX..=201 * PX).contains(&height));
        assert_eq!(rec[1].pose, Pose::Jump);
    }
    // Same path up to the apex, whether the button is held or not.
    for step in 0..=22 {
        assert_eq!(
            tapped[step],
            held[step].clone().with_apex(tapped[step].apex_left)
        );
    }
}

impl PlayerState {
    /// The same state with another `apex_left` (the only field the button changes on the way
    /// up).
    fn with_apex(mut self, apex_left: u8) -> Self {
        self.apex_left = apex_left;
        self
    }
}

// Critère 5 : double saut à 1 012 px/s, 160 px de plus (± 1). ADR 0002 : 160,03 px au pas
// 19 de sa montée. En montée, au sommet et en descente du premier saut.
#[test]
fn double_jump_adds_160_px() {
    for at in [2, 10, 21, 30] {
        let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
        let rec = play(&mut game, at + 40, |step| match step {
            1 => inp(N, TAP),
            s if s == at => inp(N, TAP),
            _ => idle(),
        });
        let at = usize::try_from(at).unwrap();
        let p = &rec[at];
        assert_eq!(p.vel.y, -DOUBLE_JUMP_SPEED + GRAVITY, "at {at}");
        assert_eq!((p.pose, p.pose_since), (Pose::DoubleJump, at as u32));
        assert!(!p.double_jump_ready);
        let (rise, top) = peak(&rec[at..], rec[at - 1].pos.y);
        // 40 967 units from a remainder of 0; a remainder moves it by one unit at most.
        assert!((40_966..=40_968).contains(&rise), "at {at}: {rise}");
        assert!((159 * PX..=161 * PX).contains(&rise));
        // Index 18 of the slice: image 19, the double jump step being image 1.
        assert_eq!(top, 18, "at {at}");
    }
}

// Critère 5 : un seul double saut en l'air ; rechargé au contact du sol.
#[test]
fn double_jump_is_spent_then_recharged_on_the_ground() {
    let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
    let rec = play(&mut game, 100, |step| match step {
        1 | 2 | 10 => inp(N, TAP),
        _ => idle(),
    });
    // Step 10, rising, double jump spent: nothing happens.
    assert_eq!(rec[10].vel.y, rec[9].vel.y + GRAVITY);
    assert_eq!(rec[10].pose, Pose::DoubleJump);
    let landing = rec
        .iter()
        .position(|p| p.on_ground && p.landed_at != 0)
        .unwrap();
    assert!(!rec[landing - 1].double_jump_ready);
    assert!(rec[landing].double_jump_ready);
    // Again from the ground: jump, then double jump.
    let at = game.step();
    let p = adv(&mut game, inp(N, TAP));
    assert_eq!((p.pose, p.vel.y), (Pose::Jump, -JUMP_SPEED + GRAVITY));
    let p = adv(&mut game, inp(N, TAP));
    assert_eq!((p.pose, p.pose_since), (Pose::DoubleJump, at + 2));
}

// Critère 5 : rechargé au contact d'un mur, en l'air, sans pousser une fois touché. Mur
// à gauche (bord de l'arène) et à droite (mur isolé). Depuis la tâche 7b, un appui contre le
// mur est un saut mural (critère 22) : le stickman s'en écarte d'abord (pas 15 à 17), puis
// l'appui du pas 18, loin de tout mur, est le double saut rechargé.
#[test]
fn double_jump_is_recharged_by_a_wall() {
    for (x, s) in [(80, -1), (1140, 1)] {
        for reach_wall in [true, false] {
            let mut game = standing(ArenaId::TestArena, x);
            let (h, away) = if reach_wall {
                (towards(s), towards(-s))
            } else {
                (N, N)
            };
            let rec = play(&mut game, 17, |step| match step {
                1 | 2 => inp(N, TAP),
                3..=14 => inp(h, NONE),
                _ => inp(away, NONE),
            });
            assert!(!rec[2].double_jump_ready);
            assert!(rec[1..=17].iter().all(|p| !p.on_ground));
            let touched = rec[3..=14]
                .iter()
                .any(|p| if s < 0 { p.wall_left } else { p.wall_right });
            assert_eq!(touched, reach_wall, "{x}");
            assert_eq!(rec[17].double_jump_ready, reach_wall, "{x}");
            assert!(!rec[17].wall_left && !rec[17].wall_right, "{x}");
            // Still rising after the double jump of step 2: a press is a double jump, if any.
            assert!(rec[17].vel.y < 0);
            assert_eq!((rec[17].pose, rec[17].pose_since), (Pose::DoubleJump, 2));
            let p = adv(&mut game, inp(N, TAP));
            if reach_wall {
                assert_eq!(
                    (p.pose, p.vel.y),
                    (Pose::DoubleJump, -DOUBLE_JUMP_SPEED + GRAVITY)
                );
                // ADR 0006 section 3: the same pose starting again restarts `pose_since`.
                assert_eq!(p.pose_since, 18, "{x}");
            } else {
                assert_eq!(p.vel.y, rec[17].vel.y + GRAVITY);
            }
        }
    }
}

/// Standing on the arena floor at `x_px`, walks towards `h` so that the ground is no longer
/// detected at the end of step `lost`, then lets go of the direction.
fn walk_off(x_px: i32, h: Horizontal, lost: u32) -> Sandbox {
    let mut dry = standing(ArenaId::TestArena, x_px);
    let mut walk = 0;
    while dry.player(0).on_ground {
        adv(&mut dry, inp(h, NONE));
        walk += 1;
        assert!(walk < 50);
    }
    let mut game = standing(ArenaId::TestArena, x_px);
    idle_to(&mut game, lost - walk);
    while game.step() < lost {
        adv(&mut game, inp(h, NONE));
    }
    let p = game.player(0);
    assert!(!p.on_ground && p.coyote_left == COYOTE_STEPS);
    assert_eq!((p.pose, p.pose_since), (Pose::Fall, lost));
    game
}

// Critère 6 : sol perdu à la fin du pas 100, saut du sol aux pas 101 à 105, double saut au
// pas 106. Au bord du sol de gauche du vide (vers la droite) et de celui de droite.
#[test]
fn coyote_time_lasts_5_images() {
    for (x, h) in [(1240, R), (1360, L)] {
        for press in 101..=106 {
            let mut game = walk_off(x, h, 100);
            idle_to(&mut game, press - 1);
            assert!(!game.player(0).on_ground);
            let p = adv(&mut game, inp(N, TAP));
            if press <= 105 {
                assert_eq!(
                    (p.pose, p.vel.y),
                    (Pose::Jump, -JUMP_SPEED + GRAVITY),
                    "{press}"
                );
                assert!(p.double_jump_ready && p.coyote_left == 0);
            } else {
                assert_eq!(
                    (p.pose, p.vel.y),
                    (Pose::DoubleJump, -DOUBLE_JUMP_SPEED + GRAVITY),
                    "{press}"
                );
                assert!(!p.double_jump_ready);
            }
        }
    }
}

// Critère 6 : le coyote time ne s'ouvre pas après un saut. Saut du sol au pas 100, appui
// au pas 101 : double saut.
#[test]
fn no_coyote_time_after_a_jump() {
    let mut game = standing(ArenaId::TestArena, 1250);
    idle_to(&mut game, 99);
    let p = adv(&mut game, inp(N, TAP));
    assert!(!p.on_ground && p.coyote_left == 0);
    let p = adv(&mut game, inp(N, TAP));
    assert_eq!(
        (p.pose, p.vel.y),
        (Pose::DoubleJump, -DOUBLE_JUMP_SPEED + GRAVITY)
    );
}

/// Standing on the arena floor at `x_px`, jumps (tapped) so that, left alone, it lands at the
/// end of step 200; `double` also spends the double jump at the next step. Then plays
/// `script` to step 215. `rec[step]` as in `play`.
fn buffer_run(x_px: i32, double: bool, script: impl Fn(u32) -> StepInput) -> Vec<PlayerState> {
    let launch = |game: &mut Sandbox, at: u32| {
        idle_to(game, at - 1);
        adv(game, inp(N, TAP));
        if double {
            adv(game, inp(N, TAP));
        }
    };
    let mut dry = standing(ArenaId::TestArena, x_px);
    launch(&mut dry, 1);
    while !dry.player(0).on_ground {
        adv(&mut dry, idle());
    }
    let jump_at = 201 - dry.step();
    let mut game = standing(ArenaId::TestArena, x_px);
    launch(&mut game, jump_at);
    play(&mut game, 215, script)
}

// Critère 7 et convention : atterrissage détecté à la fin du pas 200, appui aux pas 195 à
// 200 : saut au pas 201. Le buffer passe avant le double saut disponible. Appui au pas 194 :
// trop tôt, c'est le double saut. Appui au pas 201 : saut du sol.
#[test]
fn jump_buffer_lasts_6_images_and_beats_the_double_jump() {
    let alone = buffer_run(300, false, |_| idle());
    assert!(!alone[199].on_ground && alone[200].on_ground);
    assert_eq!((alone[200].landed_at, alone[200].pose), (200, Pose::Land));
    assert!(alone[201].on_ground && alone[201].pose == Pose::Land);

    for press in 194..=201 {
        let rec = buffer_run(
            300,
            false,
            |s| if s == press { inp(N, TAP) } else { idle() },
        );
        let p = press as usize;
        if press == 194 {
            assert_eq!(
                (rec[p].pose, rec[p].vel.y),
                (Pose::DoubleJump, -DOUBLE_JUMP_SPEED + GRAVITY)
            );
            continue;
        }
        if press <= 200 {
            // Waiting: no jump, the press is kept, the double jump untouched.
            assert_eq!(rec[p].buffer_left, BUFFER_STEPS, "{press}");
            for s in p..=200 {
                assert_eq!(
                    rec[s],
                    alone[s].clone().with_buffer(rec[s].buffer_left),
                    "{press}"
                );
                assert!(rec[s].double_jump_ready);
            }
        }
        assert_eq!(rec[201].vel.y, -JUMP_SPEED + GRAVITY, "{press}");
        assert_eq!((rec[201].pose, rec[201].pose_since), (Pose::Jump, 201));
        assert!(rec[201].double_jump_ready && rec[201].buffer_left == 0);
    }
}

impl PlayerState {
    fn with_buffer(mut self, buffer_left: u8) -> Self {
        self.buffer_left = buffer_left;
        self
    }
}

// Critère 7, double saut déjà dépensé : appui au pas 194, rien ; au pas 195, saut au 201.
#[test]
fn jump_buffer_without_double_jump() {
    let alone = buffer_run(300, true, |_| idle());
    assert!(!alone[199].on_ground && alone[200].on_ground);
    let early = buffer_run(300, true, |s| if s == 194 { inp(N, TAP) } else { idle() });
    assert_eq!(early[194], alone[194]);
    assert_eq!(early[201], alone[201]);
    assert_eq!(early[201].pose, Pose::Land);
    let late = buffer_run(300, true, |s| if s == 195 { inp(N, TAP) } else { idle() });
    assert_eq!(
        (late[201].pose, late[201].vel.y),
        (Pose::Jump, -JUMP_SPEED + GRAVITY)
    );
}

// Cas limite « sol prévu, mais finalement pas atteint » : appui au pas 195, le sol est prévu
// à la fin du pas 200 (vitesse horizontale nulle), mais la direction tenue emmène le
// stickman au-dessus du vide. Le double saut gardé en réserve part au pas 201, s'il est
// encore disponible. Bord gauche et bord droit du vide.
#[test]
fn foreseen_ground_not_reached_releases_the_double_jump() {
    for (x, h) in [(1270, R), (1330, L)] {
        for double in [false, true] {
            // The direction is let go at step 199, so as not to touch the far side of the void.
            let script = |s: u32| match s {
                195 => inp(h, TAP),
                196..=198 => inp(h, NONE),
                _ => idle(),
            };
            let alone = buffer_run(x, double, |_| idle());
            assert!(alone[200].on_ground, "the floor is under the box at first");
            let rec = buffer_run(x, double, script);
            assert_eq!(rec[195].buffer_left, BUFFER_STEPS, "{x}: ground foreseen");
            assert!(
                rec[194..=203]
                    .iter()
                    .all(|p| !p.on_ground && !p.wall_left && !p.wall_right)
            );
            for s in 195..=200 {
                assert_eq!(gravity_at(&rec, s), GRAVITY, "{x} {s}: no jump yet");
            }
            if double {
                assert_eq!(gravity_at(&rec, 201), GRAVITY, "{x}: nothing left");
            } else {
                assert_eq!(rec[201].vel.y, -DOUBLE_JUMP_SPEED + GRAVITY, "{x}");
                assert_eq!(
                    (rec[201].pose, rec[201].pose_since),
                    (Pose::DoubleJump, 201)
                );
            }
        }
    }
}

// Cas limite « prévision du buffer » : en descente seulement. Un appui en montée ne passe
// pas par la prévision, même si le sol serait atteint dans les 6 pas : double saut tout de
// suite. Haut d'un saut (sol loin) et 1 px au-dessus du sol avec une petite vitesse vers le
// haut (sol atteint au 2e pas prévu). (H) Une vitesse verticale de 0 n'est pas une descente :
// même résultat à 0. Juste en dessous de 0 près du sol, une vitesse de 1 vers le bas, elle,
// passe par la prévision et attend le sol.
#[test]
fn only_a_press_while_descending_is_forecast() {
    let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
    let rec = play(&mut game, 21, |s| inp(N, if s == 1 { TAP } else { NONE }));
    assert!(rec[21].vel.y < 0, "still rising at the start of step 22");
    let p = adv(&mut game, inp(N, TAP));
    assert_eq!(
        (p.pose, p.vel.y),
        (Pose::DoubleJump, -DOUBLE_JUMP_SPEED + GRAVITY)
    );

    for (vy, buffered) in [(-1000, false), (0, false), (1, true)] {
        let mut game = standing(ArenaId::TestArena, 300);
        let above = Vec2 {
            x: 300 * PX,
            y: FLOOR_Y - PX,
        };
        game.place(0, above);
        game.player_mut(0).vel.y = vy;
        let p = game.player(0);
        assert!(!p.on_ground && p.double_jump_ready);
        // The forecast itself sees the ground in every case.
        assert!(ground_within_buffer(
            p,
            &Obstacles {
                solids: game.arena().solids
            }
        ));
        let p = adv(&mut game, inp(N, TAP));
        if buffered {
            assert_eq!((p.buffer_left, p.pose), (BUFFER_STEPS, Pose::Fall), "{vy}");
            assert!(p.double_jump_ready);
        } else {
            assert_eq!(p.buffer_left, 0, "{vy}");
            assert_eq!(
                (p.pose, p.vel.y),
                (Pose::DoubleJump, -DOUBLE_JUMP_SPEED + GRAVITY),
                "{vy}"
            );
        }
    }
}

// Cas limite « plusieurs sauts possibles » : le coyote time passe avant le buffer. Marche
// descendante sur mesure : une marche haute, puis un sol 20 px plus bas, atteint pendant le
// 6e pas après la perte du sol. Pendant le coyote time, la prévision verrait donc le sol,
// mais c'est le saut du sol qui part. Au pas suivant la fenêtre, l'appui attend le sol.
#[test]
fn coyote_time_beats_a_foreseen_ground() {
    const UPPER: Rect = Rect {
        min: Vec2 { x: 0, y: 500 * PX },
        max: Vec2 {
            x: 1000 * PX,
            y: 600 * PX,
        },
    };
    const LOWER: Rect = Rect {
        min: Vec2 {
            x: 1000 * PX,
            y: 520 * PX,
        },
        max: Vec2 {
            x: 3000 * PX,
            y: 620 * PX,
        },
    };
    let obstacles = Obstacles {
        solids: &[UPPER, LOWER],
    };
    let run = |p: &mut PlayerState, input: StepInput, n: u32| {
        p.prev_pos = p.pos;
        step(p, &input, &obstacles, n, SHEET_TUNING);
    };
    // Standing on the upper step, walking right until the ground is lost at step `lost`.
    let mut start = PlayerState::spawned(
        Vec2 {
            x: 950 * PX,
            y: UPPER.min.y,
        },
        0,
    );
    crate::collision::detect_surfaces(&mut start, &obstacles);
    assert!(start.on_ground);
    let mut walker = start.clone();
    let mut lost = 0;
    while walker.on_ground {
        lost += 1;
        run(&mut walker, inp(R, NONE), lost);
    }
    assert_eq!(walker.coyote_left, COYOTE_STEPS);

    for press in lost + 1..=lost + 6 {
        let mut p = walker.clone();
        for n in lost + 1..press {
            run(&mut p, idle(), n);
        }
        assert!(!p.on_ground && p.vel.y > 0, "{press}");
        assert!(
            ground_within_buffer(&p, &obstacles),
            "{press}: ground foreseen"
        );
        run(&mut p, inp(N, TAP), press);
        if press <= lost + 5 {
            assert_eq!(
                (p.pose, p.vel.y, p.buffer_left),
                (Pose::Jump, -JUMP_SPEED + GRAVITY, 0),
                "{press}"
            );
            assert!(p.double_jump_ready);
        } else {
            // Coyote time over: the press waits for the ground, landed during this step.
            assert_eq!(p.buffer_left, BUFFER_STEPS, "{press}");
            assert!(p.on_ground && p.landed_at == press);
            run(&mut p, idle(), press + 1);
            assert_eq!((p.pose, p.vel.y), (Pose::Jump, -JUMP_SPEED + GRAVITY));
        }
    }
}

/// First step of `rec` after `from` that begins with a vertical speed of 0 or downwards.
fn apex_start(rec: &[PlayerState], from: usize) -> usize {
    (from + 1..rec.len())
        .find(|&s| rec[s - 1].vel.y >= 0)
        .unwrap()
}

// Critère 8 : bouton maintenu, 1 600 px/s² au lieu de 3 200 pendant 6 images au plus, à
// partir du premier pas qui débute avec une vitesse nulle ou vers le bas. Saut au pas 1 :
// le pas 22 débute encore vers le haut, les pas 23 à 28 sont réduits, le 29 ne l'est plus.
#[test]
fn reduced_gravity_at_the_apex_for_6_images() {
    assert_eq!(APEX_GRAVITY, 6_827);
    let rec = jump_flight(PRESS, HOLD);
    let start = apex_start(&rec, 1);
    assert_eq!(start, 23);
    assert!(rec[21].vel.y < 0 && rec[22].vel.y >= 0);
    let landing = rec.iter().position(|p| p.landed_at != 0).unwrap();
    for s in 2..landing {
        let expected = if (23..=28).contains(&s) {
            APEX_GRAVITY
        } else {
            GRAVITY
        };
        assert_eq!(gravity_at(&rec, s), expected, "step {s}");
    }
    // Tapped: never reduced.
    let tapped = jump_flight(TAP, NONE);
    let landing = tapped.iter().position(|p| p.landed_at != 0).unwrap();
    assert!((2..landing).all(|s| gravity_at(&tapped, s) == GRAVITY));
}

// Critère 8 : elle s'arrête pour de bon si on lâche le bouton, même tenu de nouveau, et
// aussi sur un nouvel appui qui ne fait pas sauter (ADR 0006 section 2).
#[test]
fn reduced_gravity_stops_for_good_when_let_go() {
    // Let go at step 25, held again from step 26 (without a press, as the inputs allow).
    let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
    let rec = play(&mut game, 35, |s| match s {
        1 => inp(N, PRESS),
        25 => idle(),
        _ => inp(N, HOLD),
    });
    for s in 23..=35 {
        let expected = if s <= 24 { APEX_GRAVITY } else { GRAVITY };
        assert_eq!(gravity_at(&rec, s), expected, "step {s}");
    }

    // Let go and pressed again between two steps, double jump spent: nothing jumps.
    let script = |press: Option<u32>| {
        move |s: u32| match s {
            1 | 2 => inp(N, PRESS),
            s if Some(s) == press => inp(N, PRESS),
            _ => inp(N, HOLD),
        }
    };
    let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
    let reference = play(&mut game, 60, script(None));
    let start = apex_start(&reference, 2);
    for s in start..start + 6 {
        assert_eq!(gravity_at(&reference, s), APEX_GRAVITY, "step {s}");
    }
    let press = u32::try_from(start + 2).unwrap();
    let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
    let rec = play(&mut game, 60, script(Some(press)));
    assert_eq!(rec[start + 1], reference[start + 1]);
    for s in start + 2..start + 8 {
        assert_eq!(gravity_at(&rec, s), GRAVITY, "step {s}");
    }
}

// Critère 8 : une fois par saut, le double saut compris ; la gravité réduite ne
// s'applique jamais au pas d'un saut.
#[test]
fn reduced_gravity_once_per_jump_double_jump_included() {
    let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
    let rec = play(&mut game, 120, |s| match s {
        1 | 31 => inp(N, PRESS),
        _ => inp(N, HOLD),
    });
    assert_eq!(rec[31].pose, Pose::DoubleJump);
    assert_eq!(
        gravity_at(&rec, 31) + DOUBLE_JUMP_SPEED + rec[30].vel.y,
        GRAVITY
    );
    let second = apex_start(&rec, 31);
    let landing = rec.iter().rposition(|p| p.landed_at == 0).unwrap() + 1;
    for s in 2..landing {
        if s == 31 {
            continue;
        }
        let reduced = (23..=28).contains(&s) || (second..second + 6).contains(&s);
        let expected = if reduced { APEX_GRAVITY } else { GRAVITY };
        assert_eq!(gravity_at(&rec, s), expected, "step {s}");
    }
}

// Critère 8 : « vitesse verticale nulle » compte. La tête heurte le plafond de l'arène : la
// vitesse tombe à 0, et le pas suivant, qui débute à 0, est réduit. Depuis la tâche 7b, le
// bouton tenu contre le plafond accroche (critère 23) : la gravité au sommet ne démarre que
// si les 60 images d'accroche sont déjà dépensées. Sinon, l'accroche coupe la gravité, et
// aucune gravité réduite ne suit (critère 8, « pas après une accroche au plafond »).
#[test]
fn reduced_gravity_after_a_head_bump_starts_at_zero_speed() {
    for spent in [true, false] {
        let mut game = standing(ArenaId::TestArena, 830);
        if spent {
            game.player_mut(0).hang_left = 0;
        }
        let rec = play(&mut game, 100, |s| {
            inp(N, if s == 1 { PRESS } else { HOLD })
        });
        let bump = (1..rec.len()).find(|&s| rec[s].vel.y == 0).unwrap();
        assert!(rec[bump].on_ceiling);
        if spent {
            assert_eq!(gravity_at(&rec, bump + 1), APEX_GRAVITY);
            assert_eq!(rec[bump + 1].pose, Pose::Fall);
        } else {
            assert_eq!(gravity_at(&rec, bump + 1), 0);
            assert_eq!(rec[bump + 1].pose, Pose::Ceiling);
            let fall = bump + 1 + usize::from(HANG_STEPS);
            assert_eq!(rec[fall - 1].pose, Pose::Ceiling);
            let landing = (fall..).find(|&s| rec[s].on_ground).unwrap();
            assert!((fall..landing).all(|s| gravity_at(&rec, s) == GRAVITY));
        }
    }
}

// ADR 0002 : un déplacement qui finit pile au contact garde sa vitesse un pas. Le contact
// est lu dans la détection : l'atterrissage est bien vu à ce pas-là.
#[test]
fn landing_exactly_in_contact_keeps_the_speed_one_step() {
    let mut game = standing(ArenaId::TestArena, 300);
    // 2 × 100 000 + 13 653 + 67 = 120 × 1 781: falling from 1 781 units above the floor.
    game.place(
        0,
        Vec2 {
            x: 300 * PX,
            y: FLOOR_Y - 1781,
        },
    );
    let p = game.player_mut(0);
    (p.vel.y, p.rem_y) = (100_000, 67);
    let p = adv(&mut game, idle());
    assert_eq!((p.pos.y, p.rem_y), (FLOOR_Y, 0));
    assert_eq!(p.vel.y, 100_000 + GRAVITY, "speed kept");
    assert!(p.on_ground);
    assert_eq!((p.landed_at, p.pose, p.pose_since), (1, Pose::Land, 1));
    assert_eq!(p.coyote_left, 0);
    let p = adv(&mut game, idle());
    assert_eq!((p.pos.y, p.vel.y), (FLOOR_Y, 0));
    assert_eq!((p.landed_at, p.pose), (1, Pose::Land));
}

// Poses de la tâche 5 (ADR 0006 section 3) : Idle, Run, Jump, DoubleJump, Fall, Land, avec
// pose_since, landed_at et facing. Land seulement sans direction (J20), DoubleJump jusqu'au
// sommet puis Fall (J21).
#[test]
fn poses_of_running_and_jumping() {
    let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
    let p = adv(&mut game, idle());
    assert_eq!(
        (p.pose, p.pose_since, p.facing),
        (Pose::Idle, 0, Facing::Right)
    );
    let p = adv(&mut game, inp(L, NONE));
    assert_eq!(
        (p.pose, p.pose_since, p.facing),
        (Pose::Run, 2, Facing::Left)
    );
    let p = adv(&mut game, inp(L, NONE));
    assert_eq!((p.pose, p.pose_since), (Pose::Run, 2));
    // Let go: Idle at once (while still slowing down), facing kept.
    let p = adv(&mut game, idle());
    assert_eq!(
        (p.pose, p.pose_since, p.facing),
        (Pose::Idle, 4, Facing::Left)
    );
    assert!(p.vel.x != 0);
    let p = adv(&mut game, inp(R, NONE));
    assert_eq!((p.pose, p.facing), (Pose::Run, Facing::Right));

    // Jump at step 11, Jump until the apex, then Fall, then Land for 6 steps, then Idle.
    idle_to(&mut game, 10);
    let rec = play(&mut game, 80, |s| inp(N, if s == 11 { TAP } else { NONE }));
    assert_eq!((rec[11].pose, rec[11].pose_since), (Pose::Jump, 11));
    let fall = (12..).find(|&s| rec[s].pose != Pose::Jump).unwrap();
    assert!(rec[fall - 1].vel.y < 0 && rec[fall].vel.y >= 0);
    assert_eq!(
        (rec[fall].pose, rec[fall].pose_since),
        (Pose::Fall, fall as u32)
    );
    let land = (fall..).find(|&s| rec[s].on_ground).unwrap();
    assert!(rec[fall..land].iter().all(|p| p.pose == Pose::Fall));
    let l = land as u32;
    assert_eq!(
        (rec[land].pose, rec[land].pose_since, rec[land].landed_at),
        (Pose::Land, l, l)
    );
    assert_eq!(rec[land + 5].pose, Pose::Land);
    assert_eq!(
        (rec[land + 6].pose, rec[land + 6].pose_since),
        (Pose::Idle, l + 6)
    );
    assert!(rec[land + 6..].iter().all(|p| p.landed_at == l));

    // Double jump: DoubleJump until the apex, then Fall.
    let at = game.step() + 1;
    let rec = play(&mut game, at + 60, |s| {
        inp(N, if s == at || s == at + 3 { TAP } else { NONE })
    });
    let at = at as usize;
    assert_eq!(rec[at].pose, Pose::Jump);
    assert_eq!(
        (rec[at + 3].pose, rec[at + 3].pose_since),
        (Pose::DoubleJump, at as u32 + 3)
    );
    let fall = (at + 4..)
        .find(|&s| rec[s].pose != Pose::DoubleJump)
        .unwrap();
    assert!(rec[fall - 1].vel.y < 0 && rec[fall].vel.y >= 0);
    assert_eq!(rec[fall].pose, Pose::Fall);

    // Landing with a direction held: Run at once, landed_at set (J20). On the track, which has
    // no wall: in the arena, the jump to the left now meets the inner close wall and slides
    // along it (criterion 21), pushing against it, until after the end of this run.
    let mut game = standing(ArenaId::TestTrack, 2000);
    idle_to(&mut game, 200);
    let at = game.step() + 1;
    let rec = play(&mut game, at + 60, |s| {
        if s == at { inp(N, TAP) } else { inp(L, NONE) }
    });
    let land = rec.iter().rposition(|p| !p.on_ground).unwrap() + 1;
    assert_eq!(
        (rec[land].pose, rec[land].landed_at),
        (Pose::Run, land as u32)
    );
    assert_eq!(rec[land].pose_since, land as u32);
}

// Poses : marcher dans le vide donne Fall au pas où le sol est perdu ; un saut pendant le
// coyote time donne Jump.
#[test]
fn walking_off_a_ledge_falls_then_coyote_jumps() {
    let mut game = walk_off(1240, R, 100);
    assert_eq!(game.player(0).pose, Pose::Fall);
    let p = adv(&mut game, inp(N, TAP));
    assert_eq!((p.pose, p.pose_since), (Pose::Jump, 101));
}

/// Inputs drawn from `rng` for one player: long direction holds, a jump button held for a
/// while, short taps, rare dashes.
fn draw_input(rng: &mut crate::rng::Rng, last: StepInput) -> StepInput {
    let mut input = last;
    input.jump.pressed = false;
    input.action.pressed = false;
    input.defense.pressed = false;
    if rng.below(20) == 0 {
        input.direction.horizontal = [N, L, R, R][rng.below(4) as usize];
    }
    if rng.below(40) == 0 {
        input.direction.vertical =
            [Vertical::None, Vertical::Up, Vertical::Down][rng.below(3) as usize];
    }
    if rng.below(8) == 0 {
        let down = !input.jump.held;
        input.jump = Button {
            pressed: down || rng.below(4) == 0,
            held: down,
        };
    }
    if rng.below(30) == 0 {
        input.jump.pressed = true;
    }
    input.action.pressed = rng.below(50) == 0;
    input.defense.pressed = rng.below(60) == 0;
    input
}

/// Runs `game` to `last` with inputs drawn from `rng`; checksum after each step.
fn random_run(
    game: &mut Sandbox,
    rng: &mut crate::rng::Rng,
    inputs: &mut [StepInput],
    last: u32,
    seen: &mut [u32; SEEN],
) -> Vec<u64> {
    let mut sums = Vec::new();
    let solids = game.arena().solids;
    let obstacles = crate::collision::Obstacles { solids };
    while game.step() < last {
        for input in inputs.iter_mut() {
            *input = draw_input(rng, *input);
        }
        let before: Vec<PlayerState> = (0..game.player_count())
            .map(|slot| game.player(slot).clone())
            .collect();
        game.advance(inputs);
        sums.push(game.checksum());
        for slot in 0..game.player_count() {
            let p = game.player(slot);
            let (prev, input) = (&before[slot], &inputs[slot]);
            // The box never enters a solid; a low box always shows Slide, and the standing box
            // shows Slide only when kept after a slide jump, Down held and no ground slide
            // (asked by Tom on 18 December 2026): either this step is a slide jump (a jump, the
            // pose restarted, from a ground slide), or the previous step already showed Slide.
            // A Slide coming back after Down was let go (Jump or Fall in between) fails here.
            // The slide may have started at this very step, before the jump: the slide jump is
            // then seen by its cooldown, started at this step (24, lowered by 1 at its end).
            // Ceiling exactly when hanging.
            assert!(solids.iter().all(|r| !p.body_box().overlaps(r)), "{p:?}");
            assert!(!p.low_box || p.pose == Pose::Slide, "{p:?}");
            if p.pose == Pose::Slide && !p.low_box {
                let slide_jump = prev.on_ground
                    && p.pose_since == game.step()
                    && p.slide_cooldown == SLIDE_COOLDOWN_STEPS - 1;
                assert!(
                    input.direction.vertical == Vertical::Down
                        && !p.sliding
                        && (slide_jump || prev.pose == Pose::Slide),
                    "{prev:?} -> {p:?}"
                );
            }
            assert!(!p.sliding || p.low_box, "{p:?}");
            assert_eq!(p.pose == Pose::Ceiling, p.hanging, "{p:?}");
            assert!(p.wall_jump_left < WALL_JUMP_STEPS && p.hang_left <= HANG_STEPS);
            seen[p.pose as usize] += 1;
            seen[11] += u32::from(p.coyote_left == COYOTE_STEPS);
            seen[12] += u32::from(p.buffer_left == BUFFER_STEPS);
            seen[13] += u32::from(p.apex_left > 0 && p.apex_left < APEX_STEPS);
            seen[14] += u32::from(p.pose == Pose::DoubleJump && p.pose_since == game.step());
            seen[15] += u32::from(*p == game.spawned_state(game.step()));
            let started = p.pose_since == game.step();
            seen[16] += u32::from(started && p.pose == Pose::Dash);
            // A dash-jump: a jump less than 9 steps after the start of a dash.
            seen[17] += u32::from(
                started
                    && matches!(p.pose, Pose::Jump | Pose::DoubleJump)
                    && p.dash_cooldown >= DASH_COOLDOWN_STEPS - DASH_STEPS,
            );
            seen[18] += u32::from(p.vel.x.abs() > RUN_SPEED);
            seen[19] += u32::from(
                started && p.pose == Pose::Jump && landed_within(p, game.step(), BUNNYHOP_STEPS),
            );
            seen[20] += u32::from(started && p.sliding);
            // A low passage: low box where the standing box does not fit.
            seen[21] +=
                u32::from(p.low_box && !crate::collision::fits(&obstacles, &p.standing_box()));
            seen[22] += u32::from(p.dash_refused_at == game.step());
            // A slide jump: a jump from a slide still going at the jump phase (sliding on the
            // ground and moving at the end of the previous step, Down held, no dash pressed).
            // A plain jump pressed at the step where Down is let go is not one. Down held, it is
            // shown as a slide, with the standing box (asked by Tom on 18 December 2026).
            seen[23] += u32::from(
                started
                    && p.pose == Pose::Slide
                    && !p.low_box
                    && prev.sliding
                    && prev.on_ground
                    && prev.vel.x != 0
                    && input.direction.vertical == Vertical::Down
                    && !input.defense.pressed,
            );
            // Wall jumps and hangs started, wall slides at their limit of 260 px/s.
            seen[24] += u32::from(started && p.pose == Pose::WallJump);
            seen[25] += u32::from(p.hanging && !prev.hanging);
            seen[26] += u32::from(p.pose == Pose::WallSlide && p.vel.y == WALL_SLIDE_MAX_FALL);
            // Slide pose kept in the air after a slide jump.
            seen[27] += u32::from(p.pose == Pose::Slide && !p.low_box && !p.on_ground);
        }
    }
    sums
}

/// Counters of `random_run`: steps in each pose (0 to 10), then events (11 to 27).
const SEEN: usize = 28;

// Déterminisme : 8 joueurs, dans l'arène et sur la piste, entrées tirées à graine fixe.
// Deux exécutions de 3 600 pas, mêmes sommes à chaque pas ; clone au pas 1 800, suite et
// reprise depuis le clone, mêmes sommes et même état. Tout le kit des tâches 5 à 7b y passe :
// glissades et sauts de glissade partout ; passages bas, dashes refusés faute de place,
// glissades murales, sauts muraux et accroches dans l'arène (la piste n'a ni obstacle bas, ni
// mur, ni plafond). À chaque pas, aucune boîte dans un solide, la pose `Slide` dès que la boîte
// est basse, et avec la boîte debout seulement quand elle est gardée après un saut de glissade,
// Bas tenu ; `Ceiling` exactement pendant une accroche.
//
// Certains événements sont rares avec ces entrées : un dash refusé sous la dalle n'arrive que
// dans un peu plus d'un tirage sur trois (mesuré à la tâche 12 sur les graines 2000 à 2059 :
// aucun dans 37 tirages sur 60, un seul avec la graine 2026). Un changement de règle sans
// défaut déplace toutes les trajectoires et pourrait faire tomber ce compteur à 0 par hasard.
// Les compteurs sont donc cumulés sur `COVERAGE_SEEDS` tirages (graines 2026 à 2045 : 10 dashes
// refusés), chacun vérifié à chaque pas par `random_run`. Le risque d'un 0 par hasard passe
// d'environ 0,6 à environ 0,6^20, soit moins de 1 sur 10 000.
#[test]
fn movement_is_deterministic_with_eight_players() {
    use crate::MAX_PLAYERS;
    use crate::rng::Rng;
    const FIRST_SEED: u64 = 2026;
    const COVERAGE_SEEDS: u64 = 20;
    for id in [ArenaId::TestArena, ArenaId::TestTrack] {
        let fresh_with = |seed| {
            (
                Sandbox::new(MAX_PLAYERS, 77, id),
                Rng::from_seed(seed),
                alloc::vec![StepInput::default(); MAX_PLAYERS],
            )
        };
        let fresh = || fresh_with(FIRST_SEED);
        let (mut a, mut rng_a, mut in_a) = fresh();
        let (mut b, mut rng_b, mut in_b) = fresh();
        // Steps seen in each pose (numbers 0 to 10), then coyote time opened, buffer filled,
        // reduced gravity in use, double jumps, respawns (11 to 15), dashes, dash-jumps, speeds
        // above 540 px/s and bunnyhops (16 to 19), slides, steps in a low passage, dashes
        // refused for lack of room and slide jumps (20 to 23), wall jumps, hangs and wall
        // slides at 260 px/s (24 to 26), steps in the air with the slide pose kept after a
        // slide jump (27).
        let mut seen = [0; SEEN];
        let first_a = random_run(&mut a, &mut rng_a, &mut in_a, 1800, &mut seen);
        let first_b = random_run(&mut b, &mut rng_b, &mut in_b, 1800, &mut [0; SEEN]);
        assert_eq!(first_a, first_b, "{id:?}");
        assert_eq!(a, b);

        let saved = (a.clone(), rng_a.clone(), in_a.clone());
        let tail_a = random_run(&mut a, &mut rng_a, &mut in_a, 3600, &mut seen);
        let tail_b = random_run(&mut b, &mut rng_b, &mut in_b, 3600, &mut [0; SEEN]);
        let (mut c, mut rng_c, mut in_c) = saved;
        let tail_c = random_run(&mut c, &mut rng_c, &mut in_c, 3600, &mut [0; SEEN]);
        assert_eq!(tail_a, tail_b, "{id:?}");
        assert_eq!(tail_a, tail_c, "{id:?}");
        assert_eq!(a, c);

        for seed in FIRST_SEED + 1..FIRST_SEED + COVERAGE_SEEDS {
            let (mut game, mut rng, mut inputs) = fresh_with(seed);
            random_run(&mut game, &mut rng, &mut inputs, 3600, &mut seen);
        }

        std::println!("{id:?}: poses and events = {seen:?}");
        // On the track the floor ends with the bounds: no ledge, so no coyote time; there is no
        // low obstacle, so no low passage and no dash refused for lack of room; and no wall nor
        // ceiling, so no wall slide, wall jump nor hang.
        let track = id == ArenaId::TestTrack;
        for (i, &n) in seen.iter().enumerate() {
            let impossible = track && matches!(i, 8..=11 | 21 | 22 | 24..=26);
            assert_eq!(n == 0, impossible, "{id:?} {i}: {seen:?}");
        }
    }
}

// Cas limite « prévision du buffer », à l'unité près : chute à 1 500 px/s (plafond), le sol
// à 6 × 6 400 unités sous les pieds est atteint à la fin du 6e pas prévu (le pas de l'appui
// et les 5 suivants) : l'appui attend. Une unité plus haut, il ne l'est pas : double saut.
// Sans le plafond, la prévision verrait le sol dans les deux cas.
#[test]
fn buffer_forecast_uses_the_fall_cap_to_the_unit() {
    assert_eq!(2 * MAX_FALL / 120, 6400);
    for (gap, buffered) in [(6 * 6400, true), (6 * 6400 + 1, false)] {
        let mut game = standing(ArenaId::TestArena, 300);
        game.place(
            0,
            Vec2 {
                x: 300 * PX,
                y: FLOOR_Y - gap,
            },
        );
        game.player_mut(0).vel.y = MAX_FALL;
        let p = adv(&mut game, inp(N, TAP));
        if buffered {
            assert_eq!((p.buffer_left, p.vel.y), (BUFFER_STEPS, MAX_FALL), "{gap}");
            assert!(p.double_jump_ready);
            let rec = play(&mut game, 7, |_| idle());
            assert!(
                !rec[5].on_ground && rec[6].on_ground,
                "landing at the end of image 6"
            );
            assert_eq!(
                (rec[7].pose, rec[7].vel.y),
                (Pose::Jump, -JUMP_SPEED + GRAVITY)
            );
        } else {
            assert_eq!(p.buffer_left, 0, "{gap}");
            assert_eq!(
                (p.pose, p.vel.y),
                (Pose::DoubleJump, -DOUBLE_JUMP_SPEED + GRAVITY)
            );
        }
    }
}

/// Tests of task 6: dash, dash-jump, speeds above 540 px/s, bunnyhop.
mod task6;

/// Tests of task 7a: ground slide, low passage, dash refused for lack of room.
mod task7a;

/// Tests of task 7b: wall slide, wall jump, hanging from the ceiling.
mod task7b;

/// Slide pose kept in the air after a slide jump, Down held (asked by Tom on 18 December 2026).
mod slide_pose;

/// Tests of task 1a of spec 003: kit values set by each game, kit in the arena of the sabre.
mod sabre_kit;

/// Tests of task T1 of spec 006: running speed percentage, bunnyhop and ceiling hang flags.
mod kit_tuning;
