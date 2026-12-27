//! Tests des écarts et des médailles, sans Godot.

use std::path::PathBuf;

use sb_sim::{
    CourseId, MAX_GATES, PARKOUR_COUNTDOWN_STEPS, PARKOUR_RESTART_STEPS, ParkourSolo, RunStatus,
    SoloPhase, StepInput,
};

use super::*;
use crate::parkour_pilot as pilot;
use crate::parkour_record::ParkourRecords;

/// An attempt that passed gates at these times. The unused entries hold a value that would show.
fn run(splits: &[i32]) -> RunView {
    let mut gate_ms = [-7_777; MAX_GATES];
    gate_ms[..splits.len()].copy_from_slice(splits);
    RunView {
        status: RunStatus::Running,
        elapsed_ms: 0,
        gates_passed: splits.len() as u8,
        gate_ms,
    }
}

fn text(gaps: &SplitGaps) -> Option<String> {
    gaps.shown().map(|gap| gap.text)
}

/// Ticks without anything new: how many of them still show a gap.
fn ticks_shown(gaps: &mut SplitGaps, run: &RunView) -> u32 {
    let mut shown = 0;
    for _ in 0..1_000 {
        gaps.on_tick(false, run, &[]);
        shown += u32::from(gaps.shown().is_some());
    }
    shown
}

#[test]
fn a_gap_is_written_in_hundredths_with_its_sign() {
    let of = |ms| {
        let gap = Gap::new(ms);
        (gap.text, gap.behind)
    };
    assert_eq!(of(-320), ("\u{2212}0,32 s".to_owned(), false));
    assert_eq!(of(320), ("+0,32 s".to_owned(), true));
    assert_eq!(of(-329), ("\u{2212}0,32 s".to_owned(), false));
    assert_eq!(of(1_050), ("+1,05 s".to_owned(), true));
    assert_eq!(of(-75_320), ("\u{2212}75,32 s".to_owned(), false));
    for even in [-9, 0, 9] {
        assert_eq!(of(even), ("0,00 s".to_owned(), false), "{even}");
    }
}

#[test]
fn a_gap_stays_120_steps() {
    let mut gaps = SplitGaps::new(&[1_000, 2_000]);
    gaps.on_tick(false, &run(&[]), &[]);
    assert_eq!(gaps.shown(), None);
    let passed = run(&[680]);
    gaps.on_tick(false, &passed, &[]);
    assert_eq!(text(&gaps).as_deref(), Some("\u{2212}0,32 s"));
    // The step of the gate counts.
    assert_eq!(ticks_shown(&mut gaps, &passed), 119);
    assert_eq!(gaps.shown(), None);
}

#[test]
fn the_next_gate_takes_the_place_of_the_one_before_for_120_steps() {
    let mut gaps = SplitGaps::new(&[1_000, 2_000]);
    gaps.on_tick(false, &run(&[680]), &[]);
    for _ in 0..50 {
        gaps.on_tick(false, &run(&[680]), &[]);
    }
    let second = run(&[680, 2_500]);
    gaps.on_tick(false, &second, &[]);
    assert_eq!(text(&gaps).as_deref(), Some("+0,50 s"));
    assert_eq!(ticks_shown(&mut gaps, &second), 119);
}

#[test]
fn two_gates_at_the_same_step_show_the_last_one() {
    let mut gaps = SplitGaps::new(&[1_000, 2_000]);
    gaps.on_tick(false, &run(&[1_500, 1_900]), &[]);
    assert_eq!(text(&gaps).as_deref(), Some("\u{2212}0,10 s"));
}

#[test]
fn without_a_record_there_is_no_gap() {
    let mut gaps = SplitGaps::new(&[]);
    gaps.on_tick(false, &run(&[680]), &[]);
    assert_eq!(gaps.shown(), None);
    // A record that appears during the run does not count before the next one.
    gaps.on_tick(false, &run(&[680, 900]), &[1_000, 2_000]);
    assert_eq!(gaps.shown(), None);
}

#[test]
fn a_gate_the_record_did_not_pass_has_no_gap() {
    let mut gaps = SplitGaps::new(&[1_000]);
    gaps.on_tick(false, &run(&[680]), &[]);
    assert!(gaps.shown().is_some());
    gaps.on_tick(false, &run(&[680, 900]), &[]);
    assert_eq!(gaps.shown(), None, "not the gap of the gate before");
}

#[test]
fn a_new_attempt_clears_the_gap_and_reads_the_record_again() {
    let mut gaps = SplitGaps::new(&[1_000]);
    gaps.on_tick(false, &run(&[680]), &[]);
    gaps.on_tick(true, &run(&[]), &[500]);
    assert_eq!(gaps.shown(), None);
    gaps.on_tick(false, &run(&[680]), &[]);
    assert_eq!(text(&gaps).as_deref(), Some("+0,18 s"));
}

/// A session as the screen will play it: the record is read from the replay of the best run.
struct Session {
    solo: ParkourSolo,
    records: ParkourRecords,
    gaps: SplitGaps,
    dir: PathBuf,
}

impl Session {
    fn new(tag: &str) -> Self {
        let name = format!("sb_godot-splits-{tag}-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        let mut session = Session {
            solo: ParkourSolo::new(CourseId::Test),
            records: ParkourRecords::open(&dir, CourseId::Test),
            gaps: SplitGaps::new(&[]),
            dir,
        };
        for _ in 0..PARKOUR_COUNTDOWN_STEPS {
            session.tick(&StepInput::default(), false);
        }
        session
    }

