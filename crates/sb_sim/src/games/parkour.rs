//! Parkour chrono, « Flow » à l'écran (spec 007, ADR 0023).
//!
//! `Parkour` est un seul essai, du premier pas chronométré à l'arrivée, à la mort ou aux 5
//! minutes : le chrono est le numéro du pas. `ParkourSolo` porte ce qui l'entoure en solo, hors du
//! replay : compte à rebours, délai de relance, attente du premier mouvement, Recommencer.

use alloc::vec;
use alloc::vec::Vec;

use crate::MiniGame;
use crate::checksum::Checksum;
use crate::collision::{Obstacles, detect_surfaces};
use crate::course::text::MAX_GATES;
use crate::course::{Course, CourseId, Gate, Spikes};
use crate::geom::Rect;
use crate::input::{Button, StepInput};
use crate::movement::SHEET_TUNING;
use crate::player::{BODY_WIDTH, PlayerState, PlayerView};
use crate::rng::Rng;
use crate::sandbox::move_player;

/// Longest run, 5 minutes (answer 41 of Hugo).
pub const MAX_RUN_STEPS: u32 = 18_000;
/// Countdown before the first run, 3 s, in calls of `ParkourSolo::tick`.
pub const COUNTDOWN_STEPS: u16 = 180;
/// From a death or a restart to the next run, 0.3 s (answer 38 of Hugo), in calls too.
pub const RESTART_STEPS: u8 = 18;
/// Seed of every run of a solo session. No rule draws from it, but it is part of the checksum: the
/// header of a replay has to carry this one.
pub const SOLO_SEED: u64 = 0;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunStatus {
    Running = 0,
    Finished = 1,
    Spiked = 2,
    OutOfBounds = 3,
    TimedOut = 4,
}

/// What Godot may read about a run, besides the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunView {
    pub status: RunStatus,
    /// Clock of the run; once it is over, its time.
    pub elapsed_ms: i32,
    pub gates_passed: u8,
    /// Split times. Only the first `gates_passed` ones have a meaning.
    pub gate_ms: [i32; MAX_GATES],
}

/// One run, for one player. No allocation: a clone is a copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parkour {
    step: u32,
    /// No rule draws from it.
    rng: Rng,
    runner: PlayerState,
    /// The course itself stays out of the state (ADR 0022).
    course: CourseId,
    status: RunStatus,
    /// 0 while the run goes on.
    time_ms: i32,
    gates_passed: u8,
    gate_ms: [i32; MAX_GATES],
}

impl Parkour {
    pub const PLAYERS: usize = 1;

    /// Panics unless `players` is `PLAYERS`.
    pub fn new(players: usize, seed: u64, course: CourseId) -> Self {
        assert_eq!(players, Self::PLAYERS, "the parkour takes one player");
        let arena = &course.data().arena;
        let mut runner = PlayerState::spawned(arena.spawn, 0);
        detect_surfaces(
            &mut runner,
            &Obstacles {
                solids: arena.solids,
            },
        );
        Self {
            step: 0,
            rng: Rng::from_seed(seed),
            runner,
            course,
            status: RunStatus::Running,
            time_ms: 0,
            gates_passed: 0,
            gate_ms: [0; MAX_GATES],
        }
    }

