//! Compile les parcours (ADR 0022, point 2) : lit les fichiers de la liste, les analyse et écrit
//! des constantes Rust dans `OUT_DIR`, incluses par `src/course.rs`. Un fichier faux arrête la
//! compilation avec son nom, la ligne et la règle.

extern crate alloc;

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

#[path = "src/course/text.rs"]
mod text;

use text::{CourseText, TextGate, TextRect};

/// The courses of the game: file in `courses/` and the number it must carry. Each one has its
/// variant of `CourseId`, in `src/course.rs`.
const COURSES: [(&str, u8); 4] = [("test.txt", 255), ("1.txt", 1), ("2.txt", 2), ("3.txt", 3)];

fn main() -> ExitCode {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=src/course/text.rs");
    let root = env::var("CARGO_MANIFEST_DIR").expect("set by cargo");
    let mut constants = String::new();
    let mut files = String::new();
    let mut failed = false;
    for (file, id) in COURSES {
        println!("cargo::rerun-if-changed=courses/{file}");
        let path = Path::new(&root).join("courses").join(file);
        match read_course(&path, id) {
            Ok(course) => {
                write_course(&mut constants, &course);
                writeln!(files, "    ({file:?}, {id}, include_str!({path:?})),").expect("a string");
            }
            Err(error) => {
                println!("cargo::error=crates/sb_sim/courses/{file}{error}");
                failed = true;
            }
        }
    }
    if failed {
        return ExitCode::FAILURE;
    }
    // Name, number and text of each file, for the tests.
    write!(
        constants,
        "#[cfg(test)]\nstatic COURSE_FILES: &[(&str, u8, &str)] = &[\n{files}];\n"
    )
    .expect("a string");
    let out = env::var("OUT_DIR").expect("set by cargo");
    fs::write(Path::new(&out).join("courses.rs"), constants).expect("OUT_DIR is writable");
    ExitCode::SUCCESS
}

/// The course, or the end of the message, which starts with the name of the file.
fn read_course(path: &Path, id: u8) -> Result<CourseText, String> {
    // A file that is not in UTF-8 is an error here, without a line.
    let text = fs::read_to_string(path).map_err(|error| format!(": {error}"))?;
    text::parse(&text, id).map_err(|error| format!(":{}: {}", error.line, error.kind))
}

/// Writes `static COURSE_<id>: Course`.
fn write_course(out: &mut String, course: &CourseText) {
    let solids: Vec<String> = course.solids.iter().map(rect).collect();
    let spikes: Vec<String> = course
        .spikes
        .iter()
        .map(|s| {
            format!(
                "Spikes {{ zone: {}, side: Side::{:?} }}",
                rect(&s.zone),
                s.side
            )
        })
        .collect();
    let gates: Vec<String> = course.gates.iter().map(gate).collect();
    write!(
        out,
        "static COURSE_{id}: Course = Course {{
    name: {name:?},
    print: {print:#018x},
    arena: Arena {{
        frame: {frame},
        solids: &[{solids}],
        spawn: Vec2 {{ x: {x}, y: {y} }},
        bounds: {bounds},
    }},
    spikes: &[{spikes}],
    gates: &[{gates}],
    finish: {finish},
}};
",
        id = course.id,
        name = course.name,
        print = text::print(course),
        frame = rect(&course.frame),
        solids = solids.join(", "),
        x = course.start.x,
        y = course.start.y,
        bounds = rect(&course.bounds),
        spikes = spikes.join(", "),
        gates = gates.join(", "),
        finish = gate(&course.finish),
    )
    .expect("a string");
}

fn rect(rect: &TextRect) -> String {
    let TextRect { x0, y0, x1, y1 } = rect;
    format!("Rect {{ min: Vec2 {{ x: {x0}, y: {y0} }}, max: Vec2 {{ x: {x1}, y: {y1} }} }}")
}

fn gate(gate: &TextGate) -> String {
    let TextGate { x, y0, y1 } = gate;
    format!("Gate {{ x: {x}, top: {y0}, bottom: {y1} }}")
}
