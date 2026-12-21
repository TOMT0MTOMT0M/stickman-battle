//! Pose `Slide` gardée en l'air après un saut de glissade, Bas tenu (spec 001, critère 35 bis,
//! demandé par Tom le 18 décembre 2026 après essai). Seule la pose change : boîte, vitesses et
//! positions restent celles d'avant la règle, au pas près.
//!
//! Monde sur mesure : sol à y = 1 000 px, stickman au sol en x = 0 à 540 px/s. Glissade au pas 1
//! (Bas tenu), saut de glissade au pas 2.
#![allow(
    clippy::needless_range_loop,
    reason = "states are indexed by step number, as in the convention of the spec"
)]

use alloc::format;
use alloc::vec;

use super::task7a::{act, among, oriented, play_among, px_rect};
use super::*;
use crate::checksum::Checksum;
use crate::player::{BODY_HEIGHT, BODY_WIDTH, SLIDE_HEIGHT};
use crate::rng::Rng;

const NO_V: Vertical = Vertical::None;
const DOWN: Vertical = Vertical::Down;
const FLOOR_PX: i32 = 1000;
const TALL: Vec2 = Vec2 {
    x: BODY_WIDTH,
    y: BODY_HEIGHT,
};
const LOW: Vec2 = Vec2 {
    x: BODY_WIDTH,
    y: SLIDE_HEIGHT,
};
/// Step of the slide jump in the custom world.
const JUMP_STEP: usize = 2;

fn floor() -> Rect {
    px_rect(-8000, FLOOR_PX, 8000, FLOOR_PX + 16)
}

/// Floor plus `extra`, given for `s` = 1 and mirrored for `s` = -1.
fn world(extra: &[Rect], s: i32) -> Vec<Rect> {
    let mut solids = oriented(extra, s);
    solids.push(floor());
    solids
}

/// On the floor at x = 0, moving towards `s` at 540 px/s.
fn start(solids: &[Rect], s: i32) -> PlayerState {
    let mut p = among(solids, 0, FLOOR_PX * PX);
    assert!(p.on_ground);
    p.vel.x = s * RUN_SPEED;
    p
}

/// Down held towards `s`, jump `jump`.
fn down_fore(s: i32, jump: Button) -> StepInput {
    act(towards(s), DOWN, jump, false)
}

/// Slide at step 1, slide jump at step 2, then `rest(step, state before the step)`.
fn slide_jump_then(
    solids: &[Rect],
    s: i32,
    last: u32,
    mut rest: impl FnMut(u32, &PlayerState) -> StepInput,
) -> Vec<PlayerState> {
    let rec = play_among(start(solids, s), solids, last, |t, p| match t {
        1 => down_fore(s, NONE),
        2 => down_fore(s, PRESS),
        _ => rest(t, p),
    });
    assert!(rec[1].sliding && rec[1].low_box && rec[1].pose == Pose::Slide);
    let p = &rec[JUMP_STEP];
    assert!(
        !p.sliding && !p.low_box && !p.on_ground,
        "slide jump: {p:?}"
    );
    assert_eq!(p.vel.x, s * 621 * PX, "slide jump, + 15 %");
    rec
}

/// First step after `from` whose state is on the ground.
fn landing_after(rec: &[PlayerState], from: usize) -> usize {
    (from..rec.len())
        .find(|&t| rec[t].on_ground)
        .expect("lands")
}

/// Shown in the air as a slide, with the standing box and nothing of a slide in the movement.
fn assert_air_slide(p: &PlayerState, ctx: &str) {
    assert_eq!(p.pose, Pose::Slide, "{ctx}: {p:?}");
    assert!(!p.on_ground && !p.sliding && !p.low_box, "{ctx}: {p:?}");
    assert_eq!(p.view().body_size, TALL, "{ctx}");
}

