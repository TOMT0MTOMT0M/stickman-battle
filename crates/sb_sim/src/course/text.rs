//! Analyseur des parcours en fichiers texte et empreinte d'un parcours (ADR 0022, points 1, 3
//! et 4).
//!
//! Ce fichier est compilé deux fois : comme module de la crate, et par le script de build
//! (`build.rs`), qui l'inclut par `#[path]`. Il n'utilise donc que `core` et `alloc`, et aucun
//! type du reste de la crate. Ce qu'il recopie (taille du corps, FNV-1a) est comparé à
//! l'original par les tests.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

/// Units in one simulation pixel (ADR 0002), copy of `UNITS_PER_PIXEL`.
const PX: i32 = 256;
/// Copies of `BODY_WIDTH` and `BODY_HEIGHT`.
const BODY_WIDTH: i32 = 28 * PX;
const BODY_HEIGHT: i32 = 96 * PX;

const FORMAT: i32 = 1;
// (H) Technical limits of the format.
const MAX_LINES: u32 = 4096;
const MAX_LINE_BYTES: usize = 200;
const MAX_NAME_CHARS: usize = 40;
const MAX_ID: i32 = 255;
const MAX_COORDINATE: i32 = 100_000;
const MAX_SOLIDS: usize = 1000;
const MAX_SPIKES: usize = 1000;
/// Gates of a course, and size of the split times of a run (ADR 0023, point 1).
pub const MAX_GATES: usize = 5;
const MAX_DIGITS: usize = 6;
/// (H) More than the longest move of a body in one step, 30.7 px (ADR 0023, point 4). What closes
/// an end of the finish line reaches this far on each side of it.
pub const FINISH_MARGIN: i32 = 31 * PX;

/// A parsed course. Every coordinate is in units. Built by `parse`, which sorts `solids` and
/// `spikes`: `print` relies on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CourseText {
    pub id: u8,
    pub name: String,
    pub frame: TextRect,
    pub bounds: TextRect,
    pub start: TextPoint,
    pub solids: Vec<TextRect>,
    pub spikes: Vec<TextSpikes>,
    /// In the order of the file, which is the order of the run.
    pub gates: Vec<TextGate>,
    pub finish: TextGate,
}

/// `x0 y0` included, `x1 y1` excluded. The derived order is the sorting order of the course.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TextRect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextPoint {
    pub x: i32,
    pub y: i32,
}

/// Sorted by zone; the side only separates two spikes with the same zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TextSpikes {
    pub zone: TextRect,
    pub side: Side,
}

/// Vertical segment in `x`, from `y0` down to `y1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextGate {
    pub x: i32,
    pub y0: i32,
    pub y1: i32,
}

/// Where the points of the spikes are turned. Only for the drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    Up,
    Down,
    Left,
    Right,
}

/// First refusal of a file. The first line is number 1; 0 is an empty file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CourseError {
    pub line: u32,
    pub kind: CourseErrorKind,
}

/// The refusals of ADR 0022, point 3, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CourseErrorKind {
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
    /// The word of the missing line.
    Missing(&'static str),
    OutsideFrame,
    OutsideBounds,
    StartOutside,
    StartInSolid,
    StartInSpikes,
    StartNotGrounded,
    StartOnGate,
    FinishNotClosed,
}

