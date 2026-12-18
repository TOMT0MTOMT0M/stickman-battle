//! Interface publique de `sb_sim` et pas factice (ADR 0006, tests 7 à 13).

use sb_sim::{
    ArenaId, BODY_HEIGHT, BODY_WIDTH, Button, DASH_COOLDOWN_STEPS, Direction, Facing, Horizontal,
    MAX_PLAYERS, MiniGame, PlayerView, Pose, Rect, SLIDE_HEIGHT, Sandbox, StepInput,
    UNITS_PER_PIXEL, Vec2, Vertical,
};

const PRESS: Button = Button {
    pressed: true,
    held: true,
};
const HOLD: Button = Button {
    pressed: false,
    held: true,
};

fn px(v: i32) -> i32 {
    v * UNITS_PER_PIXEL
}

fn game(players: usize) -> Sandbox {
    Sandbox::new(players, 7, ArenaId::TestArena)
}

fn dir(horizontal: Horizontal, vertical: Vertical) -> Direction {
    Direction {
        horizontal,
        vertical,
    }
}

/// Advances one step, `input` for slot 0 and nothing for the others.
fn advance(game: &mut Sandbox, input: StepInput) {
    let mut inputs = vec![StepInput::default(); game.player_count()];
    inputs[0] = input;
    game.advance(&inputs);
}

fn advance_to(game: &mut Sandbox, step: u32) {
    while game.step() < step {
        advance(game, StepInput::default());
    }
}

fn dash(direction: Direction) -> StepInput {
    StepInput {
        direction,
        defense: PRESS,
        ..StepInput::default()
    }
}

// Test 7 : numéros des énumérations, un par un.
#[test]
fn enum_numbers_are_fixed() {
    assert_eq!(Pose::Idle as u8, 0);
    assert_eq!(Pose::Run as u8, 1);
    assert_eq!(Pose::Jump as u8, 2);
    assert_eq!(Pose::DoubleJump as u8, 3);
    assert_eq!(Pose::Fall as u8, 4);
    assert_eq!(Pose::Land as u8, 5);
    assert_eq!(Pose::Dash as u8, 6);
    assert_eq!(Pose::Slide as u8, 7);
    assert_eq!(Pose::WallSlide as u8, 8);
    assert_eq!(Pose::WallJump as u8, 9);
    assert_eq!(Pose::Ceiling as u8, 10);
    assert_eq!(Facing::Left as u8, 0);
    assert_eq!(Facing::Right as u8, 1);
    assert_eq!(Horizontal::None as u8, 0);
    assert_eq!(Horizontal::Left as u8, 1);
    assert_eq!(Horizontal::Right as u8, 2);
    assert_eq!(Vertical::None as u8, 0);
    assert_eq!(Vertical::Up as u8, 1);
    assert_eq!(Vertical::Down as u8, 2);
    assert_eq!(ArenaId::TestArena as u8, 0);
    assert_eq!(ArenaId::TestTrack as u8, 1);
}

#[test]
fn step_input_default_touches_nothing() {
    assert_eq!(std::mem::size_of::<StepInput>(), 8);
    let none = StepInput::default();
    assert_eq!(none.direction, dir(Horizontal::None, Vertical::None));
    for b in [none.jump, none.action, none.defense] {
        assert_eq!(
            b,
            Button {
                pressed: false,
                held: false
            }
        );
    }
}

// Test 8 : 1 et 8 joueurs acceptés ; 0, 9, ou un nombre d'entrées faux paniquent.
#[test]
fn one_and_eight_players_are_accepted() {
    for players in [1, MAX_PLAYERS] {
        let mut g = game(players);
        assert_eq!(g.player_count(), players);
        g.advance(&vec![StepInput::default(); players]);
    }
}

#[test]
#[should_panic]
fn zero_players_panics() {
    game(0);
}

#[test]
#[should_panic]
fn nine_players_panics() {
    game(MAX_PLAYERS + 1);
}

#[test]
#[should_panic]
fn too_few_inputs_panics() {
    game(3).advance(&[StepInput::default(); 2]);
}

#[test]
#[should_panic]
fn too_many_inputs_panics() {
    game(3).advance(&[StepInput::default(); 4]);
}

// Test 9 : classement vide ; step() vaut 0 puis 1.
#[test]
fn ranking_is_empty_and_steps_count_from_zero() {
    let mut g = game(2);
    assert_eq!(g.step(), 0);
    assert!(g.ranking().is_empty());
    advance(&mut g, StepInput::default());
    assert_eq!(g.step(), 1);
    assert!(g.ranking().is_empty());
}