// Règle demandée par Tom : après un saut de glissade, Bas tenu sans interruption, la pose reste
// `Slide` pendant tout le vol, montée et descente, avec la boîte debout (28 × 96). `pose_since`
// garde le pas du saut (un saut relance toujours l'âge de la pose). À l'atterrissage, Bas
// toujours tenu et la glissade possible au pas suivant : `Slide` au pas de l'atterrissage,
// puis la glissade au sol reprend au pas suivant, sans aucune image de `Land` ni de `Run`, et
// `pose_since` ne bouge pas. À droite et à gauche.
#[test]
fn slide_pose_stays_in_the_air_while_down_is_held() {
    for s in [1, -1] {
        let solids = world(&[], s);
        let rec = slide_jump_then(&solids, s, 150, |_, _| down_fore(s, NONE));
        let landing = landing_after(&rec, JUMP_STEP);
        assert_eq!(
            (rec[JUMP_STEP].pose, rec[JUMP_STEP].pose_since),
            (Pose::Slide, 2)
        );
        assert!(rec[JUMP_STEP..landing].iter().any(|p| p.vel.y > 0));
        for t in JUMP_STEP..landing {
            assert_air_slide(&rec[t], &format!("{s} step {t}"));
            assert_eq!(rec[t].pose_since, 2, "{s} step {t}");
        }
        let p = &rec[landing];
        assert_eq!((p.pose, p.pose_since), (Pose::Slide, 2), "{s} landing");
        assert_eq!(p.landed_at, u32::try_from(landing).unwrap());
        assert_eq!(p.view().body_size, TALL, "the box is still standing");
        let p = &rec[landing + 1];
        assert!(p.sliding && p.low_box, "{s}: the ground slide starts again");
        assert_eq!((p.pose, p.pose_since), (Pose::Slide, 2), "{s}");
        assert_eq!(p.view().body_size, LOW);
        assert!(rec[1..=landing + 10].iter().all(|p| p.pose == Pose::Slide));
    }
}

// Bas relâché en l'air, en montée ou en descente : la pose redevient la pose normale à ce pas
// (`Jump` en montée, `Fall` en descente), et ne revient jamais à `Slide` en l'air, même Bas
// tenu de nouveau. En montée, `Jump` garde l'âge du saut (`pose_since` = pas du saut) : son
// étirement n'est pas redessiné au milieu du vol. En descente, `Fall` commence au relâchement. À l'atterrissage : `Run` (direction tenue). La glissade au sol suivante
// montre de nouveau `Slide`. À droite et à gauche.
#[test]
fn letting_go_of_down_in_the_air_ends_the_slide_pose_for_good() {
    for s in [1, -1] {
        for release in [6, 30] {
            let solids = world(&[], s);
            let rec = slide_jump_then(&solids, s, 150, |t, _| {
                if t == release {
                    act(towards(s), NO_V, NONE, false)
                } else {
                    down_fore(s, NONE)
                }
            });
            let release = usize::try_from(release).unwrap();
            let ctx = format!("{s} {release}");
            let landing = landing_after(&rec, JUMP_STEP);
            for t in JUMP_STEP..release {
                assert_air_slide(&rec[t], &ctx);
            }
            let p = &rec[release];
            let normal = if p.vel.y < 0 { Pose::Jump } else { Pose::Fall };
            assert_eq!(normal, if release == 6 { Pose::Jump } else { Pose::Fall });
            let since = if normal == Pose::Jump {
                2
            } else {
                u32::try_from(release).unwrap()
            };
            assert_eq!((p.pose, p.pose_since), (normal, since), "{ctx}");
            for t in release..landing {
                let expected = if rec[t].vel.y < 0 {
                    Pose::Jump
                } else {
                    Pose::Fall
                };
                assert_eq!(rec[t].pose, expected, "{ctx} step {t}");
            }
            assert_eq!(rec[landing].pose, Pose::Run, "{ctx}");
            assert!(rec[landing + 1].sliding);
            assert_eq!(rec[landing + 1].pose, Pose::Slide, "{ctx}");
        }
    }
}

