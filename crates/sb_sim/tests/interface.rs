//! Interface publique de `sb_sim` (ADR 0006, tests 7 à 13), adaptée au vrai mouvement de la tâche 5.

use sb_sim::{
    ArenaId, BODY_HEIGHT, BODY_WIDTH, Button, DASH_COOLDOWN_STEPS, Direction, Facing, Horizontal,
    MAX_PLAYERS, MiniGame, PlayerView, Pose, Rect, SLIDE_HEIGHT, Sabre, Sandbox, StepInput,
    UNITS_PER_PIXEL, Vec2, Vertical,
};

const PRESS: Button = Button {
    pressed: true,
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
    // 2 directions and 4 buttons of 2 booleans (the parry since ADR 0013).
    assert_eq!(std::mem::size_of::<StepInput>(), 10);
    let none = StepInput::default();
    assert_eq!(none.direction, dir(Horizontal::None, Vertical::None));
    for b in [none.jump, none.action, none.defense, none.parry] {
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

// Test 10, adapté à la tâche 5 : à pleine vitesse (540 px/s, atteinte à l'image 3),
// pos - prev_pos = 2 304 et prev_pos = pos du pas précédent ; à la réapparition, prev_pos == pos.
#[test]
fn constant_speed_moves_2304_units_per_step() {
    for (horizontal, dx, facing) in [
        (Horizontal::Right, 2304, Facing::Right),
        (Horizontal::Left, -2304, Facing::Left),
    ] {
        // On the track, nothing stands in the way for 20 steps.
        let mut g = Sandbox::new(2, 7, ArenaId::TestTrack);
        let held = StepInput {
            direction: dir(horizontal, Vertical::Up),
            ..StepInput::default()
        };
        for step in 1..=20 {
            let before = g.view(0).pos;
            advance(&mut g, held);
            let v = g.view(0);
            assert_eq!(v.prev_pos, before);
            assert_eq!(v.pos.y, v.prev_pos.y, "Up alone does not move");
            if step >= 4 {
                assert_eq!(v.pos.x - v.prev_pos.x, dx);
                assert_eq!(v.vel, Vec2 { x: dx * 60, y: 0 });
            }
            assert_eq!((v.facing, v.pose), (facing, Pose::Run));
            // Slot 1 has no input and stays put.
            assert_eq!(g.view(1).pos, g.arena().spawn);
        }
    }
}

// À la réapparition, tout revient à l'état du premier pas et il n'y a rien à interpoler,
// quelles que soient les entrées du pas. Dans l'arène de test : un atterrissage, un dash refusé
// faute de place sous la dalle basse, un dash vers le haut par-dessus le mur isolé et un appui
// pendant sa recharge, puis une chute dans le vide.
#[test]
fn respawn_leaves_nothing_to_interpolate() {
    let mut g = game(1);
    let spawn = g.arena().spawn;
    let tap = Button {
        pressed: true,
        held: false,
    };
    let right = |vertical| StepInput {
        direction: dir(Horizontal::Right, vertical),
        ..StepInput::default()
    };
    advance(
        &mut g,
        StepInput {
            jump: tap,
            ..StepInput::default()
        },
    );
    while g.view(0).landed_at == 0 {
        advance(&mut g, StepInput::default());
    }
    // Slide under the low slab, Down held, and press the dash there: refused for lack of room.
    while g.view(0).dash_refused_at == 0 {
        let v = g.view(0);
        let mut input = right(Vertical::Down);
        input.defense.pressed = v.pose == Pose::Slide && v.pos.x > px(440);
        advance(&mut g, input);
        assert!(g.step() < 100, "never under the slab");
    }
    assert_eq!(
        g.view(0).dash_cooldown,
        0,
        "a refusal does not use the cooldown"
    );
    // On to the right, Down let go, then stop between the corner and the lone wall.
    while g.view(0).pos.x < px(1140) {
        advance(&mut g, right(Vertical::None));
    }
    while g.view(0).vel.x != 0 {
        advance(&mut g, StepInput::default());
    }
    // Jump straight up; at the apex, dash up, then press the dash again during its cooldown.
    advance(
        &mut g,
        StepInput {
            jump: tap,
            ..StepInput::default()
        },
    );
    while g.view(0).vel.y < 0 {
        advance(&mut g, StepInput::default());
    }
    advance(&mut g, dash(dir(Horizontal::None, Vertical::Up)));
    advance(&mut g, dash(Direction::default()));
    let before = g.view(0);
    assert_ne!(before.landed_at, 0);
    assert_ne!(before.dash_refused_at, 0);
    assert_ne!(before.dash_early_at, 0);
    assert_ne!(before.dash_cooldown, 0);
    assert_eq!(before.pose, Pose::Dash);

    let everything = StepInput {
        direction: dir(Horizontal::Left, Vertical::Down),
        jump: PRESS,
        action: PRESS,
        defense: PRESS,
        parry: PRESS,
    };
    // Over the lone wall to the right, then down into the void. Above it, the double jump is
    // spent, far from any wall: no jump can save the stickman any more.
    let mut spent = false;
    loop {
        let input = if g.view(0).pos.x < px(1290) {
            right(Vertical::None)
        } else if !spent {
            spent = true;
            StepInput {
                jump: tap,
                ..StepInput::default()
            }
        } else {
            StepInput::default()
        };
        let mut next = g.clone();
        advance(&mut next, input);
        if next.view(0).pos == spawn {
            assert_ne!(g.view(0).dash_cooldown, 0);
            advance(&mut g, everything);
            break;
        }
        if input.jump.pressed {
            assert_eq!(next.view(0).pose, Pose::DoubleJump);
        }
        g = next;
        assert!(g.step() < 400, "never fell into the void");
    }
    let v = g.view(0);
    assert_eq!(v.pos, spawn);
    assert_eq!(v.prev_pos, v.pos);
    assert_eq!(v.vel, Vec2::default());
    assert_eq!(v.body_size.y, BODY_HEIGHT);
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

// Course et sauts dans tous les sens : la boîte n'entre jamais dans un solide, et chaque pas
// part de la position du pas précédent, sauf une réapparition, qui repart du départ.
#[test]
fn box_never_enters_a_solid() {
    for arena in [ArenaId::TestArena, ArenaId::TestTrack] {
        let mut g = Sandbox::new(1, 7, arena);
        let spawn = g.arena().spawn;
        let mut respawns = 0;
        for step in 1..=4000u32 {
            let horizontal = match (step / 150) % 4 {
                0 | 1 => Horizontal::Right,
                2 => Horizontal::Left,
                _ => Horizontal::None,
            };
            let jump = Button {
                pressed: step % 23 == 0 || step % 37 == 0,
                held: step % 23 < 10,
            };
            let before = g.view(0).pos;
            advance(
                &mut g,
                StepInput {
                    direction: dir(horizontal, Vertical::None),
                    jump,
                    ..StepInput::default()
                },
            );
            let v = g.view(0);
            if v.prev_pos != before {
                assert_eq!((v.prev_pos, v.pos, v.pose_since), (spawn, spawn, g.step()));
                respawns += 1;
            }
            for solid in g.arena().solids {
                assert!(!overlaps(body(&v), *solid), "{arena:?}: {v:?} in {solid:?}");
            }
        }
        assert!(respawns > 0, "{arena:?}");
    }
}

// Poses de la tâche 5, vues par Godot : arrêt, course, saut, chute, atterrissage.
#[test]
fn poses_follow_the_movement() {
    let mut g = game(1);
    assert_eq!(g.view(0).pose, Pose::Idle);
    advance(
        &mut g,
        StepInput {
            direction: dir(Horizontal::Right, Vertical::None),
            ..StepInput::default()
        },
    );
    assert_eq!((g.view(0).pose, g.view(0).pose_since), (Pose::Run, 1));
    advance(
        &mut g,
        StepInput {
            jump: Button {
                pressed: true,
                held: false,
            },
            ..StepInput::default()
        },
    );
    assert_eq!((g.view(0).pose, g.view(0).pose_since), (Pose::Jump, 2));
    let mut seen = vec![Pose::Jump];
    while g.view(0).landed_at == 0 {
        advance(&mut g, StepInput::default());
        let pose = g.view(0).pose;
        if seen.last() != Some(&pose) {
            seen.push(pose);
        }
    }
    assert_eq!(seen, [Pose::Jump, Pose::Fall, Pose::Land]);
    assert_eq!(g.view(0).landed_at, g.step());
    // Action has no effect on the pose any more.
    advance(
        &mut g,
        StepInput {
            action: PRESS,
            ..StepInput::default()
        },
    );
    assert_eq!(g.view(0).pose, Pose::Land);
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

// Test 12 : les numéros de refus restent aux pas suivants, et une resimulation depuis un
// clone redonne les mêmes. Depuis la tâche 7a, le vrai refus faute de place : glissade sous la
// dalle basse de l'arène (Bas et Droite tenus dès le pas 1, glissade au pas 4), dash pressé
// dessous aux pas 15 et 20, refusé sans consommer la recharge ; accepté au pas 45, une fois
// sorti ; pressé pendant la recharge au pas 50.
#[test]
fn refusal_steps_persist_and_resimulate_identically() {
    let script = |g: &mut Sandbox| {
        let step = g.step() + 1;
        let slide = dir(Horizontal::Right, Vertical::Down);
        let input = match step {
            15 | 20 | 45 => dash(slide),
            50 => dash(Direction::default()),
            ..45 => StepInput {
                direction: slide,
                ..StepInput::default()
            },
            _ => StepInput::default(),
        };
        advance(g, input);
    };

    let mut g = game(2);
    for _ in 0..4 {
        script(&mut g);
    }
    assert_eq!(g.view(0).pose, Pose::Slide);
    assert_eq!(g.view(0).body_size.y, SLIDE_HEIGHT);
    let saved = g.clone();
    while g.step() < 60 {
        script(&mut g);
        let v = g.view(0);
        let step = g.step();
        let refused = match step {
            0..15 => 0,
            15..20 => 15,
            _ => 20,
        };
        assert_eq!(v.dash_refused_at, refused, "{step}");
        assert_eq!(v.dash_early_at, if step >= 50 { 50 } else { 0 }, "{step}");
        if step < 45 {
            // Refusals for lack of room do not use the cooldown.
            assert_eq!(v.dash_cooldown, 0, "{step}");
        }
        if step == 15 || step == 20 {
            assert_eq!(v.pose, Pose::Slide);
        }
        if step == 45 {
            assert_eq!(v.pose, Pose::Dash);
            assert_eq!(v.dash_cooldown, DASH_COOLDOWN_STEPS - 1);
        }
    }

    let mut again = saved;
    while again.step() < 60 {
        script(&mut again);
    }
    assert_eq!(again.view(0).dash_refused_at, 20);
    assert_eq!(again.view(0).dash_early_at, 50);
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

// Spec 013, tâche 2 : le bac à sable et le Sabre gardent les valeurs par défaut du contrat,
// entrée vide et toujours actif, sans vérifier l'emplacement.
#[test]
fn the_sandbox_and_the_sabre_keep_the_default_bot_and_activity() {
    fn check(mut game: impl MiniGame, players: usize) {
        let run = StepInput {
            jump: PRESS,
            action: PRESS,
            ..StepInput::default()
        };
        for step in 0..=120 {
            assert_eq!(game.step(), step);
            for slot in [0, players - 1, players, usize::MAX] {
                assert_eq!(game.bot_input(slot), StepInput::default(), "slot {slot}");
                assert!(game.is_active(slot), "slot {slot}");
            }
            game.advance(&vec![run; players]);
        }
    }
    check(game(MAX_PLAYERS), MAX_PLAYERS);
    check(Sabre::new(2, 7), 2);
}
