//! Les trois parcours provisoires (P) de Flow se finissent (spec 007, critère 27) : un pilote joue
//! la route sûre et la route rapide de chacun jusqu'à l'arrivée, la rapide en moins de temps.
//!
//! Tout attend la validation de Hugo : aucun temps ni aucun fichier de replay (`.sbr`) n'est figé.
//! Les sommes des six routes le sont, à l'arrivée et à chaque pas (`FROZEN_ROUTE_SUMS`, tâche 14).
//! Changer un parcours demande de réécrire ses deux routes, dans `parkour/routes/`, de recopier son
//! empreinte dans `FROZEN_COURSE_PRINTS` (`src/course.rs`) et les sommes dans `FROZEN_ROUTE_SUMS`,
//! et de corriger `announced` ci-dessous si le compte des techniques change. Les temps mesurés
//! s'affichent avec `--nocapture` ; avec la variable `SB_PARKOUR_TRACE`, le trajet de chaque route
//! est écrit dans ce dossier, pour les schémas.

#[path = "parkour/route.rs"]
mod route;
#[path = "parkour/techniques.rs"]
mod techniques;

use std::fmt::Write as _;

use route::Route;
use sb_sim::{
    CourseId, Horizontal, MAX_GATES, MiniGame, PARKOUR_SOLO_SEED, Parkour, RunStatus, StepInput,
    UNITS_PER_PIXEL,
};
use techniques::{Techniques, Watch};

struct Routes {
    course: CourseId,
    /// Time aimed at on the safe route, in seconds: 20, 30 and 45 in the sheet (p. 4). (P) That
    /// it is the time of the safe route, not of the fast one, is still to be confirmed by Hugo.
    seconds: i32,
    safe: &'static str,
    fast: &'static str,
    /// Ceilings, wall jumps and slide jumps that `docs/specs/007-parcours-provisoires.md`
    /// announces on the fast route.
    announced: [u32; 3],
}

const ROUTES: [Routes; 3] = [
    Routes {
        course: CourseId::One,
        seconds: 20,
        safe: include_str!("parkour/routes/1-safe.txt"),
        fast: include_str!("parkour/routes/1-fast.txt"),
        announced: [1, 0, 0],
    },
    Routes {
        course: CourseId::Two,
        seconds: 30,
        safe: include_str!("parkour/routes/2-safe.txt"),
        fast: include_str!("parkour/routes/2-fast.txt"),
        announced: [1, 0, 4],
    },
    Routes {
        course: CourseId::Three,
        seconds: 45,
        safe: include_str!("parkour/routes/3-safe.txt"),
        fast: include_str!("parkour/routes/3-fast.txt"),
        announced: [3, 7, 2],
    },
];

/// What a whole run did.
struct Run {
    time_ms: i32,
    gate_ms: [i32; MAX_GATES],
    inputs: Vec<StepInput>,
    /// Checksum after each step, the finish last.
    sums: Vec<u64>,
    used: Techniques,
}

/// Plays `text` on `course` until the finish line, and checks that nothing else ends the run.
fn play(course: CourseId, name: &str, text: &str) -> Run {
    let mut game = Parkour::new(Parkour::PLAYERS, PARKOUR_SOLO_SEED, course);
    let mut route = Route::parse(text);
    let mut watch = Watch::default();
    let (mut inputs, mut sums) = (Vec::new(), Vec::new());
    let mut trace = String::from("step,x,y,height,pose\n");
    while game.run_view().status == RunStatus::Running {
        let before = game.player_view();
        let input = route.input(&game);
        game.advance(&[input]);
        inputs.push(input);
        sums.push(game.checksum());
        let me = game.player_view();
        watch.see(&before, &input, &me, game.step());
        let px = |units: i32| units.div_euclid(UNITS_PER_PIXEL);
        writeln!(
            trace,
            "{},{},{},{},{:?}",
            game.step(),
            px(me.pos.x),
            px(me.pos.y),
            px(me.body_size.y),
            me.pose
        )
        .unwrap();
    }
    if let Some(folder) = std::env::var_os("SB_PARKOUR_TRACE") {
        let file = std::path::Path::new(&folder).join(format!("{}-{name}.csv", course as u8));
        std::fs::write(file, trace).unwrap();
    }

    let view = game.run_view();
    let at = (game.step(), game.player_view().pos);
    assert_eq!(
        view.status,
        RunStatus::Finished,
        "{course:?} {name}: {at:?}"
    );
    assert_eq!(route.cues_left(), 0, "{course:?} {name}: cues never played");
    let gates = game.course().gates.len();
    assert_eq!(usize::from(view.gates_passed), gates, "{course:?} {name}");
    println!(
        "{course:?} {name}: {} ms, gates {:?}, {:?}",
        view.elapsed_ms,
        &view.gate_ms[..gates],
        watch.used
    );
    Run {
        time_ms: view.elapsed_ms,
        gate_ms: view.gate_ms,
        inputs,
        sums,
        used: watch.used,
    }
}

