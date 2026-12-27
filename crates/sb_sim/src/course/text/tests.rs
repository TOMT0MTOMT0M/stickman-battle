use super::CourseErrorKind::*;
use super::*;
use crate::checksum::Checksum;
use crate::rng::Rng;
use alloc::format;
use alloc::string::ToString;
use alloc::vec;

/// A small valid course. The tests replace, remove or add a line: line 1 is `BASE[0]`.
const BASE: [&str; 10] = [
    "course 1",
    "id 7",
    "name Test",
    "frame 0 0 1000 500",
    "bounds 0 -100 1000 600",
    "start 100 400",
    "solid 0 400 1000 416",
    "spikes 500 380 520 400 up",
    "gate 300 -100 600",
    "finish 900 -100 600",
];

/// `BASE` with other lines: `(line number, new line)`. A number after the end adds a line.
fn base_with(changes: &[(usize, &str)]) -> String {
    let mut lines = BASE.to_vec();
    for &(line, new) in changes {
        if line <= lines.len() {
            lines[line - 1] = new;
        } else {
            assert_eq!(line, lines.len() + 1, "the added lines follow each other");
            lines.push(new);
        }
    }
    lines.join("\n")
}

fn parse_7(text: &str) -> Result<CourseText, CourseError> {
    parse(text, 7)
}

#[track_caller]
fn accepted(changes: &[(usize, &str)]) -> CourseText {
    parse_7(&base_with(changes)).expect("a valid course")
}

#[track_caller]
fn refused_text(text: &str, line: u32, kind: CourseErrorKind) {
    assert_eq!(parse_7(text), Err(CourseError { line, kind }));
}

#[track_caller]
fn refused(changes: &[(usize, &str)], line: u32, kind: CourseErrorKind) {
    refused_text(&base_with(changes), line, kind);
}

fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> TextRect {
    TextRect {
        x0: x0 * 256,
        y0: y0 * 256,
        x1: x1 * 256,
        y1: y1 * 256,
    }
}

fn gate(x: i32, y0: i32, y1: i32) -> TextGate {
    TextGate {
        x: x * 256,
        y0: y0 * 256,
        y1: y1 * 256,
    }
}

// --- What is read ---

#[test]
fn reads_every_line_in_units() {
    let course = parse_7(&BASE.join("\n")).unwrap();
    let expected = CourseText {
        id: 7,
        name: "Test".to_string(),
        frame: rect(0, 0, 1000, 500),
        bounds: rect(0, -100, 1000, 600),
        start: TextPoint {
            x: 100 * 256,
            y: 400 * 256,
        },
        solids: vec![rect(0, 400, 1000, 416)],
        spikes: vec![TextSpikes {
            zone: rect(500, 380, 520, 400),
            side: Side::Up,
        }],
        gates: vec![gate(300, -100, 600)],
        finish: gate(900, -100, 600),
    };
    assert_eq!(course, expected);
}

#[test]
fn reads_the_four_sides() {
    let sides = [
        ("up", Side::Up),
        ("down", Side::Down),
        ("left", Side::Left),
        ("right", Side::Right),
    ];
    for (word, side) in sides {
        let line = format!("spikes 500 380 520 400 {word}");
        assert_eq!(accepted(&[(8, &line)]).spikes[0].side, side);
    }
}

#[test]
fn sorts_solids_and_spikes_but_not_gates() {
    let course = accepted(&[
        (8, "spikes 600 0 610 10 up"),
        (9, "gate 800 0 10"),
        (11, "solid 0 100 20 116"),
        (12, "solid 0 100 10 116"),
        (13, "solid 0 100 10 108"),
        (14, "spikes 500 0 510 10 down"),
        (15, "gate 200 0 10"),
    ]);
    assert_eq!(
        course.solids,
        [
            rect(0, 100, 10, 108),
            rect(0, 100, 10, 116),
            rect(0, 100, 20, 116),
            rect(0, 400, 1000, 416)
        ]
    );
    let zones: Vec<TextRect> = course.spikes.iter().map(|s| s.zone).collect();
    assert_eq!(zones, [rect(500, 0, 510, 10), rect(600, 0, 610, 10)]);
    assert_eq!(course.gates, [gate(800, 0, 10), gate(200, 0, 10)]);
}

