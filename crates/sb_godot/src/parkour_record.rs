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
//! Le fichier est écrit à côté (`.<numéro du processus>.tmp`) puis renommé : une écriture qui
//! échoue laisse l'ancien. Un fichier abîmé, trop gros ou au record refusé est copié une fois
//! (`.damaged`) avant d'être remplacé. Ne sont jamais remplacés : un fichier qui existe mais ne se
//! lit pas, un format inconnu et un record d'une `SIM_VERSION` plus grande que celle-ci.
//!
//! Un record pas encore écrit reste en attente ([`ParkourRecords::not_saved`]) ; il est retenté à
//! chaque arrivée, à chaque nouvel essai et à la fermeture du parcours. Le fichier est relu avant
//! chaque écriture : un record plus rapide d'une autre fenêtre du jeu, déjà écrit, est gardé. Il
//! n'y a pas de verrou : si deux fenêtres écrivent au même instant, la dernière l'emporte.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{ErrorKind, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sb_replay::{
    DEFAULT_CHECKPOINT_INTERVAL, GameSetup, Header, Limits, VerifiedRecord, verify_record,
};
use sb_sim::{CourseId, MiniGame, PARKOUR_SOLO_SEED, Parkour, RunStatus, SIM_VERSION, SoloTick};

use crate::recording::Recording;

/// First line of a record file.
const FORMAT_LINE: &str = "sb-parkour-record 1";
/// Start of that line whatever the format number.
const FORMAT_PREFIX: &[u8] = b"sb-parkour-record ";

/// No record file comes near this size: the longest run is under 200 kB.
const MAX_FILE_BYTES: u64 = 1 << 20;

/// How many `.damaged` names are tried before giving up.
const MAX_DAMAGED_COPIES: u32 = 100;

/// From this age, a `.tmp` file is no longer being written.
const LEFTOVER_AGE: Duration = Duration::from_secs(60);

const DAMAGED: &str = "Fichier de record abîmé : aucun record affiché.";
const UNREADABLE: &str = "Record illisible";
const OUTDATED: &str =
    "Record d'une ancienne version du jeu ou du parcours : le classement repart à zéro.";
const NEWER: &str = "Record écrit par une version plus récente du jeu : il n'est pas affiché et \
                     le fichier n'est pas modifié.";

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

/// Old times: the best one in milliseconds per (simulation version, course print).
type OldTimes = BTreeMap<(u32, u64), i32>;

/// A time as written in a line of the file.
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
    /// Written by a newer game: never replace it.
    Newer,
}

/// What the file on disk lacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unsaved {
    Nothing,
    /// The record is in it, but old times known by this session are not.
    OldTimes,
    Record,
}

