//! Tests de la tâche T1 de la spec 006 (décision de Tom du 21 décembre 2026) : trois champs de
//! `KitTuning`, le pourcentage de la vitesse de course (critère 14), le bunnyhop et l'accroche
//! au plafond (critère 3, ADR 0015 points 7 et 8). Chacun à sa valeur par défaut ne change
//! rien ; les sommes figées du bac à sable, du Sabre et des replays le prouvent aussi. Numéros
//! de pas de la convention : `rec[t]` est l'état à la fin du pas `t`, l'atterrissage détecté à
//! la fin du pas L ouvre la fenêtre de bunnyhop aux pas L + 1 à L + 5.
#![allow(
    clippy::needless_range_loop,
    reason = "states are indexed by step number, as in the convention of the spec"
)]

use super::*;
use crate::checksum::Checksum;
use crate::collision::detect_surfaces;
use crate::rng::Rng;
use crate::sandbox::move_player;

/// Half of the running speed, 270 px/s (criterion 14): `run_speed_percent` alone.
const HALF: i32 = 270 * PX;
const CHARGE: KitTuning = KitTuning {
    run_speed_percent: 50,
    ..SHEET_TUNING
};
const NO_HOP: KitTuning = KitTuning {
    bunnyhop: false,
    ..SHEET_TUNING
};
const NO_HANG: KitTuning = KitTuning {
    ceiling_hang: false,
    ..SHEET_TUNING
};
/// The kit of Last Stand during the 18 steps after a hit (spec 006 criterion 12, H).
const NO_AIR_CONTROL: KitTuning = KitTuning {
    air_control: false,
    ..SHEET_TUNING
};
/// The excess braked in the air, alone (criterion 14).
const NO_AIR_EXCESS: KitTuning = KitTuning {
    air_excess_kept: false,
    ..SHEET_TUNING
};
/// The ground slide cut, alone (criterion 14).
const NO_SLIDE: KitTuning = KitTuning {
    ground_slide: false,
    ..SHEET_TUNING
};
/// The kit of Last Stand during a charge (spec 006 criteria 3 and 14).
const LAST_STAND_CHARGE: KitTuning = KitTuning {
    run_speed_percent: 50,
    air_excess_kept: false,
    ground_slide: false,
    bunnyhop: false,
    ceiling_hang: false,
    ..SHEET_TUNING
};

fn obstacles_of(arena: ArenaId) -> Obstacles<'static> {
    Obstacles {
        solids: arena.data().solids,
    }
}

/// A player still at (`x_px`, `feet_px`) in `arena`, contacts detected, moving at `vx`.
fn placed(arena: ArenaId, x_px: i32, feet_px: i32, vx: i32) -> PlayerState {
    let mut game = Sandbox::new(1, 0, arena);
    game.place(
        0,
        Vec2 {
            x: x_px * PX,
            y: feet_px * PX,
        },
    );
    let mut p = game.player(0).clone();
    p.vel.x = vx;
    p
}

/// Plays `script(step)` with `tuning` from `first` to `last` included, through the step of a
/// player without the bounds. `rec[t]` is the state at the end of step `t`, `rec[first - 1]`
/// (and the ones before) the state `start`.
fn run_tuned(
    arena: ArenaId,
    start: PlayerState,
    tuning: KitTuning,
    first: u32,
    last: u32,
    script: impl Fn(u32) -> StepInput,
) -> Vec<PlayerState> {
    let obstacles = obstacles_of(arena);
    let mut rec = Vec::new();
    rec.resize(usize::try_from(first).unwrap(), start);
    for t in first..=last {
        let mut p = rec.last().unwrap().clone();
        move_player(&mut p, &script(t), t, &obstacles, tuning);
        rec.push(p);
    }
    rec
}

fn vx_of(rec: &[PlayerState]) -> Vec<i32> {
    rec.iter().map(|p| p.vel.x).collect()
}

fn with_down(h: Horizontal, jump: Button) -> StepInput {
    StepInput {
        direction: Direction {
            horizontal: h,
            vertical: Vertical::Down,
        },
        ..inp(h, jump)
    }
}