#[test]
fn sorts_by_x0_then_y0_then_x1_then_y1() {
    // In each pair of neighbours, the next field says the opposite of the one that decides.
    let sorted = [
        [200, 50, 210, 60], // x0 before y0
        [220, 10, 260, 20], // y0 before x1
        [220, 30, 230, 90], // x1 before y1
        [220, 30, 240, 40], // y1 alone
        [220, 30, 240, 50],
    ];
    let zones = sorted.map(|[x0, y0, x1, y1]| rect(x0, y0, x1, y1));
    // From the last to the first, then mixed.
    for order in [[4, 3, 2, 1, 0], [2, 4, 0, 3, 1]] {
        let mut text = base_with(&[(7, "#"), (8, "#")]);
        for [x0, y0, x1, y1] in order.map(|i: usize| sorted[i]) {
            text.push_str(&format!("\nsolid {x0} {y0} {x1} {y1}"));
            text.push_str(&format!("\nspikes {x0} {y0} {x1} {y1} up"));
        }
        // The floor of the start, the first of all.
        text.push_str("\nsolid 0 400 1000 416");
        let course = parse_7(&text).unwrap();
        assert_eq!(course.solids[0], rect(0, 400, 1000, 416));
        assert_eq!(course.solids[1..], zones);
        let spikes: Vec<TextRect> = course.spikes.iter().map(|s| s.zone).collect();
        assert_eq!(spikes, zones);
    }
}

#[test]
fn the_lines_after_the_header_come_in_any_order() {
    // The lines after the header in the reverse order, and no gate nor spikes.
    let text = [
        BASE[0], BASE[1], BASE[2], BASE[9], BASE[6], BASE[5], BASE[4], BASE[3],
    ]
    .join("\n");
    let course = parse_7(&text).unwrap();
    assert!(course.gates.is_empty() && course.spikes.is_empty());
}

#[test]
fn the_name_goes_to_the_end_of_the_line() {
    let course = accepted(&[(3, "  name \t L'\u{e9}t\u{e9}  # 1 \t")]);
    assert_eq!(course.name, "L'\u{e9}t\u{e9}  # 1");
}

// --- One test per refusal of ADR 0022, point 3 ---

#[test]
fn refusal_01_forbidden_character() {
    refused(&[(1, "\u{feff}course 1")], 1, ForbiddenCharacter);
    refused(&[(4, "frame 0 0 1000 500\u{0}")], 4, ForbiddenCharacter);
    refused(&[(4, "# \u{7f}")], 4, ForbiddenCharacter);
    refused(&[(4, "# \u{85}")], 4, ForbiddenCharacter);
    // A `\r` that is not part of a `\r\n`.
    refused(&[(4, "frame 0 0\r1000 500")], 4, ForbiddenCharacter);
    refused(&[(10, "finish 900 -100 600\r")], 10, ForbiddenCharacter);
}

#[test]
fn refusal_02_line_too_long() {
    let line = |bytes: usize| format!("#{}", "x".repeat(bytes - 1));
    accepted(&[(11, &line(200))]);
    refused(&[(11, &line(201))], 11, LineTooLong);
    // Bytes, not characters: 2 + 2 × 99 = 200, then 202.
    accepted(&[(11, &format!("# {}", "\u{e9}".repeat(99)))]);
    refused(
        &[(11, &format!("# {}", "\u{e9}".repeat(100)))],
        11,
        LineTooLong,
    );
    // The line ending does not count.
    let text = format!("{}\r\n{}\r\n", base_with(&[]), line(200));
    assert!(parse_7(&text).is_ok());
}

#[test]
fn refusal_03_too_many_lines() {
    let text = |lines: usize| format!("{}{}", BASE.join("\n"), "\n#".repeat(lines - 10));
    assert!(parse_7(&text(4096)).is_ok());
    assert!(parse_7(&format!("{}\n", text(4096))).is_ok());
    refused_text(&text(4097), 4097, TooManyLines);
}

#[test]
fn refusal_04_bad_format() {
    for line in [
        "course 2",
        "course",
        "course 1 1",
        "course one",
        "id 7",
        "COURSE 1",
    ] {
        refused(&[(1, line)], 1, BadFormat);
    }
    // Absent: the last line, 0 for an empty file.
    refused_text("", 0, BadFormat);
    refused_text("# nothing\n\n", 2, BadFormat);
}

#[test]
fn refusal_05_bad_id() {
    for line in [
        "id 0",
        "id 256",
        "id -7",
        "id",
        "id 7 7",
        "id x",
        "name Test",
    ] {
        refused(&[(2, line)], 2, BadId);
    }
    refused_text("course 1\n#\n#", 3, BadId);
    for id in [1, 255] {
        assert_eq!(
            parse(&base_with(&[(2, &format!("id {id}"))]), id).map(|course| course.id),
            Ok(id)
        );
    }
}

#[test]
fn refusal_06_unexpected_id() {
    refused(&[(2, "id 8")], 2, UnexpectedId);
}

