//! Spec 016, tâche 2 : Le Toit suspendu dans les règles de Last Stand.

use super::*;

const ROOF_Y: i32 = 380;
const FLOOR_Y: i32 = 560;

fn roofed(players: usize) -> LastStand {
    LastStand::in_arena(players, 7, LastStandArenaId::HangingRoof)
}

fn at(x: i32, y: i32) -> Vec2 {
    Vec2 { x: px(x), y: px(y) }
}

fn roof_edges(view: PlatformView) -> (i32, i32, i32, i32) {
    let p = |v: i32| v / px(1);
    (
        p(view.left),
        p(view.right),
        p(view.next_left),
        p(view.next_right),
    )
}

fn assert_free(game: &LastStand) {
    let floors = game.arena.data().floors[stage_at(game.step())];
    for (slot, c) in game.players.iter().enumerate() {
        for floor in floors {
            assert!(
                !c.body.body_box().overlaps(floor),
                "slot {slot} at step {}",
                game.step()
            );
        }
    }
}

#[test]
fn flat_is_the_default_arena_and_has_no_upper_floor() {
    let flat = LastStand::new(8, 7);
    assert_eq!(flat, LastStand::in_arena(8, 7, LastStandArenaId::Flat));
    assert_eq!(flat.arena_id(), LastStandArenaId::Flat);
    assert_eq!(flat.upper_floor_view(0), None);
    let game = roofed(8);
    assert_eq!(game.arena_id(), LastStandArenaId::HangingRoof);
    assert_eq!(game.platform_view(), flat.platform_view());
    assert_eq!(game.upper_floor_view(1), None);
    assert_eq!(game.upper_floor_view(usize::MAX), None);
    assert_ne!(game.checksum(), flat.checksum());
    assert_free(&game);
}

#[test]
fn the_roof_shrinks_with_the_platform_is_announced_and_vanishes() {
    let mut game = roofed(2);
    idle_until(&mut game, 540);
    let view = game.upper_floor_view(0).unwrap();
    assert_eq!(roof_edges(view), (628, 1048, 628, 1048));
    assert_eq!(
        (view.top, view.bottom, view.change_at),
        (px(380), px(396), 0)
    );
    game.advance(&[idle(); 2]);
    let view = game.upper_floor_view(0).unwrap();
    assert_eq!(roof_edges(view), (628, 1048, 670, 1006));
    assert_eq!(view.change_at, 600);
    idle_until(&mut game, 601);
    assert_eq!(
        roof_edges(game.upper_floor_view(0).unwrap()),
        (670, 1006, 670, 1006)
    );
    // Nothing falls before the last change: both players are moved to the middle of the floor.
    idle_until(&mut game, 2401);
    game.place(0, at(800, FLOOR_Y));
    game.place(1, at(870, FLOOR_Y));
    idle_until(&mut game, 2941);
    let view = game.upper_floor_view(0).unwrap();
    assert_eq!(roof_edges(view), (796, 880, 838, 838));
    assert_eq!(view.change_at, 3000);
    idle_until(&mut game, 3001);
    assert_eq!(game.upper_floor_view(0), None);
}

#[test]
fn a_jump_reaches_the_roof() {
    let mut game = roofed(2);
    game.place(0, at(600, FLOOR_Y));
    let press = first(&game, with_jump(N, PRESS));
    game.advance(&press);
    while body(&game, 0).pos.y >= px(ROOF_Y) {
        let held = first(&game, with_jump(N, HOLD));
        game.advance(&held);
        assert!(body(&game, 0).vel.y < 0, "the roof is out of reach");
    }
    for _ in 0..60 {
        let right = first(
            &game,
            with_jump(if body(&game, 0).pos.x < px(660) { R } else { N }, HOLD),
        );
        game.advance(&right);
        assert_free(&game);
    }
    let p = body(&game, 0);
    assert!(p.on_ground);
    assert_eq!(p.pos.y, px(ROOF_Y));
}