#[test]
fn players_start_at_spawn_standing_still() {
    let g = game(MAX_PLAYERS);
    let spawn = g.arena().spawn;
    for slot in 0..MAX_PLAYERS {
        let v = g.view(slot);
        assert_eq!(v.pos, spawn);
        assert_eq!(v.prev_pos, spawn);
        assert_eq!(v.vel, Vec2::default());
        assert_eq!(
            v.body_size,
            Vec2 {
                x: BODY_WIDTH,
                y: BODY_HEIGHT
            }
        );
        assert_eq!(v.facing, Facing::Right);
        assert_eq!(v.pose, Pose::Idle);
        assert_eq!(v.pose_since, 0);
        assert_eq!(v.landed_at, 0);
        assert_eq!(v.dash_dir, Direction::default());
        assert_eq!(v.dash_cooldown, 0);
        assert_eq!(v.dash_refused_at, 0);
        assert_eq!(v.dash_early_at, 0);
    }
}

// Test 10 : à vitesse constante, pos - prev_pos = 2 304 et prev_pos = pos du pas précédent ;
// à la réapparition, prev_pos == pos.
#[test]
fn constant_speed_moves_2304_units_per_step() {
    let cases = [
        (
            dir(Horizontal::Right, Vertical::None),
            2304,
            0,
            Facing::Right,
        ),
        (
            dir(Horizontal::Left, Vertical::Up),
            -2304,
            -2304,
            Facing::Left,
        ),
        (dir(Horizontal::None, Vertical::Up), 0, -2304, Facing::Right),
    ];
    for (direction, dx, dy, facing) in cases {
        // On the track, nothing stands in the way for 20 steps.
        let mut g = Sandbox::new(2, 7, ArenaId::TestTrack);
        let held = StepInput {
            direction,
            ..StepInput::default()
        };
        for _ in 0..20 {
            let before = g.view(0).pos;
            advance(&mut g, held);
            let v = g.view(0);
            assert_eq!(v.prev_pos, before);
            assert_eq!(v.pos.x - v.prev_pos.x, dx);
            assert_eq!(v.pos.y - v.prev_pos.y, dy);
            assert_eq!(v.vel.x, dx * 60);
            assert_eq!(v.vel.y, dy * 60);
            assert_eq!(v.facing, facing);
            // Slot 1 has no input and stays put.
            assert_eq!(g.view(1).pos, g.arena().spawn);
        }
    }
}

#[test]
fn respawn_leaves_nothing_to_interpolate() {
    let mut g = game(1);
    let run_left = StepInput {
        direction: dir(Horizontal::Left, Vertical::Up),
        ..StepInput::default()
    };
    for _ in 0..30 {
        advance(&mut g, run_left);
    }
    // Fills every field that the respawn must clear.
    advance(&mut g, dash(Direction::default()));
    advance(&mut g, dash(Direction::default()));
    advance(&mut g, dash(dir(Horizontal::None, Vertical::Down)));
    while g.view(0).pose != Pose::Land {
        advance(
            &mut g,
            StepInput {
                action: PRESS,
                ..StepInput::default()
            },
        );
    }
    let before = g.view(0);
    assert_ne!(before.pos, g.arena().spawn);
    assert_ne!(before.landed_at, 0);
    assert_ne!(before.dash_refused_at, 0);
    assert_ne!(before.dash_early_at, 0);

    advance(
        &mut g,
        StepInput {
            direction: dir(Horizontal::Left, Vertical::None),
            jump: PRESS,
            ..StepInput::default()
        },
    );
    let v = g.view(0);
    assert_eq!(v.pos, g.arena().spawn);
    assert_eq!(v.prev_pos, v.pos);
    assert_eq!(v.vel, Vec2::default());
    assert_eq!(v.facing, Facing::Right);
    assert_eq!(v.pose, Pose::Idle);
    assert_eq!(v.pose_since, g.step());
    assert_eq!(v.landed_at, 0);
    assert_eq!(v.dash_refused_at, 0);
    assert_eq!(v.dash_early_at, 0);
    assert_eq!(v.dash_cooldown, 0);
    assert_eq!(v.dash_dir, Direction::default());
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.min.x < b.max.x && b.min.x < a.max.x && a.min.y < b.max.y && b.min.y < a.max.y
}