#[test]
fn refusal_07_bad_name() {
    refused(&[(3, "name")], 3, BadName);
    refused(&[(3, "name \t ")], 3, BadName);
    refused(&[(3, "names Test")], 3, BadName);
    refused(&[(3, "frame 0 0 1000 500")], 3, BadName);
    refused_text("course 1\nid 7\n", 2, BadName);
    // Characters, not bytes.
    let line = |chars: usize| format!("name {}", "\u{e9}".repeat(chars));
    assert_eq!(accepted(&[(3, &line(40))]).name.chars().count(), 40);
    refused(&[(3, &line(41))], 3, BadName);
    accepted(&[(3, "name x")]);
}

#[test]
fn refusal_08_unknown_word() {
    refused(&[(11, "block 0 0 1 1")], 11, UnknownWord);
    refused(&[(11, "Solid 0 0 1 1")], 11, UnknownWord);
    // Only spaces and tabs separate the fields.
    refused(&[(11, "solid\u{a0}0 0 1 1")], 11, UnknownWord);
}

#[test]
fn refusal_09_wrong_field_count() {
    for line in [
        "frame 0 0 1",
        "bounds 0 0 1 1 1",
        "start 1",
        "solid 0 0 1 1 # comment",
        "spikes 0 0 1 1",
        "spikes",
        "gate 0 0 1 1",
        "finish",
    ] {
        refused(&[(11, line)], 11, WrongFieldCount);
    }
}

#[test]
fn refusal_10_not_an_integer() {
    // In two parts: `check-no-floats.sh` also reads the strings.
    let decimal = concat!("1", ".5");
    for field in [
        "+1", decimal, "0x1", "-", "--1", "1-", "a", "1000000", "0000001", "\u{661}", "1_0",
    ] {
        refused(&[(11, &format!("solid 0 0 {field} 10"))], 11, NotAnInteger);
    }
    // 6 digits, zeros included.
    let course = accepted(&[(11, "solid -0 000 000010 10")]);
    assert_eq!(course.solids[0], rect(0, 0, 10, 10));
}

#[test]
fn refusal_11_unknown_side() {
    for side in ["Up", "top", "1"] {
        refused(
            &[(11, &format!("spikes 0 0 10 10 {side}"))],
            11,
            UnknownSide,
        );
    }
}

#[test]
fn refusal_12_out_of_range() {
    refused(&[(11, "solid 0 0 100001 10")], 11, OutOfRange);
    refused(&[(11, "solid -100001 0 10 10")], 11, OutOfRange);
    refused(&[(11, "gate 999999 0 10")], 11, OutOfRange);
    let course = accepted(&[
        (4, "frame -100000 -100000 100000 100000"),
        (5, "bounds -100000 -100000 100000 100000"),
        (10, "finish 900 -100000 100000"),
    ]);
    assert_eq!(course.frame.x0, -25_600_000);
    assert_eq!(course.bounds.y1, 25_600_000);
}

#[test]
fn refusal_13_empty_shape() {
    for line in [
        "solid 10 0 10 10",
        "solid 11 0 10 10",
        "solid 0 10 10 10",
        "solid 0 11 10 10",
        "spikes 10 0 10 10 up",
        "gate 200 10 10",
        "gate 200 11 10",
    ] {
        refused(&[(11, line)], 11, EmptyShape);
    }
    refused(&[(4, "frame 0 0 0 500")], 4, EmptyShape);
    refused(&[(5, "bounds 0 600 1000 600")], 5, EmptyShape);
    refused(&[(10, "finish 900 600 600")], 10, EmptyShape);
    // One pixel is enough.
    accepted(&[(11, "solid 9 9 10 10"), (12, "gate 200 9 10")]);
}

#[test]
fn refusal_14_repeated() {
    for line in [3, 4, 5, 6, 10] {
        refused(&[(11, BASE[line - 1])], 11, Repeated);
    }
    refused(&[(11, "course 1")], 11, Repeated);
    refused(&[(11, "id 7")], 11, Repeated);
}

#[test]
fn refusal_15_too_many_elements() {
    let text = |line: &str, count: usize| {
        let mut text = BASE.join("\n");
        for _ in 0..count {
            text.push('\n');
            text.push_str(line);
        }
        text
    };
    // `BASE` already has one of each.
    let cases = [
        ("solid 0 0 10 10", 1000),
        ("spikes 0 0 10 10 up", 1000),
        ("gate 200 0 10", 5),
    ];
    for (line, max) in cases {
        assert!(parse_7(&text(line, max - 1)).is_ok(), "{line}");
        refused_text(&text(line, max), 10 + max as u32, TooManyElements);
    }
}

