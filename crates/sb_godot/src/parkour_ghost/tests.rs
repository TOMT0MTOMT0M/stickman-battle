//! Tests du fantôme du record, sans Godot : des essais joués par `ParkourSolo` à côté de lui.

use sb_replay::{
    DEFAULT_CHECKPOINT_INTERVAL, Fnv1a64, GhostStatus, Header, Recorder, Replay, verify_record,
};
use sb_sim::{
    PARKOUR_COUNTDOWN_STEPS, PARKOUR_RESTART_STEPS, PARKOUR_SOLO_SEED, Parkour, ParkourSolo,
    RunStatus, SIM_VERSION, SabreArenaId, SoloPhase, StepInput, Vec2,
};

use super::*;
use crate::parkour_pilot as pilot;
use crate::recording::Recording;

const COURSE: CourseId = CourseId::Test;

/// Inputs of a run that reaches the finish, `wait` steps slower than the fastest one.
fn finishing(wait: usize) -> Vec<StepInput> {
    let (run, _, status) = pilot::run_inputs(0, 0, 0, 0);
    assert_eq!(status, RunStatus::Finished);
    let mut inputs = vec![StepInput::default(); wait];
    inputs.extend(run);
    inputs
}

/// The verified record of that run.
fn record(wait: usize) -> LocalRecord {
    let mut recording = Recording::new(Header {
        game: GameSetup::Parkour { course: COURSE },
        players: 1,
        seed: PARKOUR_SOLO_SEED,
        checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
    })
    .unwrap();
    let mut run = pilot::new_run();
    for input in finishing(wait) {
        run.advance(&[input]);
        recording.record(run.step(), &[input], run.checksum());
    }
    let replay = recording.replay().unwrap().to_bytes();
    let time_ms = verify_record(&replay, Limits::UNLIMITED).unwrap().time_ms;
    LocalRecord {
        time_ms,
        gate_ms: Vec::new(),
        replay,
    }
}

/// The same record with one byte of its replay changed, in a file that is sound again.
fn changed(record: &LocalRecord, at: usize) -> LocalRecord {
    let mut record = record.clone();
    let bytes = &mut record.replay;
    bytes[at] ^= 1;
    let body = bytes.len() - 8;
    let hash = Fnv1a64::hash(&bytes[..body]);
    bytes[body..].copy_from_slice(&hash.to_le_bytes());
    record
}

/// What the host of Flow does at each step.
struct Session {
    solo: ParkourSolo,
    ghost: RecordGhost,
    record: Option<LocalRecord>,
}

impl Session {
    fn new(record: Option<LocalRecord>) -> Self {
        Session {
            solo: ParkourSolo::new(COURSE),
            ghost: RecordGhost::new(COURSE, record.as_ref()),
            record,
        }
    }

    /// At the "Go".
    fn started(record: Option<LocalRecord>) -> Self {
        let mut session = Session::new(record);
        session.idle(PARKOUR_COUNTDOWN_STEPS.into());
        assert_eq!(session.solo.phase(), SoloPhase::Running);
        session
    }

    fn tick(&mut self, input: &StepInput, restart: bool) {
        let tick = self.solo.tick(input, restart);
        let step = self.solo.game().step();
        self.ghost.after_tick(tick, step, self.record.as_ref());
    }

    fn idle(&mut self, steps: u32) {
        for _ in 0..steps {
            self.tick(&StepInput::default(), false);
        }
    }

    fn play(&mut self, inputs: &[StepInput]) {
        for input in inputs {
            self.tick(input, false);
        }
    }

    fn restart(&mut self) {
        self.tick(&StepInput::default(), true);
        self.idle(PARKOUR_RESTART_STEPS.into());
        assert_eq!(self.solo.phase(), SoloPhase::Ready);
    }

    fn ghost_pos(&self) -> Vec2 {
        self.ghost.view().expect("a ghost").pos
    }

    fn simulated(&self) -> u64 {
        self.ghost.ghost.as_ref().unwrap().simulated_steps()
    }
}

/// The state of the run after its first `step` inputs.
fn run_at(inputs: &[StepInput], step: u32) -> Parkour {
    let mut run = pilot::new_run();
    for input in &inputs[..step as usize] {
        run.advance(&[*input]);
    }
    run
}

#[test]
fn the_ghost_waits_for_the_go_then_keeps_the_step_of_the_run() {
    let mut session = Session::new(Some(record(30)));
    let start = session.ghost_pos();
    for _ in 0..PARKOUR_COUNTDOWN_STEPS {
        assert_eq!((session.ghost.step(), session.ghost_pos()), (0, start));
        session.idle(1);
    }
    let recorded = finishing(30);
    // The player does something else: the ghost follows its own replay, step for step.
    for step in 1..=100 {
        session.idle(1);
        assert_eq!(session.solo.game().step(), step);
        assert_eq!(session.ghost.step(), step);
    }
    let expected = run_at(&recorded, 100).player_view();
    assert_eq!(session.ghost.view(), Some(expected));
    assert_ne!(session.ghost_pos(), start);
}

