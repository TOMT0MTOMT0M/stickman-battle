//! Tests de la tâche 10 de la spec 007 (critères 20, 21, 23 et 24, ADR 0023 point 12). Les
//! parcours faits sur mesure passent par `run_step` ; les autres tests par `advance`, sur le
//! parcours de test.

extern crate std;

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;
use core::mem::size_of;
use std::panic::catch_unwind;

use super::*;
use crate::arena::Arena;
use crate::course::Side;
use crate::geom::Vec2;
use crate::input::{Button, Direction, Horizontal, Vertical};
use crate::movement::{DASH_SPEED, RUN_SPEED};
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

// L'arrivée n'est pas encore codée (tâche 11) : l'essai est mis à l'état fini à la main. Le
// Recommencer de l'appel de l'arrivée est perdu ; ensuite le jeu l'attend, sans rien jouer.
#[test]
fn a_finished_run_waits_for_a_restart() {
    for restart in [false, true] {
        let mut solo = after_countdown();
        solo.tick(&run_right(), false);
        solo.game.status = RunStatus::Finished;
        solo.game.time_ms = 12_345;
        solo.tick(&run_right(), restart);
        assert_eq!(solo.phase(), SoloPhase::Finished);

        let over = solo.game().clone();
        for _ in 0..30 {
            assert_eq!(solo.tick(&all(PRESS, R, Vertical::Up), false), NOTHING);
            assert_eq!(solo.phase(), SoloPhase::Finished);
            assert_eq!(solo.game(), &over);
            assert_eq!(solo.game().run_view().elapsed_ms, 12_345);
            assert_frozen(&solo);
        }
        assert_eq!(solo.tick(&idle(), true), NOTHING);
        wait_18_calls(&mut solo, &idle());
    }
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
