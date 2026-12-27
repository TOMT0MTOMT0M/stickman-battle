//! Parcours du Parkour (ADR 0022) : données constantes hors de l'état, qui n'en garde que le
//! numéro, comme pour les arènes. Les constantes sont écrites par le script de build (`build.rs`)
//! depuis les fichiers de `courses/`.

pub(crate) mod text;

pub use text::Side;

use crate::arena::Arena;
use crate::checksum::Checksum;
use crate::geom::{Rect, Vec2};

// `COURSE_<id>`, one per file of the list of `build.rs`, and `COURSE_FILES` for the tests.
include!(concat!(env!("OUT_DIR"), "/courses.rs"));

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CourseId {
    /// The three courses of the prototype. Provisional (P): Hugo will confirm or replace them
    /// (`docs/specs/007-parcours-provisoires.md`).
    One = 1,
    Two = 2,
    Three = 3,
    /// Course of the tests, never offered to the player.
    Test = 255,
}

/// Vertical segment in `x`, `top` above `bottom`, in units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gate {
    pub x: i32,
    pub top: i32,
    pub bottom: i32,
}

/// Deadly zone. It is not solid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spikes {
    pub zone: Rect,
    /// Where the points are turned, only for the drawing.
    pub side: Side,
}

#[derive(Debug)]
pub struct Course {
    pub name: &'static str,
    /// Print of what changes the simulation (ADR 0022, point 4).
    pub print: u64,
    /// Frame, solids, start and death limits.
    pub arena: Arena,
    pub spikes: &'static [Spikes],
    /// In the order of the run.
    pub gates: &'static [Gate],
    pub finish: Gate,
}

impl CourseId {
    pub fn data(self) -> &'static Course {
        match self {
            CourseId::One => &COURSE_1,
            CourseId::Two => &COURSE_2,
            CourseId::Three => &COURSE_3,
            CourseId::Test => &COURSE_255,
        }
    }

    /// The course of this number, the one its file and the options of a replay carry.
    pub fn from_number(n: u8) -> Option<CourseId> {
        match n {
            1 => Some(CourseId::One),
            2 => Some(CourseId::Two),
            3 => Some(CourseId::Three),
            255 => Some(CourseId::Test),
            _ => None,
        }
    }

    pub(crate) fn write_to(&self, sum: &mut Checksum) {
        sum.write_u8(*self as u8);
    }
}

#[cfg(test)]
mod content_tests;

#[cfg(test)]
mod tests {
    extern crate std;

    use super::text::{TextGate, TextRect, parse, print};
    use super::*;
    use alloc::string::String;
    use alloc::vec::Vec;

    /// Print of each course of the repository. The values were calculated outside of the crate,
    /// by a Python script written from the text of ADR 0022, point 4.
    const FROZEN_COURSE_PRINTS: [(CourseId, u64); 4] = [
        (CourseId::Test, 0xf5d8_fd21_edb7_38c0),
        (CourseId::One, 0xcc0b_f047_fe9a_5392),
        (CourseId::Two, 0x514e_d377_b854_664d),
        (CourseId::Three, 0x0bd8_a3c4_09b2_25c9),
    ];

    /// The courses of the list of `build.rs`, with the text of their file.
    fn courses() -> impl Iterator<Item = (CourseId, &'static str)> {
        COURSE_FILES.iter().map(|&(_, id, text)| {
            let course = CourseId::from_number(id).expect("every listed course has its variant");
            (course, text)
        })
    }

    fn rect(rect: TextRect) -> Rect {
        Rect {
            min: Vec2 {
                x: rect.x0,
                y: rect.y0,
            },
            max: Vec2 {
                x: rect.x1,
                y: rect.y1,
            },
        }
    }

    fn gate(gate: TextGate) -> Gate {
        Gate {
            x: gate.x,
            top: gate.y0,
            bottom: gate.y1,
        }
    }

    #[test]
    fn numbers_and_courses_match() {
        let known: Vec<u8> = (0..=u8::MAX)
            .filter(|&n| CourseId::from_number(n).is_some())
            .collect();
        for &n in &known {
            assert_eq!(CourseId::from_number(n).map(|id| id as u8), Some(n));
        }
        let mut listed: Vec<u8> = COURSE_FILES.iter().map(|&(_, id, _)| id).collect();
        listed.sort_unstable();
        assert_eq!(known, listed);
    }

    // The build script only reads its list: a file without its line there would be ignored.
    #[test]
    fn every_file_of_the_folder_is_in_the_list() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/courses");
        let mut found: Vec<String> = std::fs::read_dir(folder)
            .expect("the folder of the courses")
            .map(|entry| {
                entry
                    .expect("a file")
                    .file_name()
                    .into_string()
                    .expect("UTF-8")
            })
            .filter(|name| name.ends_with(".txt"))
            .collect();
        found.sort_unstable();
        let mut listed: Vec<&str> = COURSE_FILES.iter().map(|&(file, _, _)| file).collect();
        listed.sort_unstable();
        assert_eq!(found, listed, "add the file to COURSES, in build.rs");
    }

    #[test]
    fn the_constants_are_what_parse_reads() {
        for (id, text) in courses() {
            let read = parse(text, id as u8).expect("the build script accepted it");
            let course = id.data();
            assert_eq!(course.name, read.name);
            assert_eq!(course.print, print(&read));
            assert_eq!(course.arena.frame, rect(read.frame));
            assert_eq!(course.arena.bounds, rect(read.bounds));
            assert_eq!(
                (course.arena.spawn.x, course.arena.spawn.y),
                (read.start.x, read.start.y)
            );
            let solids: Vec<Rect> = read.solids.iter().map(|&solid| rect(solid)).collect();
            assert_eq!(course.arena.solids, solids);
            let spikes: Vec<Spikes> = read
                .spikes
                .iter()
                .map(|s| Spikes {
                    zone: rect(s.zone),
                    side: s.side,
                })
                .collect();
            assert_eq!(course.spikes, spikes);
            let gates: Vec<Gate> = read.gates.iter().map(|&g| gate(g)).collect();
            assert_eq!(course.gates, gates);
            assert_eq!(course.finish, gate(read.finish));
        }
    }

    #[test]
    fn the_prints_are_frozen() {
        let prints: Vec<(CourseId, u64)> = courses().map(|(id, _)| (id, id.data().print)).collect();
        assert_eq!(
            prints, FROZEN_COURSE_PRINTS,
            "the print of a course changed: bump SIM_VERSION, follow its procedure \
             (crates/sb_sim/src/lib.rs), then copy the new print in FROZEN_COURSE_PRINTS. \
             No bump for a course only added, only the line here, nor for a change of courses 1 to \
             3 as long as they are provisional, only the line here and, if a route meets the \
             change, its sums in FROZEN_ROUTE_SUMS (crates/sb_sim/tests/parkour_routes.rs): not \
             once the courses of Hugo are in, nor once \
             Flow is played online (the online handshake does not carry the print), nor once an \
             online leaderboard exists (ADR 0022, point 4)"
        );
    }
}