/// The local record of one course, and the recording of the run going on.
#[derive(Debug)]
pub struct ParkourRecords {
    course: CourseId,
    path: PathBuf,
    record: Option<LocalRecord>,
    old: OldTimes,
    disk: Disk,
    /// What of the memory is not in the file yet.
    unsaved: Unsaved,
    /// Why the last try to write it failed.
    failed: Option<String>,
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
            old: OldTimes::new(),
            disk: Disk::Replaceable,
            unsaved: Unsaved::Nothing,
            failed: None,
            notice: None,
            attempt: new_attempt(course),
        };
        records.load();
        records
    }

    pub fn record(&self) -> Option<&LocalRecord> {
        self.record.as_ref()
    }

    /// Message in French about the file read by [`ParkourRecords::open`], if it gave no record
    /// while it should have.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// Why the record is still not written, as long as it is not. `None` when only old times are
    /// missing: the record shown is in the file.
    pub fn not_saved(&self) -> Option<&str> {
        self.failed
            .as_deref()
            .filter(|_| self.unsaved == Unsaved::Record)
    }

    /// Catalogue key (Godot, three languages) of [`ParkourRecords::notice`].
    pub fn notice_key(&self) -> Option<&'static str> {
        let notice = self.notice()?;
        Some(if notice == DAMAGED {
            "FLOW_RECORD_DAMAGED"
        } else if notice == OUTDATED {
            "FLOW_RECORD_OUTDATED"
        } else if notice == NEWER {
            "FLOW_RECORD_NEWER"
        } else if notice.starts_with(UNREADABLE) {
            "FLOW_RECORD_UNREADABLE"
        } else {
            "FLOW_RECORD_UNVERIFIED"
        })
    }

    /// To call after each `ParkourSolo::tick`, with what it returned and `ParkourSolo::game`.
    /// Gives a result at the call that reaches the finish, `None` at every other one. That call
    /// plays the whole run back and writes the file; the one that starts a new run only writes a
    /// record still waiting.
    pub fn on_tick(&mut self, tick: SoloTick, game: &Parkour) -> Option<RunOutcome> {
        if tick.new_attempt {
            self.attempt = new_attempt(self.course);
            self.retry();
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
        // Always: another window of the game may have written a faster record since the last read.
        self.reload();
        let time_ms = run.time_ms;
        let previous_ms = self.record.as_ref().map(|record| record.time_ms);
        let beaten = previous_ms.is_none_or(|record_ms| time_ms < record_ms);
        if beaten {
            self.record = Some(run);
            self.unsaved = Unsaved::Record;
        }
        // A record not written yet is tried again, whatever this run is worth.
        self.save_if_needed();
        let not_saved = self.not_saved().map(str::to_owned);
        match previous_ms {
            Some(record_ms) if !beaten => RunOutcome::NoRecord { time_ms, record_ms },
            _ => RunOutcome::NewRecord {
                time_ms,
                previous_ms,
                not_saved,
            },
        }
    }

    /// One more try for a record not written yet; nothing if there is none.
    fn retry(&mut self) {
        if self.unsaved != Unsaved::Nothing {
            self.reload();
            self.save_if_needed();
        }
    }

    /// Leaving the course: the last try for what still waits, and what is lost if it fails, in
    /// French and without the folder.
    pub fn close(&mut self) -> Option<String> {
        self.retry();
        let lost = match std::mem::replace(&mut self.unsaved, Unsaved::Nothing) {
            Unsaved::Nothing => return None,
            Unsaved::OldTimes => "temps d'anciennes versions perdus, le record est bien enregistré",
            Unsaved::Record => "record perdu, il n'a pas pu être enregistré",
        };
        Some(format!("{lost} : {}", self.failed.take()?))
    }

    fn save_if_needed(&mut self) {
        self.failed = if self.unsaved == Unsaved::Nothing {
            None
        } else {
            self.save().err()
        };
    }

    /// Reads the file again: its record counts, and the one of this session only replaces it if
    /// it is faster.
    fn reload(&mut self) {
        let session = self.record.take();
        let old_in_file = self.load();
        if self.disk == Disk::Unreadable {
            // Nothing is known of the file: what was written may still be there.
            self.record = session;
            return;
        }
        // Old times that the file lost (deleted or damaged since the last read) are written back.
        self.unsaved = if self.record.is_some() && self.old != old_in_file {
            Unsaved::OldTimes
        } else {
            Unsaved::Nothing
        };
        if let Some(session) = session
            && self
                .record
                .as_ref()
                .is_none_or(|read| session.time_ms < read.time_ms)
        {
            self.record = Some(session);
            self.unsaved = Unsaved::Record;
        }
    }

    /// Reads the file. The old times found join those already known, and are returned.
    fn load(&mut self) -> OldTimes {
        let mut found = OldTimes::new();
        self.read_file(&mut found);
        for (&(sim_version, print), &time_ms) in &found {
            let time = OldTime {
                sim_version,
                print,
                time_ms,
            };
            keep_old(&mut self.old, time);
        }
        found
    }

    fn read_file(&mut self, found: &mut OldTimes) {
        self.record = None;
        self.notice = None;
        self.disk = Disk::Replaceable;
        let bytes = match read_capped(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return,
            Err(error) => {
                self.disk = Disk::Unreadable;
                self.notice = Some(format!("{UNREADABLE} : {error}"));
                return;
            }
        };
        if is_of_another_format(&bytes) {
            self.disk = Disk::Newer;
            self.notice = Some(NEWER.to_owned());
            return;
        }
        let parsed = Some(&bytes)
            .filter(|bytes| bytes.len() as u64 <= MAX_FILE_BYTES)
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .and_then(parse);
        let Some((old, best)) = parsed else {
            self.disk = Disk::KeepCopy;
            self.notice = Some(DAMAGED.to_owned());
            return;
        };
        for time in old {
            keep_old(found, time);
        }
        let Some(best) = best else { return };
        if best.time.sim_version > SIM_VERSION {
            self.disk = Disk::Newer;
            self.notice = Some(NEWER.to_owned());
            return;
        }
        if best.time.sim_version != SIM_VERSION || best.time.print != self.course.data().print {
            keep_old(found, best.time);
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

    /// Writes the file with `record`. On an error, the file of before is still there.
    fn save(&mut self) -> Result<(), String> {
        match self.disk {
            Disk::Unreadable => {
                return Err("le fichier de record existant est illisible".to_owned());
            }
            Disk::Newer => {
                return Err(
                    "le fichier de record vient d'une version plus récente du jeu".to_owned(),
                );
            }
            Disk::Replaceable | Disk::KeepCopy => {}
        }
        let Some(record) = &self.record else {
            return Ok(());
        };
        let text = render(&self.old, self.course, record);
        let dir = self.path.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(dir)
            .map_err(|error| format!("dossier des records impossible ({error})"))?;
        let temporary = temporary_path(&self.path);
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
            // The name alone: the folder holds the name of the user, and this goes to the console.
            return Err(format!(
                "écriture de {} impossible ({error})",
                file_name(self.course)
            ));
        }
        remove_leftovers(&self.path);
        self.unsaved = Unsaved::Nothing;
        // What was wrong with the file is over: it holds the record now.
        self.notice = None;
        Ok(())
    }
}

/// Leaving the course (back to the menu, or the game closing) is the last try, unless
/// [`ParkourRecords::close`] made it.
impl Drop for ParkourRecords {
    fn drop(&mut self) {
        self.retry();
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
fn keep_old(old: &mut OldTimes, time: OldTime) {
    let best = old
        .entry((time.sim_version, time.print))
        .or_insert(time.time_ms);
    *best = time.time_ms.min(*best);
}

/// The file, cut after one byte more than [`MAX_FILE_BYTES`].
fn read_capped(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// A record file whose first line gives another format number. Read from the bytes: nothing is
/// known of what follows.
fn is_of_another_format(bytes: &[u8]) -> bool {
    let first = bytes
        .split(|&byte| byte == b'\n')
        .next()
        .unwrap_or_default();
    first
        .strip_prefix(FORMAT_PREFIX)
        .is_some_and(|number| !number.is_empty() && number.iter().all(u8::is_ascii_digit))
        && first != FORMAT_LINE.as_bytes()
}

/// Where the file is written before being renamed: a name of this process, so that two windows of
/// the game never write in the same one.
fn temporary_path(path: &Path) -> PathBuf {
    path.with_extension(format!("{}.tmp", std::process::id()))
}

/// Removes the `.tmp` files of `path` left by games that were killed. A recent one is kept: another
/// window may be writing it right now. The clock of the system is only read for this.
fn remove_leftovers(path: &Path) {
    let (Some(dir), Some(stem)) = (path.parent(), path.file_stem()) else {
        return;
    };
    let start = format!("{}.", stem.to_string_lossy());
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(&start) && name.ends_with(".tmp") && is_old(&entry) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Not written for [`LEFTOVER_AGE`]. Unknown, or dated in the future: no.
fn is_old(entry: &std::fs::DirEntry) -> bool {
    entry
        .metadata()
        .and_then(|data| data.modified())
        .is_ok_and(|written| written.elapsed().is_ok_and(|age| age >= LEFTOVER_AGE))
}

/// Copies `path` under the first free `.damaged` name, unless a copy of the same bytes is there:
/// a file that cannot be replaced comes back at every try.
fn keep_copy(path: &Path) -> std::io::Result<()> {
    let bytes = std::fs::read(path)?;
    for number in 1..=MAX_DAMAGED_COPIES {
        let copy = path.with_extension(format!("{number}.damaged"));
        if !copy.try_exists()? {
            let written = std::fs::write(&copy, &bytes);
            if written.is_err() {
                // Half a copy would take a name for nothing.
                let _ = std::fs::remove_file(&copy);
            }
            return written;
        }
        if std::fs::read(&copy).is_ok_and(|kept| kept == bytes) {
            return Ok(());
        }
    }
    Err(std::io::Error::other("trop de copies de fichiers abîmés"))
}

fn render(old: &OldTimes, course: CourseId, best: &LocalRecord) -> String {
    let mut text = format!("{FORMAT_LINE}\n");
    for ((sim_version, print), time_ms) in old {
        let _ = writeln!(text, "old {sim_version} {print:016x} {time_ms}");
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