#[test]
fn refusal_16_missing() {
    for (line, word) in [(4, "frame"), (5, "bounds"), (6, "start"), (10, "finish")] {
        refused(&[(line, "#"), (11, "#")], 11, Missing(word));
    }
    // In this order, and not in the order of the file.
    refused(&[(5, "#"), (6, "#"), (10, "#")], 10, Missing("bounds"));
    refused(&[(6, "#"), (10, "#")], 10, Missing("start"));
    refused_text("course 1\nid 7\nname Test\n", 3, Missing("frame"));
}

#[test]
fn refusal_17_outside_frame() {
    for zone in ["-1 0 10 10", "990 0 1001 10", "0 -1 10 10", "0 490 10 501"] {
        refused(&[(11, &format!("solid {zone}"))], 11, OutsideFrame);
        refused(&[(11, &format!("spikes {zone} up"))], 11, OutsideFrame);
    }
    accepted(&[(11, "solid 0 0 10 10"), (12, "spikes 990 490 1000 500 up")]);
    // The first line of the file, whatever the kind.
    refused(
        &[(11, "spikes -1 0 10 10 up"), (12, "solid -1 0 10 10")],
        11,
        OutsideFrame,
    );
}

#[test]
fn refusal_18_outside_bounds() {
    for segment in ["-1 0 10", "1001 0 10", "200 -101 10", "200 0 601"] {
        refused(&[(11, &format!("gate {segment}"))], 11, OutsideBounds);
        refused(&[(10, &format!("finish {segment}"))], 10, OutsideBounds);
    }
    accepted(&[(10, "finish 1000 -100 600"), (11, "gate 0 -100 600")]);
    // The first line of the file, whatever the kind.
    refused(
        &[(10, "finish 1001 0 10"), (11, "gate -1 0 10")],
        10,
        OutsideBounds,
    );
}

#[test]
fn refusal_19_start_outside() {
    // The body is 28 × 96 px: 14 px on each side of `x`.
    accepted(&[(6, "start 14 400")]);
    refused(&[(6, "start 13 400")], 6, StartOutside);
    accepted(&[(6, "start 986 400")]);
    refused(&[(6, "start 987 400")], 6, StartOutside);
    accepted(&[(6, "start 100 96"), (11, "solid 50 96 150 100")]);
    refused(
        &[(6, "start 100 95"), (11, "solid 50 95 150 100")],
        6,
        StartOutside,
    );
    // The feet on the very bottom of the frame have no solid under them.
    refused(&[(6, "start 100 500"), (7, "#")], 6, StartNotGrounded);
    refused(&[(6, "start 100 501"), (7, "#")], 6, StartOutside);
    // In `frame`, but out of `bounds`.
    accepted(&[
        (5, "bounds 86 304 1000 600"),
        (9, "#"),
        (10, "finish 900 304 600"),
    ]);
    refused(
        &[
            (5, "bounds 87 304 1000 600"),
            (9, "#"),
            (10, "finish 900 304 600"),
        ],
        6,
        StartOutside,
    );
    refused(
        &[
            (5, "bounds 86 305 1000 600"),
            (9, "#"),
            (10, "finish 900 305 600"),
        ],
        6,
        StartOutside,
    );
}

// The standing body of `BASE`: x from 86 to 114, y from 304 to 400.

#[test]
fn refusal_20_start_in_solid() {
    accepted(&[(11, "solid 114 300 130 400"), (12, "solid 70 300 86 400")]);
    accepted(&[(11, "solid 80 290 120 304")]);
    refused(&[(11, "solid 113 300 130 400")], 6, StartInSolid);
    refused(&[(11, "solid 70 300 87 400")], 6, StartInSolid);
    refused(&[(11, "solid 80 290 120 305")], 6, StartInSolid);
}

#[test]
fn refusal_21_start_in_spikes() {
    accepted(&[(11, "spikes 114 380 130 400 up")]);
    refused(&[(11, "spikes 113 380 130 400 up")], 6, StartInSpikes);
}

#[test]
fn refusal_22_start_not_grounded() {
    refused(&[(7, "solid 0 401 1000 416")], 6, StartNotGrounded);
    refused(&[(7, "solid 114 400 1000 416")], 6, StartNotGrounded);
    refused(&[(7, "solid 0 400 86 416")], 6, StartNotGrounded);
    accepted(&[(7, "solid 113 400 1000 416")]);
    accepted(&[(7, "solid 0 400 87 416")]);
    refused(&[(7, "#")], 6, StartNotGrounded);
}

