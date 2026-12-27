//! Tirage des passages et angle des lasers de Hop (spec 017, « Le tirage et les lasers », ADR
//! 0026). Ce fichier ne connaît pas les joueurs.
//!
//! On tire le moment des passages, puis on en déduit l'angle. Un passage qui tombe trop tôt est
//! repoussé au premier pas permis, jamais retiré : chaque passage coûte quatre tirages, toujours.

use super::tuning::{
    ENTRY_STEPS, FEINT_FAST_PERCENT, FEINT_FROM_STEP, FEINT_NOTICE_STEPS, FEINT_PERCENT,
    FIRST_PASS_STEP, GAP_VARIATION_PERCENT, HIGH_FROM_STEP, HIGH_HIGH_GAP, HIGH_LOW_GAP,
    HIGH_PERCENT, HIGHS_AROUND_LOWS_EXTRA, LOOSE_CROSS_GAP, LOW_HIGH_GAP, LOW_LOW_GAP,
    MAX_SAME_IN_A_ROW, MIRROR_FEINTS_ONLY, NOTICE_STEPS, ONE_FEINT, PLATEAU_GAP, PLATEAU_STEP,
    QUEUE_LEN, RETURN_FROM_STEP, RETURN_PERCENT, START_GAP, STEPS_PER_LOW, SUDDEN_DEATH_GAP,
    SUDDEN_DEATH_RAMP_STEPS, SUDDEN_DEATH_STEP, SUDDEN_HIGH_HIGH_GAP, SUDDEN_HIGH_LOW_GAP,
    SUDDEN_HIGHS_AROUND_LOWS_EXTRA, SUDDEN_LOW_HIGH_GAP, SUDDEN_LOW_LOW_GAP, TIGHT_FROM_STEP,
    TIGHT_PERCENT, TRICK_MIN_STEPS, TRICKED_HIGH_LOW_GAP,
};
use crate::checksum::Checksum;
use crate::rng::Rng;
use crate::trig::ANGLE_TURN;

/// Way of a beam between two passes: it is a full diameter, in the plane twice per turn.
const HALF_TURN: i32 = ANGLE_TURN / 2;
const QUARTER_TURN: i32 = ANGLE_TURN / 4;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beam {
    /// To jump over.
    Low = 0,
    /// To pass under a low box.
    High = 1,
}

impl Beam {
    /// Number of beams: the size of an array indexed by `index`.
    pub(crate) const COUNT: usize = 2;

    pub(crate) fn index(self) -> usize {
        self as usize
    }

    fn other(self) -> Self {
        match self {
            Beam::Low => Beam::High,
            Beam::High => Beam::Low,
        }
    }
}

/// How a beam goes from its previous pass to the next one.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Path {
    /// From a quarter turn to the plane, before the first pass of the beam.
    Entry = 0,
    Steady = 1,
    Feint = 2,
    /// Turns back halfway: the direction of the beam is reversed.
    Return = 3,
}

impl Path {
    /// The two paths that hide the next pass until the notice.
    fn is_trick(self) -> bool {
        matches!(self, Path::Feint | Path::Return)
    }

    /// Way covered `t` steps after the start of a path of `length` steps, without its direction.
    /// One division each time, rounded down: the way is never summed up from step to step.
    fn way(self, t: u32, length: u32) -> i32 {
        let t = i32::try_from(t).expect("a path is short");
        let length = i32::try_from(length).expect("a path is short");
        let notice = i32::try_from(FEINT_NOTICE_STEPS).expect("the notice is short");
        // Until there, a feint is off the steady path.
        let feinting = length - notice;
        match self {
            Path::Entry => QUARTER_TURN + QUARTER_TURN * t / length,
            Path::Feint if t < feinting => {
                // Straight to FEINT_FAST_PERCENT of the way to the notice in half of that time,
                // then straight to the rest of it. In hundredths of a step of the steady path.
                let steady_steps = if 2 * t <= feinting {
                    2 * FEINT_FAST_PERCENT * t
                } else {
                    (2 * FEINT_FAST_PERCENT - 100) * feinting + 2 * (100 - FEINT_FAST_PERCENT) * t
                };
                HALF_TURN * steady_steps / (100 * length)
            }
            Path::Steady | Path::Feint => HALF_TURN * t / length,
            Path::Return => HALF_TURN * t.min(length - t) / length,
        }
    }
}