fn body(v: &PlayerView) -> Rect {
    Rect {
        min: Vec2 {
            x: v.pos.x - v.body_size.x / 2,
            y: v.pos.y - v.body_size.y,
        },
        max: Vec2 {
            x: v.pos.x + v.body_size.x / 2,
            y: v.pos.y,
        },
    }
}

// Pas factice de la tâche 4 : la boîte reste dans le cadre et n'entre jamais dans un solide.
#[test]
fn box_stays_inside_frame_and_out_of_solids() {
    for arena in [ArenaId::TestArena, ArenaId::TestTrack] {
        let mut g = Sandbox::new(1, 7, arena);
        let frame = g.arena().frame;
        let corners = [
            dir(Horizontal::Left, Vertical::Up),
            dir(Horizontal::Right, Vertical::Down),
            dir(Horizontal::Left, Vertical::Down),
            dir(Horizontal::Right, Vertical::Up),
        ];
        for direction in corners {
            for _ in 0..1000 {
                advance(
                    &mut g,
                    StepInput {
                        direction,
                        ..StepInput::default()
                    },
                );
                let v = g.view(0);
                let b = body(&v);
                assert!(b.min.x >= frame.min.x && b.max.x <= frame.max.x);
                assert!(b.min.y >= frame.min.y && b.max.y <= frame.max.y);
                for solid in g.arena().solids {
                    assert!(!overlaps(b, *solid), "{arena:?}: {b:?} in {solid:?}");
                }
            }
        }
    }
    // On the track, pressed against the top right corner, then onto the floor at the right end.
    let mut g = Sandbox::new(1, 7, ArenaId::TestTrack);
    let frame = g.arena().frame;
    for direction in [
        dir(Horizontal::Right, Vertical::Up),
        dir(Horizontal::None, Vertical::Down),
    ] {
        for _ in 0..1000 {
            advance(
                &mut g,
                StepInput {
                    direction,
                    ..StepInput::default()
                },
            );
        }
    }
    assert_eq!(
        g.view(0).pos,
        Vec2 {
            x: frame.max.x - BODY_WIDTH / 2,
            y: g.arena().spawn.y
        }
    );
}

#[test]
fn action_cycles_through_poses() {
    let mut g = game(1);
    let action = StepInput {
        action: PRESS,
        ..StepInput::default()
    };
    let order = [
        Pose::Run,
        Pose::Jump,
        Pose::DoubleJump,
        Pose::Fall,
        Pose::Land,
        Pose::Dash,
        Pose::Slide,
        Pose::WallSlide,
        Pose::WallJump,
        Pose::Ceiling,
        Pose::Idle,
    ];
    for expected in order {
        advance(&mut g, StepInput::default());
        advance(&mut g, action);
        let v = g.view(0);
        assert_eq!(v.pose, expected);
        assert_eq!(v.pose_since, g.step());
        let height = if expected == Pose::Slide {
            SLIDE_HEIGHT
        } else {
            BODY_HEIGHT
        };
        assert_eq!(
            v.body_size,
            Vec2 {
                x: BODY_WIDTH,
                y: height
            }
        );
        if expected == Pose::Land {
            assert_eq!(v.landed_at, g.step());
        }
    }
    // Land was reached at step 10, and holding the button does nothing.
    let held = StepInput {
        action: HOLD,
        ..StepInput::default()
    };
    advance(&mut g, held);
    assert_eq!(g.view(0).pose, Pose::Idle);
    assert_eq!(g.view(0).landed_at, 10);
}

// Test 11 : dash au pas 300, refusé au 389 (dash_early_at = 389, dash_refused_at
// inchangé), accepté au 390.
#[test]
fn dash_cooldown_lasts_ninety_steps() {
    let mut g = game(1);
    advance_to(&mut g, 299);
    advance(&mut g, dash(dir(Horizontal::Left, Vertical::Up)));
    assert_eq!(g.step(), 300);
    let v = g.view(0);
    assert_eq!(v.dash_cooldown, DASH_COOLDOWN_STEPS - 1);
    assert_eq!(v.dash_dir, dir(Horizontal::Left, Vertical::Up));

    advance_to(&mut g, 388);
    assert_eq!(g.view(0).dash_cooldown, 1);

    advance(&mut g, dash(dir(Horizontal::Right, Vertical::None)));
    assert_eq!(g.step(), 389);
    let v = g.view(0);
    assert_eq!(v.dash_early_at, 389);
    assert_eq!(v.dash_refused_at, 0);
    assert_eq!(v.dash_cooldown, 0);
    assert_eq!(v.dash_dir, dir(Horizontal::Left, Vertical::Up));

    advance(&mut g, dash(dir(Horizontal::Right, Vertical::None)));
    assert_eq!(g.step(), 390);
    let v = g.view(0);
    assert_eq!(v.dash_early_at, 389);
    assert_eq!(v.dash_cooldown, DASH_COOLDOWN_STEPS - 1);
    assert_eq!(v.dash_dir, dir(Horizontal::Right, Vertical::None));
}