    pub fn course(&self) -> &'static Course {
        self.course.data()
    }

    pub fn player_view(&self) -> PlayerView {
        self.runner.view()
    }

    pub fn run_view(&self) -> RunView {
        RunView {
            status: self.status,
            elapsed_ms: if self.status == RunStatus::Running {
                clock_ms(self.step)
            } else {
                self.time_ms
            },
            gates_passed: self.gates_passed,
            gate_ms: self.gate_ms,
        }
    }

    /// One step of a run that goes on, in the order of ADR 0023, point 3. `course` is a
    /// parameter so that the tests can use one made to measure.
    fn run_step(&mut self, input: &StepInput, course: &Course) {
        // 1. The full kit of the sheets, as in the sandbox.
        let obstacles = Obstacles {
            solids: course.arena.solids,
        };
        move_player(&mut self.runner, input, self.step, &obstacles, SHEET_TUNING);
        let body = self.runner.body_box();

        // 2. Bounds: out of them at the end of the step, dead, whatever was crossed.
        if course.arena.is_out(&body) {
            self.die(RunStatus::OutOfBounds);
            return;
        }

        // 3. Gates, in their order. Two gates crossed at the same step may be so against that
        // order: a split time never goes back.
        let from = self.runner.prev_pos.x;
        while let Some(crossing) = course
            .gates
            .get(usize::from(self.gates_passed))
            .and_then(|gate| crossing(from, &body, gate))
        {
            let passed = usize::from(self.gates_passed);
            let before = passed.checked_sub(1).map_or(0, |last| self.gate_ms[last]);
            self.gate_ms[passed] = crossing_ms(self.step, crossing).max(before);
            self.gates_passed += 1;
        }

        // 4. Finish line, before the spikes: both at the same step is a success.
        if let Some(crossing) = crossing(from, &body, &course.finish) {
            self.status = RunStatus::Finished;
            self.time_ms = crossing_ms(self.step, crossing);
            return;
        }

        // 5. Spikes.
        if spikes_hit(&body, course.spikes) {
            self.die(RunStatus::Spiked);
            return;
        }

        // 6. Duration.
        if self.step == MAX_RUN_STEPS {
            self.die(RunStatus::TimedOut);
        }
    }

    /// Ends the run without a finish: its time is the clock of this step.
    fn die(&mut self, status: RunStatus) {
        self.status = status;
        self.time_ms = clock_ms(self.step);
    }

    fn write_to(&self, sum: &mut Checksum) {
        let Parkour {
            step,
            rng,
            runner,
            course,
            status,
            time_ms,
            gates_passed,
            gate_ms,
        } = self;
        sum.write_u32(*step);
        rng.write_to(sum);
        runner.write_to(sum);
        course.write_to(sum);
        sum.write_u8(*status as u8);
        sum.write_i32(*time_ms);
        sum.write_u8(*gates_passed);
        for ms in gate_ms {
            sum.write_i32(*ms);
        }
    }
}

impl MiniGame for Parkour {
    fn advance(&mut self, inputs: &[StepInput]) {
        let [input] = inputs else {
            panic!("one input is required, got {}", inputs.len());
        };
        self.step += 1;
        if self.status == RunStatus::Running {
            self.run_step(input, self.course.data());
        } else {
            // Over: only the step goes on, and nothing is left to interpolate.
            self.runner.prev_pos = self.runner.pos;
        }
    }

    fn step(&self) -> u32 {
        self.step
    }

    fn checksum(&self) -> u64 {
        let mut sum = Checksum::new();
        self.write_to(&mut sum);
        sum.finish()
    }

    /// `[1]` once the finish line is reached, empty otherwise, even for a run that is over: a
    /// ranking always means a finish (ADR 0023, point 6).
    fn ranking(&self) -> Vec<u8> {
        if self.status == RunStatus::Finished {
            vec![1]
        } else {
            Vec::new()
        }
    }
}

/// Time of `step` whole steps, in milliseconds, rounded down.
fn clock_ms(step: u32) -> i32 {
    i32::try_from(step * 50 / 3).expect("a run lasts at most MAX_RUN_STEPS")
}

/// Where a step crossed a line: `gone` units out of the `whole` ones it covers, with
/// `1 <= gone <= whole`. `g` and `d` of ADR 0023, point 4.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Crossing {
    gone: i64,
    whole: i64,
}

/// Crossing of `line` by the step that brought the body from `from` (the x of its feet) to
/// `body`, its box at the end of the step: the same rule for the gates and the finish line,
/// whatever the facing (ADR 0023, point 4). The edge of the box turned towards the line crosses
/// it, on a straight path; the height is only read at the end of the step.
fn crossing(from: i32, body: &Rect, line: &Gate) -> Option<Crossing> {
    if body.min.y >= line.bottom || line.top >= body.max.y {
        return None;
    }
    let half = i64::from(BODY_WIDTH / 2);
    let (from, x) = (i64::from(from), i64::from(line.x));
    let (left, right) = (i64::from(body.min.x), i64::from(body.max.x));
    let (crossed, gone, whole) = if from + half < x {
        (right >= x, x - (from + half), right - (from + half))
    } else if from - half > x {
        (left <= x, (from - half) - x, (from - half) - left)
    } else {
        // Already across the line: it counts at the end of the step.
        (left <= x && x <= right, 1, 1)
    };
    crossed.then_some(Crossing { gone, whole })
}

/// Time of a crossing at `step`, in milliseconds: the whole steps before it and its part of
/// this one, rounded down once (ADR 0023, point 5).
fn crossing_ms(step: u32, crossing: Crossing) -> i32 {
    let Crossing { gone, whole } = crossing;
    let ms = ((i64::from(step) - 1) * whole + gone) * 50 / (3 * whole);
    i32::try_from(ms).expect("a run lasts at most MAX_RUN_STEPS")
}

