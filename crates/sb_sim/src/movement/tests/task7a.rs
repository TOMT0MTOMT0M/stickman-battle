//! Tests de la tâche 7a : critères 18 à 20 de la spec 001 et cas limites de la glissade, du
//! passage bas et du dash refusé. Dans les vraies arènes par `advance`, ou parmi des solides
//! sur mesure par le même pas sans les limites de mort (`sandbox::move_player`). Numéros de pas
//! de la convention : glissade déclenchée au pas 400 (image 1), vitesse gardée aux pas 400 à
//! 429 (images 1 à 30), freinée à partir du pas 430 ; fin au pas E, nouvelle glissade refusée
//! jusqu'au pas E + 23, acceptée au pas E + 24.
#![allow(
    clippy::needless_range_loop,
    reason = "states are indexed by step number, as in the convention of the spec"
)]

use alloc::format;
use alloc::vec;

use super::*;
use crate::arena::LOW_SLAB;
use crate::collision::{Obstacles, detect_surfaces, fits};
use crate::math::integrate_axis;
use crate::player::{BODY_HEIGHT, BODY_WIDTH, SLIDE_HEIGHT};
use crate::sandbox::move_player;

const NO_V: Vertical = Vertical::None;
const DOWN: Vertical = Vertical::Down;
pub(super) const HALF: i32 = BODY_WIDTH / 2;
const LOW: Vec2 = Vec2 {
    x: BODY_WIDTH,
    y: SLIDE_HEIGHT,
};
const TALL: Vec2 = Vec2 {
    x: BODY_WIDTH,
    y: BODY_HEIGHT,
};

pub(super) fn act(
    horizontal: Horizontal,
    vertical: Vertical,
    jump: Button,
    dash: bool,
) -> StepInput {
    StepInput {
        direction: Direction {
            horizontal,
            vertical,
        },
        jump,
        defense: if dash { PRESS } else { NONE },
        ..StepInput::default()
    }
}

/// Down held, with `h`.
fn down(h: Horizontal) -> StepInput {
    act(h, DOWN, NONE, false)
}

/// `h` alone, Down let go.
fn run(h: Horizontal) -> StepInput {
    act(h, NO_V, NONE, false)
}

fn assert_sliding(p: &PlayerState, ctx: &str) {
    assert!(p.sliding && p.low_box, "{ctx}: {p:?}");
    assert_eq!(p.pose, Pose::Slide, "{ctx}");
    assert_eq!(p.view().body_size, LOW, "{ctx}");
}

fn assert_standing(p: &PlayerState, ctx: &str) {
    assert_standing_box(p, ctx);
    assert_ne!(p.pose, Pose::Slide, "{ctx}");
}

/// Standing box and no slide, whatever the pose: after a slide jump with Down held, the pose
/// stays `Slide` (asked by Tom on 18 December 2026), the box does not.
fn assert_standing_box(p: &PlayerState, ctx: &str) {
    assert!(!p.sliding && !p.low_box, "{ctx}: {p:?}");
    assert_eq!(p.view().body_size, TALL, "{ctx}");
}

/// One player at step `step` - 1 of `arena`, its feet on the floor at `x` (units), moving at
/// `vx`: the next step is `step`.
fn moving_at(arena: ArenaId, step: u32, x: i32, vx: i32) -> Sandbox {
    let mut game = Sandbox::new(1, 0, arena);
    idle_to(&mut game, step - 1);
    game.place(0, Vec2 { x, y: FLOOR_Y });
    game.player_mut(0).vel.x = vx;
    assert!(game.player(0).on_ground);
    game
}

/// The same, already sliding (slide started before, its kept speed used up), box low.
fn sliding_at(arena: ArenaId, step: u32, x: i32, vx: i32) -> Sandbox {
    let mut game = moving_at(arena, step, x, vx);
    let p = game.player_mut(0);
    (p.sliding, p.low_box, p.pose, p.pose_since) = (true, true, Pose::Slide, step - 10);
    game
}

/// The x move of step `s` used `v0`, then `vel.x` at the end of the step (ADR 0002).
pub(super) fn left_at(rec: &[PlayerState], s: usize, v0: i32) -> bool {
    let (before, after) = (&rec[s - 1], &rec[s]);
    integrate_axis(before.pos.x, before.rem_x, v0, after.vel.x) == (after.pos.x, after.rem_x)
}

pub(super) fn px_rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
    Rect {
        min: Vec2 {
            x: x0 * PX,
            y: y0 * PX,
        },
        max: Vec2 {
            x: x1 * PX,
            y: y1 * PX,
        },
    }
}

/// `r` seen in a mirror at x = 0: [-max, -min) on x, so that overlaps and contacts stay the
/// same for a body at -x (the box of a body is [x - 14, x + 14) px).
fn mirror(r: Rect) -> Rect {
    Rect {
        min: Vec2 {
            x: -r.max.x,
            y: r.min.y,
        },
        max: Vec2 {
            x: -r.min.x,
            y: r.max.y,
        },
    }
}

/// `solids` as given (`s` = 1), or mirrored (`s` = -1).
pub(super) fn oriented(solids: &[Rect], s: i32) -> Vec<Rect> {
    solids
        .iter()
        .map(|&r| if s > 0 { r } else { mirror(r) })
        .collect()
}

/// Player standing still at (`x`, `feet`) units among `solids`, contacts detected.
pub(super) fn among(solids: &[Rect], x: i32, feet: i32) -> PlayerState {
    let mut p = PlayerState::spawned(Vec2 { x, y: feet }, 0);
    detect_surfaces(&mut p, &Obstacles { solids });
    p
}

/// Plays `script(step, state before the step)` among `solids`, from step 1 to `last`. `rec[t]`
/// is the state at the end of step `t`, `rec[0]` the state before. Checks at every step that
/// the box never overlaps a solid.
pub(super) fn play_among(
    start: PlayerState,
    solids: &[Rect],
    last: u32,
    mut script: impl FnMut(u32, &PlayerState) -> StepInput,
) -> Vec<PlayerState> {
    let obstacles = Obstacles { solids };
    let mut p = start;
    let mut rec = vec![p.clone()];
    for t in 1..=last {
        let input = script(t, &p);
        move_player(&mut p, &input, t, &obstacles, SHEET_TUNING);
        for r in solids {
            assert!(!p.body_box().overlaps(r), "step {t}: {p:?} in {r:?}");
        }
        rec.push(p.clone());
    }
    rec
}

/// The standing box fits at the position of `p`, among `solids`.
fn room(p: &PlayerState, solids: &[Rect]) -> bool {
    fits(&Obstacles { solids }, &p.standing_box())
}