// Critère 14 : à 100, la vitesse de course reste exacte (540 px/s, aucun arrondi) ; à 50, elle
// vaut 270 px/s, en unités entières.
#[test]
fn the_top_speed_is_a_percentage_of_the_running_speed() {
    assert_eq!(SHEET_TUNING.run_speed_percent, 100);
    assert_eq!(SHEET_TUNING.top_speed(), RUN_SPEED);
    assert_eq!(CHARGE.top_speed(), HALF);
    assert_eq!(HALF, 69_120);
}

// Critère 14 : à 50 %, l'entrée mène à 270 px/s au plus, au sol (180 px/s par image) comme en
// l'air (135 px/s par image), depuis l'arrêt, dans les deux sens ; les accélérations ne
// changent pas. Le même script à 100 % mène à 540 px/s.
#[test]
fn half_speed_on_the_ground_and_in_the_air() {
    for s in [1, -1] {
        let h = towards(s);
        // Ground, from rest.
        let start = placed(ArenaId::TestTrack, 2000, FLOOR_TOP_PX, 0);
        let half = run_tuned(ArenaId::TestTrack, start.clone(), CHARGE, 1, 10, |_| {
            inp(h, NONE)
        });
        assert!(half[1..].iter().all(|p| p.on_ground && p.pose == Pose::Run));
        let mut expected = [HALF; 10];
        expected[0] = GROUND_ACCEL;
        assert_eq!(vx_of(&half[1..]), expected.map(|v| s * v));
        let full = run_tuned(ArenaId::TestTrack, start, SHEET_TUNING, 1, 10, |_| {
            inp(h, NONE)
        });
        assert_eq!(full[10].vel.x, s * RUN_SPEED);

        // Air, from rest, 300 px above the floor: 135, then 270 until the landing.
        let start = placed(ArenaId::TestTrack, 2000, 300, 0);
        let half = run_tuned(ArenaId::TestTrack, start.clone(), CHARGE, 1, 12, |_| {
            inp(h, NONE)
        });
        assert!(half[1..].iter().all(|p| !p.on_ground));
        let mut expected = [HALF; 12];
        expected[0] = AIR_ACCEL;
        assert_eq!(vx_of(&half[1..]), expected.map(|v| s * v));
        let full = run_tuned(ArenaId::TestTrack, start, SHEET_TUNING, 1, 12, |_| {
            inp(h, NONE)
        });
        assert_eq!(full[12].vel.x, s * RUN_SPEED);

        // A jump from rest, direction held: never above 270 px/s during the whole flight.
        let start = placed(ArenaId::TestTrack, 2000, FLOOR_TOP_PX, 0);
        let rec = run_tuned(ArenaId::TestTrack, start, CHARGE, 1, 60, |t| {
            inp(h, if t == 1 { PRESS } else { HOLD })
        });
        let landing = (2..=60).find(|&t| rec[t].on_ground).unwrap();
        assert!(rec[1..=landing].iter().all(|p| p.vel.x * s <= HALF));
        assert_eq!(rec[landing].vel.x, s * HALF);
    }
}

// Critère 14 : « le saut garde sa hauteur ». Saut tenu puis double saut près du sommet,
// direction tenue, depuis l'arrêt et depuis la course à 540 px/s : à 50 % et à 100 %, la
// position et la vitesse verticales sont les mêmes à chaque pas jusqu'à l'atterrissage.
#[test]
fn half_speed_keeps_the_jump_height() {
    for s in [1, -1] {
        let h = towards(s);
        for vx in [0, s * RUN_SPEED] {
            let script = |t| {
                inp(
                    h,
                    match t {
                        1 | 22 => PRESS,
                        _ => HOLD,
                    },
                )
            };
            let start = placed(ArenaId::TestTrack, 2000, FLOOR_TOP_PX, vx);
            let half = run_tuned(ArenaId::TestTrack, start.clone(), CHARGE, 1, 80, script);
            let full = run_tuned(ArenaId::TestTrack, start, SHEET_TUNING, 1, 80, script);
            assert_eq!(half[22].pose, Pose::DoubleJump);
            let landing = (2..=80).find(|&t| full[t].on_ground).unwrap();
            for t in 1..=landing {
                let (a, b) = (&half[t], &full[t]);
                assert_eq!(
                    (a.pos.y, a.rem_y, a.vel.y),
                    (b.pos.y, b.rem_y, b.vel.y),
                    "{t}"
                );
                assert_eq!((a.pose, a.on_ground), (b.pose, b.on_ground), "{t}");
            }
            // From rest, the run is slower. (H) Leaving at 540 px/s, the speed is kept in the
            // air above 270 px/s, direction held (rules above 540 px/s): the same flight.
            assert_eq!(half[landing].pos.x == full[landing].pos.x, vx != 0);
            // Above the 200 px of the jump alone: the double jump adds its height (criteria 4
            // and 5).
            let top = full[1..=landing].iter().map(|p| p.pos.y).min().unwrap();
            assert!(
                FLOOR_TOP_PX * PX - top > 300 * PX,
                "{}",
                FLOOR_TOP_PX - top / PX
            );
        }
    }
}

