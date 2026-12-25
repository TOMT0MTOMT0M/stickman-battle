//! Record local de Flow (spec 007, critères 29 et 30 ; tâche 17). Sans Godot, donc testable avec
//! `cargo test`. Aucune règle ici : on note les entrées que l'essai a jouées, et c'est
//! `sb_replay::verify_record` qui dit le temps et les temps de passage, à l'arrivée comme au
//! lancement. Un record qui ne passe pas cette vérification n'est jamais rendu à l'écran.
//!
//! L'écran appelle [`ParkourRecords::open`] au lancement d'un parcours, puis
//! [`ParkourRecords::on_tick`] après chaque `ParkourSolo::tick` (et
//! [`ParkourRecords::on_new_session`] s'il recrée un `ParkourSolo` sans rouvrir).
//!
//! Un fichier texte par parcours, `parkour-<numéro>.rec`, dans le dossier reçu :
//!
//! ```text
//! sb-parkour-record 1
//! old <SIM_VERSION> <empreinte du parcours> <temps en ms>
//! best <SIM_VERSION> <empreinte du parcours> <temps en ms> <replay en hexadécimal>
//! ```
//!
//! `old` : un temps d'une autre version de la simulation ou du parcours (le meilleur de chacune),
//! gardé sans être montré (Hugo, 20/12, série 2, n° 28, choix A), sans son replay. `best` : le
//! record ; son temps ne sert qu'à devenir un `old` quand le replay ne se rejoue plus.
//!
//! Le fichier est écrit à côté (`.tmp`) puis renommé : une écriture qui échoue laisse l'ancien.
//! Un fichier abîmé ou au record refusé est copié (`.damaged`) avant d'être remplacé, et un
//! fichier qui existe mais ne se lit pas n'est jamais remplacé.

// Not plugged into the screen yet (spec 007, task 15, written in parallel).
#![cfg_attr(not(test), allow(dead_code))]

use std::fmt::Write as _;
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use sb_replay::{
    DEFAULT_CHECKPOINT_INTERVAL, GameSetup, Header, Limits, VerifiedRecord, verify_record,
};
use sb_sim::{CourseId, MiniGame, PARKOUR_SOLO_SEED, Parkour, RunStatus, SIM_VERSION, SoloTick};

use crate::recording::Recording;

/// First line of a record file.
const FORMAT_LINE: &str = "sb-parkour-record 1";

/// How many `.damaged` names are tried before giving up.
const MAX_DAMAGED_COPIES: u32 = 100;

const DAMAGED: &str = "Fichier de record abîmé : aucun record affiché.";
const OUTDATED: &str =
    "Record d'une ancienne version du jeu ou du parcours : le classement repart à zéro.";

/// A verified record, the only kind the screen ever sees.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalRecord {
    pub time_ms: i32,
    /// Split times of the gates passed, in order.
    pub gate_ms: Vec<i32>,
    /// The replay file (ADR 0008), for the ghost.
    pub replay: Vec<u8>,
}

impl LocalRecord {
    fn new(verified: &VerifiedRecord, replay: Vec<u8>) -> Self {
        let gates = usize::from(verified.gates_passed).min(verified.gate_ms.len());
        LocalRecord {
            time_ms: verified.time_ms,
            gate_ms: verified.gate_ms[..gates].to_vec(),
            replay,
        }
    }
}

/// What a run that reached the finish gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunOutcome {
    /// It beats the record, or there was none.
    NewRecord {
        time_ms: i32,
        previous_ms: Option<i32>,
        /// Why the file was not written; the record then only lasts as long as this value.
        not_saved: Option<String>,
    },
    /// Not faster than the record: an equal time does not beat it.
    NoRecord { time_ms: i32, record_ms: i32 },
    /// The replay of the run is refused: nothing changes. The text says why, in French.
    Refused(String),
}

/// A time of another version of the simulation or of the course.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct OldTime {
    sim_version: u32,
    print: u64,
    time_ms: i32,
}

/// The `best` line of a file, not verified yet.
#[derive(Clone, Debug, PartialEq, Eq)]
struct StoredBest {
    time: OldTime,
    replay: Vec<u8>,
}

/// What may be done with the file on disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Disk {
    /// Absent or sound: it can be replaced.
    Replaceable,
    /// Damaged or refused: keep a copy before replacing it.
    KeepCopy,
    /// It exists but cannot be read: never replace it.
    Unreadable,
}

/// The local record of one course, and the recording of the run going on.
#[derive(Debug)]
pub struct ParkourRecords {
    course: CourseId,
    path: PathBuf,
    record: Option<LocalRecord>,
    old: Vec<OldTime>,
    disk: Disk,
    notice: Option<String>,
    /// `None` only if the recorder refuses the header.
    attempt: Option<Recording>,
}