impl fmt::Display for CourseErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ForbiddenCharacter => {
                f.write_str("byte order mark or control character other than a tab")
            }
            Self::LineTooLong => write!(f, "line longer than {MAX_LINE_BYTES} bytes"),
            Self::TooManyLines => write!(f, "more than {MAX_LINES} lines"),
            Self::BadFormat => write!(f, "the first line must be `course {FORMAT}`"),
            Self::BadId => write!(f, "the second line must be `id N`, N from 1 to {MAX_ID}"),
            Self::UnexpectedId => {
                f.write_str("this `id` is not the one the list of courses gives to this file")
            }
            Self::BadName => write!(
                f,
                "the third line must be `name` and 1 to {MAX_NAME_CHARS} characters"
            ),
            Self::UnknownWord => f.write_str("unknown first word"),
            Self::WrongFieldCount => f.write_str(
                "wrong number of fields for this word (no comment at the end of a line)",
            ),
            Self::NotAnInteger => write!(
                f,
                "a field is not an integer (an optional `-`, then 1 to {MAX_DIGITS} digits)"
            ),
            Self::UnknownSide => {
                f.write_str("the side of spikes must be `up`, `down`, `left` or `right`")
            }
            Self::OutOfRange => write!(
                f,
                "an integer is out of -{MAX_COORDINATE} to {MAX_COORDINATE}"
            ),
            Self::EmptyShape => {
                f.write_str("empty or reversed shape (x0 < x1 and y0 < y1 are needed)")
            }
            Self::Repeated => f.write_str("this line is allowed only once"),
            Self::TooManyElements => write!(
                f,
                "too many elements (at most {MAX_SOLIDS} `solid`, {MAX_SPIKES} `spikes`, \
                 {MAX_GATES} `gate`)"
            ),
            Self::Missing(word) => write!(f, "the `{word}` line is missing"),
            Self::OutsideFrame => f.write_str("this element goes out of `frame`"),
            Self::OutsideBounds => f.write_str("this segment goes out of `bounds`"),
            Self::StartOutside => {
                f.write_str("the body at the start goes out of `frame` or `bounds`")
            }
            Self::StartInSolid => f.write_str("the body at the start overlaps a `solid`"),
            Self::StartInSpikes => f.write_str("the body at the start overlaps `spikes`"),
            Self::StartNotGrounded => {
                f.write_str("no `solid` is right under the feet at the start")
            }
            Self::StartOnGate => {
                f.write_str("the body at the start touches a `gate` or the `finish`")
            }
            Self::FinishNotClosed => write!(
                f,
                "each end of the `finish` must be on the edge of `bounds`, or in one `solid` that \
                 reaches {} px or more on each side of the line",
                FINISH_MARGIN / PX
            ),
        }
    }
}

impl TextRect {
    fn contains(&self, other: &TextRect) -> bool {
        self.x0 <= other.x0 && self.y0 <= other.y0 && other.x1 <= self.x1 && other.y1 <= self.y1
    }

    /// Same meaning as `Rect::overlaps`: touching edges do not overlap.
    fn overlaps(&self, other: &TextRect) -> bool {
        self.x0 < other.x1 && other.x0 < self.x1 && self.y0 < other.y1 && other.y0 < self.y1
    }

    /// The segment is inside, its ends and `x` on the edge included.
    fn holds(&self, gate: &TextGate) -> bool {
        (self.x0..=self.x1).contains(&gate.x) && self.y0 <= gate.y0 && gate.y1 <= self.y1
    }

    /// The segment touches the box: `x` between its sides, sides included, and at least one unit
    /// of height in common.
    fn touches(&self, gate: &TextGate) -> bool {
        (self.x0..=self.x1).contains(&gate.x) && self.y0 < gate.y1 && gate.y0 < self.y1
    }

    /// This block closes the end at `(x, y)` of the finish line: the end is in it, faces included,
    /// and it reaches `FINISH_MARGIN` or more on each side.
    fn closes(&self, x: i32, y: i32) -> bool {
        (self.y0..=self.y1).contains(&y)
            && x - self.x0 >= FINISH_MARGIN
            && self.x1 - x >= FINISH_MARGIN
    }
}

/// An element and its line in the file.
type Located<T> = (u32, T);

/// What the lines after the header have given so far.
#[derive(Default)]
struct Body {
    frame: Option<TextRect>,
    bounds: Option<TextRect>,
    start: Option<Located<TextPoint>>,
    solids: Vec<Located<TextRect>>,
    spikes: Vec<Located<TextSpikes>>,
    gates: Vec<Located<TextGate>>,
    finish: Option<Located<TextGate>>,
}