// Les autres poses gardent la priorité et mettent fin à la pose de glissade en l'air : double
// saut, dash, glissade murale, saut mural, accroche au plafond. Après elles, Bas toujours tenu,
// plus jamais `Slide` en l'air.
#[test]
fn other_air_poses_take_priority_and_end_it() {
    for s in [1, -1] {
        // Double jump at step 10, rising: DoubleJump until the apex, then Fall.
        let solids = world(&[], s);
        let rec = slide_jump_then(&solids, s, 150, |t, _| {
            down_fore(s, if t == 10 { PRESS } else { NONE })
        });
        let landing = landing_after(&rec, JUMP_STEP);
        assert_air_slide(&rec[9], "before the double jump");
        assert_eq!((rec[10].pose, rec[10].pose_since), (Pose::DoubleJump, 10));
        for t in 10..landing {
            let expected = if rec[t].vel.y < 0 {
                Pose::DoubleJump
            } else {
                Pose::Fall
            };
            assert_eq!(rec[t].pose, expected, "{s} double jump, step {t}");
        }

        // Dash near the apex (step 20), Down and the direction held: towards the bottom corner,
        // 9 steps of Dash (20 to 28), then Fall in the air.
        let rec = slide_jump_then(&solids, s, 150, |t, _| act(towards(s), DOWN, NONE, t == 20));
        assert_air_slide(&rec[19], "before the dash");
        for t in 20..=28 {
            assert_eq!(rec[t].pose, Pose::Dash, "{s} dash, step {t}");
        }
        assert!(!rec[29].on_ground);
        let landing = landing_after(&rec, 29);
        for t in 29..landing {
            assert_eq!(rec[t].pose, Pose::Fall, "{s} after the dash, step {t}");
        }

        // A wall 120 px ahead, as high as the jump: Slide while rising against it (the normal
        // pose is Jump there), WallSlide once it slides down, then Fall away from it.
        let wall = px_rect(134, 0, 150, FLOOR_PX);
        let solids = world(&[wall], s);
        let rec = slide_jump_then(&solids, s, 150, |t, _| {
            if t < 40 {
                down_fore(s, NONE)
            } else {
                act(Horizontal::None, DOWN, NONE, false)
            }
        });
        let touched = (JUMP_STEP..rec.len())
            .find(|&t| rec[t].wall_left || rec[t].wall_right)
            .expect("reaches the wall");
        assert!(rec[touched].vel.y < 0, "reaches the wall while rising");
        assert_air_slide(&rec[touched], "rising against the wall");
        let slid = (touched..rec.len())
            .find(|&t| rec[t].pose != Pose::Slide)
            .unwrap();
        assert_eq!(rec[slid].pose, Pose::WallSlide, "{s}");
        assert!(slid < 40);
        let landing = landing_after(&rec, slid);
        for t in slid..landing {
            assert_ne!(
                rec[t].pose,
                Pose::Slide,
                "{s} after the wall slide, step {t}"
            );
        }
        assert!(rec[40..landing].iter().all(|p| p.pose == Pose::Fall));

        // Wall jump off the same wall, pressed while rising against it.
        let rec = slide_jump_then(&solids, s, 150, |_, p| {
            let touching = p.wall_left || p.wall_right;
            down_fore(
                s,
                if touching && p.pose == Pose::Slide {
                    PRESS
                } else {
                    NONE
                },
            )
        });
        let jumped = (JUMP_STEP + 1..rec.len())
            .find(|&t| rec[t].pose == Pose::WallJump)
            .expect("wall jump");
        assert_air_slide(&rec[jumped - 1], "before the wall jump");
        let landing = landing_after(&rec, jumped);
        for t in jumped..landing {
            assert_ne!(
                rec[t].pose,
                Pose::Slide,
                "{s} after the wall jump, step {t}"
            );
        }

        // Ceiling 150 px above the floor, jump held: Ceiling, then Fall once let go.
        let ceiling = px_rect(-4000, FLOOR_PX - 166, 4000, FLOOR_PX - 150);
        let solids = world(&[ceiling], s);
        let rec = slide_jump_then(&solids, s, 150, |t, _| {
            down_fore(s, if t < 25 { HOLD } else { NONE })
        });
        let hung = (JUMP_STEP..rec.len())
            .find(|&t| rec[t].hanging)
            .expect("hangs");
        assert_air_slide(&rec[hung - 1], "before the hang");
        assert_eq!(rec[hung].pose, Pose::Ceiling);
        let landing = landing_after(&rec, hung);
        assert!(rec[hung..landing].iter().any(|p| p.pose == Pose::Fall));
        for t in hung..landing {
            assert_ne!(rec[t].pose, Pose::Slide, "{s} after the hang, step {t}");
        }
    }
}