/// One drawn pass: `beam` is in the plane at `step`, and gets there along `path`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pass {
    step: u32,
    beam: Beam,
    path: Path,
}

impl Pass {
    fn write_to(self, sum: &mut Checksum) {
        let Pass { step, beam, path } = self;
        sum.write_u32(step);
        sum.write_u8(beam as u8);
        sum.write_u8(path as u8);
    }
}

/// Where a beam was at its last pass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct BeamState {
    /// 0 = none yet.
    last_pass: u32,
    /// Angle at that pass: false for 0, true for half a turn.
    half_turn: bool,
    /// Direction after that pass: true when the angle goes down.
    reversed: bool,
}

impl BeamState {
    fn write_to(self, sum: &mut Checksum) {
        let BeamState {
            last_pass,
            half_turn,
            reversed,
        } = self;
        sum.write_u32(last_pass);
        sum.write_bool(half_turn);
        sum.write_bool(reversed);
    }
}

/// The draws of one pass, from 0 to 99 except the gap.
#[derive(Clone, Copy, Debug)]
struct Rolls {
    beam: u32,
    /// Percentage of the target gap, around 100.
    gap_percent: u32,
    tight: u32,
    path: u32,
}

impl Rolls {
    /// Always four draws, in this order, used or not: beam, variation of the gap, tight crossing,
    /// path. So pass number n (from 0) reads the draws 4n to 4n + 3 of the round.
    fn draw(rng: &mut Rng) -> Self {
        Self {
            beam: rng.below(100),
            gap_percent: 100 - GAP_VARIATION_PERCENT + rng.below(2 * GAP_VARIATION_PERCENT + 1),
            tight: rng.below(100),
            path: rng.below(100),
        }
    }
}

/// What the gap rules need to know of the passes already drawn, played or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spacing {
    /// Step of the last pass drawn of each beam, indexed by `Beam::index`, 0 = none yet.
    drawn: [u32; Beam::COUNT],
    /// Beam of the last pass drawn.
    last: Beam,
    /// Passes of `last` in a row. When it is the low one, also the low passes since the last high.
    in_a_row: u32,
    /// No high pass before this step, because of the tricked low passes since the last high.
    /// 0 = none.
    high_not_before: u32,
    /// Trial A: no low pass before this step, because of a tricked high. 0 = none.
    low_not_before: u32,
    /// Trial D: step of the last feint drawn of each beam, 0 = none.
    feints: [u32; Beam::COUNT],
}

impl Spacing {
    /// After the first pass of the round.
    fn after_first(first: Pass) -> Self {
        let mut drawn = [0; Beam::COUNT];
        drawn[first.beam.index()] = first.step;
        Self {
            drawn,
            last: first.beam,
            in_a_row: 1,
            high_not_before: 0,
            low_not_before: 0,
            feints: [0; Beam::COUNT],
        }
    }

    /// Step of the last pass drawn: every threshold is read there, except `HIGH_FROM_STEP`.
    fn last_step(&self) -> u32 {
        self.drawn[self.last.index()]
    }

    /// First step allowed for a pass of `beam`, before what a tricked high adds. All the rules
    /// are minimums, so a later step is always allowed too.
    fn earliest(&self, beam: Beam, sudden_death: bool) -> u32 {
        let pick = |normal, sudden| if sudden_death { sudden } else { normal };
        let gap = match (self.last, beam) {
            (Beam::Low, Beam::High) => pick(LOW_HIGH_GAP, SUDDEN_LOW_HIGH_GAP),
            (Beam::High, Beam::Low) => pick(HIGH_LOW_GAP, SUDDEN_HIGH_LOW_GAP),
            (Beam::Low, Beam::Low) => pick(LOW_LOW_GAP, SUDDEN_LOW_LOW_GAP),
            (Beam::High, Beam::High) => pick(HIGH_HIGH_GAP, SUDDEN_HIGH_HIGH_GAP),
        };
        let mut step = self.last_step() + gap;
        let previous = self.drawn[beam.index()];
        if previous != 0 {
            step = step.max(previous + NOTICE_STEPS);
            if beam == Beam::High && self.last == Beam::Low {
                let extra = pick(HIGHS_AROUND_LOWS_EXTRA, SUDDEN_HIGHS_AROUND_LOWS_EXTRA);
                step = step.max(previous + STEPS_PER_LOW * self.in_a_row + extra);
            }
        }
        step = step.max(match beam {
            Beam::High => self.high_not_before,
            Beam::Low => self.low_not_before,
        });
        step
    }