// Critère 14, et (H) : au-dessus de 270 px/s, les règles du kit au-dessus de 540 px/s, telles
// quelles. Au sol, direction tenue, l'excès retombe de 4 000 px/s² jusqu'à 270 ; sans
// direction, freinage normal de 180 px/s par image. En l'air, direction tenue, la vitesse est
// gardée jusqu'à 864 px/s (le seuil de l'air est le plafond du bunnyhop, il ne change pas) et
// retombe de 1 200 px/s² au-dessus ; sans direction, freinage normal de 135 px/s par image.
#[test]
fn above_half_speed_the_rules_above_540_apply() {
    for s in [1, -1] {
        let h = towards(s);
        let ground = placed(ArenaId::TestTrack, 2000, FLOOR_TOP_PX, s * RUN_SPEED);
        let rec = run_tuned(ArenaId::TestTrack, ground.clone(), CHARGE, 1, 6, |_| {
            inp(h, NONE)
        });
        assert_eq!(
            vx_of(&rec[1..]),
            [121_173, 104_106, 87_039, 69_972, HALF, HALF].map(|v| s * v)
        );
        let rec = run_tuned(ArenaId::TestTrack, ground, CHARGE, 1, 4, |_| idle());
        assert_eq!(vx_of(&rec[1..]), [92_160, 46_080, 0, 0].map(|v| s * v));

        for (start, held) in [
            (RUN_SPEED, [RUN_SPEED; 4]),
            (1000 * PX, [250_880, 245_760, 240_640, 235_520]),
        ] {
            let air = placed(ArenaId::TestTrack, 2000, 300, s * start);
            let rec = run_tuned(ArenaId::TestTrack, air, CHARGE, 1, 4, |_| inp(h, NONE));
            assert!(rec[1..].iter().all(|p| !p.on_ground));
            assert_eq!(vx_of(&rec[1..]), held.map(|v| s * v), "{start}");
        }
        let air = placed(ArenaId::TestTrack, 2000, 300, s * RUN_SPEED);
        let rec = run_tuned(ArenaId::TestTrack, air, CHARGE, 1, 5, |_| idle());
        assert_eq!(
            vx_of(&rec[1..]),
            [103_680, HALF, 34_560, 0, 0].map(|v| s * v)
        );
    }
}