impl ParkourRecords {
    /// Reads and verifies the record of `course` in `dir`. Writes nothing and never fails: what
    /// is wrong is in [`ParkourRecords::notice`], and then there is no record.
    pub fn open(dir: &Path, course: CourseId) -> Self {
        let mut records = ParkourRecords {
            course,
            path: dir.join(file_name(course)),
            record: None,
            old: Vec::new(),
            disk: Disk::Replaceable,
            notice: None,
            attempt: new_attempt(course),
        };
        records.load();
        records
    }

    /// To call when the screen makes a new `ParkourSolo` for the same course (it starts without
    /// `new_attempt`): the recording starts again.
    pub fn on_new_session(&mut self) {
        self.attempt = new_attempt(self.course);
    }

    pub fn record(&self) -> Option<&LocalRecord> {
        self.record.as_ref()
    }

    /// Message in French about the file read by [`ParkourRecords::open`], if it gave no record
    /// while it should have.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// To call after each `ParkourSolo::tick`, with what it returned and `ParkourSolo::game`.
    /// Gives a result at the call that reaches the finish, `None` at every other one. That call
    /// plays the whole run back and writes the file.
    pub fn on_tick(&mut self, tick: SoloTick, game: &Parkour) -> Option<RunOutcome> {
        if tick.new_attempt {
            self.attempt = new_attempt(self.course);
        }
        let input = tick.played?;
        // A run lasts at most `MAX_RUN_STEPS` steps (the game ends it), so does the recording.
        if let Some(attempt) = &mut self.attempt {
            attempt.record(game.step(), &[input], game.checksum());
        }
        if game.run_view().status != RunStatus::Finished {
            return None;
        }
        Some(self.finish(game.step()))
    }

    fn finish(&mut self, steps: u32) -> RunOutcome {
        let replay = match &self.attempt {
            Some(attempt) if attempt.step_count() == steps => attempt.replay().ok(),
            _ => None,
        };
        let Some(replay) = replay else {
            return RunOutcome::Refused(
                "l'essai n'a pas été enregistré depuis son premier pas".to_owned(),
            );
        };
        let bytes = replay.to_bytes();
        match verify_record(&bytes, Limits::UNLIMITED) {
            Ok(verified) if verified.course == self.course => {
                self.offer(LocalRecord::new(&verified, bytes))
            }
            Ok(_) => RunOutcome::Refused("le replay est celui d'un autre parcours".to_owned()),
            Err(refusal) => RunOutcome::Refused(refusal.message_fr()),
        }
    }

    /// Keeps `run`, already verified, if it beats the record.
    fn offer(&mut self, run: LocalRecord) -> RunOutcome {
        if self.disk == Disk::Unreadable {
            // The file may be readable now: its record counts.
            let session = self.record.take();
            self.load();
            if let Some(session) = session
                && self
                    .record
                    .as_ref()
                    .is_none_or(|r| session.time_ms < r.time_ms)
            {
                self.record = Some(session);
            }
        }
        let time_ms = run.time_ms;
        let previous_ms = self.record.as_ref().map(|record| record.time_ms);
        if let Some(record_ms) = previous_ms
            && time_ms >= record_ms
        {
            return RunOutcome::NoRecord { time_ms, record_ms };
        }
        let not_saved = self.save(&run).err();
        self.record = Some(run);
        RunOutcome::NewRecord {
            time_ms,
            previous_ms,
            not_saved,
        }
    }