#[test]
fn refusal_23_start_on_gate() {
    for segment in ["86 -100 600", "114 -100 600", "100 399 600", "100 -100 305"] {
        refused(&[(11, &format!("gate {segment}"))], 6, StartOnGate);
        refused(&[(10, &format!("finish {segment}"))], 6, StartOnGate);
    }
    // One pixel beside, and end to end in height.
    for segment in ["85 -100 600", "115 -100 600", "100 400 600", "100 -100 304"] {
        accepted(&[(11, &format!("gate {segment}"))]);
        // The block above the head closes the last one (refusal 24).
        accepted(&[
            (10, &format!("finish {segment}")),
            (11, "solid 60 290 140 304"),
        ]);
    }
}

// In `BASE`, the line is at x = 900 and the floor goes from y = 400 to 416.
#[test]
fn refusal_24_finish_not_closed() {
    let ceiling = (11, "solid 800 180 1000 200");
    // From edge to edge of the bounds, without any block near the line.
    accepted(&[(7, "solid 0 400 200 416")]);
    // From a ceiling to the floor, then each end open in turn.
    accepted(&[(10, "finish 900 200 400"), ceiling]);
    refused(&[(10, "finish 900 200 400")], 10, FinishNotClosed);
    refused(&[(10, "finish 900 200 399"), ceiling], 10, FinishNotClosed);
    // One end on the edge of the bounds does not close the other one.
    accepted(&[(10, "finish 900 -100 400")]);
    refused(&[(10, "finish 900 -100 399")], 10, FinishNotClosed);
    accepted(&[(10, "finish 900 200 600"), ceiling]);
    refused(&[(10, "finish 900 201 600"), ceiling], 10, FinishNotClosed);
    // Near the edge of the bounds is not on it.
    refused(&[(10, "finish 900 -99 600")], 10, FinishNotClosed);
    refused(&[(10, "finish 900 -100 599")], 10, FinishNotClosed);
}

#[test]
fn an_end_of_the_finish_is_closed_from_face_to_face_of_a_block() {
    for (y, closed) in [
        (179, false),
        (180, true),
        (190, true),
        (200, true),
        (201, false),
    ] {
        let (top, bottom) = (
            format!("finish 900 {y} 400"),
            format!("finish 900 -100 {y}"),
        );
        for finish in [top, bottom] {
            let changes = [(10, finish.as_str()), (11, "solid 800 180 1000 200")];
            if closed {
                accepted(&changes);
            } else {
                refused(&changes, 10, FinishNotClosed);
            }
        }
    }
}

#[test]
fn the_block_that_closes_the_finish_reaches_31_px_on_each_side() {
    let finish = (10, "finish 900 200 400");
    accepted(&[finish, (11, "solid 869 180 931 200")]);
    // Too short on one side only, whatever the other one.
    refused(
        &[finish, (11, "solid 870 180 1000 200")],
        10,
        FinishNotClosed,
    );
    refused(
        &[finish, (11, "solid 800 180 930 200")],
        10,
        FinishNotClosed,
    );
    // Beside the line.
    refused(
        &[finish, (11, "solid 700 180 800 200")],
        10,
        FinishNotClosed,
    );
    // The same for the bottom end.
    let finish = (10, "finish 900 -100 200");
    accepted(&[finish, (11, "solid 869 200 931 220")]);
    refused(
        &[finish, (11, "solid 870 200 1000 220")],
        10,
        FinishNotClosed,
    );
    refused(
        &[finish, (11, "solid 800 200 930 220")],
        10,
        FinishNotClosed,
    );

    // To the unit, which a file cannot write.
    let (x, y) = (900 * PX, 200 * PX);
    let block = |left: i32, right: i32| TextRect {
        x0: x - left,
        y0: y,
        x1: x + right,
        y1: y + PX,
    };
    let margin = 31 * PX;
    assert!(block(margin, margin).closes(x, y));
    assert!(!block(margin - 1, margin).closes(x, y));
    assert!(!block(margin, margin - 1).closes(x, y));
    assert!(block(margin, margin).closes(x, y + PX));
    assert!(!block(margin, margin).closes(x, y - 1));
    assert!(!block(margin, margin).closes(x, y + PX + 1));
}

// ADR 0023, point 12: "a block". Provisional: several blocks end to end do not count as one.
#[test]
fn two_blocks_end_to_end_do_not_close_the_finish() {
    refused(
        &[
            (10, "finish 900 200 400"),
            (11, "solid 800 180 900 200"),
            (12, "solid 900 180 1000 200"),
        ],
        10,
        FinishNotClosed,
    );
}

// The rule is only for the finish line.
#[test]
fn a_gate_may_be_open() {
    accepted(&[(9, "gate 300 100 200")]);
}