// Critère 14 (choix confié par Tom, 21/12) : `air_excess_kept` à faux, la vitesse en l'air freine de
// 135 px/s par image jusqu'à la vitesse de course du réglage, au-dessus de 864 px/s compris, pas
// d'un saut compris ; au sol, rien ne change. Les 8 images d'un saut mural freinent aussi,
// directions ignorées. Une vitesse sous la vitesse de course n'est pas touchée.
#[test]
fn the_excess_is_braked_in_the_air() {
    for s in [1, -1] {
        let h = towards(s);
        for (tuning, start, expected) in [
            (LAST_STAND_CHARGE, 540, [405, 270, 270, 270]),
            (LAST_STAND_CHARGE, 1000, [865, 730, 595, 460]),
            (NO_AIR_EXCESS, 600, [540, 540, 540, 540]),
            (NO_AIR_EXCESS, 1000, [865, 730, 595, 540]),
        ] {
            let air = placed(ArenaId::TestTrack, 2000, 300, s * start * PX);
            let rec = run_tuned(ArenaId::TestTrack, air, tuning, 1, 4, |_| inp(h, NONE));
            assert_eq!(vx_of(&rec[1..]), expected.map(|v| s * v * PX), "{start}");
        }
        for vx in [0, s * RUN_SPEED] {
            let ground = placed(ArenaId::TestTrack, 2000, FLOOR_TOP_PX, vx);
            let run = |tuning| {
                run_tuned(ArenaId::TestTrack, ground.clone(), tuning, 1, 6, |_| {
                    inp(h, NONE)
                })
            };
            let braked = KitTuning {
                air_excess_kept: false,
                ..CHARGE
            };
            assert_eq!(run(braked), run(CHARGE), "the ground: nothing changes");
        }
        // The step of a jump from the ground counts as the air.
        let ground = placed(ArenaId::TestTrack, 2000, FLOOR_TOP_PX, s * RUN_SPEED);
        let rec = run_tuned(ArenaId::TestTrack, ground, LAST_STAND_CHARGE, 1, 2, |t| {
            inp(h, if t == 1 { TAP } else { NONE })
        });
        assert_eq!(vx_of(&rec[1..]), [405 * PX, HALF].map(|v| s * v));

        // The 8 images of a wall jump, the direction held against the speed.
        for (vx, expected) in [(600, [465, 330, 270, 270]), (200, [200; 4])] {
            let mut wall_jump = placed(ArenaId::TestTrack, 2000, 300, s * vx * PX);
            wall_jump.wall_jump_left = WALL_JUMP_STEPS;
            let rec = run_tuned(
                ArenaId::TestTrack,
                wall_jump,
                LAST_STAND_CHARGE,
                1,
                4,
                |_| inp(towards(-s), NONE),
            );
            assert_eq!(vx_of(&rec[1..]), expected.map(|v| s * v * PX), "{vx}");
        }
    }
}

// Critère 14 : `ground_slide` à faux, aucune glissade ne commence, Bas tenu à 540 px/s ; (H) celle
// qui est en cours finit comme si Bas était relâché : debout, recharge de 24 images. Atterri d'un
// saut de glissade, Bas tenu, la pose est celle de la course, pas celle d'une glissade à venir.
#[test]
fn the_ground_slide_cut() {
    for s in [1, -1] {
        let h = towards(s);
        let start = placed(ArenaId::TestTrack, 2000, FLOOR_TOP_PX, s * RUN_SPEED);
        let down = |_| with_down(h, NONE);
        let rec = run_tuned(ArenaId::TestTrack, start.clone(), NO_SLIDE, 1, 40, down);
        let runs = run_tuned(ArenaId::TestTrack, start.clone(), NO_SLIDE, 1, 40, |_| {
            inp(h, NONE)
        });
        assert!(rec[1..].iter().all(|p| !p.sliding && !p.low_box));
        assert_eq!(rec[40].pos, runs[40].pos);

        let slides = run_tuned(ArenaId::TestTrack, start.clone(), SHEET_TUNING, 1, 5, down);
        assert!(slides[5].sliding);
        let cut = run_tuned(ArenaId::TestTrack, slides[5].clone(), NO_SLIDE, 6, 6, down);
        let released = run_tuned(
            ArenaId::TestTrack,
            slides[5].clone(),
            SHEET_TUNING,
            6,
            6,
            |_| inp(h, NONE),
        );
        assert_eq!(cut[6], released[6]);
        assert!(!cut[6].sliding && !cut[6].low_box);
        assert_eq!(cut[6].slide_cooldown, SLIDE_COOLDOWN_STEPS - 1);

        let hop = |t| with_down(h, if t == 3 { TAP } else { NONE });
        let rec = run_tuned(ArenaId::TestTrack, start, SHEET_TUNING, 1, 60, hop);
        let landing = (4..=60).find(|&t| rec[t].on_ground).unwrap();
        assert_eq!(rec[landing].pose, Pose::Slide);
        let l = u32::try_from(landing).unwrap();
        let cut = run_tuned(
            ArenaId::TestTrack,
            rec[landing - 1].clone(),
            NO_SLIDE,
            l,
            l,
            hop,
        );
        assert_eq!(cut[landing].pose, Pose::Run);
    }
}

