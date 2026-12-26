//! Spec 016, tâche 2 : Les Corniches dans les règles du Sabre.

use super::*;

fn ledges() -> Sabre {
    let mut game = Sabre::in_arena(2, 7, SabreArenaId::Ledges);
    idle_until(&mut game, 25);
    game
}

fn at(x: i32, y: i32) -> Vec2 {
    Vec2 {
        x: x * PX,
        y: y * PX,
    }
}

/// `x` px from the wall of `side` (0 left, 1 right).
fn from_wall(side: i32, x: i32) -> i32 {
    if side == 0 { x } else { 1312 - x }
}

/// No fighter overlaps any solid.
fn assert_free(game: &Sabre) {
    for slot in 0..2 {
        let b = body(game, slot).body_box();
        for solid in game.solids().iter().chain(game.inner_solids()) {
            assert!(
                !b.overlaps(solid),
                "slot {slot} in {solid:?} at step {}",
                game.step()
            );
        }
    }
}

/// The walls move at each step from now on, `wall_steps` steps of advance already done.
fn close_walls_from(game: &mut Sabre, wall_steps: u16) {
    game.quiet_steps = WALLS_FIRST_QUIET_STEPS;
    game.wall_steps = wall_steps;
}

/// The walls go all the way, slot 0 playing `input`; no solid is ever overlapped. Returns true
/// if slot 0 was pushed while it still stood or hung on the ledge.
fn run_the_walls(game: &mut Sabre, input: StepInput) -> bool {
    let mut pushed_on_the_ledge = false;
    for _ in 0..700 {
        let before = body(game, 0).pos.x;
        let p = adv(game, input);
        assert_free(game);
        pushed_on_the_ledge |=
            p.pos.x != before && (p.on_ground || p.hanging) && p.pos.y < 600 * PX;
    }
    assert_eq!(game.walls_view().advance_steps, WALLS_ADVANCE_STEPS);
    pushed_on_the_ledge
}

fn assert_on_the_floor(game: &Sabre) {
    let p = body(game, 0);
    assert!(p.on_ground && !p.hanging);
    assert_eq!(p.pos.y, SABRE_FLOOR_TOP_PX * PX);
}

#[test]
fn flat_is_the_default_arena_and_the_four_sides_do_not_change() {
    let flat = Sabre::new(2, 7);
    assert_eq!(flat, Sabre::in_arena(2, 7, SabreArenaId::Flat));
    assert_eq!(flat.arena_id(), SabreArenaId::Flat);
    assert!(flat.inner_solids().is_empty());
    let game = Sabre::in_arena(2, 7, SabreArenaId::Ledges);
    assert_eq!(game.arena_id(), SabreArenaId::Ledges);
    assert_eq!(game.inner_solids(), SabreArenaId::Ledges.data().inner);
    assert_eq!(game.solids(), flat.solids());
    assert_ne!(game.checksum(), flat.checksum());
}

#[test]
fn ledges_runs_are_deterministic() {
    let run = |arena| {
        let mut game = Sabre::in_arena(2, 7, arena);
        let mut rng = Rng::from_seed(16);
        let mut last = [StepInput::default(); 2];
        let sums = drawn_run(&mut game, &mut rng, &mut last, 1800);
        (sums, game)
    };
    assert_eq!(run(SabreArenaId::Ledges), run(SabreArenaId::Ledges));
}

#[test]
fn a_new_round_starts_on_the_floor_of_the_arena() {
    let mut game = ledges();
    game.place(0, at(100, 440));
    game.restart(game.step());
    for slot in 0..2 {
        let p = body(&game, slot);
        assert_eq!(p.pos.x, SabreArenaId::Ledges.data().start_x[slot]);
        assert!(p.on_ground);
    }
}

#[test]
fn a_standing_fighter_is_pushed_off_a_swallowed_ledge_with_no_input() {
    for side in [0, 1] {
        let mut game = ledges();
        game.place(0, at(from_wall(side, 100), 440));
        assert!(body(&game, 0).on_ground);
        close_walls_from(&mut game, 0);
        assert!(run_the_walls(&mut game, idle()), "side {side}");
        assert_on_the_floor(&game);
    }
}

#[test]
fn a_sliding_fighter_is_pushed_off_a_swallowed_ledge() {
    for (side, away) in [(0, R), (1, L)] {
        let mut game = ledges();
        game.place(0, at(from_wall(side, 40), 440));
        // The face is at 16 + 440 × 120 / 600 = 104 px: it reaches the slide on its way.
        for _ in 0..8 {
            adv(&mut game, go(away, Vertical::None));
        }
        assert_eq!(adv(&mut game, go(away, Vertical::Down)).pose, Pose::Slide);
        let x = body(&game, 0).pos.x / PX;
        assert!(body(&game, 0).on_ground);
        let face = if side == 0 { x - 16 } else { 1296 - x };
        close_walls_from(&mut game, u16::try_from((face - 12) * 600 / 440).unwrap());
        run_the_walls(&mut game, idle());
        assert_on_the_floor(&game);
    }
}

#[test]
fn a_hanging_fighter_is_pushed_off_a_swallowed_ledge() {
    for side in [0, 1] {
        let mut game = ledges();
        game.place(0, at(from_wall(side, 100), 456 + 96));
        let held = with_jump(N, HOLD);
        assert!(adv(&mut game, held).hanging, "side {side}");
        // The body is 72 px from the start of the wall, reached after 98 steps of advance.
        close_walls_from(&mut game, 95);
        assert!(run_the_walls(&mut game, held), "side {side}");
        assert_on_the_floor(&game);
    }
}

#[test]
fn one_hangs_under_the_beam_and_the_ledges_and_bumps_into_their_tops_from_under() {
    for (x, underside) in [(656, 296), (100, 456), (1200, 456)] {
        let mut game = ledges();
        game.place(0, at(x, underside + 96));
        let p = adv(&mut game, with_jump(N, HOLD));
        assert!(p.hanging && p.on_ceiling, "{x}");
        assert_eq!(p.pos.y, (underside + 96) * PX);
        assert_free(&game);
    }
}