// Critère 18 : la glissade commence au pas où Bas est tenu au sol à 378 px/s ou plus, 70 % de
// 540. À 378 px/s, elle commence ; à une unité de moins, non. À droite et à gauche, avec ou sans
// direction, et la direction opposée n'y change rien. Boîte de 28 × 48, pose `Slide`.
#[test]
fn slide_starts_at_378_px_per_s_to_the_unit() {
    assert_eq!(SLIDE_MIN_SPEED, percent(RUN_SPEED, 70));
    for s in [1, -1] {
        for h in [N, towards(s), towards(-s)] {
            for (v, starts) in [(SLIDE_MIN_SPEED, true), (SLIDE_MIN_SPEED - 1, false)] {
                let ctx = format!("{s} {h:?} {v}");
                let mut game = moving_at(ArenaId::TestTrack, 400, 2000 * PX, s * v);
                let p = adv(&mut game, down(h));
                if starts {
                    assert_sliding(&p, &ctx);
                    assert_eq!(p.pose_since, 400, "{ctx}");
                    assert_eq!(p.vel.x, s * v, "{ctx}");
                    assert_eq!(p.slide_left, SLIDE_KEEP_STEPS - 1, "{ctx}");
                } else {
                    assert_standing(&p, &ctx);
                    assert_eq!(p.slide_left, 0, "{ctx}");
                }
            }
        }
    }
}

// Critère 18, « dès que » : en courant Bas tenu depuis l'arrêt, la vitesse vaut 0, 180 et
// 360 px/s au début des pas 1 à 3, 540 au début du pas 4 : la glissade commence au pas 4.
#[test]
fn slide_starts_as_soon_as_the_run_reaches_378() {
    for s in [1, -1] {
        let mut game = standing(ArenaId::TestTrack, 2000);
        let rec = play(&mut game, 5, |_| down(towards(s)));
        for t in 1..=3 {
            assert_standing(&rec[t], &format!("{s} {t}"));
        }
        assert_eq!(rec[3].vel.x, s * RUN_SPEED);
        assert_sliding(&rec[4], &format!("{s}"));
        assert_eq!((rec[4].pose_since, rec[4].vel.x), (4, s * RUN_SPEED));
    }
}

// Critère 18 : au sol seulement. En l'air à 540 px/s, Bas tenu : pas de glissade ; elle
// commence au pas qui suit l'atterrissage (contact détecté à la fin du pas L).
#[test]
fn no_slide_in_the_air() {
    for s in [1, -1] {
        let mut game = Sandbox::new(1, 0, ArenaId::TestTrack);
        idle_to(&mut game, 399);
        game.place(
            0,
            Vec2 {
                x: 2000 * PX,
                y: FLOOR_Y - 20 * PX,
            },
        );
        game.player_mut(0).vel.x = s * RUN_SPEED;
        let rec = play(&mut game, 430, |_| down(towards(s)));
        let landing = (400..=430).find(|&t| rec[t].on_ground).unwrap();
        for t in 400..=landing {
            assert_standing(&rec[t], &format!("{s} {t}"));
        }
        assert_eq!(rec[landing].landed_at, landing as u32);
        assert_sliding(&rec[landing + 1], &format!("{s}"));
        assert_eq!(rec[landing + 1].pose_since, landing as u32 + 1);
    }
}

// Critère 18 : vitesse gardée 30 images (pas 400 à 429), excès au-dessus de 540 compris, puis
// freinée de 2 000 px/s² (8 533 par pas) à partir du pas 430, jusqu'à l'arrêt. La direction n'a
// aucun effet : sans direction, dans le sens du mouvement ou à l'opposé, le trajet est le même
// à l'unité près. Critère 19 : à l'arrêt complet (vitesse nulle à la fin du pas Z), la
// glissade finit au pas Z + 1, même Bas tenu, et sa recharge part de ce pas. À droite et à
// gauche.
#[test]
fn slide_keeps_its_speed_30_images_then_brakes_to_a_stop() {
    assert_eq!(SLIDE_DECEL, 8533);
    for s in [1, -1] {
        for v in [SLIDE_MIN_SPEED, RUN_SPEED, BUNNYHOP_CAP, 1000 * PX] {
            let mut paths = Vec::new();
            for h in [N, towards(s), towards(-s)] {
                let ctx = format!("{s} {v} {h:?}");
                let mut game = moving_at(ArenaId::TestTrack, 400, 2000 * PX, s * v);
                let rec = play(&mut game, 470, |_| down(h));
                for t in 400..=429 {
                    assert_sliding(&rec[t], &ctx);
                    assert_eq!(rec[t].pose_since, 400, "{ctx}");
                    assert_eq!(rec[t].vel.x, s * v, "{ctx} {t}");
                    assert!(left_at(&rec, t, s * v), "{ctx} {t}");
                    assert_eq!(usize::from(rec[t].slide_left), 429 - t, "{ctx}");
                }
                // Image 31: the first braked step.
                assert_eq!(rec[430].vel.x, s * (v - SLIDE_DECEL), "{ctx}");
                assert!(left_at(&rec, 430, s * v), "{ctx}");
                let mut t = 430;
                while rec[t].vel.x != 0 {
                    assert_sliding(&rec[t], &ctx);
                    assert_eq!(
                        rec[t + 1].vel.x,
                        approach(rec[t].vel.x, 0, SLIDE_DECEL),
                        "{ctx} {t}"
                    );
                    t += 1;
                }
                // Stopped at the end of step t, still sliding; the slide ends at step t + 1.
                assert_sliding(&rec[t], &ctx);
                assert_standing(&rec[t + 1], &ctx);
                assert_eq!(rec[t + 1].slide_cooldown, SLIDE_COOLDOWN_STEPS - 1, "{ctx}");
                assert_eq!(rec[t].slide_cooldown, 0, "{ctx}");
                paths.push((t, rec[..=t].to_vec()));
            }
            // The direction has no effect.
            for path in &paths[1..] {
                assert_eq!(path.0, paths[0].0, "{s} {v}");
                for (a, b) in path.1.iter().zip(&paths[0].1).skip(400) {
                    assert_eq!((a.pos, a.vel), (b.pos, b.vel), "{s} {v}");
                }
            }
        }
    }
}

