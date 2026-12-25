//! Parkour chrono, « Flow » à l'écran (spec 007, ADR 0023).
//!
//! `Parkour` est un seul essai, du premier pas chronométré à l'arrivée, à la mort ou aux 5
//! minutes : le chrono est le numéro du pas.

use alloc::vec;
use alloc::vec::Vec;

use crate::MiniGame;
use crate::checksum::Checksum;
use crate::collision::{Obstacles, detect_surfaces};
use crate::course::text::MAX_GATES;
use crate::course::{Course, CourseId, Spikes};
use crate::geom::Rect;
use crate::input::StepInput;
use crate::movement::SHEET_TUNING;
use crate::player::{PlayerState, PlayerView};
use crate::rng::Rng;
use crate::sandbox::move_player;

/// Longest run, 5 minutes (answer 41 of Hugo).
pub const MAX_RUN_STEPS: u32 = 18_000;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunStatus {
    Running = 0,
    /// Never reached before the finish line is coded (spec 007, task 11).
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

        // 3. Gates, then 4. finish line, which ends the step: spec 007, task 11. They belong
        // here, before the spikes: a finish and spikes at the same step is a success.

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

/// The box at the end of the step overlaps spikes: edge to edge is safe, and so is a corner of
/// a zone brushed in the middle of the step (provisional choice of ADR 0023, point 3).
fn spikes_hit(body: &Rect, spikes: &[Spikes]) -> bool {
    spikes.iter().any(|spikes| body.overlaps(&spikes.zone))
}

#[cfg(test)]
mod tests;