#[test]
fn both_routes_finish_and_the_fast_one_takes_less_time() {
    for routes in &ROUTES {
        let safe = play(routes.course, "safe", routes.safe);
        let fast = play(routes.course, "fast", routes.fast);
        let course = routes.course;
        // Clearly less: a quarter of the time at least.
        assert!(fast.time_ms * 4 < safe.time_ms * 3, "{course:?}");
        // The safe route takes about the time of the sheet: within a tenth.
        let aimed = routes.seconds * 1000;
        assert!((safe.time_ms - aimed).abs() * 10 <= aimed, "{course:?}");
        // The fast route is ahead at each gate.
        for (gate, (fast, safe)) in fast.gate_ms.iter().zip(&safe.gate_ms).enumerate() {
            assert!(*safe == 0 || fast < safe, "{course:?}, gate {gate}");
        }
    }
}

#[test]
fn only_the_fast_routes_use_the_advanced_techniques() {
    for routes in &ROUTES {
        let course = routes.course;
        let safe = play(course, "safe", routes.safe).used;
        assert_eq!(safe, Techniques::default(), "{course:?}, safe");
        // Exactly as many as the document of the courses announces.
        let fast = play(course, "fast", routes.fast).used;
        let counted = [fast.ceilings, fast.wall_jumps, fast.slide_jumps];
        assert_eq!(counted, routes.announced, "{course:?}, fast");
        // Used in every fast route; the document does not count these two.
        assert!(fast.dash_jumps > 0 && fast.bunnyhops > 0, "{course:?}");
    }
}

/// Plays `text` on the flat start of course 2, then a few more steps. Gives the techniques seen
/// and the horizontal speed at the end, in px/s: the bonus that the kit really gave.
fn try_out(text: &str) -> (Techniques, i32) {
    let mut game = Parkour::new(Parkour::PLAYERS, PARKOUR_SOLO_SEED, CourseId::Two);
    let mut route = Route::parse(text);
    let mut watch = Watch::default();
    let mut left = 8;
    while left > 0 {
        let before = game.player_view();
        let input = route.input(&game);
        game.advance(&[input]);
        watch.see(&before, &input, &game.player_view(), game.step());
        assert!(game.step() < 300, "a cue is never played: {text}");
        if route.cues_left() == 0 {
            left -= 1;
        }
    }
    assert_eq!(game.run_view().status, RunStatus::Running, "{text}");
    (watch.used, game.player_view().vel.x / UNITS_PER_PIXEL)
}