// Critère 18 : aucune glissade ne commence pendant un dash. Dash au sol au pas 300, Bas tenu
// ensuite (ou dès l'appui, en diagonale vers le bas) : pas de glissade aux pas 300 à 308, elle
// commence au pas 309, à la vitesse de fin du dash (540 px/s).
#[test]
fn no_slide_starts_during_a_dash() {
    for s in [1, -1] {
        for v in [NO_V, DOWN] {
            let mut game = moving_at(ArenaId::TestTrack, 300, 2000 * PX, 0);
            let rec = play(&mut game, 310, |t| {
                if t == 300 {
                    act(towards(s), v, NONE, true)
                } else {
                    down(N)
                }
            });
            for t in 300..=308 {
                assert_eq!(rec[t].pose, Pose::Dash, "{s} {v:?} {t}");
                assert!(!rec[t].sliding && !rec[t].low_box);
            }
            assert_eq!(rec[308].vel.x, s * RUN_SPEED);
            assert_sliding(&rec[309], &format!("{s} {v:?}"));
            assert_eq!(rec[309].pose_since, 309);
        }
    }
}

// Critère 19 : relâcher Bas au pas 410 finit la glissade à ce pas, la boîte redevient debout.
// Recharge de 24 images à partir de la fin : Bas tenu à 540 px/s, glissade refusée au pas 433,
// acceptée au pas 434. À droite et à gauche.
#[test]
fn letting_go_of_down_ends_the_slide_then_24_images_of_cooldown() {
    for s in [1, -1] {
        let fore = towards(s);
        for press in [433, 434] {
            let mut game = moving_at(ArenaId::TestTrack, 400, 2000 * PX, s * RUN_SPEED);
            let rec = play(&mut game, 435, |t| {
                if t < 410 || t >= press {
                    down(fore)
                } else {
                    run(fore)
                }
            });
            assert_sliding(&rec[409], &format!("{s}"));
            let p = &rec[410];
            assert_standing(p, &format!("{s}"));
            assert_eq!((p.pose, p.vel.x), (Pose::Run, s * RUN_SPEED));
            assert_eq!(p.slide_cooldown, SLIDE_COOLDOWN_STEPS - 1);
            assert_eq!(rec[432].slide_cooldown, 1);
            assert_eq!(rec[433].slide_cooldown, 0);
            assert_eq!(rec[433].vel.x, s * RUN_SPEED);
            if press == 433 {
                // Image 24 of the cooldown: refused, then accepted at 434, Down still held.
                assert_standing(&rec[433], &format!("{s}"));
            }
            assert_sliding(&rec[434], &format!("{s} {press}"));
            assert_eq!(rec[434].pose_since, 434);
        }
    }
}

// Critères 19 et 20 : un saut pendant la glissade la finit, avec + 15 % de vitesse (540 ->
// 621 px/s), boîte debout ; la recharge part du pas du saut. Direction tenue dans le sens du
// mouvement : la vitesse de départ reste celle de la fin du pas. À droite et à gauche.
#[test]
fn a_jump_ends_the_slide_with_15_percent_more_speed() {
    assert_eq!(percent(RUN_SPEED, SLIDE_JUMP_PERCENT), 621 * PX);
    for s in [1, -1] {
        let fore = towards(s);
        let mut game = moving_at(ArenaId::TestTrack, 400, 2000 * PX, s * RUN_SPEED);
        let rec = play(&mut game, 406, |t| {
            if t == 405 {
                act(fore, DOWN, PRESS, false)
            } else {
                down(fore)
            }
        });
        assert_sliding(&rec[404], &format!("{s}"));
        let p = &rec[405];
        assert_standing_box(p, &format!("{s}"));
        // Down held: shown as a slide (asked by Tom on 18 December 2026).
        assert_eq!((p.pose, p.pose_since), (Pose::Slide, 405));
        assert_eq!(
            p.vel,
            Vec2 {
                x: s * 621 * PX,
                y: -JUMP_SPEED + GRAVITY
            }
        );
        assert!(left_at(&rec, 405, s * 621 * PX));
        assert_eq!(p.slide_cooldown, SLIDE_COOLDOWN_STEPS - 1);
        // In the air, Down held: no slide.
        assert!(!rec[406].sliding && !rec[406].low_box);
    }
}

// Critère 20 et cas limite « saut de glissade qui dépasserait 864 px/s » : + 15 %, arrondi
// vers le bas sur la valeur absolue, plafonné à 864 px/s (221 184 unités), sans jamais faire
// perdre de vitesse. À une unité près autour du plafond, des deux côtés.
#[test]
fn slide_jump_is_capped_at_864_without_losing_speed() {
    let cap = 864 * PX;
    let cases = [
        (SLIDE_MIN_SPEED, 111_283),
        (192_333, 221_182),
        (192_334, 221_184),
        (192_335, cap),
        (cap - 1, cap),
        (cap, cap),
        (cap + 1, cap + 1),
        (1000 * PX, 1000 * PX),
    ];
    for s in [1, -1] {
        for (v, take_off) in cases {
            let mut game = moving_at(ArenaId::TestTrack, 400, 2000 * PX, s * v);
            let rec = play(&mut game, 401, |t| {
                act(towards(s), DOWN, if t == 401 { PRESS } else { NONE }, false)
            });
            assert_sliding(&rec[400], &format!("{s} {v}"));
            assert_standing_box(&rec[401], &format!("{s} {v}"));
            // Down held: shown as a slide (asked by Tom on 18 December 2026).
            assert_eq!(rec[401].pose, Pose::Slide, "{s} {v}");
            assert!(left_at(&rec, 401, s * take_off), "{s} {v}: {:?}", rec[401]);
        }
    }
}

// Cas limite « saut de glissade dans la fenêtre de bunnyhop » : les bonus ne se cumulent pas.
// Atterrissage à 540 px/s, direction tenue sans Bas ; au pas L + 1, saut Bas pressé : la glissade
// commence en courant, c'est une vraie glissade (réponse 93), et le saut part à + 15 % seulement
// (621 px/s). Sans Bas : bunnyhop, + 8 % (583,2 px/s).
#[test]
fn slide_jump_does_not_stack_with_the_bunnyhop() {
    for s in [1, -1] {
        for (vertical, take_off) in [(DOWN, 158_976), (NO_V, 149_299)] {
            let mut game = Sandbox::new(1, 0, ArenaId::TestTrack);
            idle_to(&mut game, 399);
            game.place(
                0,
                Vec2 {
                    x: 2000 * PX,
                    y: FLOOR_Y - 20 * PX,
                },
            );
            game.player_mut(0).vel.x = s * RUN_SPEED;
            let mut rec = play(&mut game, 400, |_| run(towards(s)));
            while !rec.last().unwrap().on_ground {
                rec.push(adv(&mut game, run(towards(s))));
            }
            let landing = rec.len() - 1;
            rec.push(adv(&mut game, act(towards(s), vertical, PRESS, false)));
            let p = &rec[landing + 1];
            // Down held: a slide jump, shown as a slide (asked by Tom on 18 December 2026).
            let pose = if vertical == DOWN {
                Pose::Slide
            } else {
                Pose::Jump
            };
            assert_eq!(p.pose, pose, "{s} {vertical:?}");
            assert!(!p.sliding && !p.low_box);
            assert!(left_at(&rec, landing + 1, s * take_off), "{s} {vertical:?}");
            assert_eq!(
                p.slide_cooldown,
                if vertical == DOWN {
                    SLIDE_COOLDOWN_STEPS - 1
                } else {
                    0
                }
            );
        }
    }
}