#[test]
fn the_same_inputs_put_the_player_and_its_ghost_at_the_same_place() {
    let mut session = Session::started(Some(record(0)));
    for input in finishing(0) {
        session.tick(&input, false);
        assert_eq!(session.ghost.view(), Some(session.solo.player_view()));
    }
}

#[test]
fn the_ghost_finishes_alone_and_stays_at_the_finish_without_shaking() {
    let mut session = Session::started(Some(record(30)));
    session.play(&finishing(0));
    assert_eq!(session.solo.phase(), SoloPhase::Finished);
    let recorded = finishing(30);
    let total = u32::try_from(recorded.len()).unwrap();
    assert_eq!(session.ghost.step(), total - 30);
    session.idle(29);
    assert_eq!(session.ghost.step(), total - 1);
    session.idle(1);
    let end = run_at(&recorded, total).player_view();
    assert_eq!(session.ghost.view(), Some(end));
    assert_ne!(end.pos, end.prev_pos, "it still ran at its last step");
    for _ in 0..100 {
        session.idle(1);
        let view = session.ghost.view().unwrap();
        assert_eq!((view.pos, view.prev_pos), (end.pos, end.pos));
    }
}

#[test]
fn each_attempt_starts_the_same_ghost_again_without_reading_its_replay() {
    let mut session = Session::started(Some(record(0)));
    let start = Session::new(Some(record(0))).ghost_pos();
    let mut simulated = 0;
    for _ in 0..5 {
        session.idle(50);
        // A run of 50 steps, and the wait of the restart after it.
        session.restart();
        assert_eq!((session.ghost.step(), session.ghost_pos()), (0, start));
        assert!(session.simulated() > simulated, "the same reader");
        simulated = session.simulated();
        assert!(session.ghost.next.is_none());
        // Ready: nobody has moved, neither does the ghost.
        session.idle(40);
        assert_eq!(session.ghost.step(), 0);
        let first = finishing(0)[0];
        session.tick(&first, false);
        assert_eq!((session.solo.game().step(), session.ghost.step()), (1, 1));
    }
}

#[test]
fn a_beaten_record_is_the_ghost_of_the_next_attempt() {
    let (slow, fast) = (record(30), record(0));
    let mut session = Session::started(Some(slow));
    session.play(&finishing(0));
    session.record = Some(fast);
    session.ghost.prepare(session.record.as_ref());
    // The old one goes on to its own finish.
    session.idle(30);
    assert_eq!(session.ghost.step() as usize, finishing(30).len());
    session.restart();
    session.play(&finishing(0));
    assert_eq!(session.ghost.step() as usize, finishing(0).len());
    assert_eq!(session.ghost.view(), Some(session.solo.player_view()));
}

#[test]
fn the_first_record_gives_a_ghost_to_the_next_attempt() {
    let mut session = Session::started(None);
    session.play(&finishing(0));
    assert_eq!(
        (session.ghost.view(), session.ghost.problem()),
        (None, None)
    );
    session.record = Some(record(0));
    session.ghost.prepare(session.record.as_ref());
    session.idle(10);
    assert_eq!(session.ghost.view(), None);
    session.restart();
    assert!(session.ghost.view().is_some());
}

/// Other version, other print, damaged bytes: refused before any step.
#[test]
fn a_refused_replay_gives_no_ghost_and_the_race_goes_on() {
    let good = record(0);
    // Header of ADR 0008: the simulation version at byte 6, the options (number and print of
    // the course) at byte 22.
    assert_eq!(good.replay[6..10], SIM_VERSION.to_le_bytes());
    assert_eq!(good.replay[23..31], COURSE.data().print.to_le_bytes());
    let mut cut = good.clone();
    cut.replay.truncate(40);
    let mut empty = good.clone();
    empty.replay.clear();
    for bad in [changed(&good, 6), changed(&good, 23), cut, empty] {
        let mut session = Session::started(Some(bad));
        assert_eq!(session.ghost.view(), None);
        let why = session.ghost.problem().expect("a reason").to_owned();
        assert!(!why.is_empty());
        session.idle(20);
        session.restart();
        assert_eq!(session.ghost.view(), None);
        assert_eq!(session.ghost.problem(), Some(why.as_str()));
        session.play(&finishing(0));
        assert_eq!(session.solo.phase(), SoloPhase::Finished);
        // A new record brings the ghost back.
        session.record = Some(good.clone());
        session.ghost.prepare(session.record.as_ref());
        session.restart();
        assert!(session.ghost.view().is_some());
        assert_eq!(session.ghost.problem(), None);
    }
}