// Atterrissage, Bas tenu, quand la glissade au sol ne peut pas reprendre au pas suivant : la
// pose normale (`Land`, `Run`) dès le pas de l'atterrissage, jamais une image isolée de
// `Slide`. Sans direction, la vitesse tombe sous 378 px/s en l'air : `Land`. Avec la recharge
// de la glissade pas finie : `Run`.
#[test]
fn landing_without_a_slide_to_come_shows_the_normal_pose() {
    for s in [1, -1] {
        let solids = world(&[], s);
        let rec = slide_jump_then(&solids, s, 150, |_, _| {
            act(Horizontal::None, DOWN, NONE, false)
        });
        let landing = landing_after(&rec, JUMP_STEP);
        assert_air_slide(&rec[landing - 1], "in the air");
        assert!(rec[landing].vel.x.abs() < SLIDE_MIN_SPEED);
        assert_eq!(rec[landing].pose, Pose::Land, "{s}");
        assert!(!rec[landing + 1].sliding);
        assert_ne!(rec[landing + 1].pose, Pose::Slide);

        // Same flight, slide cooldown pushed back just before the landing: still 2 at the end
        // of the landing step, so no slide at the next step.
        let mut p = start(&solids, s);
        let obstacles = Obstacles { solids: &solids };
        let mut t = 0;
        let mut landed = None;
        while landed.is_none() {
            t += 1;
            let input = match t {
                1 => down_fore(s, NONE),
                2 => down_fore(s, PRESS),
                _ => down_fore(s, NONE),
            };
            if t > 2 {
                assert_air_slide(&p, "in the air");
                p.slide_cooldown = 3;
            }
            crate::sandbox::move_player(&mut p, &input, t, &obstacles, SHEET_TUNING);
            if t > 2 && p.on_ground {
                landed = Some(p.clone());
            }
        }
        let p = landed.unwrap();
        assert_eq!((p.pose, p.slide_cooldown), (Pose::Run, 2), "{s}");
    }
}

// Un dash pendant une glissade au sol la finit (critère 19) : un saut pressé pendant ce dash,
// au même pas ou au pas suivant, est un dash-saut et non un saut de glissade. Pose `Jump`, même
// Bas tenu, et jamais `Slide` en l'air ensuite. À droite et à gauche.
#[test]
fn a_dash_jump_from_a_ground_slide_shows_jump() {
    for s in [1, -1] {
        for jump_step in [2, 3] {
            let ctx = format!("{s} {jump_step}");
            let solids = world(&[], s);
            let rec = play_among(start(&solids, s), &solids, 150, |t, _| {
                let jump = if t == jump_step { PRESS } else { NONE };
                act(towards(s), DOWN, jump, t == 2)
            });
            assert!(rec[1].sliding && rec[1].pose == Pose::Slide, "{ctx}");
            if jump_step == 3 {
                let d = &rec[2];
                assert!(
                    !d.sliding && d.dash_left > 0 && d.pose == Pose::Dash,
                    "{ctx}: {d:?}"
                );
            }
            let j = usize::try_from(jump_step).unwrap();
            let p = &rec[j];
            assert_eq!(
                (p.pose, p.pose_since),
                (Pose::Jump, jump_step),
                "{ctx}: {p:?}"
            );
            assert!(
                p.vel.x.abs() > RUN_SPEED && p.vel.y < 0,
                "a dash-jump: {p:?}"
            );
            assert_eq!(p.dash_left, 0, "{ctx}");
            let landing = landing_after(&rec, j + 1);
            for t in j..landing {
                assert_ne!(rec[t].pose, Pose::Slide, "{ctx} step {t}");
                assert!(!rec[t].on_ground, "{ctx} step {t}");
            }
        }
    }
}