/// The box at the end of the step overlaps spikes: edge to edge is safe, and so is a corner of
/// a zone brushed in the middle of the step (provisional choice of ADR 0023, point 3).
fn spikes_hit(body: &Rect, spikes: &[Spikes]) -> bool {
    spikes.iter().any(|spikes| body.overlaps(&spikes.zone))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoloPhase {
    /// Frozen, `left` calls before the "Go".
    Countdown {
        left: u16,
    },
    Running,
    /// The run reached the finish line: it stays there until a restart.
    Finished,
    /// The run is over but still readable, `left` calls before the next one.
    Restarting {
        left: u8,
    },
    /// A new run at step 0, which starts with the first move.
    Ready,
}

/// What one call of `ParkourSolo::tick` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoloTick {
    /// The input given to the run, for the recorder: at the "Go" it is not always the one
    /// received. `None` when no step was played.
    pub played: Option<StepInput>,
    /// `game()` is a new run since this call.
    pub new_attempt: bool,
}

/// The solo session around the runs. Not a `MiniGame`: no checksum, no rollback, no replay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParkourSolo {
    game: Parkour,
    phase: SoloPhase,
    /// The last call played a step.
    moving: bool,
}

impl ParkourSolo {
    pub fn new(course: CourseId) -> Self {
        Self {
            game: new_attempt(course),
            phase: SoloPhase::Countdown {
                left: COUNTDOWN_STEPS,
            },
            moving: false,
        }
    }

    /// One call per step of the clock of the game, 60 per second. `restart`: the restart
    /// control was pressed; it is not a button of the game, so not part of `StepInput`.
    pub fn tick(&mut self, input: &StepInput, restart: bool) -> SoloTick {
        let mut tick = SoloTick {
            played: None,
            new_attempt: false,
        };
        match self.phase {
            SoloPhase::Countdown { left } => {
                self.phase = match left - 1 {
                    0 => SoloPhase::Running,
                    left => SoloPhase::Countdown { left },
                };
            }
            SoloPhase::Running => {
                // Step 0 while running: this step is the "Go".
                let input = if self.game.step() == 0 {
                    held_as_pressed(input)
                } else {
                    *input
                };
                self.game.advance(&[input]);
                tick.played = Some(input);
                self.phase = self.phase_after_a_step(restart);
            }
            SoloPhase::Finished => {
                if restart {
                    self.phase = RESTARTING;
                }
            }
            SoloPhase::Restarting { left } => {
                self.phase = match left - 1 {
                    0 => {
                        self.game = new_attempt(self.game.course);
                        tick.new_attempt = true;
                        SoloPhase::Ready
                    }
                    left => SoloPhase::Restarting { left },
                };
            }
            SoloPhase::Ready => {
                let input = ready_input(input);
                let mut trial = self.game.clone();
                trial.advance(&[input]);
                // An input that does not move the runner leaves no trace.
                if trial.runner.pos != trial.runner.prev_pos {
                    self.game = trial;
                    tick.played = Some(input);
                    self.phase = self.phase_after_a_step(false);
                }
            }
        }
        self.moving = tick.played.is_some();
        tick
    }

    pub fn phase(&self) -> SoloPhase {
        self.phase
    }

    pub fn game(&self) -> &Parkour {
        &self.game
    }

    /// The view to draw: with `prev_pos` = `pos` when the last call played no step, so that a
    /// frozen runner does not shake (ADR 0023, point 10).
    pub fn player_view(&self) -> PlayerView {
        let mut view = self.game.player_view();
        if !self.moving {
            view.prev_pos = view.pos;
        }
        view
    }

    /// A finish wins over a restart asked at the same step.
    fn phase_after_a_step(&self, restart: bool) -> SoloPhase {
        match self.game.status {
            RunStatus::Finished => SoloPhase::Finished,
            RunStatus::Running if !restart => SoloPhase::Running,
            _ => RESTARTING,
        }
    }
}

const RESTARTING: SoloPhase = SoloPhase::Restarting {
    left: RESTART_STEPS,
};

/// A run of a solo session.
fn new_attempt(course: CourseId) -> Parkour {
    Parkour::new(Parkour::PLAYERS, SOLO_SEED, course)
}

/// Input of the step of the "Go": a button held counts as pressed (answer 37 of Hugo for the
/// jump, provisional for the others).
fn held_as_pressed(input: &StepInput) -> StepInput {
    let press = |button: Button| Button {
        pressed: button.pressed || button.held,
        held: button.held,
    };
    StepInput {
        direction: input.direction,
        jump: press(input.jump),
        action: press(input.action),
        defense: press(input.defense),
        parry: press(input.parry),
    }
}

/// Input that may start a new run. As it is: a direction still held since the death starts it
/// at once. Provisional choice of the producer, to be confirmed by Hugo (ADR 0023, questions);
/// the other one asks for the direction to be let go first.
fn ready_input(input: &StepInput) -> StepInput {
    *input
}

#[cfg(test)]
mod tests;