/// Moving at `v` on the track, direction held: a tapped jump at step 1, then `button(step,
/// landing)`, `down` held from step 2 on if asked. Returns the landing step L and the states
/// to L + 12.
fn hop_run(
    tuning: KitTuning,
    v: i32,
    down: bool,
    button: impl Fn(u32, u32) -> Button,
) -> (usize, Vec<PlayerState>) {
    let h = towards(v.signum());
    let start = placed(ArenaId::TestTrack, 2000, FLOOR_TOP_PX, v);
    // The dry run, without a landing yet, only taps at step 1.
    let script = |t: u32, landing: Option<u32>| {
        let jump = match landing {
            _ if t == 1 => TAP,
            Some(l) => button(t, l),
            None => NONE,
        };
        if down && t > 1 {
            with_down(h, jump)
        } else {
            inp(h, jump)
        }
    };
    let dry = run_tuned(ArenaId::TestTrack, start.clone(), tuning, 1, 60, |t| {
        script(t, None)
    });
    let landing = (2..=60).find(|&t| dry[t].on_ground).unwrap();
    let l = u32::try_from(landing).unwrap();
    let rec = run_tuned(ArenaId::TestTrack, start, tuning, 1, l + 12, |t| {
        script(t, Some(l))
    });
    assert_eq!(rec[landing].landed_at, l);
    (landing, rec)
}

// Critère 3 : bunnyhop coupé. Atterri à 540 px/s, direction tenue, un saut aux pas L + 1 à
// L + 5 part à 540 px/s, sans le + 8 % (583 px/s avec le bunnyhop). Un appui gardé en
// mémoire avant l'atterrissage non plus.
#[test]
fn bunnyhop_cut_a_jump_in_the_landing_window_leaves_at_the_normal_speed() {
    let hop = percent(RUN_SPEED, BUNNYHOP_PERCENT);
    assert_eq!(hop, 149_299);
    for s in [1, -1] {
        for k in 1..=5 {
            for (tuning, take_off) in [(NO_HOP, RUN_SPEED), (SHEET_TUNING, hop)] {
                let (landing, rec) = hop_run(tuning, s * RUN_SPEED, false, |t, l| {
                    if t == l + k { TAP } else { NONE }
                });
                let at = landing + usize::try_from(k).unwrap();
                assert_eq!(rec[at].pose, Pose::Jump, "{s} {k}");
                assert_eq!(rec[at].vel.x, s * take_off, "{s} {k} {:?}", tuning.bunnyhop);
            }
        }
        let (landing, rec) = hop_run(NO_HOP, s * RUN_SPEED, false, |t, l| {
            if t == l - 1 { TAP } else { NONE }
        });
        assert_eq!(rec[landing + 1].pose, Pose::Jump);
        assert_eq!(rec[landing + 1].vel.x, s * RUN_SPEED);
    }
}

// Critère 3 : bunnyhop coupé, donc pas de fenêtre. Atterri à 864 px/s, direction tenue :
// l'excès retombe dès le pas L + 1 (gardé aux images 1 à 4 avec le bunnyhop). Sans direction,
// le freinage normal dès L + 1 (aucun avec le bunnyhop pendant les 5 images).
#[test]
fn bunnyhop_cut_no_landing_window() {
    for s in [1, -1] {
        let h = towards(s);
        let mut start = placed(ArenaId::TestTrack, 2000, FLOOR_TOP_PX, s * BUNNYHOP_CAP);
        start.landed_at = 299;
        for (tuning, held, none) in [
            (
                NO_HOP,
                [204_117, 187_050, 169_983, 152_916, 138_240],
                [175_104, 129_024, 82_944, 36_864, 0],
            ),
            (
                SHEET_TUNING,
                [221_184, 221_184, 221_184, 221_184, 204_117],
                [221_184; 5],
            ),
        ] {
            let rec = run_tuned(ArenaId::TestTrack, start.clone(), tuning, 300, 304, |_| {
                inp(h, NONE)
            });
            assert_eq!(vx_of(&rec[300..]), held.map(|v| s * v));
            let rec = run_tuned(ArenaId::TestTrack, start.clone(), tuning, 300, 304, |_| {
                idle()
            });
            assert_eq!(vx_of(&rec[300..]), none.map(|v| s * v));
        }
    }
}