    /// Step of the next pass if it is one of `beam`, before what a tricked high adds.
    fn step_for(&self, beam: Beam, versus: bool, rolls: Rolls) -> u32 {
        let from = self.last_step();
        let earliest = self.earliest(beam, versus && from >= SUDDEN_DEATH_STEP);
        let crossing = beam != self.last;
        if crossing && from >= TIGHT_FROM_STEP && rolls.tight < TIGHT_PERCENT {
            return earliest;
        }
        let gap = target_gap(versus, from) * rolls.gap_percent / 100;
        let gap = if crossing {
            gap.max(LOOSE_CROSS_GAP)
        } else {
            gap
        };
        earliest.max(from + gap)
    }

    /// Draws the next pass and remembers it.
    fn draw_pass(&mut self, versus: bool, rolls: Rolls) -> Pass {
        let from = self.last_step();
        let beam = if self.drawn[Beam::High.index()] == 0 {
            // The only threshold read at the step of the pass itself.
            if self.step_for(Beam::Low, versus, rolls) >= HIGH_FROM_STEP {
                Beam::High
            } else {
                Beam::Low
            }
        } else if self.in_a_row >= u32::from(MAX_SAME_IN_A_ROW) {
            self.last.other()
        } else if rolls.beam < HIGH_PERCENT {
            Beam::High
        } else {
            Beam::Low
        };
        let mut step = self.step_for(beam, versus, rolls);

        let previous = self.drawn[beam.index()];
        let path = if previous == 0 {
            Path::Entry
        } else if step - previous < TRICK_MIN_STEPS {
            Path::Steady
        } else if from >= RETURN_FROM_STEP && rolls.path < RETURN_PERCENT {
            Path::Return
        } else if from >= FEINT_FROM_STEP
            && (RETURN_PERCENT..RETURN_PERCENT + FEINT_PERCENT).contains(&rolls.path)
            && !(ONE_FEINT && self.feints[beam.other().index()] > previous)
        {
            Path::Feint
        } else {
            Path::Steady
        };
        // A tricked high too close to the low before it is put off and keeps its trick.
        if path.is_trick() && (self.last, beam) == (Beam::Low, Beam::High) {
            step = step.max(from + STEPS_PER_LOW);
        }

        let pass = Pass { step, beam, path };
        self.remember(pass);
        pass
    }

    fn remember(&mut self, pass: Pass) {
        let Pass { step, beam, path } = pass;
        if path == Path::Feint {
            self.feints[beam.index()] = step;
        }
        let mirrored = if MIRROR_FEINTS_ONLY {
            path == Path::Feint
        } else {
            path.is_trick()
        };
        if beam == Beam::High && mirrored {
            self.low_not_before = step + TRICKED_HIGH_LOW_GAP;
        }
        match beam {
            Beam::High => self.high_not_before = 0,
            Beam::Low => {
                // One more low to jump before the next high, for each tricked low still waiting.
                if self.high_not_before != 0 {
                    self.high_not_before += STEPS_PER_LOW;
                }
                if path.is_trick() {
                    self.high_not_before = self.high_not_before.max(step + STEPS_PER_LOW);
                }
            }
        }
        self.in_a_row = if beam == self.last {
            self.in_a_row + 1
        } else {
            1
        };
        self.last = beam;
        self.drawn[beam.index()] = step;
    }

    fn write_to(self, sum: &mut Checksum) {
        let Spacing {
            drawn,
            last,
            in_a_row,
            high_not_before,
            low_not_before: _,
            feints: _,
        } = self;
        for step in drawn {
            sum.write_u32(step);
        }
        sum.write_u8(last as u8);
        sum.write_u32(in_a_row);
        sum.write_u32(high_not_before);
    }
}