// Critère 19 et cas limite « un dash met fin à la glissade » : dash au pas 405, boîte debout
// (critère 11), recharge de la glissade à partir du pas 405. Bas tenu ensuite à 540 px/s :
// aucune glissade pendant le dash (405 à 413), ni pendant la recharge (jusqu'au pas 428) ;
// elle recommence au pas 429. À droite et à gauche, dash en diagonale vers le bas.
#[test]
fn an_accepted_dash_ends_the_slide() {
    for s in [1, -1] {
        let fore = towards(s);
        let mut game = moving_at(ArenaId::TestTrack, 400, 2000 * PX, s * RUN_SPEED);
        let rec = play(&mut game, 430, |t| {
            if t == 405 {
                act(fore, DOWN, NONE, true)
            } else {
                down(fore)
            }
        });
        assert_sliding(&rec[404], &format!("{s}"));
        let p = &rec[405];
        assert_standing(p, &format!("{s}"));
        assert_eq!(
            (p.pose, p.pose_since, p.dash_refused_at),
            (Pose::Dash, 405, 0)
        );
        assert_eq!(p.dash_cooldown, DASH_COOLDOWN_STEPS - 1);
        assert_eq!(p.slide_cooldown, SLIDE_COOLDOWN_STEPS - 1);
        for t in 405..=428 {
            assert_standing(&rec[t], &format!("{s} {t}"));
        }
        assert_eq!(rec[414].vel.x, s * RUN_SPEED);
        assert_sliding(&rec[429], &format!("{s}"));
        assert_eq!(rec[429].pose_since, 429);
    }
}

// Critère 19 et cas limite « glissade qui quitte le sol », dans l'arène, des deux bords du
// vide : le sol est perdu à la fin du pas N, la glissade finit au pas N + 1, le stickman se
// relève (il a la place) et garde sa vitesse (700 px/s, direction tenue). Le coyote time
// s'ouvre comme pour une course, et le saut qui en profite n'a pas le bonus de glissade.
#[test]
fn a_slide_off_a_ledge_stands_up_and_keeps_its_speed() {
    let v = 700 * PX;
    for (s, x_px) in [(1, 1230), (-1, 1380)] {
        for jump in [false, true] {
            let mut game = moving_at(ArenaId::TestArena, 400, x_px * PX, s * v);
            let mut rec = play(&mut game, 400, |_| down(towards(s)));
            while rec.last().unwrap().on_ground {
                rec.push(adv(&mut game, down(towards(s))));
            }
            let lost = rec.len() - 1;
            let p = &rec[lost];
            assert_sliding(p, &format!("{s}"));
            assert_eq!(p.coyote_left, COYOTE_STEPS);
            let input = act(towards(s), DOWN, if jump { PRESS } else { NONE }, false);
            rec.push(adv(&mut game, input));
            let p = &rec[lost + 1];
            assert_standing(p, &format!("{s} {jump}"));
            assert_eq!(p.slide_cooldown, SLIDE_COOLDOWN_STEPS - 1);
            assert_eq!(p.vel.x, s * v, "speed kept");
            if jump {
                assert_eq!(p.pose, Pose::Jump);
                assert!(left_at(&rec, lost + 1, s * v), "no slide bonus");
            } else {
                assert_eq!(p.pose, Pose::Fall);
            }
        }
    }
}

/// Upper floor, ledge at x = 300 px, under a low ceiling (72 px of clearance) that goes on
/// past the ledge, above a lower floor 30 px below. Mirrored for `s` = -1.
fn ledge_under_a_low_ceiling(s: i32, drop_px: i32) -> Vec<Rect> {
    oriented(
        &[
            px_rect(-200, 400, 300, 416),
            px_rect(150, 312, 700, 328),
            px_rect(300, 400 + drop_px, 1000, 416 + drop_px),
        ],
        s,
    )
}

// Cas limite « glissade qui quitte le sol », sans la place de se relever : la glissade finit
// au pas qui suit la perte du sol, mais la boîte reste basse tant que la boîte debout ne passe
// pas, puis se relève au premier pas où elle passe, en l'air ou à l'atterrissage, toujours
// sous le plafond bas. Vitesse gardée. Aucun chevauchement de solide. Dans les deux sens.
#[test]
fn a_slide_off_a_ledge_stands_up_only_once_there_is_room() {
    for s in [1, -1] {
        let solids = ledge_under_a_low_ceiling(s, 30);
        let mut start = among(&solids, s * 50 * PX, 400 * PX);
        start.vel.x = s * RUN_SPEED;
        let rec = play_among(start, &solids, 60, |_, _| down(towards(s)));
        let lost = (1..=60).find(|&t| !rec[t].on_ground).unwrap();
        assert_sliding(&rec[lost], &format!("{s}"));
        assert!(!room(&rec[lost], &solids));
        // The slide ends, the box stays low.
        let p = &rec[lost + 1];
        assert!(
            !p.sliding && p.low_box && p.pose == Pose::Slide,
            "{s}: {p:?}"
        );
        assert_eq!(p.view().body_size, LOW);
        assert_eq!(p.slide_cooldown, SLIDE_COOLDOWN_STEPS - 1);
        assert_eq!(p.vel.x, s * RUN_SPEED);
        // Stands up at the first step that starts with room, never before.
        let up = (lost + 1..=60).find(|&t| !rec[t].low_box).unwrap();
        assert!(room(&rec[up - 1], &solids), "{s}");
        for t in lost..up - 1 {
            assert!(!room(&rec[t], &solids), "{s} {t}");
        }
        assert_standing(&rec[up], &format!("{s}"));
        assert!(
            rec[up].pos.x.abs() < 700 * PX - HALF,
            "still under the ceiling"
        );
        assert_eq!(rec[up].vel.x, s * RUN_SPEED);
    }
}

