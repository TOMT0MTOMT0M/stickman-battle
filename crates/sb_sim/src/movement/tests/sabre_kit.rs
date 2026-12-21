//! Tests de la tâche 1a de la spec 003 : réglage du kit par jeu (critère 1) et kit dans
//! l'arène du Sabre (critère 3). Numéros de pas de la convention : dash déclenché au pas 300
//! avec une recharge de R pas, refusé au pas 300 + R - 1, accepté au pas 300 + R. Saut mural au
//! pas W : images 1 à 8 aux pas W à W + 7 ; accroche détectée à la fin du pas H - 1, image 1 au
//! pas H.
#![allow(
    clippy::needless_range_loop,
    reason = "states are indexed by step number, as in the convention of the spec"
)]

use super::*;
use crate::arena::SABRE_FLOOR_TOP_PX;
use crate::checksum::Checksum;
use crate::collision::detect_surfaces;
use crate::player::{BODY_HEIGHT, DASH_COOLDOWN_STEPS};
use crate::rng::Rng;
use crate::sandbox::move_player;

const SABRE: ArenaId = ArenaId::Sabre;
/// Dash cooldown of the sabre duel, 1 s (ADR 0009 point 3).
const SABRE_TUNING: KitTuning = KitTuning {
    dash_cooldown: 60,
    ..SHEET_TUNING
};
/// The sheet values written out field by field, so that a change of `SHEET_TUNING` shows.
const SHEET_VALUES: KitTuning = KitTuning {
    dash_cooldown: 90,
    run_speed_percent: 100,
    air_excess_kept: true,
    ground_slide: true,
    bunnyhop: true,
    ceiling_hang: true,
    air_control: true,
};
/// Feet of a standing player whose head touches the underside of the ceiling of the sabre
/// arena (y = 16 px).
const CEILING_FEET: i32 = 16 * PX + BODY_HEIGHT;

fn sabre_solids() -> Obstacles<'static> {
    Obstacles {
        solids: SABRE.data().solids,
    }
}

/// Player standing still on the floor of the sabre arena at its spawn, contacts detected.
fn sabre_start() -> PlayerState {
    let mut p = PlayerState::spawned(SABRE.data().spawn, 0);
    detect_surfaces(&mut p, &sabre_solids());
    assert!(p.on_ground);
    p
}

/// Plays `script(step)` with `tuning` from `first` to `last` included, through the step of a
/// player without the bounds (the sabre arena is closed). `rec[t]` is the state at the end of
/// step `t`, `rec[first - 1]` the state before.
fn run_kit(
    start: PlayerState,
    tuning: KitTuning,
    first: u32,
    last: u32,
    script: impl Fn(u32) -> StepInput,
) -> Vec<PlayerState> {
    let obstacles = sabre_solids();
    let mut rec = Vec::new();
    rec.resize(usize::try_from(first).unwrap(), start);
    for t in first..=last {
        let mut p = rec.last().unwrap().clone();
        move_player(&mut p, &script(t), t, &obstacles, tuning);
        rec.push(p);
    }
    rec
}

fn dash_towards(h: Horizontal) -> StepInput {
    StepInput {
        defense: PRESS,
        ..inp(h, NONE)
    }
}

// Critère 1 : aucune constante du kit ne change, et le bac à sable passe la valeur des fiches.
#[test]
fn the_sheet_tuning_keeps_the_values_of_the_sheets() {
    assert_eq!(DASH_COOLDOWN_STEPS, 90);
    assert_eq!(SHEET_TUNING, SHEET_VALUES);
}

