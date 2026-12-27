//! Replays des deux routes de chaque parcours provisoire (P) de Flow (spec 007, critères 27 et 28,
//! tâche 14) : le pilote de `sb_sim` joue la route, la course est enregistrée, écrite, relue et
//! vérifiée. L'aller-retour des options et le refus d'une empreinte changée d'un bit, pour chacun des
//! parcours 1 à 3, sont ici aussi ; ceux du parcours de test, et tout le reste du critère 28, dans
//! `parkour.rs`.
//!
//! Tout se fait en mémoire : aucun replay de ces parcours n'est figé dans le dépôt tant que leurs
//! tracés ne sont pas définitifs. Le pilote et les routes sont lus à leur place, dans `sb_sim`.

#[path = "../../sb_sim/tests/parkour/route.rs"]
mod route;

mod common;

use std::num::NonZeroU16;

use common::{record_with_simulation, refused_by_every_reader, rehash};
use route::Route;
use sb_replay::{
    Checkpoint, DEFAULT_CHECKPOINT_INTERVAL, Game, GameSetup, Header, Limits, PARKOUR_GAME_ID,
    Refusal, Replay, ReplayError, verify_record, verify_replay,
};
use sb_sim::{CourseId, MiniGame, PARKOUR_SOLO_SEED, Parkour, RunStatus, StepInput};

/// The options in the header (ADR 0008): the number of the course, then its print (ADR 0023,
/// point 8).
const OPTIONS_AT: usize = 22;
const PRINT_AT: usize = OPTIONS_AT + 1;

/// Each course, its safe route, its fast route.
const ROUTES: [(CourseId, &str, &str); 3] = [
    (
        CourseId::One,
        include_str!("../../sb_sim/tests/parkour/routes/1-safe.txt"),
        include_str!("../../sb_sim/tests/parkour/routes/1-fast.txt"),
    ),
    (
        CourseId::Two,
        include_str!("../../sb_sim/tests/parkour/routes/2-safe.txt"),
        include_str!("../../sb_sim/tests/parkour/routes/2-fast.txt"),
    ),
    (
        CourseId::Three,
        include_str!("../../sb_sim/tests/parkour/routes/3-safe.txt"),
        include_str!("../../sb_sim/tests/parkour/routes/3-fast.txt"),
    ),
];

fn header(course: CourseId) -> Header {
    Header {
        game: GameSetup::Parkour { course },
        players: 1,
        seed: PARKOUR_SOLO_SEED,
        checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
    }
}

fn new_run(course: CourseId) -> Parkour {
    Parkour::new(Parkour::PLAYERS, PARKOUR_SOLO_SEED, course)
}

/// Plays `route` until the end of the run: the inputs, one list per step, and the final game.
fn play(course: CourseId, route: &str) -> (Vec<Vec<StepInput>>, Parkour) {
    let mut game = new_run(course);
    let mut route = Route::parse(route);
    let mut inputs = Vec::new();
    while game.run_view().status == RunStatus::Running {
        let input = route.input(&game);
        game.advance(&[input]);
        inputs.push(vec![input]);
    }
    assert_eq!(route.cues_left(), 0, "{course:?}: cues never played");
    (inputs, game)
}

/// Records `route`, writes it, reads it back, verifies it, and gives its verified time.
fn verified_time(course: CourseId, route: &str) -> i32 {
    let (inputs, direct) = play(course, route);
    let view = direct.run_view();
    assert_eq!(view.status, RunStatus::Finished, "{course:?}");

    let replay = record_with_simulation(header(course), &inputs);
    let bytes = replay.to_bytes();
    let back = Replay::from_bytes(&bytes).unwrap();
    assert_eq!(back, replay, "{course:?}");
    assert!(
        back.steps().eq(inputs.iter().map(Vec::as_slice)),
        "{course:?}: inputs read back"
    );

    let run = verify_replay(&bytes, Limits::UNLIMITED).unwrap();
    assert_eq!(run.header, header(course));
    assert_eq!(run.steps, direct.step(), "{course:?}");
    assert_eq!(run.final_state, direct.checksum(), "{course:?}");
    assert_eq!(run.ranking, [1], "{course:?}");

    let record = verify_record(&bytes, Limits::UNLIMITED).unwrap();
    assert_eq!(record.run, run, "{course:?}");
    assert_eq!(record.course, course);
    assert_eq!(record.time_ms, view.elapsed_ms, "{course:?}");
    assert_eq!(record.gates_passed, view.gates_passed, "{course:?}");
    assert_eq!(record.gate_ms, view.gate_ms, "{course:?}");
    record.time_ms
}

#[test]
fn both_routes_of_each_course_are_verified_and_the_fast_one_wins() {
    for (course, safe, fast) in ROUTES {
        let (safe, fast) = (verified_time(course, safe), verified_time(course, fast));
        assert!(fast < safe, "{course:?}: {fast} ms, not under {safe} ms");
    }
}

#[test]
fn the_options_of_each_course_write_and_read_back() {
    for (number, (course, ..)) in (1..).zip(ROUTES) {
        let replay = record_with_simulation(header(course), &vec![vec![StepInput::default()]; 70]);
        let bytes = replay.to_bytes();
        let mut options = vec![number];
        options.extend(course.data().print.to_le_bytes());
        assert_eq!(bytes[OPTIONS_AT - 2..OPTIONS_AT], [9, 0], "{course:?}");
        assert_eq!(bytes[OPTIONS_AT..OPTIONS_AT + 9], options, "{course:?}");

        let back = Replay::from_bytes(&bytes).unwrap();
        assert_eq!(back.header(), &header(course));
        assert_eq!(back.to_bytes(), bytes, "{course:?}");
        let info = Replay::peek(&bytes).unwrap();
        assert_eq!((info.game, info.options), (PARKOUR_GAME_ID, options));
        let game = Game::from_header(back.header()).unwrap();
        assert_eq!(game.as_parkour(), Some(&new_run(course)));
    }
}

// The file has a false checkpoint at each step: a reader that played even one step of it before
// looking at the print would say that it diverges at step 1, as the first assertion shows.
#[test]
fn one_bit_of_the_print_of_a_course_is_enough_to_refuse_its_replay() {
    for (course, _, fast) in ROUTES {
        let header = Header {
            checkpoint_interval: NonZeroU16::MIN,
            ..header(course)
        };
        let (inputs, _) = play(course, fast);
        let good = record_with_simulation(header, &inputs);
        let false_checkpoints: Vec<Checkpoint> = good
            .checkpoints()
            .iter()
            .map(|checkpoint| Checkpoint {
                state: !checkpoint.state,
                ..*checkpoint
            })
            .collect();
        let bytes = Replay::new(header, &inputs, false_checkpoints)
            .unwrap()
            .to_bytes();
        match verify_replay(&bytes, Limits::UNLIMITED) {
            Err(Refusal::Diverged(divergence)) => assert_eq!(divergence.step(), 1, "{course:?}"),
            other => panic!("{course:?}: {other:?}"),
        }

        let expected = course.data().print;
        for bit in 0..64 {
            let mut changed = bytes.clone();
            changed[PRINT_AT + bit / 8] ^= 1 << (bit % 8);
            rehash(&mut changed);
            refused_by_every_reader(
                &changed,
                ReplayError::CoursePrint {
                    course: course as u8,
                    recorded: expected ^ (1 << bit),
                    expected,
                },
            );
        }
    }
}