// Choix (H) : boîte basse posée au sol sans glissade (glissade qui a quitté le sol sous un
// plafond bas, atterrissage 10 px plus bas, toujours sans place). Le stickman y court comme au
// sol, boîte basse et pose `Slide`, sans pouvoir sauter ni dasher, et se relève dès que la
// boîte debout passe. Dans les deux sens.
#[test]
fn a_low_box_on_the_ground_without_a_slide_runs_until_there_is_room() {
    for s in [1, -1] {
        let solids = ledge_under_a_low_ceiling(s, 10);
        let mut start = among(&solids, s * 50 * PX, 400 * PX);
        start.vel.x = s * RUN_SPEED;
        let rec = play_among(start, &solids, 120, |t, p| {
            if p.sliding || t == 1 {
                down(towards(s))
            } else {
                // Down let go; jump and dash pressed every step.
                act(towards(s), NO_V, PRESS, true)
            }
        });
        let landed = (2..=120)
            .find(|&t| rec[t].on_ground && rec[t].landed_at == t as u32)
            .unwrap();
        let up = (landed..=120).find(|&t| !rec[t].low_box).unwrap();
        assert!(up > landed + 5, "{s}: ran low on the ground");
        for t in landed + 1..up {
            let p = &rec[t];
            assert!(!p.sliding && p.low_box && p.on_ground, "{s} {t}: {p:?}");
            assert_eq!((p.pose, p.vel.y), (Pose::Slide, 0));
            assert_eq!(p.vel.x, s * RUN_SPEED);
            assert_eq!((p.dash_refused_at, p.dash_cooldown), (t as u32, 0));
        }
        assert!(room(&rec[up - 1], &solids) && !room(&rec[up - 2], &solids));
        // Standing at last: the dash and the jump pressed at this step go, a dash-jump.
        assert_standing(&rec[up], &format!("{s}"));
        assert_eq!(rec[up].pose, Pose::Jump);
        assert_eq!(rec[up].dash_cooldown, DASH_COOLDOWN_STEPS - 1);
        assert_eq!(rec[up].dash_refused_at, up as u32 - 1);
    }
}

/// Plays the low passage of the test arena by `advance`, from the spawn towards the right
/// (`s` = 1) or from x = 700 px towards the left (`s` = -1), Down and the direction held. At
/// the first step that starts under the slab (the standing box would overlap it), u: jump
/// pressed at u + 1, dash at u + 2, Down let go from u + 3 on. Returns the states, indexed by
/// step, up to the step after the end of the slide, the end, and u.
fn low_passage(s: i32) -> (Vec<PlayerState>, usize, usize) {
    let mut game = if s > 0 {
        Sandbox::new(1, 0, ArenaId::TestArena)
    } else {
        standing(ArenaId::TestArena, 700)
    };
    let solids = ArenaId::TestArena.data().solids;
    let mut rec = vec![game.player(0).clone()];
    let mut under_at: Option<usize> = None;
    let mut end = None;
    while end.is_none() || rec.len() <= end.unwrap() + 1 {
        let t = rec.len();
        let under = !room(&rec[t - 1], solids);
        if under && under_at.is_none() {
            under_at = Some(t);
        }
        let mut input = down(towards(s));
        match under_at.map(|u| t - u) {
            Some(1) => input.jump = PRESS,
            Some(2) => input.defense = PRESS,
            Some(n) if n >= 3 => input.direction.vertical = NO_V,
            _ => {}
        }
        if end.is_some() {
            input.defense = PRESS;
        }
        let p = adv(&mut game, input);
        for r in solids {
            assert!(!p.body_box().overlaps(r), "{s} step {t}: {p:?} in {r:?}");
        }
        if under {
            assert_sliding(&p, &format!("{s} {t}"));
            assert!(p.vel.x * s >= LOW_SLIDE_SPEED, "{s} {t}");
            assert_eq!(p.vel.y, 0);
        } else if under_at.is_some() && end.is_none() {
            end = Some(t);
        }
        rec.push(p);
        assert!(t < 200, "{s}: never left the passage");
    }
    (rec, end.unwrap(), under_at.unwrap())
}

// Cas limite « glissade là où la boîte debout ne passe pas », de bout en bout dans l'arène de
// test, sous la dalle basse, dans les deux sens : la glissade commence au pas 4 ; sous la dalle,
// le saut est refusé (et pas gardé en mémoire), le dash est refusé (`dash_refused_at`, recharge
// non consommée), Bas relâché ne finit pas la glissade, la vitesse reste d'au moins 378 px/s ;
// elle finit au premier pas qui commence avec la place de la boîte debout, et le dash suivant
// est accepté. Aucun chevauchement de solide.
#[test]
fn low_passage_under_the_slab_both_ways() {
    for s in [1, -1] {
        let (rec, end, u) = low_passage(s);
        assert_sliding(&rec[4], &format!("{s}"));
        assert!(u > 4 && end > u + 3, "{s}: {u} {end}");
        // Jump refused, not kept in memory.
        let p = &rec[u + 1];
        assert!(p.on_ground && p.buffer_left == 0 && p.pose == Pose::Slide);
        assert!(rec[u + 1..end].iter().all(|p| p.pose == Pose::Slide));
        // Dash refused, cooldown not used.
        let p = &rec[u + 2];
        assert_eq!(
            (p.dash_refused_at, p.dash_cooldown, p.dash_left),
            (u as u32 + 2, 0, 0)
        );
        assert_eq!(rec[u + 1].dash_refused_at, 0);
        // Down let go from u + 3: the slide goes on while the standing box does not fit.
        assert!(rec[u + 3..end].iter().all(|p| p.sliding && p.low_box));
        // The end: the first step that starts with room.
        assert!(room(&rec[end - 1], ArenaId::TestArena.data().solids));
        assert!(!room(&rec[end - 2], ArenaId::TestArena.data().solids));
        assert_standing(&rec[end], &format!("{s}"));
        assert_eq!(rec[end].slide_cooldown, SLIDE_COOLDOWN_STEPS - 1);
        // The next dash is accepted.
        let p = &rec[end + 1];
        assert_eq!((p.pose, p.dash_refused_at), (Pose::Dash, u as u32 + 2));
        assert_eq!(p.dash_cooldown, DASH_COOLDOWN_STEPS - 1);
        // Passed under the slab.
        let passed = if s > 0 {
            rec[end].pos.x - HALF >= LOW_SLAB.max.x
        } else {
            rec[end].pos.x + HALF <= LOW_SLAB.min.x
        };
        assert!(passed, "{s}");
    }
}

