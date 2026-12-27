//! Tests du record local, sans Godot : des essais joués par `ParkourSolo`, dans des dossiers
//! temporaires.

use sb_replay::{Fnv1a64, Replay, verify_record};
use sb_sim::{
    Horizontal, PARKOUR_COUNTDOWN_STEPS, PARKOUR_RESTART_STEPS, ParkourSolo, SoloPhase, StepInput,
};

use super::*;

use crate::parkour_pilot as pilot;

const COURSE: CourseId = CourseId::Test;

/// A folder of its own, removed at the end of the test.
struct Folder(PathBuf);

impl Folder {
    fn new(tag: &str) -> Self {
        let name = format!("sb_godot-record-{tag}-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        Folder(dir)
    }

    fn file(&self) -> PathBuf {
        self.0.join("parkour-255.rec")
    }

    fn text(&self) -> String {
        std::fs::read_to_string(self.file()).unwrap()
    }

    fn put(&self, text: &str) {
        std::fs::create_dir_all(&self.0).unwrap();
        std::fs::write(self.file(), text).unwrap();
    }

    fn open(&self) -> ParkourRecords {
        ParkourRecords::open(&self.0, COURSE)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Inputs of a run that reaches the finish, after `wait` steps without moving: each step of
/// waiting makes it slower by one step.
fn finishing(wait: usize) -> Vec<StepInput> {
    let (run, _, status) = pilot::run_inputs(0, 0, 0, 0);
    assert_eq!(status, RunStatus::Finished);
    let mut inputs = vec![StepInput::default(); wait];
    inputs.extend(run);
    inputs
}

/// A solo session on the screen, at the "Go".
fn session() -> ParkourSolo {
    let mut solo = ParkourSolo::new(COURSE);
    for _ in 0..PARKOUR_COUNTDOWN_STEPS {
        solo.tick(&StepInput::default(), false);
    }
    solo
}

/// Plays the inputs as the screen will, and gives the results returned.
fn play(
    solo: &mut ParkourSolo,
    records: &mut ParkourRecords,
    inputs: &[StepInput],
) -> Vec<RunOutcome> {
    let mut outcomes = Vec::new();
    for input in inputs {
        let tick = solo.tick(input, false);
        outcomes.extend(records.on_tick(tick, solo.game()));
    }
    outcomes
}

/// From any phase of a run to the next run.
fn restart(solo: &mut ParkourSolo, records: &mut ParkourRecords) {
    for call in 0..=u32::from(PARKOUR_RESTART_STEPS) {
        let tick = solo.tick(&StepInput::default(), call == 0);
        records.on_tick(tick, solo.game());
    }
    assert_eq!(solo.phase(), SoloPhase::Ready);
}

/// One run that reaches the finish, on a new session.
fn run(records: &mut ParkourRecords, wait: usize) -> RunOutcome {
    let mut solo = session();
    // A new session starts without `new_attempt`: the recording has to start again too.
    records.attempt = new_attempt(records.course);
    let mut outcomes = play(&mut solo, records, &finishing(wait));
    assert_eq!(outcomes.len(), 1);
    outcomes.remove(0)
}

fn time_of(outcome: &RunOutcome) -> i32 {
    match *outcome {
        RunOutcome::NewRecord { time_ms, .. } | RunOutcome::NoRecord { time_ms, .. } => time_ms,
        RunOutcome::Refused(ref text) => panic!("refused: {text}"),
    }
}

/// A folder with the record of a run that waited 30 steps, and the text of its file.
fn with_record(tag: &str) -> (Folder, LocalRecord, String) {
    let folder = Folder::new(tag);
    let mut records = folder.open();
    run(&mut records, 30);
    let record = records.record().unwrap().clone();
    let text = folder.text();
    (folder, record, text)
}

/// `text` with the field `index` of its `best` line replaced.
fn with_best_field(text: &str, index: usize, value: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            let mut fields: Vec<&str> = line.split(' ').collect();
            if fields[0] == "best" {
                fields[index] = value;
            }
            fields.join(" ") + "\n"
        })
        .collect();
    lines.concat()
}

#[test]
fn the_first_finish_is_a_record_written_verified_and_read_back() {
    let folder = Folder::new("first");
    let mut records = folder.open();
    assert_eq!((records.record(), records.notice()), (None, None));
    assert!(!folder.0.exists(), "opening writes nothing");

    let outcome = run(&mut records, 0);
    let record = records.record().unwrap().clone();
    assert_eq!(
        outcome,
        RunOutcome::NewRecord {
            time_ms: record.time_ms,
            previous_ms: None,
            not_saved: None,
        }
    );
    let verified = verify_record(&record.replay, Limits::UNLIMITED).unwrap();
    assert_eq!(verified.time_ms, record.time_ms);
    assert_eq!(record.gate_ms.len(), usize::from(verified.gates_passed));
    assert_eq!(record.gate_ms, verified.gate_ms[..record.gate_ms.len()]);

    let reopened = folder.open();
    assert_eq!(reopened.record(), Some(&record));
    assert_eq!(reopened.notice(), None);
}

#[test]
fn the_recording_holds_the_inputs_played_from_the_first_step() {
    let folder = Folder::new("inputs");
    let mut records = folder.open();
    run(&mut records, 5);
    let replay = Replay::from_bytes(&records.record().unwrap().replay).unwrap();
    let recorded: Vec<StepInput> = replay.steps().map(|inputs| inputs[0]).collect();
    let played = finishing(5);
    assert_eq!(recorded, played[..recorded.len()]);
}

#[test]
fn only_a_strictly_faster_run_beats_the_record() {
    let (folder, first, text) = with_record("faster");
    let mut records = folder.open();

    let equal = run(&mut records, 30);
    assert_eq!(
        equal,
        RunOutcome::NoRecord {
            time_ms: first.time_ms,
            record_ms: first.time_ms,
        }
    );
    let slower = run(&mut records, 60);
    assert!(matches!(slower, RunOutcome::NoRecord { .. }));
    assert!(time_of(&slower) > first.time_ms);
    assert_eq!(folder.text(), text);

    let faster = run(&mut records, 0);
    let time_ms = time_of(&faster);
    assert!(time_ms < first.time_ms);
    assert_eq!(
        faster,
        RunOutcome::NewRecord {
            time_ms,
            previous_ms: Some(first.time_ms),
            not_saved: None,
        }
    );
    assert_eq!(folder.open().record().unwrap().time_ms, time_ms);
}

#[test]
fn a_restart_starts_a_new_recording() {
    let folder = Folder::new("restart");
    let mut records = folder.open();
    let mut solo = session();
    // Some steps of a first run, then a restart: nothing of them stays.
    assert!(play(&mut solo, &mut records, &finishing(0)[..20]).is_empty());
    restart(&mut solo, &mut records);
    let outcomes = play(&mut solo, &mut records, &finishing(0));
    assert!(matches!(outcomes[..], [RunOutcome::NewRecord { .. }]));
    // And after a finish.
    restart(&mut solo, &mut records);
    let outcomes = play(&mut solo, &mut records, &finishing(0));
    assert!(matches!(outcomes[..], [RunOutcome::NoRecord { .. }]));
}

#[test]
fn a_run_not_recorded_from_its_first_step_is_refused_and_not_written() {
    let folder = Folder::new("hole");
    let mut records = folder.open();
    let mut solo = session();
    let inputs = finishing(1);
    solo.tick(&inputs[0], false);
    let outcomes = play(&mut solo, &mut records, &inputs[1..]);
    let [RunOutcome::Refused(text)] = &outcomes[..] else {
        panic!("{outcomes:?}");
    };
    assert!(text.contains("premier pas"), "{text}");
    assert_eq!(records.record(), None);
    assert!(!folder.file().exists());
}

#[test]
fn a_run_that_does_not_reach_the_finish_gives_nothing() {
    let folder = Folder::new("unfinished");
    let mut records = folder.open();
    let mut left = StepInput::default();
    left.direction.horizontal = Horizontal::Left;
    let mut solo = session();
    assert!(play(&mut solo, &mut records, &[left; 200]).is_empty());
    assert!(!folder.file().exists());
}

#[test]
fn a_failed_write_keeps_the_record_of_before() {
    let (folder, first, text) = with_record("failed");
    let mut records = folder.open();
    // The temporary file cannot be created: a folder has its name.
    let temporary = temporary_path(&folder.file());
    std::fs::create_dir(&temporary).unwrap();
    let outcome = run(&mut records, 0);
    let RunOutcome::NewRecord {
        time_ms,
        previous_ms,
        not_saved: Some(why),
    } = outcome
    else {
        panic!("{outcome:?}");
    };
    assert_eq!(previous_ms, Some(first.time_ms));
    assert!(why.contains("impossible"), "{why}");
    // In memory for this session, the file untouched.
    assert_eq!(records.record().unwrap().time_ms, time_ms);
    assert_eq!(folder.text(), text);
    assert_eq!(folder.open().record(), Some(&first));
}

#[test]
fn a_leftover_temporary_file_changes_nothing() {
    let (folder, first, _) = with_record("leftover");
    // The name of before, this process, a game that was killed; and left alone: another course,
    // and a file that another window may be writing right now.
    let other = folder.0.join("parkour-2.7.tmp");
    let recent = folder.file().with_extension("8.tmp");
    let leftovers = [
        folder.file().with_extension("tmp"),
        temporary_path(&folder.file()),
        folder.file().with_extension("7.tmp"),
    ];
    let now = std::time::SystemTime::now();
    let write = |path: &Path, age: Duration| {
        let mut file = std::fs::File::create(path).unwrap();
        file.write_all(b"half a fi").unwrap();
        file.set_modified(now - age).unwrap();
    };
    for path in leftovers.iter().chain([&other]) {
        write(path, LEFTOVER_AGE + Duration::from_secs(1));
    }
    write(&recent, LEFTOVER_AGE / 2);
    let mut records = folder.open();
    assert_eq!(records.record(), Some(&first));
    run(&mut records, 0);
    assert_eq!(leftovers.map(|path| path.exists()), [false; 3]);
    assert!(other.exists());
    assert!(recent.exists());
}

#[test]
fn a_record_of_another_version_or_course_is_kept_without_being_shown() {
    for (tag, field, value) in [
        ("version", 1, (SIM_VERSION - 1).to_string()),
        ("course", 2, format!("{:016x}", COURSE.data().print ^ 1)),
    ] {
        let (folder, first, text) = with_record(tag);
        let stale = with_best_field(&text, field, &value);
        folder.put(&stale);
        let mut records = folder.open();
        assert_eq!(records.record(), None, "{tag}");
        assert_eq!(records.notice(), Some(OUTDATED), "{tag}");
        assert_eq!(folder.text(), stale, "opening writes nothing");

        // A slower time than the old one is a record: the ranking starts again.
        let outcome = run(&mut records, 60);
        assert!(
            matches!(
                outcome,
                RunOutcome::NewRecord {
                    previous_ms: None,
                    not_saved: None,
                    ..
                }
            ),
            "{outcome:?}"
        );
        // The old time stays, without its replay, after this write and the next one.
        let best: Vec<&str> = stale.lines().nth(1).unwrap().split(' ').collect();
        let old = format!("old {} {} {}", best[1], best[2], first.time_ms);
        assert_eq!(folder.text().lines().nth(1), Some(old.as_str()), "{tag}");
        run(&mut records, 0);
        assert_eq!(folder.text().lines().nth(1), Some(old.as_str()), "{tag}");
        assert_eq!(folder.text().lines().count(), 3);
        assert_eq!(folder.open().notice(), None);
    }
}

#[test]
fn only_the_best_old_time_of_a_version_is_kept() {
    let mut old = OldTimes::new();
    let time = |sim_version, time_ms| OldTime {
        sim_version,
        print: 7,
        time_ms,
    };
    for t in [time(1, 900), time(1, 800), time(2, 950), time(1, 850)] {
        keep_old(&mut old, t);
    }
    assert_eq!(old, OldTimes::from([((1, 7), 800), ((2, 7), 950)]));
}

#[test]
fn a_damaged_or_unverified_record_is_never_shown_and_is_copied_before_being_replaced() {
    let (_source, first, text) = with_record("source");
    let mut bytes = first.replay.clone();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    let damaged: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let cases = [
        ("empty", String::new()),
        ("garbage", "not a record\n".to_owned()),
        ("cut", text[..text.len() / 2].to_owned()),
        ("odd", with_best_field(&text, 4, "abc")),
        ("accent", with_best_field(&text, 4, "é0é0")),
        ("replay", with_best_field(&text, 4, &damaged)),
        ("time", with_best_field(&text, 3, "1")),
        ("twice", text.clone() + text.lines().nth(1).unwrap() + "\n"),
    ];
    for (tag, content) in cases {
        let folder = Folder::new(tag);
        folder.put(&content);
        let mut records = folder.open();
        assert_eq!(records.record(), None, "{tag}");
        assert!(records.notice().is_some(), "{tag}");
        assert_eq!(folder.text(), content, "opening writes nothing");
        run(&mut records, 0);
        let copy = folder.file().with_extension("1.damaged");
        assert_eq!(std::fs::read_to_string(copy).unwrap(), content, "{tag}");
        assert!(folder.open().record().is_some(), "{tag}");
    }
}

#[test]
fn bytes_that_are_not_text_are_a_damaged_file() {
    let folder = Folder::new("binary");
    std::fs::create_dir_all(&folder.0).unwrap();
    std::fs::write(folder.file(), [0xff, 0xfe, 0x00]).unwrap();
    let records = folder.open();
    assert_eq!((records.record(), records.notice()), (None, Some(DAMAGED)));
}

/// The file as another program may hold it: it exists and cannot be read, and a rename over it
/// would succeed. Released when the value is dropped.
struct Unreadable {
    #[cfg(unix)]
    path: PathBuf,
    #[cfg(windows)]
    _held: std::fs::File,
}

impl Unreadable {
    fn new(path: &Path) -> Self {
        #[cfg(windows)]
        let held = {
            use std::os::windows::fs::OpenOptionsExt as _;
            const FILE_SHARE_DELETE: u32 = 4;
            Unreadable {
                _held: std::fs::OpenOptions::new()
                    .read(true)
                    .share_mode(FILE_SHARE_DELETE)
                    .open(path)
                    .unwrap(),
            }
        };
        #[cfg(unix)]
        let held = {
            set_mode(path, 0o000);
            Unreadable {
                path: path.to_owned(),
            }
        };
        assert!(std::fs::read(path).is_err(), "not run as root");
        held
    }
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

#[cfg(unix)]
impl Drop for Unreadable {
    fn drop(&mut self) {
        set_mode(&self.path, 0o644);
    }
}

#[test]
fn a_file_that_cannot_be_read_is_never_replaced() {
    let (folder, first, text) = with_record("unreadable");
    let held = Unreadable::new(&folder.file());
    let mut records = folder.open();
    assert_eq!(records.record(), None);
    assert!(records.notice().unwrap().starts_with(UNREADABLE));
    let outcome = run(&mut records, 0);
    assert!(not_saved(&outcome).contains("illisible"), "{outcome:?}");
    drop(held);
    assert_eq!(folder.text(), text);
    assert_eq!(folder.open().record(), Some(&first));

    // Once released, the record waiting is compared and written.
    let slower = run(&mut records, 60);
    assert!(matches!(slower, RunOutcome::NoRecord { .. }), "{slower:?}");
    assert_eq!(
        folder.open().record().unwrap().time_ms,
        time_of(&outcome),
        "written"
    );
}

#[test]
fn a_file_unreadable_for_a_moment_does_not_put_a_written_record_in_doubt() {
    let (folder, first, text) = with_record("moment");
    let mut records = folder.open();
    let held = Unreadable::new(&folder.file());
    let slower = run(&mut records, 60);
    assert!(matches!(slower, RunOutcome::NoRecord { .. }), "{slower:?}");
    assert_eq!(records.record(), Some(&first));
    assert_eq!(records.not_saved(), None);
    drop(held);
    assert_eq!(folder.text(), text);
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn not_saved(outcome: &RunOutcome) -> &str {
    match outcome {
        RunOutcome::NewRecord {
            not_saved: Some(why),
            ..
        } => why,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_record_not_written_is_written_at_the_next_finish() {
    let folder = Folder::new("retry");
    let mut records = folder.open();
    let temporary = temporary_path(&folder.file());
    std::fs::create_dir_all(&temporary).unwrap();
    let first = run(&mut records, 0);
    not_saved(&first);
    assert!(!folder.file().exists());

    std::fs::remove_dir(&temporary).unwrap();
    let slower = run(&mut records, 30);
    assert!(matches!(slower, RunOutcome::NoRecord { .. }), "{slower:?}");
    assert_eq!(folder.open().record().unwrap().time_ms, time_of(&first));
}

#[test]
fn a_file_readable_again_is_compared_before_being_written() {
    let (_faster, faster, faster_text) = {
        let folder = Folder::new("readable-faster");
        let mut records = folder.open();
        run(&mut records, 0);
        let record = records.record().unwrap().clone();
        let text = folder.text();
        (folder, record, text)
    };
    let (_slower, slower, slower_text) = with_record("readable-slower");

    // The session ran 15 steps of waiting, between the two files.
    for (tag, file, text) in [
        ("keeps", &faster, &faster_text),
        ("replaces", &slower, &slower_text),
    ] {
        let folder = Folder::new(tag);
        std::fs::create_dir_all(folder.file()).unwrap();
        let mut records = folder.open();
        let session = run(&mut records, 15);
        not_saved(&session);
        std::fs::remove_dir(folder.file()).unwrap();
        folder.put(text);

        // Worse than both: what is written depends on the session and the file only.
        let outcome = run(&mut records, 60);
        let best = file.time_ms.min(time_of(&session));
        assert_eq!(
            outcome,
            RunOutcome::NoRecord {
                time_ms: time_of(&outcome),
                record_ms: best,
            },
            "{tag}"
        );
        assert_eq!(folder.open().record().unwrap().time_ms, best, "{tag}");
        assert!(time_of(&session) != slower.time_ms);
        if tag == "keeps" {
            assert_eq!(folder.text(), *text);
        }
    }
}

#[test]
fn a_file_too_large_is_a_damaged_file() {
    let (_source, _, text) = with_record("large-source");
    // A sound file up to the byte where the reading stops, so that only its size is wrong.
    let line = format!("old 1 {:016x} 5\n", 7);
    let room = MAX_FILE_BYTES as usize + 1 - text.len();
    let padded = line.replace(" 5", &format!(" {}5", "0".repeat(room % line.len())));
    let cut = text + &line.repeat(room / line.len() - 1) + &padded;
    assert_eq!(cut.len() as u64, MAX_FILE_BYTES + 1);
    assert!(parse(&cut).is_some_and(|(_, best)| best.is_some()));
    let large = cut + &line;
    let folder = Folder::new("large");
    folder.put(&large);
    let mut records = folder.open();
    assert_eq!((records.record(), records.notice()), (None, Some(DAMAGED)));
    run(&mut records, 0);
    let copy = folder.file().with_extension("1.damaged");
    assert_eq!(std::fs::read_to_string(copy).unwrap(), large);
    assert!(folder.open().record().is_some());
}

#[test]
fn a_file_of_a_newer_game_is_never_replaced() {
    let (_source, _, text) = with_record("newer-source");
    let version = with_best_field(&text, 1, &(SIM_VERSION + 1).to_string());
    let format = "sb-parkour-record 2\nsomething else".to_owned();
    for (tag, content) in [("newer-sim", version), ("newer-format", format)] {
        let folder = Folder::new(tag);
        folder.put(&content);
        let mut records = folder.open();
        assert_eq!(records.record(), None, "{tag}");
        assert_eq!(records.notice(), Some(NEWER), "{tag}");
        for wait in [30, 0] {
            let outcome = run(&mut records, wait);
            assert!(not_saved(&outcome).contains("plus récente"), "{tag}");
        }
        assert_eq!(folder.text(), content, "{tag}");
        assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 1, "{tag}");
    }
}

#[test]
fn a_run_refused_by_the_verification_writes_nothing() {
    let folder = Folder::new("refused");
    let mut records = folder.open();
    let mut solo = session();
    let mut outcomes = Vec::new();
    for (index, input) in finishing(0).iter().enumerate() {
        let mut tick = solo.tick(input, false);
        // The recorder is told another input than the one played.
        if index == 10 {
            let played = tick.played.as_mut().unwrap();
            played.direction.horizontal = Horizontal::Left;
        }
        outcomes.extend(records.on_tick(tick, solo.game()));
    }
    let [RunOutcome::Refused(text)] = &outcomes[..] else {
        panic!("{outcomes:?}");
    };
    assert!(text.contains("point de contrôle"), "{text}");
    assert_eq!(records.record(), None);
    assert!(!folder.0.exists());
}

#[test]
fn a_button_held_at_the_go_is_recorded_as_played() {
    let folder = Folder::new("held");
    let mut records = folder.open();
    let mut held = StepInput::default();
    held.jump.held = true;
    // A jump on the spot, then the run once back on the ground.
    let mut inputs = vec![held];
    inputs.extend(finishing(120));
    let outcomes = play(&mut session(), &mut records, &inputs);
    assert!(
        matches!(
            outcomes[..],
            [RunOutcome::NewRecord {
                not_saved: None,
                ..
            }]
        ),
        "{outcomes:?}"
    );
    let replay = Replay::from_bytes(&records.record().unwrap().replay).unwrap();
    let first = replay.steps().next().unwrap()[0];
    assert!(first.jump.pressed && first.jump.held);
}

#[test]
fn the_run_after_a_death_is_recorded_from_its_first_step() {
    let folder = Folder::new("death");
    let mut records = folder.open();
    let mut solo = session();
    let mut left = StepInput::default();
    left.direction.horizontal = Horizontal::Left;
    for (input, until_ready) in [(left, false), (StepInput::default(), true)] {
        let mut calls = 0;
        while if until_ready {
            solo.phase() != SoloPhase::Ready
        } else {
            !matches!(solo.phase(), SoloPhase::Restarting { .. })
        } {
            let tick = solo.tick(&input, false);
            assert_eq!(records.on_tick(tick, solo.game()), None);
            calls += 1;
            assert!(calls < 1000);
        }
    }
    let outcomes = play(&mut solo, &mut records, &finishing(0));
    assert!(
        matches!(outcomes[..], [RunOutcome::NewRecord { .. }]),
        "{outcomes:?}"
    );
}

#[test]
fn a_replay_that_diverges_in_a_sound_file_is_not_shown() {
    let (_source, first, text) = with_record("diverged-source");
    let mut bytes = first.replay.clone();
    // The state of the last checkpoint, before its digest and the file hash.
    let at = bytes.len() - 24;
    bytes[at] ^= 1;
    let body = bytes.len() - 8;
    let hash = Fnv1a64::hash(&bytes[..body]);
    bytes[body..].copy_from_slice(&hash.to_le_bytes());
    let folder = Folder::new("diverged");
    folder.put(&with_best_field(&text, 4, &hex(&bytes)));
    let records = folder.open();
    assert_eq!(records.record(), None);
    let notice = records.notice().unwrap();
    assert!(notice.contains("point de contrôle"), "{notice}");
}

#[test]
fn another_window_never_has_its_faster_record_overwritten() {
    let folder = Folder::new("two-windows");
    let mut first = folder.open();
    let mut second = folder.open();
    let fast = run(&mut second, 0);
    let text = folder.text();
    // `first` read the folder before that record was written.
    let slow = run(&mut first, 60);
    assert_eq!(
        slow,
        RunOutcome::NoRecord {
            time_ms: time_of(&slow),
            record_ms: time_of(&fast),
        }
    );
    assert_eq!(folder.text(), text);
    assert_eq!(first.record().unwrap().time_ms, time_of(&fast));
}

#[test]
fn a_saved_record_ends_the_notice_about_the_file() {
    let folder = Folder::new("notice-over");
    folder.put("not a record\n");
    let mut records = folder.open();
    assert_eq!(records.notice(), Some(DAMAGED));
    run(&mut records, 0);
    assert_eq!(records.notice(), None);
}

/// The damaged copies next to the file of the folder.
fn copies(folder: &Folder) -> usize {
    std::fs::read_dir(&folder.0)
        .unwrap()
        .filter(|entry| {
            let name = entry.as_ref().unwrap().file_name();
            name.to_string_lossy().ends_with(".damaged")
        })
        .count()
}

/// The file can be read but not replaced, as when another program has it open.
#[cfg(windows)]
#[test]
fn a_damaged_file_that_cannot_be_replaced_is_copied_once_then_replaced() {
    use std::os::windows::fs::OpenOptionsExt as _;
    const FILE_SHARE_READ: u32 = 1;
    let folder = Folder::new("held-damaged");
    folder.put("not a record\n");
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(folder.file())
        .unwrap();
    let mut records = folder.open();
    let first = run(&mut records, 0);
    not_saved(&first);
    for _ in 0..3 {
        run(&mut records, 30);
        assert_eq!(copies(&folder), 1);
    }
    assert_eq!(folder.text(), "not a record\n");

    drop(held);
    run(&mut records, 30);
    assert_eq!(copies(&folder), 1);
    assert_eq!(folder.open().record().unwrap().time_ms, time_of(&first));
}

#[test]
fn a_damaged_file_has_one_copy_and_another_one_its_own() {
    let folder = Folder::new("copies");
    for (content, expected) in [("one\n", 1), ("one\n", 1), ("two\n", 2), ("one\n", 2)] {
        folder.put(content);
        keep_copy(&folder.file()).unwrap();
        assert_eq!(copies(&folder), expected);
    }
}

#[test]
fn a_record_waiting_is_said_until_a_restart_writes_it() {
    let folder = Folder::new("waiting");
    let mut records = folder.open();
    let temporary = temporary_path(&folder.file());
    std::fs::create_dir_all(&temporary).unwrap();
    let mut solo = session();
    let first = play(&mut solo, &mut records, &finishing(0)).remove(0);
    not_saved(&first);

    // A restart tries and fails; the slower run after it does not hide that nothing is written.
    restart(&mut solo, &mut records);
    let slower = play(&mut solo, &mut records, &finishing(30)).remove(0);
    assert!(matches!(slower, RunOutcome::NoRecord { .. }), "{slower:?}");
    assert!(records.not_saved().unwrap().contains("impossible"));
    assert!(!folder.file().exists());

    std::fs::remove_dir(&temporary).unwrap();
    restart(&mut solo, &mut records);
    assert_eq!(records.not_saved(), None);
    assert_eq!(folder.open().record().unwrap().time_ms, time_of(&first));
}

#[test]
fn a_record_waiting_is_written_when_the_course_is_left() {
    let folder = Folder::new("leaving");
    let mut records = folder.open();
    let temporary = temporary_path(&folder.file());
    std::fs::create_dir_all(&temporary).unwrap();
    let first = run(&mut records, 0);
    not_saved(&first);
    std::fs::remove_dir(&temporary).unwrap();
    assert!(!folder.file().exists());
    drop(records);
    assert_eq!(folder.open().record().unwrap().time_ms, time_of(&first));
}

#[test]
fn old_times_survive_a_file_deleted_or_damaged_during_the_session() {
    let old = format!("old {} {:016x} 1234", SIM_VERSION - 1, 7);
    for (tag, content) in [("deleted", None), ("spoiled", Some("not a record\n"))] {
        let (folder, first, text) = with_record(tag);
        folder.put(&text.replacen('\n', &format!("\n{old}\n"), 1));
        let mut records = folder.open();
        assert_eq!(records.record(), Some(&first), "{tag}");
        match content {
            None => std::fs::remove_file(folder.file()).unwrap(),
            Some(content) => folder.put(content),
        }
        // Even a run that beats nothing puts them back.
        run(&mut records, 60);
        assert_eq!(folder.text().lines().nth(1), Some(old.as_str()), "{tag}");
        assert_eq!(folder.open().record(), Some(&first), "{tag}");
    }
}

#[test]
fn old_times_lost_by_another_window_are_written_back() {
    let old = format!("old {} {:016x} 1234", SIM_VERSION - 1, 7);
    let (folder, first, text) = with_record("lost");
    folder.put(&text.replacen('\n', &format!("\n{old}\n"), 1));
    let mut records = folder.open();
    // The file made again by another window, with the same record and without the old time.
    folder.put(&text);
    run(&mut records, 60);
    assert_eq!(folder.text().lines().nth(1), Some(old.as_str()));
    assert_eq!(folder.open().record(), Some(&first));
}

/// The record is in the file: not writing back the old times is not losing the record.
#[test]
fn old_times_not_written_back_are_not_a_record_not_saved() {
    let old = format!("old {} {:016x} 1234", SIM_VERSION - 1, 7);
    let (folder, first, text) = with_record("old-only");
    folder.put(&text.replacen('\n', &format!("\n{old}\n"), 1));
    let mut records = folder.open();
    folder.put(&text);
    let blocked = temporary_path(&folder.file());
    std::fs::create_dir(&blocked).unwrap();
    let slower = run(&mut records, 60);
    assert!(matches!(slower, RunOutcome::NoRecord { .. }), "{slower:?}");
    assert_eq!(records.not_saved(), None);
    assert_eq!(folder.open().record(), Some(&first));
    let lost = records.close().expect("the old times are lost");
    assert!(lost.contains("le record est bien enregistré"), "{lost}");
    assert!(!lost.contains("record perdu"), "{lost}");

    // Still tried again: a run later writes them.
    std::fs::remove_dir(&blocked).unwrap();
    run(&mut records, 60);
    assert_eq!(folder.text().lines().nth(1), Some(old.as_str()));

    // A record waiting for good is lost, and said so.
    std::fs::create_dir(&blocked).unwrap();
    not_saved(&run(&mut records, 0));
    let lost = records.close().expect("the record is lost");
    assert!(lost.starts_with("record perdu"), "{lost}");
}

#[test]
fn a_last_try_that_fails_says_why_without_the_folder() {
    let (folder, _, text) = with_record("last-try");
    let blocked = temporary_path(&folder.file());
    let mut records = folder.open();
    std::fs::create_dir(&blocked).unwrap();
    run(&mut records, 0);
    let why = records.close().expect("still not written");
    assert!(why.contains("parkour-255.rec impossible"), "{why}");
    let user_folder = std::env::temp_dir();
    assert!(!why.contains(&*user_folder.to_string_lossy()), "{why}");
    assert_eq!(folder.text(), text);
    // It was the last one: nothing is written any more, and nothing is left to say.
    std::fs::remove_dir(&blocked).unwrap();
    assert_eq!(records.close(), None);
    drop(records);
    assert_eq!(folder.text(), text);

    // Written at the last try: nothing to say.
    let mut records = folder.open();
    std::fs::create_dir(&blocked).unwrap();
    run(&mut records, 0);
    std::fs::remove_dir(&blocked).unwrap();
    assert_eq!(records.close(), None);
    assert_ne!(folder.text(), text);
}