// --- The order of the refusals ---

#[test]
fn the_lowest_rule_wins_inside_a_line() {
    let long = "x".repeat(200);
    refused(&[(11, &format!("\u{0}{long}"))], 11, ForbiddenCharacter);
    refused(&[(1, &format!("course 2 {long}"))], 1, LineTooLong);
    refused(&[(2, "id 256 7")], 2, BadId);
    refused(&[(11, "block x")], 11, UnknownWord);
    refused(&[(11, "spikes x top")], 11, WrongFieldCount);
    refused(&[(11, "spikes 200000 0 x 0 top")], 11, NotAnInteger);
    refused(&[(11, "spikes 200000 0 0 0 top")], 11, UnknownSide);
    refused(&[(11, "solid 200000 0 0 0")], 11, OutOfRange);
    refused(&[(11, "frame 0 0 0 0")], 11, EmptyShape);
    refused(&[(11, "course 1 1")], 11, WrongFieldCount);
    refused(&[(11, "name")], 11, WrongFieldCount);
    refused(&[(11, "id x")], 11, NotAnInteger);

    // Lines 4 097 and following: refusals 1 and 2 before 3, and 3 before the content.
    let comments = "\n#".repeat(4086);
    let text = |last: &str| format!("{}{comments}\n{last}", BASE.join("\n"));
    refused_text(&text("\u{0}"), 4097, ForbiddenCharacter);
    refused_text(&text(&long), 4097, TooManyLines);
    refused_text(&text(&format!("{long}x")), 4097, LineTooLong);
    refused_text(&text("block"), 4097, TooManyLines);

    // Too many elements, after an empty shape.
    let gates = "\ngate 200 0 10".repeat(4);
    let text = format!("{}{gates}\ngate 200 10 10", BASE.join("\n"));
    refused_text(&text, 15, EmptyShape);
}

#[test]
fn the_first_line_wins_between_lines() {
    refused(&[(4, "frame 0 0 0 0"), (5, "block")], 4, EmptyShape);
    refused(&[(11, "gate 0 0"), (12, "\u{0}")], 11, WrongFieldCount);
    refused(&[(2, "id 8"), (3, "name")], 2, UnexpectedId);
    // A line refusal comes before an absence and a rule between elements.
    refused(&[(4, "#"), (11, "block")], 11, UnknownWord);
    refused(&[(7, "solid -1 0 10 10"), (11, "block")], 11, UnknownWord);
}

#[test]
fn rules_between_elements_are_checked_in_order() {
    // Each pair breaks two rules. The first one is given, even from a later line.
    let outside_frame = (11, "solid -1 0 10 10");
    refused(&[(10, "#"), outside_frame], 11, Missing("finish"));
    refused(&[(9, "gate -1 0 10"), outside_frame], 11, OutsideFrame);
    refused(&[(6, "start 0 400"), (9, "gate -1 0 10")], 9, OutsideBounds);
    refused(
        &[(6, "start 0 400"), (11, "solid 0 300 10 400")],
        6,
        StartOutside,
    );
    refused(
        &[
            (11, "solid 100 390 110 400"),
            (12, "spikes 100 390 110 400 up"),
        ],
        6,
        StartInSolid,
    );
    refused(
        &[(7, "#"), (11, "spikes 100 390 110 400 up")],
        6,
        StartInSpikes,
    );
    refused(&[(7, "#"), (11, "gate 100 0 600")], 6, StartNotGrounded);
    refused(&[(10, "finish 100 0 600")], 6, StartOnGate);
}

#[test]
fn every_refusal_has_its_own_text() {
    let kinds = [
        ForbiddenCharacter,
        LineTooLong,
        TooManyLines,
        BadFormat,
        BadId,
        UnexpectedId,
        BadName,
        UnknownWord,
        WrongFieldCount,
        NotAnInteger,
        UnknownSide,
        OutOfRange,
        EmptyShape,
        Repeated,
        TooManyElements,
        Missing("frame"),
        OutsideFrame,
        OutsideBounds,
        StartOutside,
        StartInSolid,
        StartInSpikes,
        StartNotGrounded,
        StartOnGate,
        FinishNotClosed,
    ];
    let mut texts: Vec<String> = kinds.iter().map(ToString::to_string).collect();
    texts.sort();
    texts.dedup();
    assert_eq!(texts.len(), 24);
}

// --- The print ---

/// `BASE` with two of each list, to see their order.
const PAIRS: [(usize, &str); 3] = [
    (11, "solid 200 100 300 116"),
    (12, "spikes 600 380 620 400 left"),
    (13, "gate 700 0 100"),
];