// Vérification exacte de la place, à une unité près, aux deux bords de la dalle basse : à
// x = 594 px (côté droit) et x = 406 px (côté gauche), la boîte debout touche la dalle sans la
// chevaucher : Bas relâché finit la glissade, le saut part, le dash part. Une unité plus sous
// la dalle : glissade continuée, saut refusé, dash refusé sans consommer la recharge. Dans les
// deux sens de glissade.
#[test]
fn standing_room_is_checked_to_the_unit_at_the_slab() {
    let right = LOW_SLAB.max.x + HALF;
    let left = LOW_SLAB.min.x - HALF;
    assert_eq!((right, left), (594 * PX, 406 * PX));
    for (x, inside) in [(right, right - 1), (left, left + 1)] {
        for s in [1, -1] {
            for (pos, fits_there) in [(x, true), (inside, false)] {
                for what in ["release", "jump", "dash"] {
                    let ctx = format!("{x} {s} {pos} {what}");
                    let v = s * SLIDE_MIN_SPEED;
                    let mut game = sliding_at(ArenaId::TestArena, 400, pos, v);
                    let input = match what {
                        "release" => run(towards(s)),
                        "jump" => act(towards(s), DOWN, PRESS, false),
                        _ => act(towards(s), DOWN, NONE, true),
                    };
                    let p = adv(&mut game, input);
                    if !fits_there {
                        assert_sliding(&p, &ctx);
                        assert_eq!(p.vel.y, 0, "{ctx}");
                        let refused = if what == "dash" { 400 } else { 0 };
                        assert_eq!((p.dash_refused_at, p.dash_cooldown), (refused, 0), "{ctx}");
                        continue;
                    }
                    assert_standing_box(&p, &ctx);
                    // A jump with Down held is a slide jump, shown as a slide (asked by Tom on
                    // 18 December 2026).
                    let pose = match what {
                        "release" => Pose::Run,
                        "jump" => Pose::Slide,
                        _ => Pose::Dash,
                    };
                    assert_eq!((p.pose, p.dash_refused_at), (pose, 0), "{ctx}");
                }
            }
        }
    }
}

// Vérification exacte de la place contre un plafond sur mesure : dessous à 96 px au-dessus des
// pieds, la boîte debout le touche sans le chevaucher et la glissade finit ; une unité plus bas,
// elle continue. Dans les deux sens.
#[test]
fn standing_room_is_checked_to_the_unit_under_a_ceiling() {
    let floor = px_rect(0, 400, 1000, 416);
    for (bottom, ends) in [(304 * PX, true), (304 * PX + 1, false)] {
        let ceiling = Rect {
            min: Vec2 {
                x: 300 * PX,
                y: 200 * PX,
            },
            max: Vec2 {
                x: 600 * PX,
                y: bottom,
            },
        };
        let solids = [floor, ceiling];
        for s in [1, -1] {
            let mut start = among(&solids, 450 * PX, 400 * PX);
            assert_eq!(room(&start, &solids), ends);
            (start.sliding, start.low_box, start.pose) = (true, true, Pose::Slide);
            start.vel.x = s * SLIDE_MIN_SPEED;
            let rec = play_among(start, &solids, 1, |_, _| run(towards(s)));
            assert_eq!(rec[1].sliding, !ends, "{bottom} {s}");
            assert_eq!(rec[1].low_box, !ends, "{bottom} {s}");
        }
    }
}

/// Floor, and a low ceiling (72 px of clearance) from x = 200 px to `end_px`. Optionally a
/// wall closing the tunnel at x = `wall_px`. Mirrored for `s` = -1.
fn tunnel(s: i32, end_px: i32, wall_px: Option<i32>) -> Vec<Rect> {
    let mut solids = vec![
        px_rect(-500, 400, 3000, 416),
        px_rect(200, 312, end_px, 328),
    ];
    if let Some(w) = wall_px {
        solids.push(px_rect(w, 328, w + 16, 400));
    }
    oriented(&solids, s)
}

// Cas limite « au moins 378 px/s » sous un obstacle bas : la vitesse gardée 30 images, puis
// freinée, s'arrête exactement à 378 px/s et y reste dans le tunnel ; Bas tenu, elle repart
// vers 0 dès la sortie, et la glissade finit à l'arrêt. Dans les deux sens.
#[test]
fn a_slide_under_a_low_ceiling_never_goes_below_378() {
    for s in [1, -1] {
        let solids = tunnel(s, 800, None);
        let mut start = among(&solids, s * 100 * PX, 400 * PX);
        start.vel.x = s * RUN_SPEED;
        let rec = play_among(start, &solids, 200, |_, _| down(N));
        assert_sliding(&rec[1], &format!("{s}"));
        // Kept for 30 images (steps 1 to 30), already under the ceiling at the end.
        assert_eq!(rec[30].vel.x, s * RUN_SPEED);
        assert!(!room(&rec[30], &solids));
        // Braked from step 31, stopping exactly on 378 px/s at step 35.
        assert_eq!(rec[34].vel.x, s * (RUN_SPEED - 4 * SLIDE_DECEL));
        assert_eq!(rec[35].vel.x, s * LOW_SLIDE_SPEED);
        let out = (36..=200).find(|&t| room(&rec[t], &solids)).unwrap();
        for t in 35..=out {
            assert_eq!(rec[t].vel.x, s * LOW_SLIDE_SPEED, "{s} {t}");
            assert_sliding(&rec[t], &format!("{s} {t}"));
        }
        // Out: plain braking towards 0, then the slide ends at the full stop.
        assert_eq!(rec[out + 1].vel.x, s * (LOW_SLIDE_SPEED - SLIDE_DECEL));
        let stop = (out..=200).find(|&t| rec[t].vel.x == 0).unwrap();
        assert_sliding(&rec[stop], &format!("{s}"));
        assert_standing(&rec[stop + 1], &format!("{s}"));
    }
}

// Cas limite « au moins 378 px/s », entrée lente : la glissade, déjà freinée sous 378 px/s,
// entre sous le plafond bas ; au premier pas qui commence sans la place de la boîte debout, la
// vitesse remonte d'un coup à 378 px/s (dès le début du pas). Dans les deux sens.
#[test]
fn a_slow_slide_entering_a_low_passage_goes_back_to_378() {
    for s in [1, -1] {
        let solids = tunnel(s, 800, None);
        let mut start = among(&solids, -s * 40 * PX, 400 * PX);
        start.vel.x = s * 400 * PX;
        let rec = play_among(start, &solids, 60, |_, _| down(N));
        let under = (1..=60).find(|&t| !room(&rec[t - 1], &solids)).unwrap();
        assert!(under > 31, "{s}: entered during the braking");
        assert!(rec[under - 1].vel.x * s < LOW_SLIDE_SPEED, "{s}");
        assert_eq!(rec[under].vel.x, s * LOW_SLIDE_SPEED, "{s}");
        assert!(left_at(&rec, under, s * LOW_SLIDE_SPEED), "{s}");
    }
}

