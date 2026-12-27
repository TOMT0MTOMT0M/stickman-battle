//! Spec 016, tâches 2, 6 et 8 : les arènes à étages dans les règles de Last Stand.

use super::*;

const ROOF_Y: i32 = 380;
const FLOOR_Y: i32 = 560;
const STAND_Y: i32 = 400;

fn roofed(players: usize) -> LastStand {
    LastStand::in_arena(players, 7, LastStandArenaId::HangingRoof)
}

fn stands(players: usize) -> LastStand {
    LastStand::in_arena(players, 7, LastStandArenaId::Bleachers)
}

/// The arenas other than the flat one.
fn staged() -> impl Iterator<Item = LastStandArenaId> {
    LastStandArenaId::ALL
        .into_iter()
        .filter(|&id| id != LastStandArenaId::Flat)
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
    idle_until(&mut game, 3003);
    assert!(!body(&game, 0).on_ground, "falling");
    // Coyote time first, then the double jump.
    for (step, pose) in [(3003, Pose::Jump), (3010, Pose::DoubleJump)] {
        idle_until(&mut game, step);
        let press = first(&game, with_jump(N, PRESS));
        game.advance(&press);
        let p = body(&game, 0);
        assert_eq!(p.pose, pose, "step {step}");
        assert!(p.vel.y < 0, "step {step}");
    }
    idle_until(&mut game, 3100);
    let p = body(&game, 0);
    assert!(p.on_ground);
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
fn runs_in_every_arena_are_deterministic() {
    let run = |id| {
        let mut game = LastStand::in_arena(8, 7, id);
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
    for id in staged() {
        assert_eq!(run(id), run(id), "{id:?}");
    }
}

/// Slot 0 strikes `strike` at the next step, from `from`, on slot 1 at `to`. True if it hits.
fn strikes(strike: Strike, from: Vec2, to: Vec2) -> bool {
    let mut game = roofed(2);
    game.place(0, from);
    game.place(1, to);
    let next = game.step() + 1;
    let attacker = &mut game.players[0];
    attacker.strike = strike;
    attacker.begin(ContenderAction::Active, next, ACTIVE_STEPS);
    game.advance(&[idle(); 2]);
    assert_free(&game);
    game.contender_view(1).hit_at == next
}

// (P) Les coups ne lisent pas les solides : ils passent à travers un étage fin (spec 016, choix 9).
#[test]
fn a_strike_up_or_down_goes_through_the_roof() {
    // Head against the underside (feet at 492), target standing on the roof.
    let under = at(838, 396 + 96);
    let on = at(838, ROOF_Y);
    assert!(strikes(Strike::Up, under, on));
    assert!(!strikes(Strike::Normal, under, on));
    // In the air just above the roof, target in the air with its head under it.
    let above = at(838, ROOF_Y - 1);
    assert!(strikes(Strike::Down, above, under));
    assert!(!strikes(Strike::Normal, above, under));
}

/// `arena`, `players` players, 100 seeds: the bot in slot 0 is alone and still in play at 70 s.
fn alone_the_bot_lasts_70_s(arena: LastStandArenaId) {
    for players in [2, 8] {
        for seed in 0..100 {
            let mut game = LastStand::in_arena(players, seed, arena);
            // Slot 1 falls from very high beside the frame for more than 70 s; the others are out
            // at the first step.
            let x = if seed % 2 == 0 {
                px(-2_000)
            } else {
                2 * MIDDLE_X + px(2_000)
            };
            game.place(1, Vec2 { x, y: px(-110_000) });
            for slot in 2..players {
                above_the_line(&mut game, slot, 1);
            }
            while game.step() < 4200 {
                let mut inputs = first(&game, idle());
                inputs[0] = game.bot_input(0);
                game.advance(&inputs);
                assert_eq!(
                    game.contender_view(0).eliminated_at,
                    0,
                    "{arena:?}, {players} players, seed {seed}, step {}",
                    game.step()
                );
            }
        }
    }
}

// Critère 16, la part tenue : seul, le bot tient 70 s sur 100 graines.
#[test]
fn alone_the_bot_lasts_70_s_in_the_hanging_roof() {
    alone_the_bot_lasts_70_s(LastStandArenaId::HangingRoof);
}

#[test]
fn alone_the_bot_lasts_70_s_in_the_bleachers() {
    alone_the_bot_lasts_70_s(LastStandArenaId::Bleachers);
}

// ADR 0025 : la plateforme principale est le premier sol à tous les paliers, et chaque sol garde
// son rang : il rétrécit sur place ou disparaît avec ceux qui le suivent dans la liste.
#[test]
fn each_floor_keeps_its_rank_from_a_stage_to_the_next() {
    for id in LastStandArenaId::ALL {
        let floors = id.data().floors;
        for stage in 0..floors.len() {
            let step = if stage == 0 {
                0
            } else {
                CHANGE_STEPS[stage - 1]
            };
            assert_eq!(stage_at(step), stage);
            assert_eq!(floors[stage][0], platform_at(step), "{id:?}, stage {stage}");
        }
        for pair in floors.windows(2) {
            assert!(pair[1].len() <= pair[0].len(), "{id:?}");
            for (before, after) in pair[0].iter().zip(pair[1]) {
                assert_eq!((after.min.y, after.max.y), (before.min.y, before.max.y));
                assert!(after.min.x >= before.min.x && after.max.x <= before.max.x);
            }
        }
    }
}

// Critère 12 : les annonces de 20, 30 et 40 s, plateforme et toit.
#[test]
fn every_later_shrink_is_announced_for_the_roof_too() {
    let mut game = roofed(2);
    for (at_step, now, next) in [
        (1200, (670, 1006), (712, 964)),
        (1800, (712, 964), (754, 922)),
        (2400, (754, 922), (796, 880)),
    ] {
        idle_until(&mut game, at_step - 100);
        game.place(0, at(800, FLOOR_Y));
        game.place(1, at(870, FLOOR_Y));
        // The next step is the first announced one.
        idle_until(&mut game, at_step - 60);
        let view = game.upper_floor_view(0).unwrap();
        assert_eq!(roof_edges(view), (now.0, now.1, now.0, now.1));
        assert_eq!(view.change_at, 0);
        while game.step() + 1 < at_step {
            game.advance(&[idle(); 2]);
            let view = game.upper_floor_view(0).unwrap();
            assert_eq!(roof_edges(view), (now.0, now.1, next.0, next.1));
            assert_eq!(view.change_at, at_step);
            assert_eq!(game.platform_view().change_at, at_step);
        }
        game.advance(&[idle(); 2]);
        assert_eq!(
            roof_edges(game.upper_floor_view(0).unwrap()),
            (next.0, next.1, next.0, next.1)
        );
    }
}

// Critère 14 : aucun des deux flancs du toit ne s'accroche, à aucun palier.
#[test]
fn no_flank_of_the_roof_is_a_ledge_at_any_stage() {
    for step in [100, 700, 1300, 1900, 2500] {
        for (right, facing) in [(false, Facing::Right), (true, Facing::Left)] {
            let mut game = roofed(2);
            game.step = step;
            let roof = game.upper_floor_view(0).unwrap();
            let x = if right {
                roof.right + px(18)
            } else {
                roof.left - px(18)
            };
            game.place(
                0,
                Vec2 {
                    x,
                    y: px(ROOF_Y + 96),
                },
            );
            game.players[0].body.facing = facing;
            game.advance(&[idle(); 2]);
            assert_eq!(game.contender_view(0).ledge_side, LedgeSide::None, "{step}");
        }
    }
}

// Critère 14 : dans l'arène au toit, le suspendu tombe quand son bout disparaît.
#[test]
fn a_hanging_player_falls_when_its_end_disappears_in_the_roofed_arena() {
    let mut game = roofed(2);
    idle_until(&mut game, 581);
    game.place(0, at(138 - 18, FLOOR_Y + 96));
    game.players[0].body.facing = Facing::Right;
    game.advance(&[idle(); 2]);
    assert_eq!(game.contender_view(0).ledge_side, LedgeSide::Left);
    idle_until(&mut game, 601);
    assert_eq!(game.contender_view(0).ledge_side, LedgeSide::None);
    let y = body(&game, 0).pos.y;
    idle_until(&mut game, 620);
    assert!(body(&game, 0).pos.y > y);
}

// Critère 14 bis : projeté vers le haut sous le toit, on s'y cogne et on retombe.
#[test]
fn a_knockback_up_under_the_roof_bumps_and_falls_back() {
    let mut game = roofed(2);
    game.place(0, at(800, FLOOR_Y));
    // In the air in the band of the strike up, under the roof.
    game.place(1, at(860, 520));
    game.players[0].body.facing = Facing::Right;
    let next = game.step() + 1;
    let attacker = &mut game.players[0];
    attacker.strike = Strike::Up;
    attacker.begin(ContenderAction::Active, next, ACTIVE_STEPS);
    game.advance(&[idle(); 2]);
    assert_eq!(game.contender_view(1).hit_at, next);
    assert!(body(&game, 1).vel.y < 0);
    let mut top = body(&game, 1).body_box().min.y;
    for _ in 0..90 {
        game.advance(&[idle(); 2]);
        top = top.min(body(&game, 1).body_box().min.y);
        assert_free(&game);
    }
    assert_eq!(top, px(396));
    assert!(body(&game, 1).on_ground);
    assert_eq!(body(&game, 1).pos.y, px(FLOOR_Y));
}

/// Drawn inputs, but a player within 60 px of an end of the platform, or past it, steers back to
/// the middle: without that, every round ends long before the roof disappears.
fn held_back(game: &LastStand, slot: usize, mut input: StepInput) -> StepInput {
    let platform = game.platform_view();
    let x = game.player_view(slot).pos.x;
    if x < platform.next_left + px(60) {
        input.direction.horizontal = R;
    } else if x > platform.next_right - px(60) {
        input.direction.horizontal = L;
    }
    input
}

/// 100 rounds of 8 players in `arena`, drawn inputs held back from the ends (`held_back`), up to
/// the end of the round or step 3 100: nobody in a solid. Returns the rounds that go past step
/// 3 000, and the steps at which someone stands on a floor other than the main one.
fn hundred_drawn_rounds(arena: LastStandArenaId) -> (u32, u32) {
    let (mut past_the_end, mut upstairs) = (0u32, 0u32);
    for seed in 0..100 {
        let mut game = LastStand::in_arena(8, seed, arena);
        let mut rng = crate::rng::Rng::from_seed(seed);
        while game.round_view().over_at == 0 && game.step() < 3100 {
            let inputs: Vec<StepInput> = (0..8)
                .map(|slot| {
                    let bits = u16::try_from(rng.below(0x1000)).unwrap();
                    held_back(&game, slot, StepInput::from_bits(bits).unwrap_or_default())
                })
                .collect();
            game.advance(&inputs);
            assert_free(&game);
            let main = arena.data().floors[0][0].min.y;
            upstairs += u32::from(
                game.players
                    .iter()
                    .any(|c| c.eliminated_at == 0 && c.body.on_ground && c.body.pos.y != main),
            );
        }
        past_the_end += u32::from(game.step() > 3000);
    }
    std::println!(
        "{arena:?}: rounds past step 3000: {past_the_end}, steps with another floor in use: {upstairs}"
    );
    (past_the_end, upstairs)
}

// Critère 15 : 100 parties à 8 aux entrées tirées, par arène, aucun joueur dans un solide.
#[test]
fn a_hundred_drawn_rounds_of_8_never_enter_a_solid() {
    for arena in LastStandArenaId::ALL {
        let (past_the_end, upstairs) = hundred_drawn_rounds(arena);
        // All 100 go past it when this is written.
        assert!(past_the_end >= 95, "{arena:?}: {past_the_end}");
        assert_eq!(upstairs > 0, arena != LastStandArenaId::Flat, "{arena:?}");
    }
}

// Critères 11 et 12, Les Gradins : chaque gradin ne perd que son bout extérieur, annoncé 1 s avant,
// et disparaît en entier à 30 s.
#[test]
fn the_stands_lose_their_outer_end_and_vanish_at_30_s() {
    let mut game = stands(2);
    let mut lefts = [278, 383, 488].into_iter();
    let mut left = lefts.next().unwrap();
    for change in [600, 1200, 1800] {
        idle_until(&mut game, change - 100);
        game.place(0, at(800, FLOOR_Y));
        game.place(1, at(870, FLOOR_Y));
        idle_until(&mut game, change - 60);
        let views = |game: &LastStand| {
            [0, 1].map(|index| roof_edges(game.upper_floor_view(index).unwrap()))
        };
        assert_eq!(
            views(&game),
            [
                (left, 578, left, 578),
                (1098, 1676 - left, 1098, 1676 - left)
            ]
        );
        let next = lefts.next();
        // Gone: both ends meet in the middle, the two bands cover it whole.
        let (next_left, next_right) = next.map_or((533, 533), |x| (x, 578));
        while game.step() + 1 < change {
            game.advance(&[idle(); 2]);
            assert_eq!(
                views(&game),
                [
                    (left, 578, next_left, next_right),
                    (1098, 1676 - left, 1676 - next_right, 1676 - next_left)
                ]
            );
            assert_eq!(game.upper_floor_view(0).unwrap().change_at, change);
        }
        game.advance(&[idle(); 2]);
        let Some(next) = next else {
            assert_eq!(game.upper_floor_view(0), None);
            assert_eq!(game.upper_floor_view(1), None);
            return;
        };
        left = next;
    }
    unreachable!("the stands never vanished");
}

// Critère 14 : les flancs des gradins ne s'accrochent pas, les bouts de la plateforme si.
#[test]
fn no_flank_of_the_stands_is_a_ledge() {
    for step in [100, 700, 1300] {
        for index in [0, 1] {
            for (right, facing) in [(false, Facing::Right), (true, Facing::Left)] {
                let mut game = stands(2);
                game.step = step;
                let stand = game.upper_floor_view(index).unwrap();
                let x = if right {
                    stand.right + px(18)
                } else {
                    stand.left - px(18)
                };
                let y = px(STAND_Y + 96);
                game.place(0, Vec2 { x, y });
                game.players[0].body.facing = facing;
                game.advance(&[idle(); 2]);
                assert_eq!(game.contender_view(0).ledge_side, LedgeSide::None);
            }
        }
        let mut game = stands(2);
        game.step = step;
        let x = game.platform_view().left - px(18);
        game.place(
            0,
            Vec2 {
                x,
                y: px(FLOOR_Y + 96),
            },
        );
        game.players[0].body.facing = Facing::Right;
        game.advance(&[idle(); 2]);
        assert_eq!(game.contender_view(0).ledge_side, LedgeSide::Left);
    }
}

// Critère 14 bis, aux Gradins : le gradin qui disparaît laisse tomber sur la plateforme.
#[test]
fn a_stand_vanishes_under_a_player_who_lands_on_the_platform() {
    for x in [533, 1143] {
        let mut game = stands(2);
        idle_until(&mut game, 1790);
        game.place(0, at(x, STAND_Y));
        game.place(1, at(838, FLOOR_Y));
        assert!(body(&game, 0).on_ground);
        idle_until(&mut game, 1799);
        assert!(body(&game, 0).on_ground);
        idle_until(&mut game, 1802);
        assert!(!body(&game, 0).on_ground && body(&game, 0).double_jump_ready);
        idle_until(&mut game, 1900);
        assert!(body(&game, 0).on_ground);
        assert_eq!(body(&game, 0).pos.y, px(FLOOR_Y));
    }
}