#[test]
fn the_print_ignores_what_the_simulation_does_not_read() {
    let text = base_with(&PAIRS);
    let reference = print(&parse_7(&text).unwrap());
    let same = |text: &str| assert_eq!(print(&parse_7(text).unwrap()), reference, "{text}");

    same(&format!("{text}\n"));
    same(&text.replace('\n', "\r\n"));
    same(&format!("{}\r\n", text.replace('\n', "\r\n")));
    same(&text.replace(' ', " \t  "));
    same(&text.replace('\n', " \n\t"));
    same(&text.replace('\n', "\n\n"));
    same(&text.replace('\n', "\n  # comment\n"));
    let with = |changes: &[(usize, &str)]| base_with(&[&PAIRS[..], changes].concat());
    same(&with(&[(3, "name Another name")]));
    same(&with(&[(4, "frame -10 -20 1030 540")]));
    same(&with(&[(8, "spikes 500 380 520 400 down")]));
    // Solids, spikes, and other lines in another order.
    same(&with(&[(7, PAIRS[0].1), (11, BASE[6])]));
    same(&with(&[(8, PAIRS[1].1), (12, BASE[7])]));
    same(&with(&[(5, BASE[9]), (10, BASE[4])]));
}

#[test]
fn a_file_with_windows_line_endings_is_the_same_course() {
    let text = base_with(&PAIRS);
    assert_eq!(parse_7(&text.replace('\n', "\r\n")), parse_7(&text));
}

#[test]
fn the_order_of_spikes_with_the_same_zone_changes_nothing() {
    let up = "spikes 500 380 520 400 up";
    let left = "spikes 500 380 520 400 left";
    assert_eq!(
        accepted(&[(8, up), (11, left)]),
        accepted(&[(8, left), (11, up)])
    );
}

#[test]
fn the_print_sees_every_value_of_the_simulation() {
    type Value = fn(&mut CourseText) -> &mut i32;
    let values: [Value; 31] = [
        |c| &mut c.bounds.x0,
        |c| &mut c.bounds.y0,
        |c| &mut c.bounds.x1,
        |c| &mut c.bounds.y1,
        |c| &mut c.start.x,
        |c| &mut c.start.y,
        |c| &mut c.solids[0].x0,
        |c| &mut c.solids[0].y0,
        |c| &mut c.solids[0].x1,
        |c| &mut c.solids[0].y1,
        |c| &mut c.solids[1].x0,
        |c| &mut c.solids[1].y0,
        |c| &mut c.solids[1].x1,
        |c| &mut c.solids[1].y1,
        |c| &mut c.spikes[0].zone.x0,
        |c| &mut c.spikes[0].zone.y0,
        |c| &mut c.spikes[0].zone.x1,
        |c| &mut c.spikes[0].zone.y1,
        |c| &mut c.spikes[1].zone.x0,
        |c| &mut c.spikes[1].zone.y0,
        |c| &mut c.spikes[1].zone.x1,
        |c| &mut c.spikes[1].zone.y1,
        |c| &mut c.gates[0].x,
        |c| &mut c.gates[0].y0,
        |c| &mut c.gates[0].y1,
        |c| &mut c.gates[1].x,
        |c| &mut c.gates[1].y0,
        |c| &mut c.gates[1].y1,
        |c| &mut c.finish.x,
        |c| &mut c.finish.y0,
        |c| &mut c.finish.y1,
    ];
    let course = accepted(&PAIRS);
    let mut prints = vec![print(&course)];
    for value in values {
        for change in [-1, 1] {
            let mut changed = course.clone();
            *value(&mut changed) += change;
            prints.push(print(&changed));
        }
    }
    // One element less of each kind, and a solid turned into spikes.
    for (line, _) in PAIRS {
        let mut changes = PAIRS;
        changes[line - 11].1 = "#";
        prints.push(print(&accepted(&changes)));
    }
    prints.push(print(&accepted(&[
        (11, "spikes 200 100 300 116 up"),
        PAIRS[1],
        PAIRS[2],
    ])));
    // The gates in the other order.
    prints.push(print(&accepted(&[
        (9, PAIRS[2].1),
        PAIRS[0],
        PAIRS[1],
        (13, BASE[8]),
    ])));

    let count = prints.len();
    prints.sort_unstable();
    prints.dedup();
    assert_eq!(prints.len(), count, "two different courses share a print");
}

// --- What this file copies from the crate ---

#[test]
fn the_copies_are_equal_to_the_originals() {
    assert_eq!(PX, crate::UNITS_PER_PIXEL);
    assert_eq!(BODY_WIDTH, crate::BODY_WIDTH);
    assert_eq!(BODY_HEIGHT, crate::BODY_HEIGHT);
}

