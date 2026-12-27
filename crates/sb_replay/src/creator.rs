//! Temps du créateur de chaque parcours de Flow (ADR 0022, point 6 ; spec 007, critère 33) : la
//! meilleure course de Hugo ou de Tom. Les trois médailles en découlent, calculées à l'affichage.
//!
//! Le temps vient d'un replay rangé dans `crates/sb_replay/creator_times/` (P). Les tests de ce
//! module lisent l'en-tête du replay de chaque ligne, rejouent celui de chaque ligne qui vaut
//! encore, et refusent une ligne qui ne dit pas ce que dit son replay.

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
/// To add a line, from Git Bash at the root of the repository, here for course 1:
///
/// 0. The game keeps the best run in a text file, its replay in hexadecimal on the line `best`.
///    Take it before a new version of the game or of the course: the replay is dropped then.
///    ```text
///    REC="$APPDATA/Godot/app_userdata/Stickman Battle/records/parkour-1.rec"
///    mkdir -p crates/sb_replay/creator_times
///    sed -n 's/^best [^ ]* [^ ]* [^ ]* //p' "$REC" | xxd -r -p > crates/sb_replay/creator_times/parkour-1.sbr
///    ```
/// 1. `cargo run -p sb_replay --bin record-verify -- crates/sb_replay/creator_times/parkour-1.sbr`
///    must say `Résultat : vérifié`, and gives the course.
/// 2. `grep '^best ' "$REC" | cut -d ' ' -f 2-4` gives the `SIM_VERSION`, the print of the course
///    and the time in milliseconds, in this order.
/// 3. Write the line, in place of the one of the course that is still valid, if there is one.
/// 4. `cargo test -p sb_replay creator` compares the line with its replay, and tells the right
///    value if one is wrong.
///
/// No test knows who ran: the review must see that the run is one of Hugo or Tom.
///
/// Version and print are written as numbers, never as `SIM_VERSION` nor `course.data().print`: the
/// tests would then refuse the line after a change of the rules or of the course, instead of
/// letting it be outdated. An outdated line gives no time and blocks nothing. Keep it with its
/// replay, the new one under another name, or remove both.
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
    use crate::{
        DEFAULT_CHECKPOINT_INTERVAL, Fnv1a64, GameSetup, Header, Limits, PARKOUR_GAME_ID, Recorder,
        Replay, verify_record,
    };

    fn courses() -> impl Iterator<Item = CourseId> {
        (0..=u8::MAX).filter_map(CourseId::from_number)
    }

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

    /// What the header of a replay of the Parkour says, whatever its `SIM_VERSION` and its print:
    /// version, number of the course, print.
    fn header(bytes: &[u8]) -> Result<(u32, u8, u64), String> {
        let info = Replay::peek(bytes).map_err(|error| error.to_string())?;
        match (info.game, info.options.split_first()) {
            (PARKOUR_GAME_ID, Some((&course, print))) if print.len() == 8 => {
                let print = u64::from_le_bytes(print.try_into().unwrap());
                Ok((info.sim_version, course, print))
            }
            (game, _) => Err(format!("not a run of the Parkour, game {game}")),
        }
    }

    /// The rules of the table. Every time is above zero, a course has at most one valid line, and
    /// every line has its replay, given by `read`, whose header has the version, the course and
    /// the print of the line. The replay of a valid line is played back and has its time; the one
    /// of an outdated line cannot be. The errors tell the value to write. Gives the number of
    /// valid lines.
    fn check(
        lines: &[CreatorTime],
        read: impl Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<usize, String> {
        let mut valid: Vec<&CreatorTime> = Vec::new();
        for line in lines {
            if line.time_ms <= 0 {
                return Err(format!("time not above zero: {line:?}"));
            }
            let bytes = read(line.replay)?;
            let (sim_version, course, print) =
                header(&bytes).map_err(|error| format!("replay refused: {error}, {line:?}"))?;
            if course != line.course as u8 {
                return Err(format!("the replay says course {course}: {line:?}"));
            }
            if sim_version != line.sim_version {
                return Err(format!(
                    "the replay says sim_version: {sim_version}, not {}: {line:?}",
                    line.sim_version
                ));
            }
            if print != line.course_print {
                return Err(format!(
                    "the replay says course_print: {print:#018x}, not {:#018x}: {line:?}",
                    line.course_print
                ));
            }
            if !line.is_valid() {
                continue;
            }
            if valid.iter().any(|one| one.course == line.course) {
                return Err(format!("second valid line: {line:?}"));
            }
            let record = verify_record(&bytes, Limits::UNLIMITED)
                .map_err(|refusal| format!("replay refused: {refusal}, {line:?}"))?;
            if record.time_ms != line.time_ms {
                return Err(format!(
                    "the replay says time_ms: {}: {line:?}",
                    record.time_ms
                ));
            }
            valid.push(line);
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
        let with_a_time = courses()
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
        for course in courses() {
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

    /// `bytes` as written by a build of another version, or of another state of the course: `field`
    /// replaced from byte `at` of the header, and the file hash that goes with it.
    fn rewritten(bytes: &[u8], at: usize, field: &[u8]) -> Vec<u8> {
        let mut bytes = bytes.to_vec();
        bytes[at..at + field.len()].copy_from_slice(field);
        let hashed = bytes.len() - 8;
        let hash = Fnv1a64::hash(&bytes[..hashed]);
        bytes[hashed..].copy_from_slice(&hash.to_le_bytes());
        bytes
    }

    /// Places of ADR 0008 in the file.
    const SIM_VERSION_AT: usize = 6;
    const PRINT_AT: usize = 23;

    #[test]
    fn the_check_accepts_the_verified_time_and_outdated_lines_with_their_replays() {
        let (bytes, time_ms) = pilot_run();
        let good = line(CourseId::One, time_ms);
        let files = outdated_lines().map(|line| {
            let file = rewritten(&bytes, SIM_VERSION_AT, &line.sim_version.to_le_bytes());
            let file = rewritten(&file, PRINT_AT, &line.course_print.to_le_bytes());
            // It does not play back any more, only its header is read.
            verify_record(&file, Limits::UNLIMITED).unwrap_err();
            (line, file)
        });
        for (outdated, file) in &files {
            let outdated = CreatorTime {
                replay: "old.sbr",
                ..*outdated
            };
            let read = |name: &str| match name {
                "old.sbr" => Ok(file.clone()),
                _ => Ok(bytes.clone()),
            };
            assert_eq!(check(&[outdated], read), Ok(0));
            assert_eq!(check(&[outdated, good], read), Ok(1));
        }
        assert_eq!(check(&[], |_| Err("read".to_owned())), Ok(0));
    }

    /// Why `check` refuses `lines`, all with the replay `bytes`.
    fn refusal(lines: &[CreatorTime], bytes: &[u8]) -> String {
        check(lines, |_| Ok(bytes.to_vec())).expect_err("table accepted")
    }

    // A line copied wrong gives no time, like an outdated one: only its replay tells them apart.
    #[test]
    fn the_check_refuses_a_line_that_its_replay_contradicts() {
        let (bytes, time_ms) = pilot_run();
        let good = line(CourseId::One, time_ms);
        for sim_version in [SIM_VERSION - 1, SIM_VERSION + 1] {
            let wrong = CreatorTime {
                sim_version,
                ..good
            };
            let text = refusal(&[wrong], &bytes);
            let start = format!("the replay says sim_version: {SIM_VERSION}, not {sim_version}: ");
            assert!(text.starts_with(&start), "{text}");
        }
        let (right, wrong) = (good.course_print, CourseId::Test.data().print);
        let text = refusal(
            &[CreatorTime {
                course_print: wrong,
                ..good
            }],
            &bytes,
        );
        let start = format!("the replay says course_print: {right:#018x}, not {wrong:#018x}: ");
        assert!(text.starts_with(&start), "{text}");
        // Valid for its own course, or with the print of the replay.
        for course_print in [CourseId::Two.data().print, right] {
            let wrong = CreatorTime {
                course_print,
                ..line(CourseId::Two, time_ms)
            };
            let text = refusal(&[wrong], &bytes);
            assert!(text.starts_with("the replay says course 1: "), "{text}");
        }
        for wrong in [time_ms - 1, time_ms + 1] {
            let text = refusal(&[line(CourseId::One, wrong)], &bytes);
            let start = format!("the replay says time_ms: {time_ms}: ");
            assert!(text.starts_with(&start), "{text}");
        }
    }

    #[test]
    fn the_check_refuses_a_bad_table_or_a_bad_replay() {
        let (bytes, time_ms) = pilot_run();
        let good = line(CourseId::One, time_ms);
        let text = refusal(&[good, good], &bytes);
        assert!(text.starts_with("second valid line"), "{text}");
        for wrong in [0, -1] {
            let text = refusal(&[line(CourseId::One, wrong)], &bytes);
            assert!(text.starts_with("time not above zero"), "{text}");
        }
        let text = refusal(&[good], &bytes[..bytes.len() - 1]);
        assert!(text.starts_with("replay refused"), "{text}");
        let sabre = include_bytes!("../tests/data/sabre.sbr");
        let text = refusal(&[good], sabre);
        assert!(text.contains("not a run of the Parkour"), "{text}");
        // The header is right, a checkpoint is not.
        let last = bytes.len() - 9;
        let text = refusal(&[good], &rewritten(&bytes, last, &[!bytes[last]]));
        assert!(text.starts_with("replay refused"), "{text}");
        // Outdated or not, a line has its replay.
        for line in outdated_lines().into_iter().chain([good]) {
            assert_eq!(
                check(&[line], |name| Err(format!("{name} missing"))),
                Err("run.sbr missing".to_owned())
            );
        }
    }
}