/// Gap wanted after a pass at step `from`, before its variation.
fn target_gap(versus: bool, from: u32) -> u32 {
    if versus && from >= SUDDEN_DEATH_STEP {
        let into = (from - SUDDEN_DEATH_STEP).min(SUDDEN_DEATH_RAMP_STEPS);
        PLATEAU_GAP - (PLATEAU_GAP - SUDDEN_DEATH_GAP) * into / SUDDEN_DEATH_RAMP_STEPS
    } else {
        START_GAP - (START_GAP - PLATEAU_GAP) * from.min(PLATEAU_STEP) / PLATEAU_STEP
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Schedule {
    /// Sudden death only exists in versus.
    versus: bool,
    /// Indexed by `Beam::index`.
    beams: [BeamState; Beam::COUNT],
    /// Next passes, in increasing steps. Always full: with at most `MAX_SAME_IN_A_ROW` passes of
    /// one beam in a row, it holds the next pass of every beam in play.
    queue: [Pass; QUEUE_LEN],
    spacing: Spacing,
}

impl Schedule {
    pub(crate) fn new(versus: bool, rng: &mut Rng) -> Self {
        let first = Pass {
            step: FIRST_PASS_STEP,
            beam: Beam::Low,
            path: Path::Entry,
        };
        // Nothing to choose, but four draws like any other pass.
        Rolls::draw(rng);
        let mut spacing = Spacing::after_first(first);
        let mut queue = [first; QUEUE_LEN];
        for pass in &mut queue[1..] {
            *pass = spacing.draw_pass(versus, Rolls::draw(rng));
        }
        Self {
            versus,
            beams: [BeamState::default(); Beam::COUNT],
            queue,
            spacing,
        }
    }

    /// The beam in the plane at `step` (never both), then refills the queue. To call once per
    /// step, in order, from step 1: panics if a pass was skipped.
    pub(crate) fn advance(&mut self, step: u32, rng: &mut Rng) -> Option<Beam> {
        let Pass {
            step: due,
            beam,
            path,
        } = self.queue[0];
        assert!(step <= due, "the pass of step {due} was skipped");
        if step != due {
            return None;
        }
        let state = &mut self.beams[beam.index()];
        state.last_pass = step;
        if path == Path::Return {
            state.reversed = !state.reversed;
        } else {
            state.half_turn = !state.half_turn;
        }
        self.queue.rotate_left(1);
        self.queue[QUEUE_LEN - 1] = self.spacing.draw_pass(self.versus, Rolls::draw(rng));
        Some(beam)
    }

    /// Angle in `ANGLE_TURN` units, in `[0, ANGLE_TURN[`, `None` when the beam is not in play:
    /// before the start of its entry. Depends on the state only, to call after `advance(step)`.
    pub(crate) fn angle(&self, beam: Beam, step: u32) -> Option<i32> {
        let BeamState {
            last_pass,
            half_turn,
            reversed,
        } = self.beams[beam.index()];
        let next = self.upcoming(beam)?;
        let start = match next.path {
            Path::Entry => next.step - ENTRY_STEPS,
            Path::Steady | Path::Feint | Path::Return => last_pass,
        };
        let way = next.path.way(step.checked_sub(start)?, next.step - start);
        let from = if half_turn { HALF_TURN } else { 0 };
        let angle = if reversed { from - way } else { from + way };
        Some(angle.rem_euclid(ANGLE_TURN))
    }

    /// Step of the last pass of `beam`, 0 = none yet.
    pub(crate) fn last_pass(&self, beam: Beam) -> u32 {
        self.beams[beam.index()].last_pass
    }

    /// Step of the next pass of `beam`, 0 = not known.
    pub(crate) fn next_pass(&self, beam: Beam) -> u32 {
        self.upcoming(beam).map_or(0, |pass| pass.step)
    }

    fn upcoming(&self, beam: Beam) -> Option<Pass> {
        self.queue.iter().copied().find(|pass| pass.beam == beam)
    }

    pub(crate) fn write_to(&self, sum: &mut Checksum) {
        let Schedule {
            versus,
            beams,
            queue,
            spacing,
        } = self;
        sum.write_bool(*versus);
        for beam in beams {
            beam.write_to(sum);
        }
        for pass in queue {
            pass.write_to(sum);
        }
        spacing.write_to(sum);
    }
}

#[cfg(test)]
mod tests;
