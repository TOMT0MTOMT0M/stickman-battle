//! Temps du créateur de chaque parcours de Flow (ADR 0022, point 6 ; spec 007, critère 33) : la
//! meilleure course de Hugo ou de Tom. Les trois médailles en découlent, calculées à l'affichage.
//!
//! Le temps vient d'un replay rangé dans `crates/sb_replay/creator_times/` (P). Les tests de ce
//! module rejouent celui de chaque ligne qui vaut encore, et refusent un temps qui n'est pas le sien.

use sb_sim::{CourseId, SIM_VERSION};

/// One run of Hugo or Tom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CreatorTime {
    course: CourseId,
    /// [`crate::VerifiedRecord::time_ms`] of the replay.
    time_ms: i32,
    /// `SIM_VERSION` and `Course::print` of the day of the run.
    sim_version: u32,
    course_print: u64,
    /// File name in `crates/sb_replay/creator_times/`. Only the tests read the file.
    replay: &'static str,
}

/// Empty until Hugo or Tom runs the courses: never the time of the pilot of the tests.
///
/// To add a line:
/// 1. put the replay of the run in `crates/sb_replay/creator_times/`;
/// 2. `cargo run -p sb_replay --bin record-verify -- <file>` gives the course, the time in
///    milliseconds and the `SIM_VERSION`;
/// 3. copy the print of the course from `FROZEN_COURSE_PRINTS` (`sb_sim`);
/// 4. replace the line of the course that is still valid, if there is one.
///
/// Version and print are written as numbers, never as `SIM_VERSION` nor `course.data().print`: the
/// line would then stay valid after a change of the rules or of the course. An outdated line gives
/// no time and blocks nothing; it can stay or be removed with its replay.
///
/// ```text
/// CreatorTime {
///     course: CourseId::One,
///     time_ms: <milliseconds>,
///     sim_version: <number>,
///     course_print: 0x<16 digits>,
///     replay: "parkour-1.sbr",
/// },
/// ```
const CREATOR_TIMES: &[CreatorTime] = &[];

/// The creator's time of `course` in milliseconds, or nothing if neither Hugo nor Tom has run it
/// with the rules and the course of this build. The game then shows no medal (P).
pub fn creator_time_ms(course: CourseId) -> Option<i32> {
    time_in(CREATOR_TIMES, course)
}

fn time_in(lines: &[CreatorTime], course: CourseId) -> Option<i32> {
    lines
        .iter()
        .find(|line| line.course == course && line.is_valid())
        .map(|line| line.time_ms)
}

impl CreatorTime {
    /// Run with the rules and the course of this build.
    fn is_valid(&self) -> bool {
        self.sim_version == SIM_VERSION && self.course_print == self.course.data().print
    }
}

// The pilot of the routes, read at its place in `sb_sim`.
#[cfg(test)]
#[path = "../../sb_sim/tests/parkour/route.rs"]
mod route;

#[cfg(test)]
mod tests {
    use std::path::Path;

    use sb_sim::{MiniGame, PARKOUR_SOLO_SEED, Parkour, RunStatus};

    use super::route::Route;
    use super::*;
    use crate::{DEFAULT_CHECKPOINT_INTERVAL, GameSetup, Header, Limits, Recorder, verify_record};

    const COURSES: [CourseId; 4] = [
        CourseId::One,
        CourseId::Two,
        CourseId::Three,
        CourseId::Test,
    ];

    /// A line that is valid today.
    fn line(course: CourseId, time_ms: i32) -> CreatorTime {
        CreatorTime {
            course,
            time_ms,
            sim_version: SIM_VERSION,
            course_print: course.data().print,
            replay: "run.sbr",
        }
    }

