//! Tests des tâches 10 et 11 de la spec 007 (critères 20 à 25, ADR 0023 point 12). Les parcours
//! faits sur mesure passent par `run_step` ; les autres tests par `advance`, sur le parcours de
//! test.

extern crate std;

use alloc::boxed::Box;
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;
use core::mem::size_of;
use std::panic::catch_unwind;

use super::*;
use crate::arena::Arena;
use crate::course::Side;
use crate::geom::Vec2;
use crate::input::{Button, Direction, Horizontal, Vertical};
use crate::movement::{DASH_SPEED, JUMP_SPEED, RUN_SPEED};
use crate::player::{BODY_HEIGHT, BODY_WIDTH, Facing, Pose, SLIDE_HEIGHT};

const PX: i32 = crate::UNITS_PER_PIXEL;
const HALF: i32 = BODY_WIDTH / 2;
const N: Horizontal = Horizontal::None;
const R: Horizontal = Horizontal::Right;
const PRESS: Button = Button {
    pressed: true,
    held: true,
};
const HOLD: Button = Button {
    pressed: false,
    held: true,
};
const OFF: Button = Button {
    pressed: false,
    held: false,
};

fn idle() -> StepInput {
    StepInput::default()
}

fn to(horizontal: Horizontal, vertical: Vertical) -> StepInput {
    StepInput {
        direction: Direction {
            horizontal,
            vertical,
        },
        ..idle()
    }
}

fn run_right() -> StepInput {
    to(R, Vertical::None)
}

/// Every button in the state `button`, with a direction.
fn all(button: Button, horizontal: Horizontal, vertical: Vertical) -> StepInput {
    StepInput {
        jump: button,
        action: button,
        defense: button,
        parry: button,
        ..to(horizontal, vertical)
    }
}

fn new_run() -> Parkour {
    Parkour::new(1, SOLO_SEED, CourseId::Test)
}

fn at(x: i32, y: i32) -> Vec2 {
    Vec2 { x, y }
}

fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
    Rect {
        min: at(x0, y0),
        max: at(x1, y1),
    }
}

/// Puts the runner at `pos`, still, its contacts detected.
fn place(game: &mut Parkour, pos: Vec2, solids: &[Rect]) {
    let p = &mut game.runner;
    (p.pos, p.prev_pos, p.vel) = (pos, pos, Vec2::default());
    (p.rem_x, p.rem_y) = (0, 0);
    detect_surfaces(p, &Obstacles { solids });
}

/// A random but plausible input: directions held for a while, some presses.
fn draw_input(rng: &mut Rng, last: &StepInput) -> StepInput {
    let mut input = *last;
    if rng.below(12) == 0 {
        input.direction.horizontal = [N, Horizontal::Left, R, R][rng.below(4) as usize];
    }
    if rng.below(12) == 0 {
        input.direction.vertical =
            [Vertical::None, Vertical::Up, Vertical::Down][rng.below(3) as usize];
    }
    for button in [&mut input.jump, &mut input.defense] {
        let held = if rng.below(8) == 0 {
            !button.held
        } else {
            button.held
        };
        *button = Button {
            pressed: held && !button.held,
            held,
        };
    }
    input
}

/// Course without anything but `solids` and `spikes`, inside `bounds`.
fn course(solids: Vec<Rect>, spikes: &[Rect], bounds: Rect) -> Course {
    let spikes: Vec<Spikes> = spikes
        .iter()
        .map(|&zone| Spikes {
            zone,
            side: Side::Up,
        })
        .collect();
    let test = CourseId::Test.data();
    Course {
        name: "made to measure",
        print: 0,
        arena: Arena {
            frame: bounds,
            solids: Box::leak(solids.into_boxed_slice()),
            spawn: test.arena.spawn,
            bounds,
        },
        spikes: Box::leak(spikes.into_boxed_slice()),
        gates: &[],
        finish: test.finish,
    }
}

/// Bounds that nothing leaves.
const WIDE: Rect = Rect {
    min: Vec2 {
        x: -100_000 * PX,
        y: -100_000 * PX,
    },
    max: Vec2 {
        x: 100_000 * PX,
        y: 100_000 * PX,
    },
};

/// `advance` on a course made to measure.
fn advance_on(game: &mut Parkour, input: &StepInput, course: &Course) {
    assert_eq!(game.status, RunStatus::Running);
    game.step += 1;
    game.run_step(input, course);
}

// --- Critère 20 : création, kit, état et somme ---

#[test]
fn a_new_run_stands_at_the_start_of_its_course() {
    let game = new_run();
    let data = CourseId::Test.data();
    assert!(core::ptr::eq(game.course(), data));
    assert_eq!(game.step(), 0);
    let view = game.player_view();
    assert_eq!(view.pos, at(120 * PX, 781 * PX));
    assert_eq!(view.prev_pos, view.pos);
    assert_eq!((view.facing, view.pose), (Facing::Right, Pose::Idle));
    assert!(game.runner.on_ground, "contacts are detected at creation");
    assert_eq!(
        game.run_view(),
        RunView {
            status: RunStatus::Running,
            elapsed_ms: 0,
            gates_passed: 0,
            gate_ms: [0; MAX_GATES],
        }
    );
    assert_eq!(game.ranking(), Vec::<u8>::new());
}

#[test]
#[should_panic(expected = "the parkour takes one player")]
fn no_player_panics() {
    Parkour::new(0, 0, CourseId::Test);
}

#[test]
#[should_panic(expected = "the parkour takes one player")]
fn two_players_panic() {
    Parkour::new(2, 0, CourseId::Test);
}

#[test]
fn a_step_takes_exactly_one_input() {
    for inputs in [vec![], vec![idle(); 2]] {
        let panicked = catch_unwind(|| new_run().advance(&inputs)).is_err();
        assert!(panicked, "{} inputs", inputs.len());
    }
}

/// Plays `steps` steps from `game` on the test course, and the kit alone beside it: same runner
/// at every step. Returns the runner after each step, the start first.
fn play_beside_the_kit(
    mut game: Parkour,
    steps: usize,
    script: impl Fn(u32, &PlayerState) -> StepInput,
) -> Vec<PlayerState> {
    let obstacles = Obstacles {
        solids: game.course().arena.solids,
    };
    let mut kit = game.runner.clone();
    let mut rec = vec![kit.clone()];
    for _ in 0..steps {
        let step = game.step() + 1;
        let input = script(step, &game.runner);
        game.advance(&[input]);
        move_player(&mut kit, &input, step, &obstacles, SHEET_TUNING);
        assert_eq!(game.runner, kit, "step {step}");
        assert_eq!(game.status, RunStatus::Running);
        rec.push(kit.clone());
    }
    rec
}

// Dash au pas 1, saut au pas 5 : le dash-saut garde la vitesse du dash.
#[test]
fn a_dash_jump_is_the_one_of_the_kit() {
    let rec = play_beside_the_kit(new_run(), 30, |step, _| StepInput {
        defense: if step == 1 { PRESS } else { OFF },
        jump: if step >= 5 {
            Button {
                pressed: step == 5,
                held: true,
            }
        } else {
            OFF
        },
        ..run_right()
    });
    assert_eq!((rec[4].pose, rec[4].vel.x), (Pose::Dash, DASH_SPEED));
    assert_eq!((rec[5].pose, rec[5].dash_left), (Pose::Jump, 0));
    assert!(rec[5].vel.x > 3 * RUN_SPEED / 2 && rec[5].vel.y < 0);
    let frozen = [4, 5, 15, 30].map(|step: usize| (rec[step].pos.x, rec[step].pos.y));
    assert_eq!(
        frozen,
        [
            (58_026, 199_936),
            (64_810, 195_224),
            (127_957, 160_621),
            (206_677, 150_472)
        ]
    );
}

// Saut au pas 6 en courant, atterrissage au pas L, saut au pas L + 1 : départ à + 8 %.
#[test]
fn a_bunnyhop_is_the_one_of_the_kit() {
    let rec = play_beside_the_kit(new_run(), 70, |step, p| {
        let again = p.landed_at != 0 && step == p.landed_at + 1;
        StepInput {
            jump: if step == 6 || again { PRESS } else { OFF },
            ..run_right()
        }
    });
    let landing = (1..rec.len())
        .find(|&step| rec[step].landed_at != 0)
        .expect("it lands");
    assert_eq!(rec[landing].vel.x, RUN_SPEED);
    assert_eq!(rec[landing + 1].vel.x, RUN_SPEED * 108 / 100);
    let frozen = [6, landing, landing + 1, 70].map(|step| (step, rec[step].pos.x, rec[step].pos.y));
    assert_eq!(
        frozen,
        [
            (6, 41_088, 195_224),
            (48, 137_856, 199_936),
            (49, 140_344, 195_224),
            (70, 192_598, 148_839)
        ]
    );
}