/// Reads a course file. `expected_id` is the number the list of courses gives to this file.
/// Never panics, whatever the text.
pub fn parse(text: &str, expected_id: u8) -> Result<CourseText, CourseError> {
    let mut last_line = 0;
    let mut format_read = false;
    let mut id = None;
    let mut name = None;
    let mut body = Body::default();

    for (line, content) in (1u32..).zip(text.lines()) {
        last_line = line;
        let refuse = |kind| CourseError { line, kind };
        check_raw_line(line, content).map_err(refuse)?;
        let content = content.trim_matches(is_blank);
        if content.is_empty() || content.starts_with('#') {
            continue;
        }
        if !format_read {
            read_format(content).map_err(refuse)?;
            format_read = true;
        } else if id.is_none() {
            id = Some(read_id(content, expected_id).map_err(refuse)?);
        } else if name.is_none() {
            name = Some(read_name(content).map_err(refuse)?);
        } else {
            body.read(line, content).map_err(refuse)?;
        }
    }

    let absent = |kind| CourseError {
        line: last_line,
        kind,
    };
    if !format_read {
        return Err(absent(CourseErrorKind::BadFormat));
    }
    let id = id.ok_or(absent(CourseErrorKind::BadId))?;
    let name = name.ok_or(absent(CourseErrorKind::BadName))?;
    let missing = |word| absent(CourseErrorKind::Missing(word));
    let frame = body.frame.ok_or(missing("frame"))?;
    let bounds = body.bounds.ok_or(missing("bounds"))?;
    let start = body.start.ok_or(missing("start"))?;
    let finish = body.finish.ok_or(missing("finish"))?;

    check_places(&body, &frame, &bounds, finish)?;
    check_start(&body, &frame, &bounds, start, finish.1)?;
    check_finish(&body, &bounds, finish)?;

    let mut solids: Vec<TextRect> = body.solids.iter().map(|&(_, solid)| solid).collect();
    let mut spikes: Vec<TextSpikes> = body.spikes.iter().map(|&(_, spikes)| spikes).collect();
    solids.sort_unstable();
    spikes.sort_unstable();
    Ok(CourseText {
        id,
        name,
        frame,
        bounds,
        start: start.1,
        solids,
        spikes,
        gates: body.gates.iter().map(|&(_, gate)| gate).collect(),
        finish: finish.1,
    })
}

/// The only separators of a line.
fn is_blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

fn fields(content: &str) -> impl Iterator<Item = &str> {
    content.split(is_blank).filter(|field| !field.is_empty())
}

/// Refusals 1 to 3, for every line, comments included. `content` has no line ending any more.
fn check_raw_line(line: u32, content: &str) -> Result<(), CourseErrorKind> {
    if content
        .chars()
        .any(|c| c == '\u{feff}' || (c.is_control() && c != '\t'))
    {
        return Err(CourseErrorKind::ForbiddenCharacter);
    }
    if content.len() > MAX_LINE_BYTES {
        return Err(CourseErrorKind::LineTooLong);
    }
    if line > MAX_LINES {
        return Err(CourseErrorKind::TooManyLines);
    }
    Ok(())
}

/// The integer of a header line made of `word` and one integer, if it is one.
fn header_integer(content: &str, word: &str) -> Option<i32> {
    let mut fields = fields(content);
    if fields.next() != Some(word) {
        return None;
    }
    let value = integer(fields.next()?)?;
    fields.next().is_none().then_some(value)
}

fn read_format(content: &str) -> Result<(), CourseErrorKind> {
    if header_integer(content, "course") == Some(FORMAT) {
        Ok(())
    } else {
        Err(CourseErrorKind::BadFormat)
    }
}

fn read_id(content: &str, expected_id: u8) -> Result<u8, CourseErrorKind> {
    let id = header_integer(content, "id")
        .and_then(|id| u8::try_from(id).ok())
        .filter(|&id| id != 0)
        .ok_or(CourseErrorKind::BadId)?;
    if id == expected_id {
        Ok(id)
    } else {
        Err(CourseErrorKind::UnexpectedId)
    }
}

fn read_name(content: &str) -> Result<String, CourseErrorKind> {
    let name = content
        .split_once(is_blank)
        .filter(|&(word, _)| word == "name")
        .map(|(_, name)| name.trim_matches(is_blank))
        .ok_or(CourseErrorKind::BadName)?;
    if (1..=MAX_NAME_CHARS).contains(&name.chars().count()) {
        Ok(String::from(name))
    } else {
        Err(CourseErrorKind::BadName)
    }
}

/// An optional `-`, then 1 to 6 digits. At most 999 999 in absolute value: no overflow.
fn integer(field: &str) -> Option<i32> {
    let (negative, digits) = match field.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, field),
    };
    if !(1..=MAX_DIGITS).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value = digits
        .bytes()
        .fold(0, |value, digit| value * 10 + i32::from(digit - b'0'));
    Some(if negative { -value } else { value })
}