// Critère 3 et spec 009 critère 20 : la glissade au sol est gardée, et le saut d'une vraie
// glissade (déclenchée en courant) n'est pas un bunnyhop : + 15 % avec le bunnyhop coupé
// aussi. Une glissade reprise à l'atterrissage, Bas tenu depuis, n'est pas une vraie
// glissade : son saut dans la fenêtre prend + 8 % avec le bunnyhop, rien sans.
#[test]
fn bunnyhop_cut_keeps_the_slide_jump() {
    let slide_jump = percent(RUN_SPEED, SLIDE_JUMP_PERCENT);
    assert_eq!(slide_jump, 621 * PX);
    for s in [1, -1] {
        let h = towards(s);
        let start = placed(ArenaId::TestTrack, 2000, FLOOR_TOP_PX, s * RUN_SPEED);
        let mut runs = Vec::new();
        for tuning in [NO_HOP, SHEET_TUNING] {
            let rec = run_tuned(ArenaId::TestTrack, start.clone(), tuning, 1, 3, |t| {
                with_down(h, if t == 3 { TAP } else { NONE })
            });
            assert!(rec[1].sliding && rec[1].real_slide);
            assert_eq!(rec[3].pose, Pose::Slide);
            assert_eq!(rec[3].vel.x, s * slide_jump);
            runs.push(rec);
        }
        assert_eq!(runs[0], runs[1]);

        // Slide taken again at the landing, Down held since: jump at L + 2.
        for (tuning, take_off) in [
            (NO_HOP, RUN_SPEED),
            (SHEET_TUNING, percent(RUN_SPEED, BUNNYHOP_PERCENT)),
        ] {
            let (landing, rec) = hop_run(tuning, s * RUN_SPEED, true, |t, l| {
                if t == l + 2 { TAP } else { NONE }
            });
            assert!(rec[landing + 1].sliding && !rec[landing + 1].real_slide);
            assert_eq!(
                rec[landing + 2].vel.x,
                s * take_off,
                "{:?}",
                tuning.bunnyhop
            );
        }
    }
}

// Critère 3, ADR 0015 point 7 : accroche coupée. Sous le plafond de l'arène de test, saut tenu
// sans direction : jamais accroché, jamais la pose `Ceiling`. Jusqu'au contact, le même vol
// qu'en plein air ; la tête s'arrête au plafond (vitesse à 0), puis la gravité réduite au
// sommet dure 6 images, comme au sommet du saut en plein air, puis la gravité normale jusqu'au
// sol. Le même script avec l'accroche accroche le stickman au pas suivant le contact.
#[test]
fn ceiling_hang_cut_no_hang_and_the_apex_gravity_as_without_a_ceiling() {
    let script = |t| inp(N, if t == 1 { PRESS } else { HOLD });
    let under = placed(ArenaId::TestArena, 830, FLOOR_TOP_PX, 0);
    let rec = run_tuned(ArenaId::TestArena, under.clone(), NO_HANG, 1, 100, script);
    let open = run_tuned(
        ArenaId::TestTrack,
        placed(ArenaId::TestTrack, 2000, FLOOR_TOP_PX, 0),
        NO_HANG,
        1,
        100,
        script,
    );
    let bump = (1..=100).find(|&t| rec[t].on_ceiling).unwrap();
    assert_eq!(rec[bump].vel.y, 0);
    assert!(
        open[bump].vel.y < 0,
        "the ceiling is touched before the apex"
    );
    for t in 1..bump {
        assert_eq!(
            (rec[t].pos.y, rec[t].rem_y, rec[t].vel.y),
            (open[t].pos.y, open[t].rem_y, open[t].vel.y),
            "{t}"
        );
    }
    let landing = (bump..=100).find(|&t| rec[t].on_ground).unwrap();
    assert!(
        rec[1..=landing]
            .iter()
            .all(|p| !p.hanging && p.pose != Pose::Ceiling)
    );
    assert_eq!(rec[bump + 1].pose, Pose::Fall);
    let apex = usize::from(APEX_STEPS);
    for t in bump + 1..landing {
        let expected = if t <= bump + apex {
            APEX_GRAVITY
        } else {
            GRAVITY
        };
        assert_eq!(gravity_at(&rec, t), expected, "{t}");
    }
    // In the open, the same 6 images of reduced gravity from the apex.
    let top = (2..=100).find(|&t| open[t - 1].vel.y >= 0).unwrap();
    for t in top..top + apex {
        assert_eq!(gravity_at(&open, t), APEX_GRAVITY, "{t}");
    }
    assert_eq!(gravity_at(&open, top + apex), GRAVITY);

    // With the hang, the same script hangs at the step after the contact.
    let hung = run_tuned(ArenaId::TestArena, under, SHEET_TUNING, 1, 100, script);
    assert_eq!(hung[..=bump], rec[..=bump]);
    assert!(hung[bump + 1].hanging);
    assert_eq!(hung[bump + 1].pose, Pose::Ceiling);
}

