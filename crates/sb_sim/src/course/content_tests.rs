//! Règles de contenu des parcours (ADR 0023, points 3, 4 et 12) : ce que l'analyseur accepte, mais
//! qu'un parcours livré ne doit pas avoir. Elles passent sur chaque fichier de la liste de
//! `build.rs` : un parcours ajouté n'a rien à écrire ici.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::COURSE_FILES;
use super::text::{CourseText, FINISH_MARGIN, parse};
use crate::UNITS_PER_PIXEL;

/// (H) Less could be jumped over in one step (ADR 0023, point 3).
const MIN_SPIKES: i32 = 4 * UNITS_PER_PIXEL;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    ThinSpikes,
    /// The left or right edge of a block, too close to the finish line at its height.
    EdgeNearFinish,
    /// A gate that a step may cross just after the finish line.
    GateBeyondFinish,
    GateCount,
}

/// The rules that `course` breaks, in the order of `Fault`.
fn faults(course: &CourseText) -> Vec<Fault> {
    let finish = course.finish;
    let near = |x: i32| (x - finish.x).abs() < FINISH_MARGIN;

    let thin = course.spikes.iter().any(|spikes| {
        let zone = spikes.zone;
        zone.x1 - zone.x0 < MIN_SPIKES || zone.y1 - zone.y0 < MIN_SPIKES
    });
    let edge = course.solids.iter().any(|solid| {
        solid.y0 < finish.y1 && finish.y0 < solid.y1 && (near(solid.x0) || near(solid.x1))
    });
    // A line from edge to edge of the bounds is always reached from the side of the start. A
    // shorter one may be reached from both sides: beyond it is then either side.
    let whole = finish.y0 == course.bounds.y0 && finish.y1 == course.bounds.y1;
    let start_side = (course.start.x - finish.x).signum();
    let beyond = course.gates.iter().any(|gate| {
        let side = (gate.x - finish.x).signum();
        near(gate.x) && side != 0 && !(whole && side == start_side)
    });
    let count = !(3..=5).contains(&course.gates.len());

    [
        (thin, Fault::ThinSpikes),
        (edge, Fault::EdgeNearFinish),
        (beyond, Fault::GateBeyondFinish),
        (count, Fault::GateCount),
    ]
    .into_iter()
    .filter_map(|(broken, fault)| broken.then_some(fault))
    .collect()
}

// The constants of the game are what `parse` reads: see `the_constants_are_what_parse_reads`.
#[test]
fn every_course_follows_the_content_rules() {
    assert!(!COURSE_FILES.is_empty());
    for &(file, id, text) in COURSE_FILES {
        let course = parse(text, id).expect("the build script accepted it");
        assert_eq!(faults(&course), [], "{file}");
    }
}

/// A course that follows every rule, but for `lines`. Its finish line is at x = 900.
fn course_with(lines: &[&str]) -> CourseText {
    let text = format!(
        "course 1\nid 7\nname Test\nframe 0 0 1000 500\nbounds 0 -100 1000 600\n\
         start 100 400\nsolid 0 400 1000 416\n{}",
        lines.join("\n")
    );
    parse(&text, 7).expect("the parser accepts it: only the content is wrong")
}

const FINISH: &str = "finish 900 -100 600";
const GATES: &str = "gate 300 -100 600\ngate 500 -100 600\ngate 700 -100 600";

#[track_caller]
fn check(lines: &[&str], expected: &[Fault]) {
    assert_eq!(faults(&course_with(lines)), expected, "{lines:?}");
}

#[test]
fn spikes_under_4_px_are_a_fault() {
    for (zone, expected) in [
        ("500 380 504 384", &[][..]),
        ("500 380 503 400", &[Fault::ThinSpikes]),
        ("500 380 520 383", &[Fault::ThinSpikes]),
    ] {
        check(&[FINISH, GATES, &format!("spikes {zone} up")], expected);
    }
}

#[test]
fn an_edge_of_a_block_near_the_finish_is_a_fault() {
    const FAULT: &[Fault] = &[Fault::EdgeNearFinish];
    for (block, expected) in [
        // The left edge after the line, then the right edge before it.
        ("931 300 1000 400", &[][..]),
        ("930 300 1000 400", FAULT),
        ("800 300 869 400", &[]),
        ("800 300 870 400", FAULT),
        // The other edge of a block that crosses the line.
        ("800 300 930 400", FAULT),
        ("870 300 1000 400", FAULT),
        // An edge right on the line.
        ("900 300 1000 400", FAULT),
    ] {
        check(&[FINISH, GATES, &format!("solid {block}")], expected);
    }
}

// Here the line goes from 200 to 400, between a ceiling and the floor.
#[test]
fn an_edge_out_of_the_height_of_the_finish_is_not_a_fault() {
    for (block, expected) in [
        ("910 100 920 200", &[][..]),
        ("910 100 920 201", &[Fault::EdgeNearFinish]),
        ("910 400 920 416", &[]),
        ("910 399 920 416", &[Fault::EdgeNearFinish]),
    ] {
        let lines = [
            "finish 900 200 400",
            "solid 800 180 1000 200",
            GATES,
            &format!("solid {block}"),
        ];
        check(&lines, expected);
    }
}

#[test]
fn a_gate_just_beyond_the_finish_is_a_fault() {
    const FAULT: &[Fault] = &[Fault::GateBeyondFinish];
    let two = "gate 300 -100 600\ngate 500 -100 600";
    for (x, expected) in [
        (901, FAULT),
        (930, FAULT),
        (931, &[]),
        (870, &[]),
        (900, &[]),
    ] {
        check(&[FINISH, two, &format!("gate {x} -100 600")], expected);
    }
    // The start at the right of the line: beyond it is on the left.
    let two = "gate 700 -100 600\ngate 500 -100 600";
    for (x, expected) in [(49, FAULT), (20, FAULT), (19, &[]), (51, &[])] {
        let lines = ["finish 50 -100 600", two, &format!("gate {x} -100 600")];
        check(&lines, expected);
    }
    // A short line may be reached from both sides.
    let two = "gate 300 -100 600\ngate 500 -100 600";
    for (x, expected) in [(869, &[][..]), (870, FAULT), (930, FAULT), (931, &[])] {
        let lines = ["finish 900 -100 400", two, &format!("gate {x} -100 600")];
        check(&lines, expected);
    }
}

#[test]
fn less_than_3_gates_is_a_fault() {
    for (count, expected) in [
        (0, &[Fault::GateCount][..]),
        (2, &[Fault::GateCount]),
        (3, &[]),
        (5, &[]),
    ] {
        let gates: Vec<String> = (0..count)
            .map(|i| format!("gate {} -100 600", 300 + 100 * i))
            .collect();
        check(&[FINISH, &gates.join("\n")], expected);
    }
}
