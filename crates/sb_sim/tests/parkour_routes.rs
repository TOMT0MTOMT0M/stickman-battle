//! Les trois parcours provisoires (P) de Flow se finissent (spec 007, critère 27) : un pilote joue
//! la route sûre et la route rapide de chacun jusqu'à l'arrivée, la rapide en moins de temps.
//!
//! Tout attend la validation de Hugo : aucun temps n'est figé, aucun replay n'est enregistré
//! (tâche 14). Changer un parcours demande seulement de réécrire ses deux routes, dans
//! `parkour/routes/`. Les temps mesurés s'affichent avec `--nocapture` ; avec la variable
//! `SB_PARKOUR_TRACE`, le trajet de chaque route est écrit dans ce dossier, pour les schémas.

#[path = "parkour/route.rs"]
mod route;

use std::fmt::Write as _;

use route::Route;
use sb_sim::{
    CourseId, MAX_GATES, MiniGame, PARKOUR_SOLO_SEED, Parkour, Pose, RunStatus, SLIDE_HEIGHT,
    UNITS_PER_PIXEL,
};

struct Routes {
    course: CourseId,
    /// Time aimed at on the safe route, in seconds: 20, 30 and 45 in the sheet (p. 4). (P) That
    /// it is the time of the safe route, not of the fast one, is still to be confirmed by Hugo.
    seconds: i32,
    safe: &'static str,
    fast: &'static str,
}

const ROUTES: [Routes; 3] = [
    Routes {
        course: CourseId::One,
        seconds: 20,
        safe: include_str!("parkour/routes/1-safe.txt"),
        fast: include_str!("parkour/routes/1-fast.txt"),
    },
    Routes {
        course: CourseId::Two,
        seconds: 30,
        safe: include_str!("parkour/routes/2-safe.txt"),
        fast: include_str!("parkour/routes/2-fast.txt"),
    },
    Routes {
        course: CourseId::Three,
        seconds: 45,
        safe: include_str!("parkour/routes/3-safe.txt"),
        fast: include_str!("parkour/routes/3-fast.txt"),
    },
];

/// Running speed of the kit, in units per second (movement.rs).
const RUN_SPEED: i32 = 540 * UNITS_PER_PIXEL;

/// What a whole run did.
struct Run {
    time_ms: i32,
    gate_ms: [i32; MAX_GATES],
    checksum: u64,
    /// The advanced techniques of the sheet, p. 4.
    ceiling: bool,
    dash_jump: bool,
    bunnyhop: bool,
    wall_jump: bool,
    slide_jump: bool,
}

/// Plays `text` on `course` until the finish line, and checks that nothing else ends the run.
fn play(course: CourseId, name: &str, text: &str) -> Run {
    let mut game = Parkour::new(Parkour::PLAYERS, PARKOUR_SOLO_SEED, course);
    let mut route = Route::parse(text);
    let (mut ceiling, mut dash_jump, mut bunnyhop) = (false, false, false);
    let (mut wall_jump, mut slide_jump) = (false, false);
    let mut trace = String::from("step,x,y,height,pose\n");
    while game.run_view().status == RunStatus::Running {
        let before = game.player_view();
        let input = route.input(&game);
        game.advance(&[input]);
        let me = game.player_view();
        ceiling |= me.pose == Pose::Ceiling;
        wall_jump |= me.pose == Pose::WallJump;
        if input.jump.pressed && matches!(me.pose, Pose::Jump | Pose::DoubleJump) {
            dash_jump |= before.pose == Pose::Dash && before.vel.x.abs() > RUN_SPEED;
            bunnyhop |= me.pose == Pose::Jump
                && before.landed_at > 0
                && game.step() - before.landed_at <= 5
                && me.vel.x.abs() > RUN_SPEED;
        }
        // The slide pose with the standing box is the one of a slide jump: Down held on the step
        // of the jump. Let go on that step, the slide ends first and the jump is an ordinary one.
        slide_jump |= input.jump.pressed
            && before.pose == Pose::Slide
            && before.body_size.y == SLIDE_HEIGHT
            && me.pose == Pose::Slide
            && me.body_size.y > SLIDE_HEIGHT;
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
        "{course:?} {name}: {} ms, gates {:?}",
        view.elapsed_ms,
        &view.gate_ms[..gates]
    );
    Run {
        time_ms: view.elapsed_ms,
        gate_ms: view.gate_ms,
        checksum: game.checksum(),
        ceiling,
        dash_jump,
        bunnyhop,
        wall_jump,
        slide_jump,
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
fn only_the_fast_routes_need_the_advanced_techniques() {
    for routes in &ROUTES {
        let course = routes.course;
        let safe = play(course, "safe", routes.safe);
        let used = [
            safe.ceiling,
            safe.dash_jump,
            safe.bunnyhop,
            safe.wall_jump,
            safe.slide_jump,
        ];
        assert_eq!(used, [false; 5], "{course:?}, safe");
        let fast = play(course, "fast", routes.fast);
        let used = [fast.ceiling, fast.dash_jump, fast.bunnyhop];
        assert_eq!(used, [true; 3], "{course:?}, fast");
        // The low passages of courses 2 and 3, and the shaft of course 3, climbed from wall to
        // wall.
        let slides = matches!(course, CourseId::Two | CourseId::Three);
        assert!(fast.slide_jump || !slides, "{course:?}, slide jump");
        let shaft = course == CourseId::Three;
        assert!(fast.wall_jump || !shaft, "{course:?}, wall jump");
    }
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