fn player_sum(p: &PlayerState) -> u64 {
    let mut sum = Checksum::new();
    p.write_to(&mut sum);
    sum.finish()
}

/// `steps` steps of inputs drawn from `seed` in the closed arena of the sabre, from its spawn,
/// with `tuning`: the state at the end of each step.
fn drawn_run(seed: u64, tuning: KitTuning, steps: u32) -> Vec<PlayerState> {
    let arena = ArenaId::Sabre;
    let mut start = PlayerState::spawned(arena.data().spawn, 0);
    detect_surfaces(&mut start, &obstacles_of(arena));
    let mut rng = Rng::from_seed(seed);
    let mut inputs = Vec::new();
    let mut last = StepInput::default();
    for _ in 0..steps {
        last = draw_input(&mut rng, last);
        inputs.push(last);
    }
    run_tuned(arena, start, tuning, 1, steps, |t| {
        inputs[usize::try_from(t - 1).unwrap()]
    })
}

// Chaque réglage à sa valeur par défaut ne change rien : sur des entrées tirées, le réglage
// écrit champ par champ avec les valeurs par défaut donne le même état à chaque pas que
// `SHEET_TUNING` (et le bac à sable, `the_sandbox_plays_the_sheet_tuning`) ; chaque champ
// changé seul donne une autre partie, donc il est bien lu. Les sommes figées existantes
// (`FROZEN_LONG_RUN`, `FROZEN_SABRE_RUN`, replays) prouvent le reste.
#[test]
fn each_field_at_its_default_changes_nothing() {
    let steps = 3600;
    let defaults = KitTuning {
        dash_cooldown: DASH_COOLDOWN_STEPS,
        run_speed_percent: 100,
        air_excess_kept: true,
        ground_slide: true,
        bunnyhop: true,
        ceiling_hang: true,
        air_control: true,
    };
    for seed in [11, 12] {
        let reference = drawn_run(seed, SHEET_TUNING, steps);
        assert_eq!(drawn_run(seed, defaults, steps), reference, "seed {seed}");
        for changed in [
            CHARGE,
            NO_AIR_EXCESS,
            NO_SLIDE,
            NO_HOP,
            NO_HANG,
            NO_AIR_CONTROL,
        ] {
            assert_ne!(drawn_run(seed, changed, steps), reference, "{changed:?}");
        }
    }
}

// L'accroche coupée est lue même là où les entrées tirées n'atteignent pas le plafond : un
// stickman lâché tête contre le plafond de l'arène de test, saut tenu, s'accroche avec la
// valeur par défaut et tombe sans elle.
#[test]
fn the_ceiling_hang_field_is_read() {
    let mut p = placed(ArenaId::TestArena, 830, FLOOR_TOP_PX - 276 + 96, 0);
    detect_surfaces(&mut p, &obstacles_of(ArenaId::TestArena));
    assert!(p.on_ceiling && !p.on_ground);
    for (tuning, hangs) in [(SHEET_TUNING, true), (NO_HANG, false)] {
        let rec = run_tuned(ArenaId::TestArena, p.clone(), tuning, 1, 1, |_| {
            inp(N, HOLD)
        });
        assert_eq!(rec[1].hanging, hangs);
    }
}