fn side(field: &str) -> Option<Side> {
    match field {
        "up" => Some(Side::Up),
        "down" => Some(Side::Down),
        "left" => Some(Side::Left),
        "right" => Some(Side::Right),
        _ => None,
    }
}

impl Body {
    /// One line after the header: refusals 8 to 15, in this order.
    fn read(&mut self, line: u32, content: &str) -> Result<(), CourseErrorKind> {
        let mut fields = fields(content);
        let word = fields.next().unwrap_or_default();
        let mut fields: Vec<&str> = fields.collect();
        let count = match word {
            "course" | "id" => 1,
            // The text of a name has no number of fields, but there is one.
            "name" => fields.len().max(1),
            "start" => 2,
            "gate" | "finish" => 3,
            "frame" | "bounds" | "solid" => 4,
            "spikes" => 5,
            _ => return Err(CourseErrorKind::UnknownWord),
        };
        if fields.len() != count {
            return Err(CourseErrorKind::WrongFieldCount);
        }
        if word == "name" {
            return Err(CourseErrorKind::Repeated);
        }
        let side_field = if word == "spikes" { fields.pop() } else { None };

        let mut values = [0; 4];
        for (value, field) in values.iter_mut().zip(&fields) {
            *value = integer(field).ok_or(CourseErrorKind::NotAnInteger)?;
        }
        let side = match side_field {
            Some(field) => side(field).ok_or(CourseErrorKind::UnknownSide)?,
            None => Side::Up,
        };
        for value in &mut values {
            if !(-MAX_COORDINATE..=MAX_COORDINATE).contains(value) {
                return Err(CourseErrorKind::OutOfRange);
            }
            *value *= PX;
        }

        let [a, b, c, d] = values;
        let point = TextPoint { x: a, y: b };
        let gate = TextGate { x: a, y0: b, y1: c };
        let rect = TextRect {
            x0: a,
            y0: b,
            x1: c,
            y1: d,
        };
        let empty = match word {
            "frame" | "bounds" | "solid" | "spikes" => a >= c || b >= d,
            "gate" | "finish" => b >= c,
            _ => false,
        };
        if empty {
            return Err(CourseErrorKind::EmptyShape);
        }
        match word {
            "frame" => set_once(&mut self.frame, rect),
            "bounds" => set_once(&mut self.bounds, rect),
            "start" => set_once(&mut self.start, (line, point)),
            "finish" => set_once(&mut self.finish, (line, gate)),
            "solid" => push(&mut self.solids, (line, rect), MAX_SOLIDS),
            "spikes" => {
                let spikes = TextSpikes { zone: rect, side };
                push(&mut self.spikes, (line, spikes), MAX_SPIKES)
            }
            "gate" => push(&mut self.gates, (line, gate), MAX_GATES),
            // `course` or `id` after the header.
            _ => Err(CourseErrorKind::Repeated),
        }
    }
}

fn set_once<T>(slot: &mut Option<T>, value: T) -> Result<(), CourseErrorKind> {
    if slot.is_some() {
        return Err(CourseErrorKind::Repeated);
    }
    *slot = Some(value);
    Ok(())
}

fn push<T>(list: &mut Vec<T>, value: T, max: usize) -> Result<(), CourseErrorKind> {
    if list.len() >= max {
        return Err(CourseErrorKind::TooManyElements);
    }
    list.push(value);
    Ok(())
}

/// Refusals 17 and 18. When several elements break the same rule, the first line is given.
fn check_places(
    body: &Body,
    frame: &TextRect,
    bounds: &TextRect,
    finish: Located<TextGate>,
) -> Result<(), CourseError> {
    let solids = body.solids.iter().copied();
    let spikes = body
        .spikes
        .iter()
        .map(|&(line, spikes)| (line, spikes.zone));
    let outside_frame = solids
        .chain(spikes)
        .filter(|(_, zone)| !frame.contains(zone))
        .map(|(line, _)| line)
        .min();
    if let Some(line) = outside_frame {
        let kind = CourseErrorKind::OutsideFrame;
        return Err(CourseError { line, kind });
    }
    let outside_bounds = body
        .gates
        .iter()
        .chain([&finish])
        .filter(|(_, gate)| !bounds.holds(gate))
        .map(|&(line, _)| line)
        .min();
    if let Some(line) = outside_bounds {
        let kind = CourseErrorKind::OutsideBounds;
        return Err(CourseError { line, kind });
    }
    Ok(())
}

