//! Les trois parcours provisoires (P) de Flow se finissent (spec 007, critère 27) : un pilote joue
//! la route sûre et la route rapide de chacun jusqu'à l'arrivée, la rapide en moins de temps.
//!
//! Tout attend la validation de Hugo : aucun temps n'est figé, aucun replay n'est enregistré
//! (tâche 14). Changer un parcours demande de réécrire ses deux routes, dans `parkour/routes/`, de
//! recopier son empreinte dans `FROZEN_COURSE_PRINTS` (`src/course.rs`), et de corriger `announced`
//! ci-dessous si le compte des techniques change. Les temps mesurés s'affichent avec
//! `--nocapture` ; avec la variable `SB_PARKOUR_TRACE`, le trajet de chaque route est écrit dans ce
//! dossier, pour les schémas.

#[path = "parkour/route.rs"]
mod route;
#[path = "parkour/techniques.rs"]
mod techniques;

use std::fmt::Write as _;

use route::Route;
use sb_sim::{
    CourseId, MAX_GATES, MiniGame, PARKOUR_SOLO_SEED, Parkour, RunStatus, UNITS_PER_PIXEL,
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
    checksum: u64,
    used: Techniques,
}

/// Plays `text` on `course` until the finish line, and checks that nothing else ends the run.
fn play(course: CourseId, name: &str, text: &str) -> Run {
    let mut game = Parkour::new(Parkour::PLAYERS, PARKOUR_SOLO_SEED, course);
    let mut route = Route::parse(text);
    let mut watch = Watch::default();
    let mut trace = String::from("step,x,y,height,pose\n");
    while game.run_view().status == RunStatus::Running {
        let before = game.player_view();
        let input = route.input(&game);
        game.advance(&[input]);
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
        checksum: game.checksum(),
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
            assert_eq!(first.checksum, second.checksum, "{:?}", routes.course);
            assert_eq!(first.time_ms, second.time_ms, "{:?}", routes.course);
        }
    }
}