// Cas limite « la direction opposée inverse le sens d'un coup, sans changer la vitesse » sous
// un obstacle bas : la vitesse change de signe dès le pas de l'appui, le décompte des 30
// images continue. Hors de l'obstacle, la direction opposée n'a aucun effet (critère 18). Dans
// les deux sens.
#[test]
fn the_opposite_direction_turns_a_cramped_slide_round_at_once() {
    for s in [1, -1] {
        let solids = tunnel(s, 800, None);
        let mut start = among(&solids, s * 100 * PX, 400 * PX);
        start.vel.x = s * RUN_SPEED;
        let mut turn = None;
        let rec = play_among(start, &solids, 25, |t, p| {
            if turn.is_none() && t > 1 && !room(p, &solids) {
                turn = Some(t + 2);
            }
            if t == 1 || turn.is_some_and(|k| t >= k) {
                down(towards(-s))
            } else {
                down(N)
            }
        });
        let k = turn.unwrap() as usize;
        // Before: outside, then under the ceiling, opposite direction held only at step 1.
        assert_eq!(rec[1].vel.x, s * RUN_SPEED);
        assert_eq!(rec[k - 1].vel.x, s * RUN_SPEED);
        assert_eq!(rec[k].vel.x, -s * RUN_SPEED, "{s}");
        assert!(left_at(&rec, k, -s * RUN_SPEED), "{s}");
        assert!(
            rec[k].pos.x * s < rec[k - 1].pos.x * s,
            "moves back at once"
        );
        assert_eq!(rec[k].slide_left + 1, rec[k - 1].slide_left);
        assert_sliding(&rec[k], &format!("{s}"));
    }
}

// Cas limite « arrêté par un mur, le stickman repart à 378 px/s dès qu'on presse la direction
// libre » (H), sous un obstacle bas fermé par un mur : contact lu (`wall_right` ou
// `wall_left`), vitesse nulle ; sans direction, ou Bas relâché, rien ne bouge et la glissade
// continue ; vers le mur, la collision l'arrête encore ; vers le côté libre, 378 px/s dès le
// pas de l'appui. Dans les deux sens.
#[test]
fn a_cramped_slide_stopped_by_a_wall_restarts_at_378() {
    for s in [1, -1] {
        let solids = tunnel(s, 800, Some(600));
        let mut start = among(&solids, s * 100 * PX, 400 * PX);
        start.vel.x = s * RUN_SPEED;
        let rec = play_among(start, &solids, 120, |_, _| down(N));
        let touch = |p: &PlayerState| if s > 0 { p.wall_right } else { p.wall_left };
        let stuck = (1..=120)
            .find(|&t| touch(&rec[t]) && rec[t].vel.x == 0)
            .unwrap();
        let wall_side = 600 * PX - HALF;
        assert_eq!(rec[stuck].pos.x, s * wall_side);
        let mut p = rec[stuck].clone();
        let obstacles = Obstacles { solids: &solids };
        let mut t = 200;
        for input in [down(N), down(N), run(N), down(towards(s)), run(towards(s))] {
            t += 1;
            move_player(&mut p, &input, t, &obstacles, SHEET_TUNING);
            assert_sliding(&p, &format!("{s} {input:?}"));
            assert_eq!((p.pos.x, p.vel.x), (s * wall_side, 0), "{s} {input:?}");
            assert!(touch(&p));
        }
        let before = p.clone();
        move_player(&mut p, &down(towards(-s)), t + 1, &obstacles, SHEET_TUNING);
        assert_sliding(&p, &format!("{s}"));
        assert_eq!(p.vel.x, -s * LOW_SLIDE_SPEED);
        let moved = integrate_axis(before.pos.x, before.rem_x, -s * LOW_SLIDE_SPEED, p.vel.x);
        assert_eq!((p.pos.x, p.rem_x), moved, "{s}");
    }
}

// Choix (H) : un dash pressé pendant la recharge, là où la boîte debout ne passe pas, est un
// dash pressé trop tôt (`dash_early_at`), pas un refus faute de place : la recharge passe
// d'abord.
#[test]
fn the_dash_cooldown_is_checked_before_the_room() {
    let mut game = sliding_at(ArenaId::TestArena, 400, 500 * PX, SLIDE_MIN_SPEED);
    game.player_mut(0).dash_cooldown = 10;
    let p = adv(&mut game, act(R, DOWN, NONE, true));
    assert_eq!((p.dash_early_at, p.dash_refused_at), (400, 0));
    assert_sliding(&p, "cooldown first");
}

// Réponse 93 de Hugo (spec 009, critère 6) : Bas et la direction tenus, un saut pressé dès chaque
// atterrissage. Le premier sort d'une vraie glissade, commencée en courant : + 15 % (621 px/s).
// Les suivants sortent de la glissade reprise à chaque atterrissage : + 8 % du bunnyhop, arrondi
// vers le bas, jusqu'au plafond de 864 px/s, atteint au 6e saut (621, 670, 724, 782, 844, 864),
// puis gardé. Avant la réponse 93, chaque saut prenait + 15 % (864 au 4e). Sur la piste, dans les
// deux sens.
#[test]
fn holding_down_while_bunnyhopping_gives_one_slide_jump_then_bunnyhops() {
    for (s, x_px) in [(1, 200), (-1, 3800)] {
        let mut game = standing(ArenaId::TestTrack, x_px);
        game.player_mut(0).vel.x = s * RUN_SPEED;
        let mut take_offs = Vec::new();
        while take_offs.len() < 7 {
            let on_ground = game.player(0).on_ground;
            let jump = if on_ground { PRESS } else { NONE };
            let p = adv(&mut game, act(towards(s), DOWN, jump, false));
            if on_ground && !p.on_ground {
                assert_eq!(p.slide_cooldown, SLIDE_COOLDOWN_STEPS - 1, "a slide jump");
                // Down held: shown as a slide (asked by Tom on 18 December 2026).
                assert_eq!((p.pose, p.pose_since), (Pose::Slide, game.step()));
                take_offs.push(p.vel.x * s);
            }
            assert!(game.step() < 400);
        }
        assert_eq!(take_offs[0], 621 * PX, "{s}: + 15 % from the real slide");
        for k in 1..take_offs.len() {
            let bunnyhop = percent(take_offs[k - 1], BUNNYHOP_PERCENT).min(BUNNYHOP_CAP);
            assert_eq!(take_offs[k], bunnyhop, "{s} jump {k}: {take_offs:?}");
        }
        let px: Vec<i32> = take_offs.iter().map(|v| v / PX).collect();
        assert_eq!(px, [621, 670, 724, 782, 844, 864, 864], "{s}");
    }
}

