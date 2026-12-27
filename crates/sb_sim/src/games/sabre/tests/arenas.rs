//! Spec 016, tâches 2, 5 et 7 : les arènes à étages dans les règles du Sabre.

use super::*;

/// The arenas other than the flat one.
fn staged() -> impl Iterator<Item = SabreArenaId> {
    SabreArenaId::ALL
        .into_iter()
        .filter(|&id| id != SabreArenaId::Flat)
}

fn fighting(arena: SabreArenaId) -> Sabre {
    let mut game = Sabre::in_arena(2, 7, arena);
    idle_until(&mut game, 25);
    game
}

/// A solid against each wall, which the walls swallow (criterion 10), in px.
struct Shelf {
    arena: SabreArenaId,
    top: i32,
    underside: i32,
    /// Distance from the side of the frame to its inner end.
    end: i32,
}

const SHELVES: [Shelf; 2] = [
    Shelf {
        arena: SabreArenaId::Ledges,
        top: 440,
        underside: 456,
        end: 216,
    },
    Shelf {
        arena: SabreArenaId::Dojo,
        top: 272,
        underside: 288,
        end: 256,
    },
];

// Every inner solid that touches a wall is in `SHELVES`, so that no arena escapes criterion 10.
#[test]
fn the_shelves_are_the_solids_against_the_walls() {
    for id in SabreArenaId::ALL {
        let data = id.data();
        let found: Vec<Rect> = data
            .inner
            .iter()
            .filter(|r| r.min.x == data.arena.solids[LEFT_WALL].max.x)
            .copied()
            .collect();
        let expected: Vec<Rect> = SHELVES
            .iter()
            .filter(|shelf| shelf.arena == id)
            .map(|shelf| Rect {
                min: at(16, shelf.top),
                max: at(shelf.end, shelf.underside),
            })
            .collect();
        assert_eq!(found, expected, "{id:?}");
    }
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

/// Each shelf, against the left wall (0) then the right one (1).
fn shelves_by_side() -> impl Iterator<Item = (&'static Shelf, i32)> {
    SHELVES.iter().flat_map(|shelf| [(shelf, 0), (shelf, 1)])
}

/// The walls go all the way, slot 0 playing `input`; no solid is ever overlapped. Returns true
/// if slot 0 was pushed while it still stood or hung on the shelf.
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
    for id in staged() {
        let game = Sabre::in_arena(2, 7, id);
        assert_eq!(game.arena_id(), id);
        assert_eq!(game.inner_solids(), id.data().inner);
        assert_eq!(game.solids(), *id.data().arena.solids);
        assert_ne!(game.checksum(), flat.checksum());
    }
}

#[test]
fn runs_in_every_arena_are_deterministic() {
    let run = |arena| {
        let mut game = Sabre::in_arena(2, 7, arena);
        let mut rng = Rng::from_seed(16);
        let mut last = [StepInput::default(); 2];
        let sums = drawn_run(&mut game, &mut rng, &mut last, 1800);
        (sums, game)
    };
    for id in staged() {
        assert_eq!(run(id), run(id), "{id:?}");
    }
}

// Critère 5 : après une vraie fin de manche (ici au chrono), murs avancés.
#[test]
fn a_new_round_starts_on_the_floor_of_the_arena_with_the_walls_back() {
    for id in staged() {
        a_new_round_starts_on_the_floor(id);
    }
}

fn a_new_round_starts_on_the_floor(id: SabreArenaId) {
    let mut game = fighting(id);
    game.place(0, at(150, 440));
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
        assert_eq!(p.pos.x, id.data().start_x[slot]);
        assert_eq!(p.pos.y, SABRE_FLOOR_TOP_PX * PX);
        assert!(p.on_ground);
    }
    let (walls, sides) = (game.walls_view(), id.data().arena.solids);
    assert_eq!((walls.left, walls.right), (sides[0].max.x, sides[1].min.x));
}

// Choix 5, au Puits : les murs font 200 px chacun au lieu de 440, dans les mêmes 600 pas, à vitesse
// constante à une unité près, et s'arrêtent comme ailleurs à 400 px l'un de l'autre.
#[test]
fn the_walls_of_the_well_travel_200_px_in_the_same_600_steps() {
    let mut game = fighting(SabreArenaId::Well);
    let step = 200 * PX / 600;
    let mut before = 16 * PX;
    for n in 0..=WALLS_ADVANCE_STEPS {
        game.wall_steps = n;
        let walls = game.walls_view();
        assert_eq!(walls.left + walls.right, 832 * PX);
        assert!(n == 0 || (step..=step + 1).contains(&(walls.left - before)));
        before = walls.left;
    }
    assert_eq!(before, 216 * PX);

    // In a real match, from the same step and as long as in the flat arena.
    let [mut well, mut flat] =
        [SabreArenaId::Well, SabreArenaId::Flat].map(|id| Sabre::in_arena(2, 7, id));
    for _ in 0..2_600 {
        well.advance(&[idle(); 2]);
        flat.advance(&[idle(); 2]);
        let (a, b) = (well.walls_view(), flat.walls_view());
        assert_eq!(a.advance_steps, b.advance_steps);
        assert_free(&well);
    }
    let walls = well.walls_view();
    assert_eq!(walls.advance_steps, WALLS_ADVANCE_STEPS);
    assert_eq!((walls.left, walls.right), (216 * PX, 616 * PX));
}