/// The ways to use a technique without pressing Jump on the step, or in the pose, that one
/// expects: a safe route must not hide one of them.
#[test]
fn no_way_to_use_a_technique_goes_unseen() {
    let none = Techniques::default();
    let bunnyhop = Techniques {
        bunnyhops: 1,
        ..none
    };
    let slide_jump = Techniques {
        slide_jumps: 1,
        jumps_off_slides: 1,
        ..none
    };
    // A slide taken up again at a landing, Down held: its jump gets the bonus of the bunnyhop.
    let slide_bunnyhop = Techniques {
        bunnyhops: 1,
        jumps_off_slides: 1,
        ..none
    };
    let dash_jump = Techniques {
        dash_jumps: 1,
        ..none
    };
    let cases = [
        (
            "jump kept in memory before a landing",
            "x>200 ground : jump\nfalling y>740 : jump",
            bunnyhop,
            583,
        ),
        (
            "jump kept in memory, Down pressed on the step it goes",
            "x>200 ground : jump\nfalling y>740 : jump\nground : down",
            slide_jump,
            621,
        ),
        (
            "Down and Jump on the same step",
            "x>200 ground : down jump",
            slide_jump,
            621,
        ),
        (
            "Down held since the air, jump kept in memory",
            "x>200 ground : jump\nt>20 : down\nfalling y>740 : jump",
            slide_bunnyhop,
            583,
        ),
        (
            "Down held since the air, jump on the first step on the ground",
            "x>200 ground : jump\nt>20 : down\nground : jump",
            slide_bunnyhop,
            583,
        ),
        (
            "Down held since the air, jump two steps later",
            "x>200 ground : jump\nt>20 : down\nground :\nt>1 : jump",
            slide_bunnyhop,
            583,
        ),
        (
            "Down held since the air, jump after the window",
            "x>200 ground : jump\nt>20 : down\nground :\nt>9 : jump",
            Techniques {
                jumps_off_slides: 1,
                ..none
            },
            540,
        ),
        (
            "dash and Jump on the same step",
            "x>200 ground : dash jump",
            dash_jump,
            1440,
        ),
        // The last step of each window, then the next one.
        (
            "last step of the dash",
            "x>200 ground : dash\nt>7 : jump",
            dash_jump,
            1440,
        ),
        ("dash over", "x>200 ground : dash\nt>8 : jump", none, 540),
        (
            "last step of the bunnyhop window",
            "x>200 ground : jump\nground :\nt>3 : jump",
            bunnyhop,
            583,
        ),
        (
            "bunnyhop window over",
            "x>200 ground : jump\nground :\nt>4 : jump",
            none,
            540,
        ),
        (
            "Down let go on the step of the jump",
            "x>200 ground : down\nt>9 : level jump",
            none,
            540,
        ),
    ];
    let mut wrong = String::new();
    for (name, text, used, speed) in cases {
        let seen = try_out(&format!("x>0 : right\n{text}"));
        if seen != (used, speed) {
            writeln!(wrong, "{name}: {seen:?}, not {:?}", (used, speed)).unwrap();
        }
    }
    assert!(wrong.is_empty(), "\n{wrong}");
}

#[test]
fn a_route_played_twice_gives_the_same_run() {
    for routes in &ROUTES {
        for (name, text) in [("safe", routes.safe), ("fast", routes.fast)] {
            let first = play(routes.course, name, text);
            let second = play(routes.course, name, text);
            assert_eq!(first.sums, second.sums, "{:?}", routes.course);
            assert_eq!(first.time_ms, second.time_ms, "{:?}", routes.course);
        }
    }
}