/// Refusals 19 to 23: the standing body at the start. The line is the one of `start`.
fn check_start(
    body: &Body,
    frame: &TextRect,
    bounds: &TextRect,
    (line, start): Located<TextPoint>,
    finish: TextGate,
) -> Result<(), CourseError> {
    let standing = TextRect {
        x0: start.x - BODY_WIDTH / 2,
        y0: start.y - BODY_HEIGHT,
        x1: start.x + BODY_WIDTH / 2,
        y1: start.y,
    };
    let holds_up =
        |solid: &TextRect| solid.y0 == start.y && solid.x0 < standing.x1 && standing.x0 < solid.x1;
    let mut solids = body.solids.iter().map(|(_, solid)| solid);
    let mut spikes = body.spikes.iter().map(|(_, spikes)| &spikes.zone);
    let mut gates = body.gates.iter().map(|(_, gate)| gate).chain([&finish]);

    let kind = if !frame.contains(&standing) || !bounds.contains(&standing) {
        CourseErrorKind::StartOutside
    } else if solids.clone().any(|solid| solid.overlaps(&standing)) {
        CourseErrorKind::StartInSolid
    } else if spikes.any(|zone| zone.overlaps(&standing)) {
        CourseErrorKind::StartInSpikes
    } else if !solids.any(holds_up) {
        CourseErrorKind::StartNotGrounded
    } else if gates.any(|gate| standing.touches(gate)) {
        CourseErrorKind::StartOnGate
    } else {
        return Ok(());
    };
    Err(CourseError { line, kind })
}

/// Refusal 24: a body must not slip past an end of the finish line within a step (ADR 0023,
/// point 4). One block has to close an end: several blocks end to end do not.
fn check_finish(
    body: &Body,
    bounds: &TextRect,
    (line, finish): Located<TextGate>,
) -> Result<(), CourseError> {
    let in_block = |y| {
        let mut solids = body.solids.iter();
        solids.any(|(_, solid)| solid.closes(finish.x, y))
    };
    let top_closed = finish.y0 == bounds.y0 || in_block(finish.y0);
    let bottom_closed = finish.y1 == bounds.y1 || in_block(finish.y1);
    if top_closed && bottom_closed {
        Ok(())
    } else {
        let kind = CourseErrorKind::FinishNotClosed;
        Err(CourseError { line, kind })
    }
}

/// Number of the calculation of the print, its first byte.
const PRINT_VERSION: u8 = 1;

/// Print of a parsed course: FNV-1a 64 bits over what changes the simulation, in units and in
/// little-endian. The name, the frame and the side of the spikes are left out.
pub fn print(course: &CourseText) -> u64 {
    let mut print = Print::new();
    print.write_bytes(&[PRINT_VERSION]);
    print.write_rect(&course.bounds);
    print.write_i32(course.start.x);
    print.write_i32(course.start.y);
    print.write_count(course.solids.len());
    for solid in &course.solids {
        print.write_rect(solid);
    }
    print.write_count(course.spikes.len());
    for spikes in &course.spikes {
        print.write_rect(&spikes.zone);
    }
    print.write_count(course.gates.len());
    for gate in &course.gates {
        print.write_gate(gate);
    }
    print.write_gate(&course.finish);
    print.0
}

/// Copy of the FNV-1a of `checksum.rs`, which is private to the crate.
struct Print(u64);

impl Print {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    fn write_i32(&mut self, v: i32) {
        self.write_bytes(&v.to_le_bytes());
    }

    /// `parse` accepts at most 1 000 elements of a kind.
    fn write_count(&mut self, count: usize) {
        self.write_bytes(&(count as u32).to_le_bytes());
    }

    fn write_rect(&mut self, rect: &TextRect) {
        let TextRect { x0, y0, x1, y1 } = *rect;
        for v in [x0, y0, x1, y1] {
            self.write_i32(v);
        }
    }

    fn write_gate(&mut self, gate: &TextGate) {
        let TextGate { x, y0, y1 } = *gate;
        for v in [x, y0, y1] {
            self.write_i32(v);
        }
    }
}

// The path is written because rustfmt also reaches this file through `build.rs`, where the default
// one would be `src/course/tests.rs`.
#[cfg(test)]
#[path = "text/tests.rs"]
mod tests;