// Critère 6 : à chaque position des murs, lue dans le jeu, 100 px au moins jusqu'à la poutre.
#[test]
fn every_position_of_the_walls_leaves_100_px_beside_the_beams() {
    for (id, count) in [
        (SabreArenaId::Ledges, 1),
        (SabreArenaId::Dojo, 1),
        (SabreArenaId::Well, 2),
    ] {
        let mut game = fighting(id);
        let start = game.solids();
        let beams: Vec<Rect> = game
            .inner_solids()
            .iter()
            .filter(|r| r.min.x > start[LEFT_WALL].max.x && r.max.x < start[RIGHT_WALL].min.x)
            .copied()
            .collect();
        assert_eq!(beams.len(), count, "{id:?}");
        for n in 0..=WALLS_ADVANCE_STEPS {
            game.wall_steps = n;
            let solids = game.solids();
            for beam in &beams {
                assert!(beam.min.x - solids[LEFT_WALL].max.x >= 100 * PX, "{n}");
                assert!(solids[RIGHT_WALL].min.x - beam.max.x >= 100 * PX, "{n}");
            }
        }
    }
}

// Critère 10 : poussé à la vitesse du mur, puis la chute avec saut mural et double saut, sans
// touche perdue.
#[test]
fn a_swallowed_shelf_keeps_the_wall_speed_the_jumps_and_the_touches() {
    for (shelf, side) in shelves_by_side() {
        let mut game = fighting(shelf.arena);
        game.place(0, at(from_wall(side, 100), shelf.top));
        close_walls_from(&mut game, 0);
        let mut moved = false;
        while body(&game, 0).on_ground {
            let (x, wall) = (body(&game, 0).pos.x, game.walls_view().left);
            adv(&mut game, idle());
            let push = (body(&game, 0).pos.x - x).abs();
            if moved {
                assert_eq!(
                    push,
                    game.walls_view().left - wall,
                    "{:?}, side {side}",
                    shelf.arena
                );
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
        assert_eq!(p.pose, Pose::WallJump, "{:?}, side {side}", shelf.arena);
        assert!(p.vel.y < 0);
        for _ in 0..10 {
            adv(&mut game, idle());
        }
        let p = adv(&mut game, with_jump(N, PRESS));
        assert_eq!(p.pose, Pose::DoubleJump, "{:?}, side {side}", shelf.arena);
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
fn a_standing_fighter_is_pushed_off_a_swallowed_shelf_with_no_input() {
    for (shelf, side) in shelves_by_side() {
        let mut game = fighting(shelf.arena);
        game.place(0, at(from_wall(side, 100), shelf.top));
        assert!(body(&game, 0).on_ground);
        close_walls_from(&mut game, 0);
        assert!(
            run_the_walls(&mut game, idle()),
            "{:?}, side {side}",
            shelf.arena
        );
        assert_on_the_floor(&game);
    }
}

// La glissade, Bas tenu vers le mur : la boîte est encore basse quand le mur pousse.
#[test]
fn a_sliding_fighter_is_pushed_off_a_swallowed_shelf() {
    for (shelf, side) in shelves_by_side() {
        let towards = if side == 0 { L } else { R };
        let mut game = fighting(shelf.arena);
        game.place(0, at(from_wall(side, 195), shelf.top));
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
                assert!(
                    p.low_box && p.pose == Pose::Slide,
                    "{:?}, side {side}, {step}",
                    shelf.arena
                );
                assert_eq!(p.pos.y, shelf.top * PX);
                pushed = true;
                break;
            }
        }
        assert!(pushed, "{:?}, side {side}", shelf.arena);
        run_the_walls(&mut game, idle());
        assert_on_the_floor(&game);
    }
}

#[test]
fn a_hanging_fighter_is_pushed_off_a_swallowed_shelf() {
    for (shelf, side) in shelves_by_side() {
        let mut game = fighting(shelf.arena);
        game.place(0, at(from_wall(side, 100), shelf.underside + 96));
        let held = with_jump(N, HOLD);
        assert!(
            adv(&mut game, held).hanging,
            "{:?}, side {side}",
            shelf.arena
        );
        // The body is 72 px from the start of the wall, reached after 98 steps of advance.
        close_walls_from(&mut game, 95);
        assert!(
            run_the_walls(&mut game, held),
            "{:?}, side {side}",
            shelf.arena
        );
        assert_on_the_floor(&game);
    }
}

#[test]
fn one_hangs_under_every_inner_solid_and_bumps_into_it_from_under() {
    for id in staged() {
        for solid in id.data().inner {
            let mut game = fighting(id);
            let under = Vec2 {
                x: i32::midpoint(solid.min.x, solid.max.x),
                y: solid.max.y + 96 * PX,
            };
            game.place(0, under);
            let p = adv(&mut game, with_jump(N, HOLD));
            assert!(p.hanging && p.on_ceiling, "{id:?}: {solid:?}");
            assert_eq!(p.pos.y, under.y);
            assert_free(&game);
        }
    }
}