#[test]
fn the_print_is_the_checksum_of_the_same_fields() {
    let course = accepted(&PAIRS);
    let mut sum = Checksum::new();
    let write = |sum: &mut Checksum, values: &[i32]| {
        for &v in values {
            sum.write_i32(v);
        }
    };
    sum.write_u8(1);
    let b = course.bounds;
    write(&mut sum, &[b.x0, b.y0, b.x1, b.y1]);
    write(&mut sum, &[course.start.x, course.start.y]);
    sum.write_u32(2);
    for r in &course.solids {
        write(&mut sum, &[r.x0, r.y0, r.x1, r.y1]);
    }
    sum.write_u32(2);
    for TextSpikes { zone: r, .. } in &course.spikes {
        write(&mut sum, &[r.x0, r.y0, r.x1, r.y1]);
    }
    sum.write_u32(2);
    for g in course.gates.iter().chain([&course.finish]) {
        write(&mut sum, &[g.x, g.y0, g.y1]);
    }
    assert_eq!(print(&course), sum.finish());
}

// --- Any text ---

/// Checks what holds for any text: no panic, a line of the file, a sorted course.
fn check_any_text(text: &str) -> Result<CourseText, CourseError> {
    let result = parse_7(text);
    match &result {
        Ok(course) => {
            assert!(course.solids.is_sorted() && course.spikes.is_sorted());
            print(course);
        }
        Err(error) => assert!(error.line as usize <= text.lines().count(), "{error:?}"),
    }
    assert_eq!(parse_7(text), result);
    result
}

#[test]
fn random_texts_never_panic() {
    const PIECES: [&str; 44] = [
        "course",
        "id",
        "name",
        "frame",
        "bounds",
        "start",
        "solid",
        "spikes",
        "gate",
        "finish",
        "up",
        "down",
        "left",
        "right",
        " ",
        " ",
        " ",
        "\t",
        "\n",
        "\n",
        "\r\n",
        "\r",
        "#",
        "-",
        "+",
        ".",
        "0",
        "1",
        "7",
        "100",
        "400",
        "999999",
        "-999999",
        "100000",
        "-100000",
        "2147483648",
        "-2147483648",
        "99999999999999999999",
        "\u{0}",
        "\u{feff}",
        "\u{e9}",
        "\u{1f600}",
        "\u{a0}",
        "\u{2028}",
    ];
    fn piece(rng: &mut Rng) -> &'static str {
        PIECES[rng.below(PIECES.len() as u32) as usize]
    }
    let mut rng = Rng::from_seed(0x0022);
    let mut accepted = 0;
    let mut kinds: Vec<CourseErrorKind> = Vec::new();
    for round in 0..20_000 {
        let text = if round % 4 == 0 {
            // Pieces only.
            (0..rng.below(60)).map(|_| piece(&mut rng)).collect()
        } else {
            // The valid course, with a few fields or lines changed.
            let mut lines: Vec<Vec<&str>> = BASE.iter().map(|l| l.split(' ').collect()).collect();
            for _ in 0..=rng.below(3) {
                let line = rng.below(lines.len() as u32) as usize;
                match rng.below(4) {
                    0 => {
                        lines.remove(line);
                    }
                    1 => lines.push(lines[line].clone()),
                    _ => {
                        let field = rng.below(lines[line].len() as u32) as usize;
                        lines[line][field] = piece(&mut rng);
                    }
                }
            }
            let lines: Vec<String> = lines.iter().map(|fields| fields.join(" ")).collect();
            lines.join("\n")
        };
        match check_any_text(&text) {
            Ok(_) => accepted += 1,
            Err(error) if !kinds.contains(&error.kind) => kinds.push(error.kind),
            Err(_) => {}
        }
    }
    // The texts go deep enough to mean something: some are valid, and most refusals are seen.
    assert!(accepted > 100, "{accepted}");
    assert!(kinds.len() >= 18, "{kinds:?}");
}

#[test]
fn extreme_texts_never_panic() {
    let huge = "9".repeat(100_000);
    for text in [
        huge.as_str(),
        &"\n".repeat(100_000),
        &"\r".repeat(1000),
        "-",
        "\u{feff}",
        "course 1\nid -",
    ] {
        assert!(check_any_text(text).is_err());
    }
    // The largest coordinates everywhere, down to the body at the start.
    refused(
        &[
            (4, "frame -100000 -100000 100000 100000"),
            (5, "bounds -100000 -100000 100000 100000"),
            (6, "start -100000 -100000"),
        ],
        6,
        StartOutside,
    );
}