// Réapparition (sortie par le bas, dans le vide de l'arène) pendant la pose de glissade gardée :
// l'état repart de zéro, pose `Idle`, et Bas toujours tenu, aucun `Slide` en l'air ensuite, même
// après un saut. Saut de glissade au bord du vide, Bas seul : la vitesse retombe en l'air et le
// stickman tombe dans le vide.
#[test]
fn a_respawn_ends_the_slide_pose_kept_in_the_air() {
    let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
    game.place(
        0,
        Vec2 {
            x: (VOID_PX.0 - 5) * PX,
            y: FLOOR_Y,
        },
    );
    game.player_mut(0).vel.x = RUN_SPEED;
    assert!(game.player(0).on_ground);
    let down_only = |jump| act(N, DOWN, jump, false);
    let p = adv(&mut game, act(R, DOWN, NONE, false));
    assert!(p.sliding, "{p:?}");
    let p = adv(&mut game, down_only(PRESS));
    assert_eq!(p.pose, Pose::Slide, "slide jump: {p:?}");
    let mut kept = 0;
    let respawn = loop {
        let p = adv(&mut game, down_only(NONE));
        if p == game.spawned_state(game.step()) {
            break game.step();
        }
        assert_air_slide(&p, "over the void");
        kept += 1;
        assert!(game.step() < 300);
    };
    assert!(kept > 20, "{kept} steps kept over the void");
    assert_eq!(game.player(0).pose, Pose::Idle);
    // Down held from the start point, then a jump with Down held: never Slide in the air.
    let mut rec = Vec::new();
    for t in respawn + 1..respawn + 80 {
        let jump = if t == respawn + 10 { PRESS } else { NONE };
        rec.push(adv(&mut game, down_only(jump)));
    }
    assert!(rec.iter().any(|p| !p.on_ground));
    for p in &rec {
        assert_ne!(p.pose, Pose::Slide, "{p:?}");
    }
}

/// Chain of slide jumps on the track, Down and the direction held from the start: the first
/// at step 2, each next one at the step after the landing. Records every step until 10 steps
/// after the landing of the last jump, and returns the take-off steps.
fn slide_jump_chain(game: &mut Sandbox, s: i32, jumps: usize) -> (Vec<PlayerState>, Vec<u32>) {
    let mut rec = vec![game.player(0).clone()];
    let mut take_offs = Vec::new();
    let mut end = u32::MAX;
    while game.step() < end {
        let next = game.step() + 1;
        let before = game.player(0);
        let landed_just_before = next > 2 && before.on_ground && before.landed_at == next - 1;
        let jump = take_offs.len() < jumps && (next == 2 || landed_just_before);
        if jump {
            take_offs.push(next);
        }
        let p = adv(game, down_fore(s, if jump { PRESS } else { NONE }));
        if take_offs.len() == jumps && p.landed_at == next && end == u32::MAX {
            end = next + 10;
        }
        rec.push(p);
    }
    (rec, take_offs)
}