// Critère 1 : la recharge vient du réglage. Dash au pas 300 ; avec 60, appui refusé au pas
// 359 (`dash_early_at`, sans dash), accepté au pas 360 ; avec 90, le comportement des fiches :
// refusé au pas 389, accepté au pas 390. Dash vers la droite puis la gauche, et l'inverse.
#[test]
fn kit_tuning_sets_the_dash_cooldown() {
    for (tuning, refused, accepted) in [(SABRE_TUNING, 359, 360), (SHEET_TUNING, 389, 390)] {
        let r = tuning.dash_cooldown;
        let (ri, ai) = (
            usize::try_from(refused).unwrap(),
            usize::try_from(accepted).unwrap(),
        );
        for (first, second) in [(R, L), (L, R)] {
            let rec = run_kit(sabre_start(), tuning, 300, accepted, |t| match t {
                300 => dash_towards(first),
                t if t == refused => dash_towards(second),
                t if t == accepted => dash_towards(second),
                _ => idle(),
            });
            let what = (r, first);
            assert_eq!(rec[300].pose, Pose::Dash, "{what:?}");
            assert_eq!(rec[300].dash_cooldown, r - 1, "{what:?}");
            // The cooldown runs out at the end of step 300 + R - 1.
            assert_eq!(rec[ri - 1].dash_cooldown, 1, "{what:?}");
            let p = &rec[ri];
            assert_eq!(p.dash_early_at, refused, "{what:?}");
            assert_ne!(p.pose, Pose::Dash, "{what:?}");
            assert_eq!((p.dash_left, p.dash_cooldown), (0, 0), "{what:?}");
            // The held direction only makes it run.
            assert_eq!(p.pose, Pose::Run, "{what:?}");
            let p = &rec[ai];
            assert_eq!((p.pose, p.pose_since), (Pose::Dash, accepted), "{what:?}");
            assert_eq!(p.dash_dir.horizontal, second, "{what:?}");
            assert_eq!(p.dash_left, DASH_STEPS - 1, "{what:?}");
            assert_eq!(p.dash_cooldown, r - 1, "{what:?}");
            assert_eq!(p.dash_early_at, refused, "{what:?}");
        }
    }
}

fn player_sum(p: &PlayerState) -> u64 {
    let mut sum = Checksum::new();
    p.write_to(&mut sum);
    sum.finish()
}

/// `steps` steps of drawn inputs from `seed` in the sabre arena with `tuning`, from the spawn;
/// the state at the end of each step.
fn drawn_kit_run(seed: u64, tuning: KitTuning, steps: u32) -> Vec<PlayerState> {
    let mut rng = Rng::from_seed(seed);
    let mut inputs = Vec::new();
    let mut last = StepInput::default();
    for _ in 0..steps {
        last = draw_input(&mut rng, last);
        inputs.push(last);
    }
    run_kit(sabre_start(), tuning, 1, steps, |t| {
        inputs[usize::try_from(t - 1).unwrap()]
    })
}

// Critère 1 : avec la valeur des fiches, le bac à sable (dans l'arène du Sabre, qu'il accepte)
// et le kit réglé à 90 donnent le même état à chaque pas, sur des entrées tirées. Les sommes
// figées du bac à sable (`FROZEN_LONG_RUN`, replays de référence et figés) le prouvent aussi.
#[test]
fn the_sandbox_plays_the_sheet_tuning() {
    let steps = 3600;
    let rec = drawn_kit_run(11, SHEET_VALUES, steps);
    let mut rng = Rng::from_seed(11);
    let mut game = Sandbox::new(1, 0, SABRE);
    let mut last = StepInput::default();
    let mut dashes = 0;
    for t in 1..=steps {
        last = draw_input(&mut rng, last);
        let p = adv(&mut game, last);
        assert_eq!(p, rec[usize::try_from(t).unwrap()], "step {t}");
        dashes += u32::from(p.pose == Pose::Dash && p.pose_since == t);
    }
    assert!(dashes >= 10, "only {dashes} dashes");
    // With 60, the same inputs give another run: the tuning is read.
    assert_ne!(drawn_kit_run(11, SABRE_TUNING, steps), rec);
}

// Déterminisme : même graine et mêmes entrées, deux exécutions avec la recharge du Sabre,
// même somme de l'état du joueur à chaque pas.
#[test]
fn kit_tuning_runs_are_deterministic() {
    for seed in [3, 4] {
        let first: Vec<u64> = drawn_kit_run(seed, SABRE_TUNING, 3600)
            .iter()
            .map(player_sum)
            .collect();
        let second: Vec<u64> = drawn_kit_run(seed, SABRE_TUNING, 3600)
            .iter()
            .map(player_sum)
            .collect();
        assert_eq!(first, second, "seed {seed}");
    }
}

/// A ground jump pressed at the next step, then a press at the first step that begins without
/// rising (the apex): returns the step of that second press, not played yet.
fn jump_then_press_at_apex(game: &mut Sandbox, h: Horizontal) -> u32 {
    let jumped = adv(game, inp(h, PRESS));
    assert_eq!(jumped.pose, Pose::Jump);
    while game.player(0).vel.y < 0 {
        adv(game, inp(h, HOLD));
    }
    game.step() + 1
}

/// One player in the sabre arena, walked from the spawn towards `h` until it stands against
/// the wall on that side.
fn standing_at_the_wall(h: Horizontal) -> Sandbox {
    let mut game = Sandbox::new(1, 0, SABRE);
    while !(game.player(0).wall_left || game.player(0).wall_right) {
        adv(&mut game, inp(h, NONE));
        assert!(game.step() < 200, "never reached the wall");
    }
    let p = game.player(0);
    assert!(p.on_ground);
    assert_eq!(p.pos.y, SABRE_FLOOR_TOP_PX * PX);
    game
}