#[test]
fn dash_without_direction_follows_facing() {
    let mut g = game(1);
    advance(
        &mut g,
        StepInput {
            direction: dir(Horizontal::Left, Vertical::None),
            ..StepInput::default()
        },
    );
    advance(&mut g, dash(Direction::default()));
    assert_eq!(g.view(0).dash_dir, dir(Horizontal::Left, Vertical::None));
}

// Test 12 : les deux numéros de refus restent aux pas suivants, et une resimulation
// depuis un clone redonne les mêmes.
#[test]
fn refusal_steps_persist_and_resimulate_identically() {
    let script = |g: &mut Sandbox| {
        let step = g.step() + 1;
        let input = match step {
            5 | 20 => dash(Direction::default()),
            12 => dash(dir(Horizontal::None, Vertical::Down)),
            _ => StepInput::default(),
        };
        advance(g, input);
    };

    let mut g = game(2);
    for _ in 0..4 {
        script(&mut g);
    }
    let saved = g.clone();
    while g.step() < 60 {
        script(&mut g);
        let v = g.view(0);
        let step = g.step();
        assert_eq!(v.dash_refused_at, if step >= 12 { 12 } else { 0 });
        assert_eq!(v.dash_early_at, if step >= 20 { 20 } else { 0 });
        // A refused dash with Down does not start the cooldown again.
        if step == 12 {
            assert_eq!(v.dash_cooldown, DASH_COOLDOWN_STEPS - 1 - 7);
        }
    }

    let mut again = saved;
    while again.step() < 60 {
        script(&mut again);
    }
    assert_eq!(again.view(0).dash_refused_at, 12);
    assert_eq!(again.view(0).dash_early_at, 20);
    assert_eq!(again, g);
    assert_eq!(again.checksum(), g.checksum());
}

// Test 13, critères 30 et 32 : dimensions des deux arènes, boîte de départ libre, posée
// sur un solide et entière dans frame, limites de mort autour du cadre.
#[test]
fn arenas_have_their_dimensions() {
    for (id, width) in [(ArenaId::TestArena, 1417), (ArenaId::TestTrack, 4000)] {
        let arena = id.data();
        let frame = arena.frame;
        assert_eq!(frame.min, Vec2 { x: 0, y: 0 });
        assert_eq!(
            frame.max,
            Vec2 {
                x: px(width),
                y: px(797)
            }
        );
        assert_eq!(arena.bounds, frame);

        for solid in arena.solids {
            assert!(solid.min.x >= frame.min.x && solid.max.x <= frame.max.x);
            assert!(solid.min.y >= frame.min.y && solid.max.y <= frame.max.y);
            assert!(solid.min.x < solid.max.x && solid.min.y < solid.max.y);
        }

        let spawn = arena.spawn;
        let start = Rect {
            min: Vec2 {
                x: spawn.x - BODY_WIDTH / 2,
                y: spawn.y - BODY_HEIGHT,
            },
            max: Vec2 {
                x: spawn.x + BODY_WIDTH / 2,
                y: spawn.y,
            },
        };
        assert!(start.min.x >= frame.min.x && start.max.x <= frame.max.x);
        assert!(start.min.y >= frame.min.y && start.max.y <= frame.max.y);
        assert!(arena.solids.iter().all(|s| !overlaps(start, *s)));
        assert!(
            arena
                .solids
                .iter()
                .any(|s| s.min.y == spawn.y && s.min.x < start.max.x && start.min.x < s.max.x)
        );

        let g = Sandbox::new(1, 0, id);
        assert!(std::ptr::eq(g.arena(), arena));
    }
    assert_eq!(ArenaId::TestTrack.data().spawn.x, px(200));
}