/// A game on the track whose stickman lands at 540 px/s towards `s`, `air` held in the air (from
/// step 400); the landing step L. `cooldown`: the slide cooldown set just before.
fn landing(s: i32, air: StepInput, cooldown: u8) -> (Sandbox, Vec<PlayerState>, usize) {
    let mut game = Sandbox::new(1, 0, ArenaId::TestTrack);
    idle_to(&mut game, 399);
    game.place(
        0,
        Vec2 {
            x: 2000 * PX,
            y: FLOOR_Y - 20 * PX,
        },
    );
    game.player_mut(0).vel.x = s * RUN_SPEED;
    game.player_mut(0).slide_cooldown = cooldown;
    let mut rec = play(&mut game, 400, |_| air);
    while !rec.last().unwrap().on_ground {
        rec.push(adv(&mut game, air));
    }
    let l = rec.len() - 1;
    assert_eq!(rec[l].landed_at, u32::try_from(l).unwrap());
    (game, rec, l)
}

// Réponse 93 (spec 009, critère 6, P de la question 4) : une glissade est vraie sauf si elle part
// d'un Bas tenu sans interruption depuis le pas de l'atterrissage (ou avant). Atterrissage au pas
// L à 540 px/s ; Bas et saut pressés ensemble au pas L + k :
// - Bas tenu en l'air et depuis : glissade reprise, pas vraie, le saut prend le + 8 % du bunnyhop
//   (583,2 px/s) ;
// - sans Bas à l'atterrissage, Bas pressé au pas L + 1 à L + 5, dans la fenêtre : glissade
//   déclenchée en courant, vraie, + 15 % sans cumul (621 px/s) ;
// - Bas tenu à l'atterrissage, relâché au pas L + 1, repris au pas L + 2 : vraie aussi.
// Des deux côtés.
#[test]
fn a_real_slide_is_not_one_held_since_the_landing() {
    for s in [1, -1] {
        let fore = towards(s);
        // (Down in the air, Down let go at L + 1, jump step after L, real, take-off)
        let cases = [
            (true, false, 1, false, 149_299),
            (true, false, 5, false, 149_299),
            (false, false, 1, true, 158_976),
            (false, false, 5, true, 158_976),
            (true, true, 2, true, 158_976),
        ];
        for (held, break_at_1, k, real, take_off) in cases {
            let ctx = format!("{s} held {held} break {break_at_1} L + {k}");
            let air = if held { down(fore) } else { run(fore) };
            let (mut game, mut rec, l) = landing(s, air, 0);
            assert_eq!(rec[l].down_since_landing, held, "{ctx}");
            for j in 1..k {
                let input = if break_at_1 && j == 1 { run(fore) } else { air };
                rec.push(adv(&mut game, input));
            }
            // Down alone at L + k on a copy: the slide starts there.
            let mut slid = game.clone();
            let q = adv(&mut slid, down(fore));
            assert!(q.sliding, "{ctx}");
            assert_eq!(q.real_slide, real, "{ctx}");
            rec.push(adv(&mut game, act(fore, DOWN, PRESS, false)));
            let t = l + k;
            assert_eq!(rec[t].pose, Pose::Slide, "{ctx}");
            assert!(!rec[t].sliding && !rec[t].real_slide);
            assert!(left_at(&rec, t, s * take_off), "{ctx}");
            assert_eq!(rec[t].slide_cooldown, SLIDE_COOLDOWN_STEPS - 1);
        }
    }
}

// Réponse 93 : la glissade reprise d'un atterrissage, Bas tenu depuis, n'est pas vraie même quand
// elle ne part qu'après la fenêtre de bunnyhop, faute de recharge (10 images de recharge à
// l'atterrissage) : son saut ne prend aucun bonus et part à la vitesse de la glissade (540 px/s).
#[test]
fn a_slide_held_since_the_landing_is_not_real_after_the_window() {
    for s in [1, -1] {
        let fore = towards(s);
        let (mut game, mut rec, l) = landing(s, down(fore), 30);
        assert!(rec[l].slide_cooldown > 0 && !rec[l].sliding);
        while !rec.last().unwrap().sliding {
            rec.push(adv(&mut game, down(fore)));
        }
        let start = rec.len() - 1;
        assert!(start > l + 5, "{s}: after the window");
        assert!(!rec[start].real_slide, "{s}");
        rec.push(adv(&mut game, act(fore, DOWN, PRESS, false)));
        assert!(left_at(&rec, start + 1, s * RUN_SPEED), "{s}: no bonus");
    }
}

// Réponse 93 : une vraie glissade, commencée en courant au pas 401, garde son + 15 % tant qu'elle
// dure (saut au pas 425, image 25 de la glissade, vitesse gardée) ; plafond de 864 px/s inchangé
// (800 px/s donne 864, pas 920).
#[test]
fn a_real_slide_keeps_its_bonus_and_the_864_cap() {
    for s in [1, -1] {
        for (speed, take_off) in [(RUN_SPEED, 621 * PX), (800 * PX, BUNNYHOP_CAP)] {
            let script = |t: u32| act(towards(s), DOWN, if t == 425 { PRESS } else { NONE }, false);
            let mut game = moving_at(ArenaId::TestTrack, 400, 2000 * PX, s * speed);
            let rec = play(&mut game, 425, script);
            assert!(rec[424].sliding && rec[424].real_slide, "{s}");
            assert!(left_at(&rec, 425, s * take_off), "{s} {speed}");

            // Rollback: saved during the real slide (after step 410), another branch (Down let
            // go, a jump, a dash), then restored with `clone_from`: the jump at step 425 leaves
            // at the same speed, and the state is the same.
            let mut game = moving_at(ArenaId::TestTrack, 400, 2000 * PX, s * speed);
            play(&mut game, 410, script);
            assert!(game.player(0).real_slide);
            let saved = game.clone();
            play(&mut game, 430, |t| {
                act(
                    towards(-s),
                    NO_V,
                    if t == 412 { PRESS } else { NONE },
                    t == 420,
                )
            });
            game.clone_from(&saved);
            let again = play(&mut game, 425, script);
            assert!(
                left_at(&again, 425, s * take_off),
                "{s} {speed}: after the rollback"
            );
            assert_eq!(again[425], rec[425], "{s} {speed}");
        }
    }
}