#[test]
fn the_replay_of_another_game_is_no_ghost() {
    let recorder = Recorder::new(Header {
        game: GameSetup::Sabre {
            arena: SabreArenaId::Flat,
        },
        players: 2,
        seed: 1,
        checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
    })
    .unwrap();
    let other = LocalRecord {
        time_ms: 0,
        gate_ms: Vec::new(),
        replay: recorder.to_replay().to_bytes(),
    };
    let ghost = RecordGhost::new(COURSE, Some(&other));
    assert_eq!(ghost.view(), None);
    assert!(ghost.problem().unwrap().contains("ce parcours"));
}

#[test]
fn a_ghost_that_diverges_disappears_and_does_not_come_back() {
    let good = record(0);
    // The state of the last checkpoint.
    let bad = changed(&good, good.replay.len() - 24);
    let mut session = Session::started(Some(bad));
    assert!(session.ghost.view().is_some());
    session.play(&finishing(0));
    assert_eq!(session.solo.phase(), SoloPhase::Finished);
    assert_eq!(session.ghost.view(), None);
    let why = session.ghost.problem().unwrap();
    assert!(why.contains("point de contrôle"), "{why}");
    session.restart();
    session.play(&finishing(0));
    assert_eq!(session.ghost.view(), None);
}

/// A game that panics at step 3.
#[derive(Clone)]
struct Fragile(u32);

impl MiniGame for Fragile {
    fn advance(&mut self, _inputs: &[StepInput]) {
        assert!(self.0 < 2, "broken on purpose");
        self.0 += 1;
    }

    fn step(&self) -> u32 {
        self.0
    }

    fn checksum(&self) -> u64 {
        self.0.into()
    }

    fn ranking(&self) -> Vec<u8> {
        Vec::new()
    }
}

#[test]
fn a_panic_of_the_ghost_is_only_an_error() {
    let replay = Replay::from_bytes(&record(0).replay).unwrap();
    let mut ghost = Ghost::new(replay, Fragile(0)).unwrap();
    assert_eq!(play_to(&mut ghost, 2), Ok(()));
    let why = play_to(&mut ghost, 3).unwrap_err();
    assert!(why.contains("broken on purpose"), "{why}");
    assert!(matches!(
        ghost.status(),
        GhostStatus::Failed { step: 3, .. }
    ));
    let why = guarded::<()>(|| panic!("elsewhere")).unwrap_err();
    assert!(why.contains("elsewhere"), "{why}");
}

/// Without contact and without effect: the race is the same with and without a ghost.
#[test]
fn the_race_is_the_same_with_and_without_a_ghost() {
    let mut with = Session::started(Some(record(30)));
    let mut without = Session::started(None);
    for round in 0..3 {
        for input in finishing(round * 7) {
            with.tick(&input, false);
            without.tick(&input, false);
            assert_eq!(with.solo, without.solo);
            assert_eq!(with.solo.game().checksum(), without.solo.game().checksum());
        }
        with.restart();
        without.restart();
    }
    assert!(with.ghost.view().is_some());
}

/// The body of the ghost is the one of the player: same poses for the same run.
#[test]
fn the_ghost_has_the_poses_of_the_player() {
    let mut session = Session::started(Some(record(0)));
    let (mut player, mut ghost) = (GhostPose::default(), GhostPose::default());
    let mut shapes = Vec::new();
    for input in finishing(0) {
        session.tick(&input, false);
        let step = session.solo.game().step();
        let (a, b) = (session.solo.player_view(), session.ghost.view().unwrap());
        player.advance(&a, step, 1.0 / 60.0);
        ghost.advance(&b, session.ghost.step(), 1.0 / 60.0);
        let shape = ghost.skeleton(&b, session.ghost.step());
        assert_eq!(player.skeleton(&a, step), shape);
        if shapes.last() != Some(&shape) {
            shapes.push(shape);
        }
    }
    assert!(shapes.len() > 100, "it moves: {}", shapes.len());
    // Back to the start: the pose of a new run at once, not the end of the last one.
    session.restart();
    let view = session.ghost.view().unwrap();
    ghost.reset();
    ghost.advance(&view, 0, 1.0 / 60.0);
    let mut fresh = GhostPose::default();
    fresh.advance(&view, 0, 1.0 / 60.0);
    assert_eq!(ghost.skeleton(&view, 0), fresh.skeleton(&view, 0));
}

#[test]
fn the_ghost_is_drawn_at_35_percent() {
    assert_eq!(GHOST_OPACITY, 0.35);
}