/// The track, x = 300 px (or its mirror), running towards `s` at 540 px/s.
fn track_start(s: i32) -> Sandbox {
    let mut game = Sandbox::new(1, 0, ArenaId::TestTrack);
    let x = if s > 0 { 300 } else { 3700 };
    game.place(
        0,
        Vec2 {
            x: x * PX,
            y: FLOOR_Y,
        },
    );
    game.player_mut(0).vel.x = s * RUN_SPEED;
    game
}

// Chaîne de 4 sauts de glissade sur la piste, Bas et la direction tenus du début à la fin :
// `Slide` à chaque pas, des glissades au sol, des sauts, des vols et des atterrissages. Vitesses
// de départ 621 (+ 15 %, vraie glissade), puis 670, 724 et 782 px/s (+ 8 % du bunnyhop : réponse
// 93 de Hugo, spec 009 tâche 3).
#[test]
fn a_chain_of_four_slide_jumps_stays_in_slide_from_start_to_end() {
    for s in [1, -1] {
        let mut game = track_start(s);
        let (rec, take_offs) = slide_jump_chain(&mut game, s, 4);
        assert_eq!(take_offs.len(), 4);
        let speeds: Vec<i32> = take_offs
            .iter()
            .map(|&t| rec[usize::try_from(t).unwrap()].vel.x.abs() / PX)
            .collect();
        assert_eq!(speeds, [621, 670, 724, 782], "{s}");
        for (t, p) in rec.iter().enumerate().skip(1) {
            assert_eq!(p.pose, Pose::Slide, "{s} step {t}: {p:?}");
        }
        let airborne = rec.iter().filter(|p| !p.on_ground).count();
        assert!(airborne > 120, "{s}: {airborne} steps in the air");
        assert!(rec.iter().any(|p| p.sliding && p.on_ground));
        // The box follows the movement, not the pose: standing in the air.
        for p in rec.iter().filter(|p| !p.on_ground) {
            assert!(!p.low_box && !p.sliding);
            assert_eq!(p.view().body_size, TALL);
        }
    }
}

// Déterminisme : même partie et mêmes entrées, deux exécutions, même somme à chaque pas.
#[test]
fn slide_jump_chain_is_deterministic() {
    let run = || {
        let mut game = track_start(1);
        let (rec, _) = slide_jump_chain(&mut game, 1, 4);
        (rec, game.checksum())
    };
    let (a, sum_a) = run();
    let (b, sum_b) = run();
    assert_eq!(a, b);
    assert_eq!(sum_a, sum_b);
    let mut other = track_start(-1);
    slide_jump_chain(&mut other, -1, 4);
    assert_ne!(other.checksum(), sum_a);
}

// ---------------------------------------------------------------- mouvement inchangé

/// Inputs drawn from `seed`, held a few steps, Down held more often than not, so that slides,
/// slide jumps, double jumps, dashes, walls and ceilings mix.
fn drawn_inputs(seed: u64, steps: usize) -> Vec<StepInput> {
    let mut rng = Rng::from_seed(seed);
    let mut out = Vec::new();
    while out.len() < steps {
        let hold = 3 + rng.below(25);
        let horizontal = [N, L, R, R][rng.below(4) as usize];
        let vertical = [Vertical::Up, DOWN, DOWN, DOWN, NO_V][rng.below(5) as usize];
        let jump = rng.below(3) != 0;
        let dash = rng.below(6) == 0;
        for i in 0..hold {
            let first = i == 0;
            out.push(StepInput {
                direction: Direction {
                    horizontal,
                    vertical,
                },
                jump: Button {
                    pressed: jump && first,
                    held: jump,
                },
                defense: Button {
                    pressed: dash && first,
                    held: dash,
                },
                ..StepInput::default()
            });
        }
    }
    out.truncate(steps);
    out
}

/// Every field but the pose and its start step.
fn write_movement(p: &PlayerState, sum: &mut Checksum) {
    let mut q = p.clone();
    q.pose = Pose::Idle;
    q.pose_since = 0;
    q.write_to(sum);
}