    /// The rules of the table. Every time is above zero, a course has at most one valid line, and
    /// the replay of a valid line, given by `read`, is a run of this course in this time. The
    /// replay of an outdated line is not read. Gives the number of replays checked.
    fn check(
        lines: &[CreatorTime],
        read: impl Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<usize, String> {
        if let Some(line) = lines.iter().find(|line| line.time_ms <= 0) {
            return Err(format!("time not above zero: {line:?}"));
        }
        let valid: Vec<_> = lines.iter().filter(|line| line.is_valid()).collect();
        for (index, line) in valid.iter().enumerate() {
            if valid[..index].iter().any(|one| one.course == line.course) {
                return Err(format!("second valid line: {line:?}"));
            }
            let bytes = read(line.replay)?;
            let record = verify_record(&bytes, Limits::UNLIMITED)
                .map_err(|refusal| format!("replay refused: {refusal}, {line:?}"))?;
            if record.course != line.course {
                return Err(format!("replay of {:?}: {line:?}", record.course));
            }
            if record.time_ms != line.time_ms {
                return Err(format!("replay in {} ms: {line:?}", record.time_ms));
            }
        }
        Ok(valid.len())
    }

    /// The fast route of course 1, played by the pilot and recorded in memory: its replay and the
    /// time read in the game.
    fn pilot_run() -> (Vec<u8>, i32) {
        let course = CourseId::One;
        let mut route = Route::parse(include_str!("../../sb_sim/tests/parkour/routes/1-fast.txt"));
        let mut game = Parkour::new(Parkour::PLAYERS, PARKOUR_SOLO_SEED, course);
        let mut recorder = Recorder::new(Header {
            game: GameSetup::Parkour { course },
            players: 1,
            seed: PARKOUR_SOLO_SEED,
            checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
        })
        .unwrap();
        while game.run_view().status == RunStatus::Running {
            let input = [route.input(&game)];
            game.advance(&input);
            recorder
                .record(game.step(), &input, game.checksum())
                .unwrap();
        }
        assert_eq!(game.run_view().status, RunStatus::Finished);
        assert_eq!(route.cues_left(), 0, "cues never played");
        (recorder.finish().to_bytes(), game.run_view().elapsed_ms)
    }

    #[test]
    fn the_table_tells_the_verified_time_of_its_replays() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("creator_times");
        let checked = check(CREATOR_TIMES, |name| {
            let path = folder.join(name);
            std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))
        });
        let with_a_time = COURSES
            .into_iter()
            .filter(|&course| creator_time_ms(course).is_some())
            .count();
        assert_eq!(checked, Ok(with_a_time));
    }

    #[test]
    fn a_valid_line_gives_its_time_to_its_course_only() {
        let lines = [line(CourseId::Two, 31_234), line(CourseId::One, 20_001)];
        assert_eq!(time_in(&lines, CourseId::One), Some(20_001));
        assert_eq!(time_in(&lines, CourseId::Two), Some(31_234));
        assert_eq!(time_in(&lines, CourseId::Three), None);
        assert_eq!(time_in(&lines, CourseId::Test), None);
    }

    #[test]
    fn an_empty_table_gives_no_time() {
        for course in COURSES {
            assert_eq!(time_in(&[], course), None);
        }
    }

    /// Lines of another version, older or newer, and of another state of the course.
    fn outdated_lines() -> [CreatorTime; 4] {
        let good = line(CourseId::One, 20_001);
        [
            CreatorTime {
                sim_version: SIM_VERSION - 1,
                ..good
            },
            CreatorTime {
                sim_version: SIM_VERSION + 1,
                ..good
            },
            CreatorTime {
                course_print: good.course_print ^ 1,
                ..good
            },
            // The print of another course is not enough either.
            CreatorTime {
                course_print: CourseId::Two.data().print,
                ..good
            },
        ]
    }

    #[test]
    fn a_line_of_another_version_or_print_gives_no_time() {
        for outdated in outdated_lines() {
            assert_eq!(time_in(&[outdated], CourseId::One), None, "{outdated:?}");
            // Nor does it hide the valid line that follows it.
            let lines = [outdated, line(CourseId::One, 19_000)];
            assert_eq!(time_in(&lines, CourseId::One), Some(19_000));
        }
    }

    #[test]
    fn the_check_accepts_the_verified_time_and_ignores_outdated_lines() {
        let (bytes, time_ms) = pilot_run();
        let mut lines = outdated_lines().map(|line| CreatorTime {
            replay: "gone.sbr",
            ..line
        });
        let read = |name: &str| match name {
            "run.sbr" => Ok(bytes.clone()),
            _ => Err(format!("{name} read")),
        };
        assert_eq!(check(&lines, read), Ok(0));
        lines[1] = line(CourseId::One, time_ms);
        assert_eq!(check(&lines, read), Ok(1));
        assert_eq!(check(&[], read), Ok(0));
    }

    #[test]
    fn the_check_refuses_a_table_that_does_not_tell_its_replays() {
        let (bytes, time_ms) = pilot_run();
        let refusal = |lines: &[CreatorTime], bytes: &[u8]| {
            check(lines, |_| Ok(bytes.to_vec())).expect_err("table accepted")
        };
        let good = line(CourseId::One, time_ms);
        for wrong in [time_ms - 1, time_ms + 1] {
            let text = refusal(&[line(CourseId::One, wrong)], &bytes);
            assert!(text.starts_with("replay in "), "{text}");
        }
        let text = refusal(&[line(CourseId::Two, time_ms)], &bytes);
        assert!(text.starts_with("replay of One"), "{text}");
        let text = refusal(&[good], &bytes[..bytes.len() - 1]);
        assert!(text.starts_with("replay refused"), "{text}");
        let text = refusal(&[good, good], &bytes);
        assert!(text.starts_with("second valid line"), "{text}");
        for wrong in [0, -1] {
            let text = refusal(&[line(CourseId::One, wrong)], &bytes);
            assert!(text.starts_with("time not above zero"), "{text}");
        }
        assert_eq!(
            check(&[good], |name| Err(format!("{name} missing"))),
            Err("run.sbr missing".to_owned())
        );
    }
}