#[test]
fn the_head_bumps_under_the_roof_and_the_player_falls_back() {
    let mut game = roofed(2);
    game.place(0, at(838, FLOOR_Y));
    let press = first(&game, with_jump(N, PRESS));
    game.advance(&press);
    let mut top = body(&game, 0).body_box().min.y;
    for _ in 0..60 {
        let held = first(&game, with_jump(N, HOLD));
        game.advance(&held);
        top = top.min(body(&game, 0).body_box().min.y);
        assert_free(&game);
    }
    assert_eq!(top, px(396));
    assert!(body(&game, 0).on_ground);
    assert_eq!(body(&game, 0).pos.y, px(FLOOR_Y));
}

#[test]
fn the_roof_vanishes_under_a_player_who_lands_with_its_jumps() {
    let mut game = roofed(2);
    idle_until(&mut game, 2401);
    game.place(0, at(800, FLOOR_Y));
    game.place(1, at(720, FLOOR_Y));
    idle_until(&mut game, 2991);
    game.place(0, at(838, ROOF_Y));
    idle_until(&mut game, 3000);
    assert!(body(&game, 0).on_ground);
    assert_eq!(body(&game, 0).pos.y, px(ROOF_Y));
    idle_until(&mut game, 3040);
    let p = body(&game, 0);
    assert!(p.on_ground && p.double_jump_ready);
    assert_eq!(p.pos.y, px(FLOOR_Y));
}

#[test]
fn a_hit_pushes_the_same_on_the_roof_and_on_the_floor() {
    let hit = |feet: i32| {
        let mut game = roofed(2);
        game.place(0, at(800, feet));
        game.place(1, at(860, feet));
        game.players[0].body.facing = Facing::Right;
        let strike = StepInput {
            action: Button {
                pressed: true,
                held: false,
            },
            ..idle()
        };
        game.advance(&[strike, idle()]);
        while game.contender_view(1).hit_at == 0 {
            game.advance(&[idle(); 2]);
            assert!(game.step() < 60, "no hit");
        }
        (
            game.step(),
            body(&game, 1).vel,
            game.contender_view(1).knocked_left,
        )
    };
    assert_eq!(hit(ROOF_Y), hit(FLOOR_Y));
}

#[test]
fn falling_off_the_roof_onto_a_head_does_nothing() {
    let mut game = roofed(2);
    let mut alone = roofed(2);
    game.place(0, at(650, ROOF_Y));
    alone.place(0, at(1200, FLOOR_Y));
    game.place(1, at(600, FLOOR_Y));
    alone.place(1, at(600, FLOOR_Y));
    for _ in 0..60 {
        let left = first(
            &game,
            go(if body(&game, 0).pos.x > px(600) { L } else { N }),
        );
        game.advance(&left);
        alone.advance(&[idle(); 2]);
        assert_eq!(game.players[1], alone.players[1]);
    }
    assert_eq!(body(&game, 0).pos.y, px(FLOOR_Y));
    assert_eq!(game.contender_view(0).eliminated_at, 0);
}

#[test]
fn the_flank_of_the_roof_is_not_a_ledge() {
    let mut game = roofed(2);
    game.place(0, at(628 - 18, ROOF_Y + 96));
    game.players[0].body.facing = Facing::Right;
    game.advance(&[idle(); 2]);
    assert_eq!(game.contender_view(0).ledge_side, LedgeSide::None);
}

#[test]
fn roofed_runs_are_deterministic() {
    let run = || {
        let mut game = roofed(8);
        let mut rng = crate::rng::Rng::from_seed(16);
        let mut sums = Vec::new();
        for _ in 0..1200 {
            let inputs: Vec<StepInput> = (0..8)
                .map(|_| {
                    let bits = u16::try_from(rng.below(0x1000)).unwrap();
                    StepInput::from_bits(bits).unwrap_or_default()
                })
                .collect();
            game.advance(&inputs);
            assert_free(&game);
            sums.push(game.checksum());
        }
        (sums, game)
    };
    assert_eq!(run(), run());
}