/// Movement of the scripted chains and of drawn games, step by step, folded into one sum. With
/// `pose_blind`, the pose is wiped after every step: whatever the pose was, the rest must not
/// change. Also returns the steps in the air with the slide pose kept (standing box), in the
/// scripted chains and in the drawn games (always 0 with `pose_blind`).
fn movement_print(pose_blind: bool) -> (u64, Vec<PlayerState>, [u32; 2]) {
    let mut sum = Checksum::new();
    let mut all = Vec::new();
    let mut kept = [0; 2];
    let kept_in_the_air =
        |p: &PlayerState| u32::from(p.pose == Pose::Slide && !p.low_box && !p.on_ground);
    let mut keep = |p: &PlayerState, sum: &mut Checksum| {
        write_movement(p, sum);
        let mut q = p.clone();
        q.pose = Pose::Idle;
        q.pose_since = 0;
        all.push(q);
    };
    for s in [1, -1] {
        let mut game = track_start(s);
        // The chain, then Down let go in the air, then held again.
        let mut taken = 0;
        for t in 1..=400u32 {
            let p = game.player(0);
            let press = (t == 2 || (p.on_ground && t > 10)) && taken < 6;
            taken += usize::from(press);
            let vertical = if (150..170).contains(&t) { NO_V } else { DOWN };
            game.advance(&[act(
                towards(s),
                vertical,
                if press { PRESS } else { NONE },
                false,
            )]);
            kept[0] += kept_in_the_air(game.player(0));
            if pose_blind {
                game.player_mut(0).pose = Pose::Idle;
                game.player_mut(0).pose_since = 0;
            }
            keep(game.player(0), &mut sum);
        }
    }
    for (arena, seed) in [
        (ArenaId::TestArena, 31),
        (ArenaId::TestArena, 32),
        (ArenaId::TestArena, 33),
        (ArenaId::TestTrack, 34),
    ] {
        let mut game = Sandbox::new(1, 7, arena);
        for input in drawn_inputs(seed, 4000) {
            game.advance(&[input]);
            kept[1] += kept_in_the_air(game.player(0));
            if pose_blind {
                game.player_mut(0).pose = Pose::Idle;
                game.player_mut(0).pose_since = 0;
            }
            keep(game.player(0), &mut sum);
        }
    }
    (sum.finish(), all, kept)
}

/// Value of `movement_print(false)` computed on `main` at 8d7cba4, before the slide pose in
/// the air: the movement did not change by a single unit. Computed again for spec 009, task 3,
/// whose answers 93 (slide jump) and 94 (hang) change the movement on purpose: the slide pose
/// still never changes it (the blind run below).
const MOVEMENT_PRINT_BEFORE: u64 = 0xfbd7_f3f1_629a_0917;

// Mouvement strictement inchangé : positions, restes, vitesses, boîte, contacts, compteurs et
// fenêtres, pas à pas, identiques à ceux calculés sur `main` avant la règle (somme figée), et
// identiques quand la pose est effacée après chaque pas (la pose ne revient jamais dans le
// mouvement).
#[test]
fn movement_is_unchanged_by_the_slide_pose() {
    let (print, states, kept) = movement_print(false);
    let (blind_print, blind_states, _) = movement_print(true);
    assert_eq!(states.len(), blind_states.len());
    for (k, (a, b)) in states.iter().zip(&blind_states).enumerate() {
        assert_eq!(a, b, "state {k}");
    }
    assert_eq!(print, blind_print);
    // The scripted chains and the drawn games do go through slide jumps held in the air.
    assert!(states.len() > 16_000);
    std::println!("steps with the slide pose kept in the air: {kept:?}");
    assert!(kept[0] > 100 && kept[1] > 0, "{kept:?}");
    assert_eq!(
        print, MOVEMENT_PRINT_BEFORE,
        "movement print {print:#018x} differs from main"
    );
}