// Sous le bloc en hauteur (dessous à 505 px, 276 px au-dessus du sol) : saut tenu, la tête au
// plafond, puis course accrochée vers la droite.
#[test]
fn a_ceiling_hang_is_the_one_of_the_kit() {
    let mut game = new_run();
    place(
        &mut game,
        at(1470 * PX, 781 * PX),
        CourseId::Test.data().arena.solids,
    );
    assert!(game.runner.on_ground);
    let rec = play_beside_the_kit(game, 40, |step, _| StepInput {
        jump: Button {
            pressed: step == 1,
            held: true,
        },
        ..to(if step > 15 { R } else { N }, Vertical::None)
    });
    let hang = (1..rec.len())
        .find(|&step| rec[step].hanging)
        .expect("it hangs");
    assert!(rec[hang..].iter().all(|p| p.pose == Pose::Ceiling));
    assert!(rec[hang..].iter().all(|p| p.pos.y == (505 + 96) * PX));
    let frozen = [hang, 20, 40].map(|step| (step, rec[step].pos.x));
    assert_eq!(frozen, [(16, 376_608), (20, 382_101), (40, 414_528)]);
}

// ADR 0023, point 2 : 256 octets au plus, sans rien hors de l'état.
#[test]
fn the_state_fits_in_256_bytes() {
    let size = size_of::<Parkour>();
    std::println!("Parkour: {size} bytes");
    assert!(size <= 256, "{size} bytes");
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// A state where the numbers of every field of `Parkour` are recognizable.
fn numbered() -> Parkour {
    let mut game = Parkour::new(1, 0x0102_0304_0506_0708, CourseId::Test);
    game.step = 0x1122_3344;
    game.status = RunStatus::OutOfBounds;
    game.time_ms = 0x0001_e240;
    game.gates_passed = 3;
    game.gate_ms = [1, 0x0203, 0x0405_0607, -1, 0];
    game
}

// Somme = FNV-1a des octets écrits à la main, dans l'ordre du point 2. Le stickman est celui du
// départ.
#[test]
fn checksum_matches_hand_written_bytes() {
    #[rustfmt::skip]
    let bytes: [u8; 104] = [
        0x44, 0x33, 0x22, 0x11,                         // step
        0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01, // rng
        0x00, 0x78, 0x00, 0x00, 0x00, 0x0d, 0x03, 0x00, // prev_pos (120, 781) px
        0x00, 0x78, 0x00, 0x00, 0x00, 0x0d, 0x03, 0x00, // pos
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // vel
        0x00, 0x00, 0x00, 0x00,                         // pose_since
        0x00, 0x00, 0x00, 0x00,                         // landed_at
        0x00, 0x00, 0x00, 0x00,                         // dash_refused_at
        0x00, 0x00, 0x00, 0x00,                         // dash_early_at
        0x01,                                           // facing
        0x00,                                           // pose
        0x00, 0x00,                                     // dash_dir
        0x00,                                           // dash_cooldown
        0x00, 0x00,                                     // rem_x, rem_y
        0x01, 0x00, 0x00, 0x00,                         // contacts
        0x00, 0x00, 0x00,                               // coyote, buffer, apex
        0x01,                                           // double_jump_ready
        0x00,                                           // dash_left
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00,             // slide
        0x00,                                           // wall_jump_left
        0x00,                                           // hanging
        0x3c,                                           // hang_left
        0xff,                                           // course
        0x03,                                           // status
        0x40, 0xe2, 0x01, 0x00,                         // time_ms
        0x03,                                           // gates_passed
        0x01, 0x00, 0x00, 0x00,                         // gate_ms
        0x03, 0x02, 0x00, 0x00,
        0x07, 0x06, 0x05, 0x04,
        0xff, 0xff, 0xff, 0xff,
        0x00, 0x00, 0x00, 0x00,
    ];
    assert_eq!(numbered().checksum(), fnv1a(&bytes));
}

// Changer un seul champ change la somme. `course` n'a qu'un numéro possible pour l'instant : seul
// le test des octets le garde. Les champs du stickman ont le leur dans `sandbox.rs`.
#[test]
fn every_field_changes_the_checksum() {
    type Change = (&'static str, fn(&mut Parkour));
    let base = numbered();
    // Un champ ajouté ne compile plus ici tant qu'il n'a pas sa ligne plus bas.
    let Parkour {
        step: _,
        rng: _,
        runner: _,
        course: _,
        status: _,
        time_ms: _,
        gates_passed: _,
        gate_ms: _,
    } = &base;
    let changes: [Change; 11] = [
        ("step", |g| g.step += 1),
        ("rng", |g| g.rng = Rng::from_seed(43)),
        ("runner, first field", |g| g.runner.prev_pos.x += 1),
        ("runner, last field", |g| g.runner.hang_left -= 1),
        ("status", |g| g.status = RunStatus::Spiked),
        ("time_ms", |g| g.time_ms += 1),
        ("gates_passed", |g| g.gates_passed += 1),
        ("gate_ms[0]", |g| g.gate_ms[0] += 1),
        ("gate_ms[1]", |g| g.gate_ms[1] += 1),
        ("gate_ms[3]", |g| g.gate_ms[3] += 1),
        ("gate_ms[4]", |g| g.gate_ms[4] += 1),
    ];
    for (name, change) in changes {
        let mut game = base.clone();
        change(&mut game);
        assert_ne!(game.checksum(), base.checksum(), "{name}");
    }
}

// Déterminisme : même graine et mêmes entrées, même somme à chaque pas ; une partie reprise d'un
// état sauvegardé donne celles d'une partie jouée d'une traite. À graine de jeu égale, d'autres
// entrées donnent d'autres sommes alors que les deux essais courent encore.
#[test]
fn same_seed_and_inputs_give_the_same_sums() {
    const SAVED_AT: u32 = 20;
    /// The status and the sum after each step, then the last state.
    fn play(input_seed: u64, saves: bool) -> (Vec<(RunStatus, u64)>, Parkour) {
        let mut rng = Rng::from_seed(input_seed);
        let mut game = Parkour::new(1, 2026, CourseId::Test);
        // Away from the edge of the course, so that no run is over before the saved state.
        place(
            &mut game,
            at(400 * PX, 781 * PX),
            CourseId::Test.data().arena.solids,
        );
        let mut input = idle();
        let mut sums = Vec::new();
        for step in 0..600 {
            input = draw_input(&mut rng, &input);
            if saves && step == SAVED_AT {
                // Goes on from a saved state, after other steps were tried.
                assert_eq!(game.status, RunStatus::Running);
                let saved = game.clone();
                for _ in 0..3 {
                    game.advance(&[all(PRESS, R, Vertical::Up)]);
                }
                assert_ne!(game.runner.pos, saved.runner.pos);
                game = saved;
            }
            game.advance(&[input]);
            sums.push((game.status, game.checksum()));
        }
        (sums, game)
    }
    let mut ends = Vec::new();
    for seed in 1..=8 {
        let (sums, game) = play(seed, false);
        assert_eq!(
            (sums.clone(), game.clone()),
            play(seed, false),
            "seed {seed}"
        );
        assert_eq!(
            (sums.clone(), game.clone()),
            play(seed, true),
            "seed {seed}"
        );
        let others = play(seed + 100, false).0;
        let acted = sums.iter().zip(&others).any(|(one, other)| {
            (one.0, other.0) == (RunStatus::Running, RunStatus::Running) && one.1 != other.1
        });
        assert!(acted, "seed {seed}: the inputs change nothing");
        ends.push(game.status);
    }
    assert!(ends.contains(&RunStatus::Spiked), "{ends:?}");
}

// --- Critère 23 : piques et limites ---

/// A run in the middle of a diagonal dash through the open air, and the input that goes on.
fn flying() -> (Parkour, StepInput) {
    let mut game = new_run();
    place(&mut game, at(0, 0), &[]);
    // Diagonal dash down to the right: 19 px on each axis per step.
    let open = course(vec![], &[], WIDE);
    let input = to(R, Vertical::Down);
    advance_on(
        &mut game,
        &StepInput {
            defense: PRESS,
            ..input
        },
        &open,
    );
    advance_on(&mut game, &input, &open);
    (game, input)
}

/// The box at the end of the next step, on a course without anything.
fn next_box(game: &Parkour, input: &StepInput) -> Rect {
    let mut next = game.clone();
    advance_on(&mut next, input, &course(vec![], &[], WIDE));
    next.runner.body_box()
}

// Une unité de chevauchement en fin de pas tue au pas même ; bord à bord, non. Des quatre côtés.
#[test]
fn spikes_kill_from_one_unit_of_overlap_on_every_side() {
    let (game, input) = flying();
    let b = next_box(&game, &input);
    let (w, h) = (b.max.x - b.min.x, b.max.y - b.min.y);
    assert_eq!((w, h), (BODY_WIDTH, BODY_HEIGHT));
    // Zone of the size of the body, on each side of it, edge to edge.
    let beside = |dx: i32, dy: i32| rect(b.min.x + dx, b.min.y + dy, b.max.x + dx, b.max.y + dy);
    let cases = [
        (beside(w, 0), beside(w - 1, 0)),
        (beside(-w, 0), beside(1 - w, 0)),
        (beside(0, h), beside(0, h - 1)),
        (beside(0, -h), beside(0, 1 - h)),
    ];
    for (safe, deadly) in cases {
        // The deadly zone comes second: every zone is read.
        for (zone, status) in [(safe, RunStatus::Running), (deadly, RunStatus::Spiked)] {
            let mut next = game.clone();
            advance_on(&mut next, &input, &course(vec![], &[safe, zone], WIDE));
            assert_eq!(next.status, status, "{zone:?}");
            assert_eq!(next.runner.body_box(), b);
            // The step of the death is shown like the others.
            assert_eq!(next.runner.prev_pos, game.runner.pos);
            assert_ne!(next.runner.prev_pos, next.runner.pos);
        }
    }
}

// Sur le parcours de test, par `advance` : chute dans la fosse, mort au premier pas où les pieds
// passent sous le haut des piques (857 px), temps du pas, puis plus rien ne bouge.
#[test]
fn falling_on_the_spikes_of_the_course_ends_the_run_at_that_step() {
    let mut game = new_run();
    place(
        &mut game,
        at(880 * PX, 700 * PX),
        CourseId::Test.data().arena.solids,
    );
    while game.runner.pos.y <= 857 * PX {
        assert_eq!(game.status, RunStatus::Running);
        assert!(game.step() < 60, "it never falls");
        game.advance(&[idle()]);
    }
    let over = game.run_view();
    assert_eq!(over.status, RunStatus::Spiked);
    assert_eq!(
        over.elapsed_ms,
        i32::try_from(game.step() * 50 / 3).unwrap()
    );
    assert_ne!(game.runner.prev_pos, game.runner.pos);
    assert_eq!(game.ranking(), Vec::<u8>::new());

    // Over: only `step` and `prev_pos` still change, whatever the input.
    for _ in 0..3 {
        let mut expected = game.clone();
        expected.step += 1;
        expected.runner.prev_pos = expected.runner.pos;
        game.advance(&[all(PRESS, R, Vertical::Up)]);
        assert_eq!(game, expected);
        assert_eq!(game.run_view(), over);
    }
}

// Coin de zone frôlé en diagonale : la boîte passe dedans au milieu du pas, mais ni au début ni à
// la fin. Il ne tue pas (choix provisoire de l'ADR 0023).
#[test]
fn a_corner_brushed_in_the_middle_of_a_step_does_not_kill() {
    let (game, input) = flying();
    let before = game.runner.body_box();
    let after = next_box(&game, &input);
    // 4 × 4 px just under the feet of the start, and just left of the end.
    let zone = rect(
        after.min.x - 4 * PX,
        before.max.y,
        after.min.x,
        before.max.y + 4 * PX,
    );
    let middle = Rect::body(
        at(
            i32::midpoint(game.runner.pos.x, after.min.x + HALF),
            i32::midpoint(game.runner.pos.y, after.max.y),
        ),
        game.runner.body_size(),
    );
    assert!(middle.overlaps(&zone));
    assert!(!before.overlaps(&zone) && !after.overlaps(&zone));
    let mut next = game.clone();
    advance_on(&mut next, &input, &course(vec![], &[zone], WIDE));
    assert_eq!(next.status, RunStatus::Running);
}

// Piques dont le bas est à 48 px du sol, la hauteur d'une glissade : on passe dessous en
// glissant, bord à bord. Une unité plus bas, ou debout, on meurt.
#[test]
fn a_slide_passes_under_spikes() {
    let floor = 781 * PX;
    let bottom = floor - SLIDE_HEIGHT;
    for (slides, bottom, status) in [
        (true, bottom, RunStatus::Running),
        (true, bottom + 1, RunStatus::Spiked),
        (false, bottom, RunStatus::Spiked),
    ] {
        let course = course(
            vec![rect(0, floor, 2000 * PX, floor + 16 * PX)],
            &[rect(300 * PX, bottom - 24 * PX, 340 * PX, bottom)],
            WIDE,
        );
        let mut game = new_run();
        while game.status == RunStatus::Running && game.runner.pos.x < 400 * PX {
            let down = slides && game.runner.pos.x > 200 * PX;
            let input = to(R, if down { Vertical::Down } else { Vertical::None });
            advance_on(&mut game, &input, &course);
            assert!(game.step() < 100, "it never gets there");
        }
        assert_eq!(game.status, status, "slides: {slides}, {bottom}");
        assert_eq!(game.runner.low_box, slides);
    }
}

// Les quatre limites à une unité près : une unité de chevauchement suffit pour rester en vie.
#[test]
fn bounds_hold_to_one_unit_on_every_side() {
    let (game, input) = flying();
    let b = next_box(&game, &input);
    // Bounds that end at `inside` on one side only: one unit of the body is left in, or none.
    let wide = |change: fn(&mut Rect, i32), edge: i32| {
        let mut bounds = WIDE;
        change(&mut bounds, edge);
        bounds
    };
    let left = |edge| wide(|r, edge| r.min.x = edge, edge);
    let right = |edge| wide(|r, edge| r.max.x = edge, edge);
    let top = |edge| wide(|r, edge| r.min.y = edge, edge);
    let bottom = |edge| wide(|r, edge| r.max.y = edge, edge);
    let cases = [
        (left(b.max.x - 1), left(b.max.x)),
        (right(b.min.x + 1), right(b.min.x)),
        (top(b.max.y - 1), top(b.max.y)),
        (bottom(b.min.y + 1), bottom(b.min.y)),
    ];
    for (inside, outside) in cases {
        for (bounds, status) in [
            (inside, RunStatus::Running),
            (outside, RunStatus::OutOfBounds),
        ] {
            let mut next = game.clone();
            advance_on(&mut next, &input, &course(vec![], &[], bounds));
            assert_eq!(next.status, status, "{bounds:?}");
            // No way back to the start: the body stays where it died.
            assert_eq!(next.runner.body_box(), b);
        }
    }
}

// Sur le parcours de test, par `advance` : le sol s'arrête avec les limites, à 2 400 px. Mort au
// premier pas où la boîte n'a plus rien dedans. Le départ est après la ligne d'arrivée (2 300 px).
#[test]
fn running_off_the_end_of_the_course_ends_the_run_at_that_step() {
    let mut game = new_run();
    place(
        &mut game,
        at(2330 * PX, 781 * PX),
        CourseId::Test.data().arena.solids,
    );
    while game.runner.pos.x - HALF < 2400 * PX {
        assert_eq!(game.status, RunStatus::Running);
        assert!(game.step() < 60, "it never leaves");
        game.advance(&[run_right()]);
    }
    assert_eq!(game.status, RunStatus::OutOfBounds);
    assert_eq!(
        game.run_view().elapsed_ms,
        i32::try_from(game.step() * 50 / 3).unwrap()
    );
    assert_eq!(game.ranking(), Vec::<u8>::new());
}

// L'ordre du pas : les limites passent avant les piques, et les piques avant les 5 minutes.
#[test]
fn bounds_come_before_spikes_and_spikes_before_the_duration() {
    let (mut game, input) = flying();
    game.step = MAX_RUN_STEPS - 1;
    let b = next_box(&game, &input);
    let mut beyond = WIDE;
    beyond.max.x = b.min.x;
    for (bounds, zones, status) in [
        (beyond, vec![b], RunStatus::OutOfBounds),
        (WIDE, vec![b], RunStatus::Spiked),
        (WIDE, vec![], RunStatus::TimedOut),
    ] {
        let mut next = game.clone();
        advance_on(&mut next, &input, &course(vec![], &zones, bounds));
        assert_eq!((next.status, next.time_ms), (status, 300_000));
    }
}

// --- Chrono et durée ---

// Le chrono est le numéro du pas, en millisecondes arrondies vers le bas ; l'essai s'arrête au
// pas 18 000, pas avant, et son temps ne bouge plus.
#[test]
fn the_clock_counts_the_steps_and_stops_after_5_minutes() {
    let mut game = new_run();
    let mut seen = Vec::new();
    for step in 1..MAX_RUN_STEPS {
        game.advance(&[idle()]);
        assert_eq!(game.status, RunStatus::Running, "step {step}");
        assert_eq!(game.time_ms, 0);
        if [1, 2, 3, 60, 17_999].contains(&step) {
            seen.push(game.run_view().elapsed_ms);
        }
    }
    assert_eq!(seen, [16, 33, 50, 1000, 299_983]);
    for _ in 0..3 {
        game.advance(&[run_right()]);
        let view = game.run_view();
        assert_eq!(
            (view.status, view.elapsed_ms),
            (RunStatus::TimedOut, 300_000)
        );
        assert_eq!(game.ranking(), Vec::<u8>::new());
    }
}

// Point 6 : classement non vide = arrivée atteinte.
#[test]
fn only_a_finished_run_is_ranked() {
    let mut game = new_run();
    for (status, ranking) in [
        (RunStatus::Running, vec![]),
        (RunStatus::Finished, vec![1]),
        (RunStatus::Spiked, vec![]),
        (RunStatus::OutOfBounds, vec![]),
        (RunStatus::TimedOut, vec![]),
    ] {
        game.status = status;
        assert_eq!(game.ranking(), ranking, "{status:?}");
    }
}

// --- Critère 22 : la traversée et le temps ---

/// `g` and `d` of the crossing of a line at `x`, tall enough for the height to count for
/// nothing, by a body that goes from `from` to `to` in a step.
fn cross(from: i32, to: i32, x: i32) -> Option<(i64, i64)> {
    let size = at(BODY_WIDTH, BODY_HEIGHT);
    crossing(from, &Rect::body(at(to, 0), size), &tall(x)).map(|c| (c.gone, c.whole))
}

/// A line that nothing goes over or under.
fn tall(x: i32) -> Gate {
    Gate {
        x,
        top: WIDE.min.y,
        bottom: WIDE.max.y,
    }
}

// Le bord tourné vers la ligne la franchit, à une unité près : toucher suffit, et rester juste
// avant ne compte pas. Des deux côtés.
#[test]
fn the_edge_turned_towards_the_line_crosses_it() {
    // From the left, the front edge starts at 1 000.
    let a = 1000 - HALF;
    assert_eq!(cross(a, a + 6, 1007), None);
    assert_eq!(cross(a, a + 6, 1006), Some((6, 6)));
    assert_eq!(cross(a, a + 6, 1003), Some((3, 6)));
    assert_eq!(cross(a, a + 6, 1001), Some((1, 6)));
    assert_eq!(cross(a, a, 1001), None);
    // From the right, going left.
    let a = 1000 + HALF;
    assert_eq!(cross(a, a - 6, 993), None);
    assert_eq!(cross(a, a - 6, 994), Some((6, 6)));
    assert_eq!(cross(a, a - 6, 997), Some((3, 6)));
    assert_eq!(cross(a, a - 6, 999), Some((1, 6)));
    // Away from the line.
    assert_eq!(cross(a, a + 6, 999), None);
}

// La plus grande avance possible en un pas dépasse la largeur du corps : la ligne est passée en
// entier, aucune des deux boîtes ne la touche, et elle compte.
#[test]
fn a_line_passed_whole_in_one_step_counts() {
    let far = 7851;
    assert!(far > BODY_WIDTH);
    let a = -HALF;
    assert_eq!(cross(a, a + far, 1), Some((1, 7851)));
    assert_eq!(cross(a, a + far, 600), Some((600, 7851)));
    let a = HALF;
    assert_eq!(cross(a, a - far, -600), Some((600, 7851)));
}

// Déjà à cheval sur la ligne : elle compte en fin de pas, si la boîte la touche encore.
#[test]
fn a_line_already_touched_counts_at_the_end_of_the_step() {
    let x = 1000;
    for from in [x - HALF, x - 5, x, x + HALF] {
        assert_eq!(cross(from, from, x), Some((1, 1)), "{from}");
        for (to, crossed) in [
            (x - HALF - 1, None),
            (x - HALF, Some((1, 1))),
            (x + HALF, Some((1, 1))),
            (x + HALF + 1, None),
        ] {
            assert_eq!(cross(from, to, x), crossed, "{from} to {to}");
        }
    }
}

// La hauteur se lit sur la boîte de fin de pas : une unité en commun suffit, bord à bord non.
#[test]
fn a_line_needs_one_unit_of_height_in_common() {
    let body = Rect::body(at(10, 0), at(BODY_WIDTH, BODY_HEIGHT));
    for (top, bottom, crossed) in [
        (0, 100, false),
        (-1, 100, true),
        (-BODY_HEIGHT - 100, -BODY_HEIGHT, false),
        (-BODY_HEIGHT - 100, 1 - BODY_HEIGHT, true),
        (-20, -10, true),
    ] {
        // From the left, from the right, and across the line already.
        for (from, x) in [(0, HALF + 5), (20, 15 - HALF), (0, 0)] {
            let line = Gate { x, top, bottom };
            assert_eq!(
                crossing(from, &body, &line).is_some(),
                crossed,
                "{from}, {line:?}"
            );
        }
    }
}

fn ms(step: u32, gone: i64, whole: i64) -> i32 {
    crossing_ms(step, Crossing { gone, whole })
}

// La table du point 5, calculée à la main, et le numérateur qui déborde d'un `i32`.
#[test]
fn the_times_of_the_table_are_exact() {
    for (step, gone, whole, time) in [
        (1, 6, 6, 16),
        (3, 6, 6, 50),
        (60, 6, 6, 1000),
        (18_000, 6, 6, 300_000),
        (1, 3, 6, 8),
        (61, 1, 2, 1008),
        (1, 1, 6827, 0),
        (18_000, 7851, 7851, 300_000),
        (18_000, 1, 7851, 299_983),
        (18_000, i64::from(u32::MAX), i64::from(u32::MAX), 300_000),
    ] {
        assert_eq!(ms(step, gone, whole), time, "({step}, {gone} / {whole})");
    }
    // At the end of a step, the time is the clock of this step.
    for step in 1..=MAX_RUN_STEPS {
        assert_eq!(ms(step, 7, 7), clock_ms(step));
    }
}

// Franchir plus tôt ne donne jamais un temps plus grand, sur des traversées tirées à graine fixe.
// L'ordre exact et l'arrondi vers le bas sont refaits en `i128`, sans la fonction.
#[test]
fn an_earlier_crossing_never_has_a_greater_time() {
    let mut rng = Rng::from_seed(22);
    let mut draw = |near: Option<u32>| {
        let most = [10, 7851, u32::MAX][rng.below(3) as usize];
        let whole = 1 + rng.below(most);
        let gone = 1 + rng.below(whole);
        let step = match near {
            // The same step or the next one, so that the fractions decide.
            Some(step) => (step + rng.below(2)).min(MAX_RUN_STEPS),
            None => 1 + rng.below(MAX_RUN_STEPS),
        };
        (step, i64::from(gone), i64::from(whole))
    };
    let (mut same_step, mut differ) = (0, 0);
    for _ in 0..20_000 {
        let one = draw(None);
        let other = draw(Some(one.0));
        // Steps of each crossing, as a numerator over its `whole`.
        let steps =
            |(k, g, d): (u32, i64, i64)| (i128::from(k) - 1) * i128::from(d) + i128::from(g);
        let times = [one, other].map(|crossed| {
            let time = ms(crossed.0, crossed.1, crossed.2);
            let (exact, unit) = (steps(crossed) * 50, 3 * i128::from(crossed.2));
            let floor = i128::from(time) * unit;
            assert!(floor <= exact && exact < floor + unit, "{crossed:?}");
            assert!((0..=300_000).contains(&time), "{crossed:?}");
            time
        });
        let order = (steps(one) * i128::from(other.2)).cmp(&(steps(other) * i128::from(one.2)));
        assert!(
            times[0].cmp(&times[1]) == order || times[0] == times[1],
            "{one:?}, {other:?}: {times:?}"
        );
        same_step += u32::from(one.0 == other.0);
        differ += u32::from(times[0] != times[1]);
    }
    assert!(same_step > 5000 && differ > 5000, "{same_step}, {differ}");
}

/// Plays `input` for a step on an open course with these lines; gives the run after it.
fn step_with_lines(game: &Parkour, input: &StepInput, gates: &[Gate], finish: Gate) -> Parkour {
    let mut next = game.clone();
    advance_on(
        &mut next,
        input,
        &with_lines(course(vec![], &[], WIDE), gates, finish),
    );
    next
}

fn with_lines(course: Course, gates: &[Gate], finish: Gate) -> Course {
    Course {
        gates: Box::leak(gates.to_vec().into_boxed_slice()),
        finish,
        ..course
    }
}

/// A line far from everything.
const NOWHERE: Gate = Gate {
    x: 90_000 * PX,
    top: 0,
    bottom: 1,
};

// En plein dash, vers la droite et vers la gauche : la fraction du pas donne le temps.
#[test]
fn the_finish_counts_in_a_dash_in_both_directions() {
    for (horizontal, sign) in [(R, 1), (Horizontal::Left, -1)] {
        let mut game = new_run();
        place(&mut game, at(0, 0), &[]);
        let input = to(horizontal, Vertical::None);
        let dash = StepInput {
            defense: PRESS,
            ..input
        };
        game = step_with_lines(&game, &dash, &[], NOWHERE);
        let from = game.runner.pos.x;
        // The dash goes 6 826 or 6 827 units per step. The line is 1 707 ahead of the edge.
        let finish = tall(from + sign * (HALF + 1707));
        let end = step_with_lines(&game, &input, &[], finish);
        assert_eq!(end.runner.pose, Pose::Dash);
        let whole = i64::from((end.runner.pos.x - from).abs());
        assert!((6826..=6827).contains(&whole), "{whole}");
        assert_eq!(end.status, RunStatus::Finished);
        // Step 2, a quarter of the way: 5 quarters of 50 / 3 ms.
        assert_eq!(end.run_view().elapsed_ms, 20);
        // The step of the finish is shown like the others.
        assert_eq!(end.runner.prev_pos, game.runner.pos);
    }
}

// À reculons : le dos passe la ligne en premier, le regard tourné de l'autre côté.
#[test]
fn the_finish_counts_backwards() {
    let mut game = new_run();
    place(&mut game, at(0, 0), &[]);
    game.runner.vel.x = -RUN_SPEED;
    assert_eq!(game.runner.facing, Facing::Right);
    let finish = tall(-HALF - 100);
    let end = step_with_lines(&game, &idle(), &[], finish);
    assert_eq!(
        end.runner.facing,
        Facing::Right,
        "the runner goes backwards"
    );
    let whole = i64::from(-end.runner.pos.x);
    assert!(whole > 100);
    assert_eq!(end.status, RunStatus::Finished);
    assert_eq!(end.time_ms, ms(1, 100, whole));
}

// Segment court, atteint par le haut : la boîte est à cheval sur `x` depuis longtemps, l'arrivée
// compte au premier pas où les pieds passent sous le haut du segment, en fin de pas.
#[test]
fn the_finish_counts_from_above_a_short_segment() {
    let mut game = new_run();
    place(&mut game, at(0, 0), &[]);
    let finish = Gate {
        x: 5 * PX,
        top: 60 * PX,
        bottom: 160 * PX,
    };
    while game.status == RunStatus::Running {
        assert!(game.runner.pos.y <= finish.top && game.step() < 60);
        game = step_with_lines(&game, &idle(), &[], finish);
    }
    assert_eq!(game.status, RunStatus::Finished);
    assert!(game.runner.pos.y > finish.top);
    assert_eq!(game.time_ms, clock_ms(game.step()));
}

// Le vrai kit passe toute la ligne en un pas : vitesse du dash, plus 4 px de correction de coin.
#[test]
fn the_kit_can_pass_the_whole_line_in_one_step() {
    let mut game = new_run();
    game.step = 1;
    place(&mut game, at(0, 0), &[]);
    game.runner.vel = at(DASH_SPEED, -300 * PX);
    let free = step_with_lines(&game, &run_right(), &[], NOWHERE);
    // A block above, whose right end is 4 px too far for the body to go up beside it.
    let edge = free.runner.body_box().min.x + 4 * PX;
    let block = rect(
        edge - 20 * PX,
        -BODY_HEIGHT - 40 * PX,
        edge,
        -BODY_HEIGHT - 1,
    );
    let finish = tall(HALF + 600);
    let course = with_lines(course(vec![block], &[], WIDE), &[], finish);
    advance_on(&mut game, &run_right(), &course);
    assert_eq!(
        (free.runner.pos.x, game.runner.pos.x),
        (6784, 6784 + 4 * PX)
    );
    assert!(game.runner.body_box().min.x > finish.x, "passed whole");
    assert_eq!(game.status, RunStatus::Finished);
    // Step 2, 600 units out of 7 808: 8 408 × 50 / 23 424 = 17 and 22 192 / 23 424. Without the
    // correction, out of 6 784, it would be 18.
    assert_eq!(game.time_ms, 17);
}

// Un mur arrête le corps juste après la ligne : la fraction se compte sur le trajet raccourci.
#[test]
fn a_wall_after_the_line_shortens_the_step_of_the_crossing() {
    let finish = tall(HALF + 600);
    let wall = rect(HALF + 1000, -500 * PX, HALF + 1000 + 16 * PX, 500 * PX);
    // At 540 px/s, 2 304 units per step: 600 × 50 / 6 912 = 4 ms. Stopped after 1 000 units by the
    // wall: 600 × 50 / 3 000 = 10 ms.
    for (solids, x, time) in [(vec![], 2304, 4), (vec![wall], 1000, 10)] {
        let mut game = new_run();
        place(&mut game, at(0, 0), &[]);
        game.runner.vel.x = RUN_SPEED;
        let course = with_lines(course(solids, &[], WIDE), &[], finish);
        advance_on(&mut game, &run_right(), &course);
        assert_eq!(game.runner.pos.x, x);
        assert_eq!((game.status, game.time_ms), (RunStatus::Finished, time));
    }
}

// Segment court et glissade, 48 px de haut : au ras du sol, il est franchi en glissant ; en hauteur,
// la glissade passe dessous, bord à bord, là où une unité de plus ou un corps debout le franchit.
#[test]
fn a_slide_crosses_a_short_segment_only_at_its_height() {
    let floor = 781 * PX;
    let head = floor - SLIDE_HEIGHT;
    for (slides, top, bottom, status) in [
        (true, floor - 10 * PX, floor, RunStatus::Finished),
        (true, head - 24 * PX, head, RunStatus::Running),
        (true, head - 24 * PX, head + 1, RunStatus::Finished),
        (false, head - 24 * PX, head, RunStatus::Finished),
    ] {
        let x = 320 * PX;
        let course = with_lines(
            course(vec![rect(0, floor, 2000 * PX, floor + 16 * PX)], &[], WIDE),
            &[],
            Gate { x, top, bottom },
        );
        let mut game = new_run();
        while game.status == RunStatus::Running && game.runner.pos.x < 400 * PX {
            let down = slides && game.runner.pos.x > 200 * PX;
            let input = to(R, if down { Vertical::Down } else { Vertical::None });
            advance_on(&mut game, &input, &course);
            assert!(game.step() < 100, "it never gets there");
        }
        let context = format!("slides: {slides}, {top} to {bottom}");
        assert_eq!(game.status, status, "{context}");
        assert_eq!(game.runner.low_box, slides, "{context}");
        if status == RunStatus::Finished {
            let (from, end) = (game.runner.prev_pos.x, game.runner.pos.x);
            let time = ms(
                game.step(),
                i64::from(x - from - HALF),
                i64::from(end - from),
            );
            assert_eq!(game.time_ms, time, "{context}");
        }
    }
}

// Segment court dépassé en diagonale par-dessus un bout : la boîte est à sa hauteur quand elle
// atteint la ligne, plus en fin de pas. Il n'est compté ni à ce pas ni aux suivants (choix
// provisoire de l'ADR 0023, point 4). Une unité de segment de plus, et il l'est. Par les deux bouts.
#[test]
fn a_short_segment_passed_over_its_end_does_not_count() {
    let mut jump = new_run();
    place(&mut jump, at(0, 0), &[]);
    jump.runner.vel = at(RUN_SPEED, -JUMP_SPEED);
    let rising = StepInput {
        jump: HOLD,
        ..run_right()
    };
    let (dive, diving) = flying();
    for (game, input, up) in [(jump, rising, true), (dive, diving, false)] {
        let (before, after) = (game.runner.body_box(), next_box(&game, &input));
        // The line is one unit ahead: the body reaches it at the height it starts from.
        let x = before.max.x + 1;
        let line = |more: i32| {
            let (top, bottom) = if up {
                (after.max.y - more, before.max.y + 50 * PX)
            } else {
                (before.min.y - 50 * PX, after.min.y + more)
            };
            Gate { x, top, bottom }
        };
        let missed = line(0);
        assert!(missed.top < before.max.y && before.min.y < missed.bottom);
        assert!(after.max.x > x, "the step goes past the line");
        let counted = step_with_lines(&game, &input, &[], line(1));
        assert_eq!(counted.status, RunStatus::Finished, "up: {up}");

        let mut game = game;
        while game.runner.body_box().min.x <= x {
            assert!(game.step() < 20, "it never leaves the line");
            game = step_with_lines(&game, &input, &[missed], missed);
            assert_eq!(game.status, RunStatus::Running, "up: {up}");
            assert_eq!(game.gates_passed, 0, "up: {up}");
        }
    }
}

// --- Critère 22 : les points de passage ---

/// The input that runs through the test course without a stop: it jumps over the pit, then over
/// the hole.
fn route(game: &Parkour) -> StepInput {
    let p = &game.runner;
    let edges = [780 * PX..800 * PX, 1400 * PX..1500 * PX];
    let jump = p.on_ground && edges.iter().any(|edge| edge.contains(&p.pos.x));
    StepInput {
        jump: if jump { PRESS } else { OFF },
        ..run_right()
    }
}

// Le parcours de test par `advance` : chaque point de passage au pas où le corps le franchit, ses
// temps croissants, chacun à sa fraction de pas ; puis l'arrivée.
#[test]
fn the_gates_of_the_course_are_passed_in_order() {
    let mut game = new_run();
    let lines: Vec<Gate> = game
        .course()
        .gates
        .iter()
        .copied()
        .chain([game.course().finish])
        .collect();
    let mut expected = Vec::new();
    while game.status == RunStatus::Running {
        assert!(game.step() < 400, "it never gets there");
        assert_eq!(usize::from(game.gates_passed), expected.len());
        assert_eq!(game.time_ms, 0);
        assert_eq!(game.ranking(), Vec::<u8>::new());
        game.advance(&[route(&game)]);
        let p = &game.runner;
        if p.pos.x + HALF >= lines[expected.len()].x {
            let gone = i64::from(lines[expected.len()].x - p.prev_pos.x - HALF);
            let whole = i64::from(p.pos.x - p.prev_pos.x);
            expected.push(ms(game.step(), gone, whole));
        }
    }
    assert!(expected.is_sorted_by(|a, b| a < b), "{expected:?}");
    let view = game.run_view();
    assert_eq!(view.status, RunStatus::Finished);
    assert_eq!(view.gates_passed, 3);
    assert_eq!(view.gate_ms, [expected[0], expected[1], expected[2], 0, 0]);
    assert_eq!(view.elapsed_ms, expected[3]);
    assert_eq!(game.ranking(), [1]);

    // Over: only `step` and `prev_pos` still change, whatever the input.
    for _ in 0..3 {
        let mut expected = game.clone();
        expected.step += 1;
        expected.runner.prev_pos = expected.runner.pos;
        game.advance(&[all(PRESS, R, Vertical::Up)]);
        assert_eq!(game, expected);
        assert_eq!(game.run_view(), view);
        assert_eq!(game.ranking(), [1]);
    }
}

/// A line `ahead` units in front of the edge of the body.
fn ahead(game: &Parkour, ahead: i32) -> Gate {
    tall(game.runner.pos.x + HALF + ahead)
}

// Deux points au même pas, avec l'arrivée derrière : les trois comptent, chacun à sa fraction.
#[test]
fn two_gates_and_the_finish_count_at_the_same_step() {
    let (mut game, input) = flying();
    game.step = 60;
    let line = |x| ahead(&game, x);
    let end = step_with_lines(&game, &input, &[line(10), line(2000), NOWHERE], line(4000));
    let whole = i64::from(end.runner.pos.x - game.runner.pos.x);
    let times = [10, 2000, 4000].map(|gone| ms(61, gone, whole));
    assert_eq!(end.gates_passed, 2);
    assert_eq!(end.gate_ms, [times[0], times[1], 0, 0, 0]);
    assert_eq!((end.status, end.time_ms), (RunStatus::Finished, times[2]));
    assert!(times[0] < times[1] && times[1] < times[2], "{times:?}");
}

// Un point de passage juste après l'arrivée, franchi au même pas : il compte, avec un temps plus
// grand que le temps final. Voulu (ADR 0023, point 3) : le temps final reste juste, et un test de
// contenu l'interdira sur les parcours du dépôt.
#[test]
fn a_gate_just_after_the_finish_may_have_a_greater_time() {
    let (mut game, input) = flying();
    game.step = 60;
    let end = step_with_lines(&game, &input, &[ahead(&game, 4000)], ahead(&game, 1000));
    let whole = i64::from(end.runner.pos.x - game.runner.pos.x);
    assert_eq!((end.status, end.gates_passed), (RunStatus::Finished, 1));
    assert_eq!(end.gate_ms[0], ms(61, 4000, whole));
    assert_eq!(end.time_ms, ms(61, 1000, whole));
    assert!(end.gate_ms[0] > end.time_ms);
}

// Deux points au même pas, le second avant le premier sur le trajet : même temps, jamais un temps
// plus petit que le précédent.
#[test]
fn a_split_time_never_goes_back() {
    let (mut game, input) = flying();
    game.step = 60;
    let line = |x| ahead(&game, x);
    let end = step_with_lines(&game, &input, &[line(4000), line(10)], NOWHERE);
    let whole = i64::from(end.runner.pos.x - game.runner.pos.x);
    let first = ms(61, 4000, whole);
    assert!(ms(61, 10, whole) < first);
    assert_eq!(end.gates_passed, 2);
    assert_eq!(end.gate_ms, [first, first, 0, 0, 0]);
}

// Un point franchi avant son tour ne compte pas ; il compte quand on le repasse, à son tour. Un
// point déjà passé ne compte pas deux fois. L'arrivée n'attend aucun point.
#[test]
fn a_gate_crossed_before_its_turn_does_not_count() {
    let mut game = new_run();
    place(&mut game, at(0, 0), &[]);
    // In the order of the run: the far one, then the near one.
    let gates = [tall(150 * PX), tall(50 * PX)];
    let play = |game: &mut Parkour, horizontal, until: fn(i32) -> bool| {
        while !until(game.runner.pos.x) {
            assert!(game.step() < 300, "it never gets there");
            *game = step_with_lines(game, &to(horizontal, Vertical::None), &gates, NOWHERE);
        }
    };
    play(&mut game, R, |x| x > 100 * PX);
    assert_eq!((game.gates_passed, game.gate_ms), (0, [0; 5]));
    play(&mut game, R, |x| x > 200 * PX);
    assert_eq!(game.gates_passed, 1);
    let first = game.gate_ms[0];
    assert!(first > 0);
    play(&mut game, Horizontal::Left, |x| x < 100 * PX);
    assert_eq!((game.gates_passed, game.gate_ms), (1, [first, 0, 0, 0, 0]));
    play(&mut game, Horizontal::Left, |x| x < 0);
    assert_eq!(game.gates_passed, 2);
    assert_eq!(game.gate_ms[0], first);
    assert!(game.gate_ms[1] > first);
    let over = game.gate_ms;
    play(&mut game, R, |x| x > 200 * PX);
    assert_eq!((game.gates_passed, game.gate_ms), (2, over));

    let (game, input) = flying();
    let end = step_with_lines(&game, &input, &[NOWHERE], ahead(&game, 10));
    assert_eq!((end.status, end.gates_passed), (RunStatus::Finished, 0));
}

// --- Critère 25 : l'ordre du pas à l'arrivée ---

// Arrivée et piques au même pas : réussi, avec le temps de l'arrivée. Sans l'arrivée, les mêmes
// piques tuent, et le point franchi à ce pas compte.
#[test]
fn a_finish_wins_over_spikes_at_the_same_step() {
    let (game, input) = flying();
    let spikes = next_box(&game, &input);
    let gate = [ahead(&game, 100)];
    for (finish, status) in [
        (ahead(&game, 200), RunStatus::Finished),
        (NOWHERE, RunStatus::Spiked),
    ] {
        let course = with_lines(course(vec![], &[spikes], WIDE), &gate, finish);
        let mut end = game.clone();
        advance_on(&mut end, &input, &course);
        let whole = i64::from(end.runner.pos.x - game.runner.pos.x);
        assert_eq!(end.status, status);
        assert_eq!(end.gates_passed, 1);
        assert_eq!(end.gate_ms[0], ms(3, 100, whole));
        let time = if status == RunStatus::Finished {
            ms(3, 200, whole)
        } else {
            clock_ms(3)
        };
        assert_eq!(end.time_ms, time);
        assert_eq!(end.ranking().is_empty(), status != RunStatus::Finished);
    }
}

// Arrivée et sortie des limites au même pas, par les quatre côtés : mort, et rien n'est compté, pas
// même le point de passage. Avec une unité de moins dehors, la même arrivée compte.
#[test]
fn leaving_the_bounds_wins_over_a_finish_at_the_same_step() {
    /// Moves one bound so that only so many units of the box stay inside.
    type Limit = fn(&mut Rect, &Rect, i32);
    let (game, input) = flying();
    let b = next_box(&game, &input);
    let (gate, finish) = ([ahead(&game, 100)], ahead(&game, 200));
    let sides: [(&str, Limit); 4] = [
        ("left", |r, b, inside| r.min.x = b.max.x - inside),
        ("right", |r, b, inside| r.max.x = b.min.x + inside),
        ("top", |r, b, inside| r.min.y = b.max.y - inside),
        ("bottom", |r, b, inside| r.max.y = b.min.y + inside),
    ];
    for (side, limit) in sides {
        for (inside, status) in [(0, RunStatus::OutOfBounds), (1, RunStatus::Finished)] {
            let mut bounds = WIDE;
            limit(&mut bounds, &b, inside);
            let mut end = game.clone();
            let course = with_lines(course(vec![], &[], bounds), &gate, finish);
            advance_on(&mut end, &input, &course);
            assert_eq!(end.status, status, "{side}");
            if status == RunStatus::OutOfBounds {
                assert_eq!((end.gates_passed, end.gate_ms), (0, [0; 5]), "{side}");
                assert_eq!(end.time_ms, clock_ms(3), "{side}");
                assert_eq!(end.ranking(), Vec::<u8>::new(), "{side}");
            }
        }
    }
}

// Une arrivée au pas 18 000 compte ; sans elle, l'essai s'arrête à ce pas.
#[test]
fn a_finish_at_the_last_step_counts() {
    let (mut game, input) = flying();
    game.step = MAX_RUN_STEPS - 1;
    let end = step_with_lines(&game, &input, &[], ahead(&game, 1));
    assert_eq!((end.step, end.status), (18_000, RunStatus::Finished));
    assert_eq!(end.time_ms, 299_983);
    let end = step_with_lines(&game, &input, &[], NOWHERE);
    assert_eq!((end.status, end.time_ms), (RunStatus::TimedOut, 300_000));
}

// --- Critère 21 : compte à rebours ---

const NOTHING: SoloTick = SoloTick {
    played: None,
    new_attempt: false,
};

/// `ParkourSolo::player_view` has nothing to interpolate, and shows the run.
fn assert_frozen(solo: &ParkourSolo) {
    let view = solo.player_view();
    assert_eq!(view.prev_pos, view.pos);
    assert_eq!(view.pos, solo.game().player_view().pos);
}

/// A session after its countdown, the next call is the "Go".
fn after_countdown() -> ParkourSolo {
    let mut solo = ParkourSolo::new(CourseId::Test);
    for _ in 0..COUNTDOWN_STEPS {
        solo.tick(&idle(), false);
    }
    solo
}

// 180 appels sans aucun pas, quelles que soient les entrées, Recommencer compris ; le pas 1 est
// joué au 181e.
#[test]
fn the_countdown_plays_nothing_for_180_calls() {
    assert_eq!(COUNTDOWN_STEPS, 180);
    for input in [
        idle(),
        run_right(),
        all(PRESS, R, Vertical::Up),
        all(HOLD, Horizontal::Left, Vertical::Down),
    ] {
        let mut solo = ParkourSolo::new(CourseId::Test);
        assert_eq!(solo.phase(), SoloPhase::Countdown { left: 180 });
        assert_frozen(&solo);
        for call in 1..=180 {
            assert_eq!(solo.tick(&input, call % 2 == 0), NOTHING, "call {call}");
            assert_eq!(solo.game(), &new_run());
            assert_frozen(&solo);
            let phase = if call < 180 {
                SoloPhase::Countdown { left: 180 - call }
            } else {
                SoloPhase::Running
            };
            assert_eq!(solo.phase(), phase, "call {call}");
        }
        assert_eq!(solo.game().step(), 0);
        assert!(solo.tick(&input, false).played.is_some());
        assert_eq!(solo.game().step(), 1);
    }
}

// Au « Go », une touche tenue fait partir : la direction fait courir, le saut fait sauter, le dash
// part ; l'entrée jouée le dit. Au pas suivant, tenu n'est plus que tenu.
#[test]
fn a_control_held_at_the_go_starts_at_once() {
    let cases: [(StepInput, Pose); 3] = [
        (run_right(), Pose::Run),
        (
            StepInput {
                jump: HOLD,
                ..idle()
            },
            Pose::Jump,
        ),
        (
            StepInput {
                defense: HOLD,
                ..idle()
            },
            Pose::Dash,
        ),
    ];
    for (input, pose) in cases {
        let mut solo = after_countdown();
        let played = solo.tick(&input, false).played.expect("the step of the Go");
        assert_eq!(played, held_as_pressed(&input));
        assert_eq!(solo.game().player_view().pose, pose);
        assert_ne!(solo.player_view().pos, solo.player_view().prev_pos);
        assert_eq!(solo.tick(&input, false).played, Some(input));
        assert_eq!(solo.game().step(), 2);
    }
    let go = held_as_pressed(&all(HOLD, R, Vertical::Up));
    assert_eq!(go, all(PRESS, R, Vertical::Up));
    assert_eq!(held_as_pressed(&idle()), idle());
}

// Personne ne touche à rien au « Go » : le chrono part quand même.
#[test]
fn the_clock_starts_at_the_go_without_any_input() {
    let mut solo = after_countdown();
    assert_eq!(solo.tick(&idle(), false).played, Some(idle()));
    assert_eq!(solo.game().run_view().elapsed_ms, 16);
    assert_eq!(solo.phase(), SoloPhase::Running);
}

// --- Critère 24 : mort, relance, Recommencer ---

const RESTART_18: SoloPhase = SoloPhase::Restarting { left: 18 };

/// Holds `input` until the run dies, at the call that has just been made.
fn die_holding(input: &StepInput) -> ParkourSolo {
    let mut solo = after_countdown();
    while solo.phase() == SoloPhase::Running {
        assert_eq!(solo.tick(input, false).played, Some(*input));
        assert!(solo.game().step() < 200, "it never dies");
    }
    solo
}

/// The 18 calls after a death or a restart: nothing is played, the old run stays readable.
fn wait_18_calls(solo: &mut ParkourSolo, input: &StepInput) {
    assert_eq!(solo.phase(), RESTART_18);
    let over = solo.game().clone();
    for call in 1..18 {
        assert_eq!(solo.tick(input, true), NOTHING);
        assert_eq!(solo.phase(), SoloPhase::Restarting { left: 18 - call });
        assert_eq!(solo.game(), &over);
        assert_frozen(solo);
    }
    let last = solo.tick(input, true);
    assert_eq!((last.played, last.new_attempt), (None, true));
    assert_eq!(solo.phase(), SoloPhase::Ready);
    assert_eq!(solo.game(), &new_run());
    assert_frozen(solo);
}

// Mort dans la fosse, droite tenue : le pas de la mort s'affiche comme les autres, puis 18
// appels, puis un jeu neuf. La direction restée tenue le lance au 19e appel (choix provisoire).
#[test]
fn a_death_gives_a_new_run_after_18_calls() {
    let mut solo = die_holding(&run_right());
    assert_eq!(solo.game().run_view().status, RunStatus::Spiked);
    let view = solo.player_view();
    assert_eq!(view, solo.game().player_view());
    assert_ne!(view.prev_pos, view.pos);

    wait_18_calls(&mut solo, &run_right());

    let mut expected = new_run();
    expected.advance(&[run_right()]);
    let tick = solo.tick(&run_right(), false);
    assert_eq!(tick.played, Some(run_right()));
    assert!(!tick.new_attempt);
    assert_eq!(solo.game(), &expected);
    assert_eq!(solo.phase(), SoloPhase::Running);
}

// Une entrée sans effet ne lance rien et ne laisse aucune trace ; la première qui déplace est le
// pas 1. Un bouton seulement tenu ne compte pas comme appuyé : ce n'est pas le « Go ».
#[test]
fn a_new_run_starts_with_the_first_input_that_moves() {
    let mut ready = die_holding(&run_right());
    wait_18_calls(&mut ready, &idle());
    let without_effect = [
        idle(),
        to(N, Vertical::Down),
        to(N, Vertical::Up),
        all(HOLD, N, Vertical::None),
        StepInput {
            action: PRESS,
            parry: PRESS,
            ..idle()
        },
    ];
    for input in without_effect {
        for restart in [false, true] {
            let mut solo = ready.clone();
            assert_eq!(solo.tick(&input, restart), NOTHING, "{input:?}");
            assert_eq!(solo, ready);
        }
    }

    // A dash down on the floor: the kit takes it and uses the cooldown, but it moves nothing. It
    // leaves no trace either, so the dash is still there for the real first step.
    let blocked = StepInput {
        defense: PRESS,
        ..to(N, Vertical::Down)
    };
    let mut trial = new_run();
    trial.advance(&[blocked]);
    assert_eq!(trial.runner.pos, trial.runner.prev_pos);
    assert!(trial.runner.dash_left > 0 && trial.runner.dash_cooldown > 0);
    let mut solo = ready.clone();
    assert_eq!(solo.tick(&blocked, false), NOTHING);
    assert_eq!(solo.phase(), SoloPhase::Ready);
    assert_eq!(solo.game(), &new_run());
    assert_eq!(solo.player_view().dash_cooldown, 0);
    let dash = StepInput {
        defense: PRESS,
        ..run_right()
    };
    assert_eq!(solo.tick(&dash, false).played, Some(dash));
    assert_eq!(solo.player_view().pose, Pose::Dash);

    let first_moves = [
        run_right(),
        to(Horizontal::Left, Vertical::None),
        StepInput {
            jump: PRESS,
            ..idle()
        },
        StepInput {
            defense: PRESS,
            ..idle()
        },
    ];
    for input in first_moves {
        // Restart does nothing while waiting, even with an input that starts the run.
        for restart in [false, true] {
            let mut solo = ready.clone();
            solo.tick(&idle(), false);
            assert_eq!(solo.tick(&input, restart).played, Some(input));
            assert_eq!(solo.phase(), SoloPhase::Running);
            let mut expected = new_run();
            expected.advance(&[input]);
            assert_eq!(solo.game(), &expected);
            assert_eq!(solo.game().run_view().elapsed_ms, 16);
            assert_eq!(solo.player_view(), expected.player_view());
        }
    }
}

// Recommencer pendant l'essai : le pas est joué d'abord, puis tout se passe comme après une mort.
// Au pas du « Go » aussi : le compte à rebours est fini.
#[test]
fn a_restart_is_like_a_death() {
    for before in [0, 10] {
        let mut solo = after_countdown();
        for _ in 0..before {
            solo.tick(&run_right(), false);
        }
        assert_eq!(solo.tick(&run_right(), true).played, Some(run_right()));
        assert_eq!(solo.game().step(), before + 1);
        assert_eq!(solo.game().run_view().status, RunStatus::Running);
        assert_eq!(solo.player_view(), solo.game().player_view());
        wait_18_calls(&mut solo, &all(PRESS, R, Vertical::None));
    }
}

// Les 5 minutes relancent comme une mort (réponse 41).
#[test]
fn the_5_minutes_are_like_a_death() {
    let mut solo = after_countdown();
    for step in 1..=MAX_RUN_STEPS {
        assert_eq!(solo.phase(), SoloPhase::Running, "step {step}");
        solo.tick(&idle(), false);
    }
    assert_eq!(solo.game().run_view().status, RunStatus::TimedOut);
    wait_18_calls(&mut solo, &idle());
}

// Un essai neuf qui finit dès son premier pas suit la même règle que les autres.
#[test]
fn a_new_run_can_die_at_its_first_step() {
    let mut solo = die_holding(&run_right());
    wait_18_calls(&mut solo, &idle());
    // On the edge of the spikes, in the air: the first step falls on them.
    solo.game.runner.pos = at(880 * PX, 857 * PX);
    solo.game.runner.on_ground = false;
    assert_eq!(solo.tick(&idle(), false).played, Some(idle()));
    assert_eq!(solo.game().run_view().status, RunStatus::Spiked);
    assert_eq!(solo.phase(), RESTART_18);
}

/// Plays the test course from the step of the "Go" up to the call before the finish. `route`
/// reads the game and never looks back.
fn one_call_before_the_finish() -> ParkourSolo {
    let mut solo = after_countdown();
    loop {
        let before = solo.clone();
        let input = route(solo.game());
        assert_eq!(solo.tick(&input, false).played, Some(input));
        match solo.phase() {
            SoloPhase::Running => assert!(solo.game().step() < 400, "it never gets there"),
            SoloPhase::Finished => return before,
            phase => panic!("{phase:?}, {:?}", solo.game().run_view()),
        }
    }
}

// De bout en bout sur le parcours de test. Au pas de l'arrivée, l'essai est gardé et le
// Recommencer de cet appel est perdu ; ensuite le jeu l'attend, sans rien jouer. Le pas de
// l'arrivée s'affiche comme les autres, puis plus rien ne bouge.
#[test]
fn a_finished_run_waits_for_a_restart() {
    let before = one_call_before_the_finish();
    let input = route(before.game());
    let mut ends = Vec::new();
    for restart in [false, true] {
        let mut solo = before.clone();
        assert_eq!(solo.tick(&input, restart).played, Some(input));
        assert_eq!(solo.phase(), SoloPhase::Finished);
        let view = solo.game().run_view();
        assert_eq!((view.status, view.gates_passed), (RunStatus::Finished, 3));
        let clock = clock_ms(solo.game().step());
        assert!((clock - 17..=clock).contains(&view.elapsed_ms), "{view:?}");
        assert_eq!(solo.game().ranking(), [1]);
        assert_eq!(solo.player_view(), solo.game().player_view());
        assert_ne!(solo.player_view().prev_pos, solo.player_view().pos);

        let over = solo.game().clone();
        ends.push(over.clone());
        for _ in 0..30 {
            assert_eq!(solo.tick(&all(PRESS, R, Vertical::Up), false), NOTHING);
            assert_eq!(solo.phase(), SoloPhase::Finished);
            assert_eq!(solo.game(), &over);
            assert_frozen(&solo);
        }
        assert_eq!(solo.tick(&idle(), true), NOTHING);
        wait_18_calls(&mut solo, &idle());
    }
    assert_eq!(ends[0], ends[1], "the restart changes nothing");
}

// Ce que l'enregistreur recevra suffit : un `Parkour` neuf à chaque `new_attempt`, avancé des seules
// entrées `played`, est l'essai de la séance à chaque appel. Et la même séance se rejoue pareil.
#[test]
fn the_played_inputs_replay_every_run() {
    let session = |seed: u64| {
        let mut rng = Rng::from_seed(seed);
        let mut solo = ParkourSolo::new(CourseId::Test);
        let mut replay = new_run();
        let mut input = idle();
        let mut attempts = 0;
        let mut sums = Vec::new();
        for _ in 0..3000 {
            input = draw_input(&mut rng, &input);
            let tick = solo.tick(&input, rng.below(300) == 0);
            if tick.new_attempt {
                replay = new_run();
                attempts += 1;
            }
            if let Some(played) = tick.played {
                replay.advance(&[played]);
            } else {
                assert_frozen(&solo);
            }
            assert_eq!(&replay, solo.game());
            sums.push(replay.checksum());
        }
        assert!(attempts > 2, "{attempts} runs");
        (sums, solo)
    };
    for seed in 1..=4 {
        assert_eq!(session(seed), session(seed), "seed {seed}");
    }
}
