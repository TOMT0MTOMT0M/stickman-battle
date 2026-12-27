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

// Critère 5 : après une vraie fin de manche (ici au chrono), murs avancés.
#[test]
fn a_new_round_starts_on_the_floor_of_the_arena_with_the_walls_back() {
    let mut game = ledges();
    game.place(0, at(100, 440));
    game.wall_steps = 300;
    game.fighters[1].touches_left = 2;
    game.round_steps_left = 2;
    // Back to back, so that the facing has to be set again.
    game.fighters[0].body.facing = Facing::Left;
    game.fighters[1].body.facing = Facing::Right;
    while game.match_view().round == 1 {
        game.advance(&[idle(); 2]);
        assert!(game.step() < 60, "the round did not end");
    }
    assert_eq!(game.match_view().phase, MatchPhase::Neutral);
    let (a, b) = (body(&game, 0), body(&game, 1));
    assert_eq!(b.pos.x - a.pos.x, 400 * PX);
    assert_eq!((a.facing, b.facing), (Facing::Right, Facing::Left));
    for (slot, p) in [a, b].into_iter().enumerate() {
        assert_eq!(p.pos.x, SabreArenaId::Ledges.data().start_x[slot]);
        assert_eq!(p.pos.y, SABRE_FLOOR_TOP_PX * PX);
        assert!(p.on_ground);
    }
    let walls = game.walls_view();
    assert_eq!((walls.left, walls.right), (16 * PX, 1296 * PX));
}

// Critère 6 : à chaque position des murs, lue dans le jeu, 100 px au moins jusqu'à la poutre.
#[test]
fn every_position_of_the_walls_leaves_100_px_beside_the_beam() {
    let mut game = ledges();
    let beams: Vec<Rect> = game
        .inner_solids()
        .iter()
        .filter(|r| r.min.x > 16 * PX && r.max.x < 1296 * PX)
        .copied()
        .collect();
    assert_eq!(beams.len(), 1);
    for n in 0..=WALLS_ADVANCE_STEPS {
        game.wall_steps = n;
        let solids = game.solids();
        for beam in &beams {
            assert!(beam.min.x - solids[LEFT_WALL].max.x >= 100 * PX, "{n}");
            assert!(solids[RIGHT_WALL].min.x - beam.max.x >= 100 * PX, "{n}");
        }
    }
}

// Critère 10 : poussé à la vitesse du mur, puis la chute avec saut mural et double saut, sans
// touche perdue.
#[test]
fn a_swallowed_ledge_keeps_the_wall_speed_the_jumps_and_the_touches() {
    for side in [0, 1] {
        let mut game = ledges();
        game.place(0, at(from_wall(side, 100), 440));
        close_walls_from(&mut game, 0);
        let mut moved = false;
        while body(&game, 0).on_ground {
            let (x, wall) = (body(&game, 0).pos.x, game.walls_view().left);
            adv(&mut game, idle());
            let push = (body(&game, 0).pos.x - x).abs();
            if moved {
                assert_eq!(push, game.walls_view().left - wall, "side {side}");
            }
            moved |= push != 0;
            assert!(game.step() < 700);
        }
        // Past the coyote time.
        for _ in 0..6 {
            adv(&mut game, idle());
        }
        assert!(body(&game, 0).pos.y < 600 * PX);
        let p = adv(&mut game, with_jump(N, PRESS));
        assert_eq!(p.pose, Pose::WallJump, "side {side}");
        assert!(p.vel.y < 0);
        for _ in 0..10 {
            adv(&mut game, idle());
        }
        let p = adv(&mut game, with_jump(N, PRESS));
        assert_eq!(p.pose, Pose::DoubleJump, "side {side}");
        assert!(p.vel.y < 0);
        for _ in 0..180 {
            adv(&mut game, idle());
            assert_free(&game);
        }
        assert_on_the_floor(&game);
        assert_eq!(game.fighter_view(0).touches_left, TOUCHES);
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

// La glissade, Bas tenu vers le mur : la boîte est encore basse quand le mur pousse.
#[test]
fn a_sliding_fighter_is_pushed_off_a_swallowed_ledge() {
    for (side, towards) in [(0, L), (1, R)] {
        let mut game = ledges();
        game.place(0, at(from_wall(side, 195), 440));
        // The faces are at 89 px from the sides of the frame.
        close_walls_from(&mut game, 100);
        for _ in 0..7 {
            adv(&mut game, go(towards, Vertical::None));
        }
        let mut pushed = false;
        for step in 0..30 {
            let p = adv(&mut game, go(towards, Vertical::Down));
            assert_free(&game);
            // Against the face at the end of a step: the wall, which moves after the body,
            // has pushed it.
            let (walls, b) = (game.walls_view(), p.body_box());
            let against = if side == 0 {
                b.min.x == walls.left
            } else {
                b.max.x == walls.right
            };
            if against {
                assert!(p.low_box && p.pose == Pose::Slide, "side {side}, {step}");
                assert_eq!(p.pos.y, 440 * PX);
                pushed = true;
                break;
            }
        }
        assert!(pushed, "side {side}");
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