    /// In the order of the host: the record first, so that it may already be this very run.
    fn tick(&mut self, input: &StepInput, restart: bool) {
        let tick = self.solo.tick(input, restart);
        self.records.on_tick(tick, self.solo.game());
        let record = self.records.record();
        self.gaps.on_tick(
            tick.new_attempt,
            &self.solo.game().run_view(),
            record.map_or(&[], |record| &record.gate_ms),
        );
    }

    /// Plays to the finish; gives the gap shown at each gate and the splits of the run.
    fn finish(&mut self, inputs: &[StepInput]) -> (Vec<Option<String>>, Vec<i32>) {
        let mut shown = Vec::new();
        for input in inputs {
            let before = self.solo.game().run_view().gates_passed;
            self.tick(input, false);
            if self.solo.game().run_view().gates_passed > before {
                shown.push(text(&self.gaps));
            }
            if self.solo.phase() == SoloPhase::Finished {
                break;
            }
        }
        assert_eq!(self.solo.phase(), SoloPhase::Finished);
        let splits = passed_splits(&self.solo.game().run_view()).to_vec();
        (shown, splits)
    }

    fn restart(&mut self) {
        for call in 0..=PARKOUR_RESTART_STEPS {
            self.tick(&StepInput::default(), call == 0);
        }
        assert_eq!(self.solo.phase(), SoloPhase::Ready);
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_run_is_compared_to_the_replay_of_the_record_it_beats() {
    let (inputs, _, status) = pilot::run_inputs(0, 0, 0, 0);
    assert_eq!(status, RunStatus::Finished);
    let mut slow = vec![StepInput::default(); 30];
    slow.extend(&inputs);

    let mut session = Session::new("beaten");
    let (shown, first) = session.finish(&slow);
    assert_eq!(shown, [None, None, None], "no record yet");
    session.restart();
    let (shown, second) = session.finish(&inputs);
    let record = session.records.record().expect("a record");
    assert_eq!(record.gate_ms, second, "the second run is the record now");
    assert_eq!(first.len(), 3);
    let expected: Vec<_> = first
        .iter()
        .zip(&second)
        .map(|(record_ms, ms)| Some(Gap::new(ms - record_ms).text))
        .collect();
    assert_eq!(shown, expected);
    // The runner stood still for 30 steps: half a second.
    assert_eq!(shown[0].as_deref(), Some("\u{2212}0,50 s"));

    // At the finish the run does not step any more, and the gap still goes away.
    for _ in 0..GAP_STEPS {
        session.tick(&StepInput::default(), false);
    }
    assert_eq!(session.solo.phase(), SoloPhase::Finished);
    assert_eq!(session.gaps.shown(), None);
}

#[test]
fn the_medals_are_rounded_up_to_the_hundredth() {
    let times = |ms| medal_times(ms).map(|m| [m.gold, m.silver, m.bronze]);
    assert_eq!(times(20_000), Some([22_000, 25_000, 30_000]));
    // 18 182 ms: 20 000,2 / 22 727,5 / 27 273.
    assert_eq!(times(18_182), Some([20_010, 22_730, 27_280]));
    // 12 345 ms: 13 579,5 / 15 431,25 / 18 517,5.
    assert_eq!(times(12_345), Some([13_580, 15_440, 18_520]));
    assert_eq!(times(1), Some([10, 10, 10]));
    for wrong in [0, -1, i32::MIN, i32::MAX] {
        assert_eq!(times(wrong), None, "{wrong}");
    }
}

#[test]
fn without_a_creator_time_there_is_no_medal() {
    assert!(medal_rows(None, None).is_empty());
    assert!(medal_rows(None, Some(1_000)).is_empty());
    assert!(medal_rows(Some(0), Some(1_000)).is_empty());
}

#[test]
fn the_creator_time_is_hidden_until_the_gold() {
    let rows = |record| {
        let rows = medal_rows(Some(20_000), record);
        let times: Vec<_> = rows.iter().map(|row| row.time.clone()).collect();
        let reached: Vec<_> = rows.iter().map(|row| row.reached).collect();
        (times, reached)
    };
    let hidden = ["???", "0:22,000", "0:25,000", "0:30,000"];
    let known = ["0:20,000", "0:22,000", "0:25,000", "0:30,000"];
    let (f, t) = (false, true);
    for (record, times, reached) in [
        (None, hidden, [f, f, f, f]),
        (Some(30_001), hidden, [f, f, f, f]),
        (Some(30_000), hidden, [f, f, f, t]),
        (Some(25_000), hidden, [f, f, t, t]),
        (Some(22_001), hidden, [f, f, t, t]),
        (Some(22_000), known, [f, t, t, t]),
        (Some(20_001), known, [f, t, t, t]),
        (Some(20_000), known, [t, t, t, t]),
    ] {
        assert_eq!(
            rows(record),
            (times.map(str::to_owned).to_vec(), reached.to_vec()),
            "{record:?}"
        );
    }
    let keys: Vec<_> = medal_rows(Some(20_000), None)
        .iter()
        .map(|row| row.key)
        .collect();
    assert_eq!(
        keys,
        [
            "FLOW_MEDAL_CREATOR",
            "FLOW_MEDAL_GOLD",
            "FLOW_MEDAL_SILVER",
            "FLOW_MEDAL_BRONZE"
        ]
    );
}