// Critère 3 : dans l'arène du Sabre, depuis le sol, le saut mural marche sur chaque mur. Le
// stickman marche jusqu'au mur, saute, et appuie de nouveau au sommet, toujours contre le mur :
// c'est un saut mural (600 px/s vers l'extérieur, 1 050 px/s vers le haut, regard tourné).
#[test]
fn wall_jump_works_on_both_walls_of_the_sabre_arena() {
    for (h, s) in [(L, 1), (R, -1)] {
        let mut game = standing_at_the_wall(h);
        let w = jump_then_press_at_apex(&mut game, h);
        let before = game.player(0).clone();
        assert!(!before.on_ground);
        assert!(if s > 0 {
            before.wall_left
        } else {
            before.wall_right
        });
        let p = adv(&mut game, inp(h, PRESS));
        assert_eq!(game.step(), w);
        assert_eq!((p.pose, p.pose_since), (Pose::WallJump, w), "{h:?}");
        assert_eq!(p.vel.x, s * WALL_JUMP_OUT_SPEED, "{h:?}");
        assert_eq!(p.vel.y, -WALL_JUMP_SPEED + GRAVITY, "{h:?}");
        assert_eq!(p.facing, if s > 0 { Facing::Right } else { Facing::Left });
        assert_eq!(p.wall_jump_left, WALL_JUMP_STEPS - 1);
        assert!(p.pos.y < before.pos.y);
    }
}

// Critère 3, et avant tout sa faisabilité : le plafond est à 600 px du sol, la tête debout à
// 504 px de lui. Saut et double saut (200 + 160 px) ne suffisent pas au milieu de l'arène ;
// saut, saut mural puis double saut, si : la tête touche le plafond, et le saut tenu accroche
// le stickman, loin des murs, pieds à 112 px, et il court accroché.
#[test]
fn hang_from_the_ceiling_of_the_sabre_arena() {
    // Jump and double jump only, from the middle of the floor: the ceiling stays out of reach.
    let mut game = Sandbox::new(1, 0, SABRE);
    jump_then_press_at_apex(&mut game, N);
    adv(&mut game, inp(N, PRESS));
    assert_eq!(game.player(0).pose, Pose::DoubleJump);
    let mut highest = game.player(0).pos.y;
    while !game.player(0).on_ground {
        highest = highest.min(adv(&mut game, inp(N, HOLD)).pos.y);
    }
    assert!(highest > CEILING_FEET, "reached the ceiling without a wall");

    for (h, s) in [(L, 1), (R, -1)] {
        let away = towards(s);
        let mut game = standing_at_the_wall(h);
        let w = jump_then_press_at_apex(&mut game, h);
        assert_eq!(adv(&mut game, inp(h, PRESS)).pose, Pose::WallJump);
        // Away from the wall, then the double jump at the apex of the wall jump, jump held.
        while game.player(0).vel.y < 0 {
            adv(&mut game, inp(away, HOLD));
        }
        let d = adv(&mut game, inp(away, PRESS));
        assert_eq!(d.pose, Pose::DoubleJump, "{h:?}");
        assert!(game.step() > w + u32::from(WALL_JUMP_STEPS));
        while !game.player(0).on_ceiling {
            assert!(game.player(0).vel.y < 0, "{h:?}: fell before the ceiling");
            adv(&mut game, inp(away, HOLD));
        }
        // Head against the underside of the ceiling at the end of step H - 1.
        let touched = game.player(0).clone();
        assert_eq!(touched.pos.y, CEILING_FEET, "{h:?}");
        assert_eq!(
            SABRE_FLOOR_TOP_PX * PX - (touched.pos.y - BODY_HEIGHT),
            600 * PX
        );
        let hang_at = game.step() + 1;
        for t in hang_at..hang_at + 30 {
            let p = adv(&mut game, inp(away, HOLD));
            assert!(p.hanging, "{h:?} step {t}");
            assert_eq!((p.pose, p.pose_since), (Pose::Ceiling, hang_at), "{h:?}");
            assert_eq!((p.pos.y, p.vel.y), (CEILING_FEET, 0), "{h:?}");
            assert!(!p.wall_left && !p.wall_right && !p.on_ground, "{h:?}");
            assert!(p.vel.x * s > 0 && p.vel.x.abs() <= HANG_SPEED, "{h:?}");
        }
        assert_eq!(game.player(0).vel.x, s * HANG_SPEED);
    }
}