    fn load(&mut self) {
        self.record = None;
        self.old.clear();
        self.notice = None;
        self.disk = Disk::Replaceable;
        let bytes = match std::fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return,
            Err(error) => {
                self.disk = Disk::Unreadable;
                self.notice = Some(format!("Record illisible : {error}"));
                return;
            }
        };
        let Some((old, best)) = std::str::from_utf8(&bytes).ok().and_then(parse) else {
            self.disk = Disk::KeepCopy;
            self.notice = Some(DAMAGED.to_owned());
            return;
        };
        for time in old {
            keep_old(&mut self.old, time);
        }
        let Some(best) = best else { return };
        if best.time.sim_version != SIM_VERSION || best.time.print != self.course.data().print {
            keep_old(&mut self.old, best.time);
            self.notice = Some(OUTDATED.to_owned());
            return;
        }
        let refused = match verify_record(&best.replay, Limits::UNLIMITED) {
            Ok(verified)
                if verified.course == self.course && verified.time_ms == best.time.time_ms =>
            {
                self.record = Some(LocalRecord::new(&verified, best.replay));
                return;
            }
            Ok(_) => "le temps ou le parcours ne sont pas ceux du replay".to_owned(),
            Err(refusal) => refusal.message_fr(),
        };
        self.disk = Disk::KeepCopy;
        self.notice = Some(format!(
            "Record non vérifié, il n'est pas affiché : {refused}."
        ));
    }

    /// Writes the file with `run` as the record. On an error, the file of before is still there.
    fn save(&mut self, run: &LocalRecord) -> Result<(), String> {
        if self.disk == Disk::Unreadable {
            return Err("le fichier de record existant est illisible".to_owned());
        }
        let text = render(&self.old, self.course, run);
        let dir = self.path.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(dir)
            .map_err(|error| format!("dossier {} impossible ({error})", dir.display()))?;
        let temporary = self.path.with_extension("tmp");
        let written = std::fs::File::create(&temporary).and_then(|mut file| {
            file.write_all(text.as_bytes())?;
            file.sync_all()
        });
        let replaced = written.and_then(|()| {
            if self.disk == Disk::KeepCopy {
                keep_copy(&self.path)?;
            }
            std::fs::rename(&temporary, &self.path)
        });
        if let Err(error) = replaced {
            let _ = std::fs::remove_file(&temporary);
            return Err(format!(
                "écriture de {} impossible ({error})",
                self.path.display()
            ));
        }
        self.disk = Disk::Replaceable;
        Ok(())
    }
}

fn file_name(course: CourseId) -> String {
    format!("parkour-{}.rec", course as u8)
}

/// Empty recording of a run, from its step 0.
fn new_attempt(course: CourseId) -> Option<Recording> {
    Recording::new(Header {
        game: GameSetup::Parkour { course },
        players: 1,
        seed: PARKOUR_SOLO_SEED,
        checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
    })
    .ok()
}

/// One old time per version of the simulation and of the course: the best one.
fn keep_old(old: &mut Vec<OldTime>, time: OldTime) {
    match old
        .iter_mut()
        .find(|o| (o.sim_version, o.print) == (time.sim_version, time.print))
    {
        Some(same) => same.time_ms = same.time_ms.min(time.time_ms),
        None => old.push(time),
    }
}

/// Copies `path` under the first free `.damaged` name.
fn keep_copy(path: &Path) -> std::io::Result<()> {
    for number in 1..=MAX_DAMAGED_COPIES {
        let copy = path.with_extension(format!("{number}.damaged"));
        if !copy.try_exists()? {
            return std::fs::copy(path, copy).map(|_| ());
        }
    }
    Err(std::io::Error::other("trop de copies de fichiers abîmés"))
}

fn render(old: &[OldTime], course: CourseId, best: &LocalRecord) -> String {
    let mut text = format!("{FORMAT_LINE}\n");
    for time in old {
        let _ = writeln!(
            text,
            "old {} {:016x} {}",
            time.sim_version, time.print, time.time_ms
        );
    }
    let _ = write!(
        text,
        "best {SIM_VERSION} {:016x} {} ",
        course.data().print,
        best.time_ms
    );
    for byte in &best.replay {
        let _ = write!(text, "{byte:02x}");
    }
    text.push('\n');
    text
}

/// `None` if the text is not a whole record file.
fn parse(text: &str) -> Option<(Vec<OldTime>, Option<StoredBest>)> {
    // Every line ends with a newline: a file cut short does not.
    let mut lines = text.strip_suffix('\n')?.split('\n');
    if lines.next()? != FORMAT_LINE {
        return None;
    }
    let mut old = Vec::new();
    let mut best = None;
    for line in lines {
        match *line.split(' ').collect::<Vec<_>>().as_slice() {
            ["old", version, print, time] => old.push(parse_time(version, print, time)?),
            ["best", version, print, time, replay] if best.is_none() => {
                best = Some(StoredBest {
                    time: parse_time(version, print, time)?,
                    replay: parse_hex(replay)?,
                });
            }
            _ => return None,
        }
    }
    Some((old, best))
}

fn parse_time(version: &str, print: &str, time: &str) -> Option<OldTime> {
    Some(OldTime {
        sim_version: version.parse().ok()?,
        print: u64::from_str_radix(print, 16).ok()?,
        time_ms: time.parse().ok()?,
    })
}

fn parse_hex(text: &str) -> Option<Vec<u8>> {
    let digit = |byte: u8| char::from(byte).to_digit(16);
    let pairs = text.as_bytes().chunks(2);
    pairs
        .map(|pair| match *pair {
            [high, low] => u8::try_from(digit(high)? * 16 + digit(low)?).ok(),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests;