/// FNV-1a 64 of the checksums of a run, little-endian bytes, one after the other (as in
/// `determinism.rs`).
fn digest(sums: &[u64]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in sums.iter().flat_map(|sum| sum.to_le_bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// For each route, the checksum of the state at the finish, then the `digest` of the checksums,
/// one per step: the same on Windows and Linux, in debug and in release. The digest is needed: two
/// runs with other jumps on the way often end in the same state, at the same time.
///
/// A checksum covers the player, the time and the split times, and the number of the course, but
/// neither `SIM_VERSION` nor the print of the course: bumping the version changes nothing here,
/// nor does a change of the course that the route never meets.
const FROZEN_ROUTE_SUMS: [(CourseId, &str, u64, u64); 6] = [
    (
        CourseId::One,
        "safe",
        0x7023_141e_3c4c_e796,
        0x7c1e_10bd_4f96_8154,
    ),
    (
        CourseId::One,
        "fast",
        0x7028_5981_1413_8993,
        0x5c5d_c60e_4309_927f,
    ),
    (
        CourseId::Two,
        "safe",
        0x86eb_e81e_a080_c076,
        0xfa97_e9a9_3bc2_3652,
    ),
    (
        CourseId::Two,
        "fast",
        0xb5b4_e802_348a_91b4,
        0x33da_359f_67a9_85f2,
    ),
    (
        CourseId::Three,
        "safe",
        0x4e03_01fa_1dc2_3fb6,
        0xd6ef_f606_945f_8878,
    ),
    (
        CourseId::Three,
        "fast",
        0xb442_544c_5cf0_318f,
        0xaa5a_2e42_9415_503a,
    ),
];

#[test]
fn the_sums_of_the_routes_are_frozen() {
    let mut actual = Vec::new();
    for routes in &ROUTES {
        for (name, text) in [("safe", routes.safe), ("fast", routes.fast)] {
            let run = play(routes.course, name, text);
            let last = *run.sums.last().unwrap();
            actual.push((routes.course, name, last, digest(&run.sums)));
        }
    }
    let new_values: String = actual
        .iter()
        .map(|(course, name, last, digest)| {
            format!("    (CourseId::{course:?}, \"{name}\", 0x{last:016x}, 0x{digest:016x}),\n")
        })
        .collect();
    assert_eq!(
        actual, FROZEN_ROUTE_SUMS,
        "the sums of a route changed. If a course or a route file was changed on purpose while \
         courses 1 to 3 are provisional: copy the new print in FROZEN_COURSE_PRINTS \
         (crates/sb_sim/src/course.rs) and the sums below, without bumping SIM_VERSION \
         (docs/specs/007-parcours-provisoires.md; ADR 0022, point 4, says when this ends). If only \
         the pilot changed (parkour/route.rs, TAP_STEPS for example): copy the sums, without \
         bumping SIM_VERSION. If neither a course, nor a route, nor the pilot changed, a rule of \
         the simulation did: bump SIM_VERSION and follow its procedure (crates/sb_sim/src/lib.rs), \
         then copy the sums. If the sums differ only on one system, or \
         only in debug or in release, copy nothing: the simulation is no longer deterministic. New \
         values of FROZEN_ROUTE_SUMS:\n{new_values}"
    );
}

/// Plays `inputs` on `course` with a rollback at each step, as a synchronisation test does: the
/// game goes back `distance` steps, plays them with wrong inputs, goes back again, then plays them
/// with the right ones and saves them again. Every sum has to be the one of `sums`.
fn play_with_rollbacks(course: CourseId, inputs: &[StepInput], sums: &[u64], distance: usize) {
    let mut game = Parkour::new(Parkour::PLAYERS, PARKOUR_SOLO_SEED, course);
    // `saves[step]`: the game before `inputs[step]`.
    let mut saves: Vec<Parkour> = Vec::new();
    let mut other_branches = 0;
    for (step, &input) in inputs.iter().enumerate() {
        saves.push(game.clone());
        game.advance(&[input]);
        assert_eq!(game.checksum(), sums[step], "{course:?}, step {step}");
        let Some(from) = (step + 1).checked_sub(distance) else {
            continue;
        };

        game.clone_from(&saves[from]);
        for input in &inputs[from..=step] {
            let mut wrong = *input;
            wrong.direction.horizontal = match input.direction.horizontal {
                Horizontal::Left => Horizontal::Right,
                Horizontal::Right | Horizontal::None => Horizontal::Left,
            };
            wrong.jump.pressed = !input.jump.pressed;
            game.advance(&[wrong]);
        }
        other_branches += usize::from(game.checksum() != sums[step]);

        game.clone_from(&saves[from]);
        for again in from..=step {
            saves[again].clone_from(&game);
            game.advance(&[inputs[again]]);
            assert_eq!(
                game.checksum(),
                sums[again],
                "{course:?}, distance {distance}: step {again} played again from step {from}"
            );
        }
    }
    // Not idle: nearly all the wrong inputs led somewhere else.
    assert!(
        other_branches * 10 > inputs.len() * 9,
        "{course:?}: {other_branches} other branches in {} steps",
        inputs.len()
    );
}

/// The synchronisation test of the Parkour (`crates/sb_net/tests/parkour_session.rs`) plays the
/// test course under GGRS; this one does the same work on the routes, without GGRS.
#[test]
fn rollbacks_on_the_routes_change_no_sum() {
    for routes in &ROUTES {
        for (name, text) in [("safe", routes.safe), ("fast", routes.fast)] {
            let Run {
                mut inputs,
                mut sums,
                ..
            } = play(routes.course, name, text);
            // A few steps after the finish, so that it is played again as often as the others.
            let mut game = Parkour::new(Parkour::PLAYERS, PARKOUR_SOLO_SEED, routes.course);
            for input in &inputs {
                game.advance(&[*input]);
            }
            for _ in 0..7 {
                inputs.push(StepInput::default());
                game.advance(&[StepInput::default()]);
                sums.push(game.checksum());
            }
            for distance in [2, 7] {
                play_with_rollbacks(routes.course, &inputs, &sums, distance);
            }
        }
    }
}