// Contrôle en l'air coupé (spec 006, critère 12, H) : en l'air, la vitesse horizontale est
// gardée telle quelle, sans direction (au lieu du freinage de 135 px/s par image), avec la
// direction opposée et au-dessus de 864 px/s ; au sol, le freinage reste. Avec le contrôle, le
// même départ freine.
#[test]
fn the_air_control_field_is_read() {
    for s in [1, -1] {
        for (h, vx) in [(N, 600), (towards(-s), 600), (towards(s), 200), (N, 1200)] {
            let start = placed(ArenaId::TestTrack, 2000, 300, s * vx * PX);
            let kept = run_tuned(
                ArenaId::TestTrack,
                start.clone(),
                NO_AIR_CONTROL,
                1,
                8,
                |_| inp(h, NONE),
            );
            assert!(kept[1..].iter().all(|p| !p.on_ground));
            assert!(
                kept[1..].iter().all(|p| p.vel.x == s * vx * PX),
                "{s} {h:?} {vx}"
            );
            let steered = run_tuned(ArenaId::TestTrack, start, SHEET_TUNING, 1, 1, |_| {
                inp(h, NONE)
            });
            assert_ne!(steered[1].vel.x, s * vx * PX, "{s} {h:?} {vx}");
        }
        // On the ground, without a direction: the usual braking, 180 px/s per step.
        let start = placed(ArenaId::TestTrack, 2000, FLOOR_TOP_PX, s * 540 * PX);
        let rec = run_tuned(ArenaId::TestTrack, start, NO_AIR_CONTROL, 1, 1, |_| {
            inp(N, NONE)
        });
        assert!(rec[1].on_ground);
        assert_eq!(rec[1].vel.x, s * (540 * PX - GROUND_ACCEL));
    }
}

// Déterminisme : le kit du Last Stand pendant la charge (50 %, bunnyhop et accroche coupés),
// même graine et mêmes entrées, deux exécutions : même somme de l'état du joueur à chaque pas.
#[test]
fn tuned_kit_runs_are_deterministic() {
    for seed in [3, 4] {
        let first: Vec<u64> = drawn_run(seed, LAST_STAND_CHARGE, 3600)
            .iter()
            .map(player_sum)
            .collect();
        let second: Vec<u64> = drawn_run(seed, LAST_STAND_CHARGE, 3600)
            .iter()
            .map(player_sum)
            .collect();
        assert_eq!(first, second, "seed {seed}");
    }
}

// Rollback : le Last Stand change de réglage d'un pas à l'autre (début et fin de charge). Le
// réglage est un argument du pas, jamais une mémoire : une partie dont le réglage alterne (30 pas
// de charge, 30 pas sans) donne le même état à chaque pas jouée d'une traite ou reprise depuis une
// copie de l'état à n'importe quel pas, comme après un chargement.
#[test]
fn a_tuning_that_changes_between_steps_replays_the_same_from_a_saved_state() {
    let arena = ArenaId::Sabre;
    let obstacles = obstacles_of(arena);
    let tuning_at = |t: u32| {
        if (t / 30).is_multiple_of(2) {
            LAST_STAND_CHARGE
        } else {
            SHEET_TUNING
        }
    };
    for seed in [5, 6] {
        let mut rng = Rng::from_seed(seed);
        let mut inputs = Vec::new();
        let mut last = StepInput::default();
        for _ in 0..1200 {
            last = draw_input(&mut rng, last);
            inputs.push(last);
        }
        let mut start = PlayerState::spawned(arena.data().spawn, 0);
        detect_surfaces(&mut start, &obstacles);
        let play = |from: &PlayerState, first: u32| {
            let mut p = from.clone();
            let mut rec = Vec::new();
            for t in first..=1200 {
                let input = inputs[usize::try_from(t - 1).unwrap()];
                move_player(&mut p, &input, t, &obstacles, tuning_at(t));
                rec.push(p.clone());
            }
            rec
        };
        let straight = play(&start, 1);
        assert_ne!(
            straight,
            drawn_run(seed, SHEET_TUNING, 1200),
            "the tuning is read"
        );
        for resume in [29, 30, 31, 59, 60, 61, 500, 1199] {
            let saved = &straight[usize::try_from(resume - 1).unwrap()];
            let again = play(saved, resume + 1);
            assert_eq!(
                again.as_slice(),
                &straight[usize::try_from(resume).unwrap()..],
                "seed {seed}, resumed after step {resume}"
            );
        }
    }
}
