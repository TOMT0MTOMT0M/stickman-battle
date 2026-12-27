//! Hop, de 1 à 8 joueurs (spec 017, ADR 0026) : un laser bas à sauter, un laser haut à passer
//! baissé, le dernier debout gagne ; seul, le score est le temps tenu.
//!
//! Un pas : les vivants bougent (kit de Hop, bords de la piste, accroupi), puis, si un laser est
//! dans le plan, tous les vivants sont testés au même pas, puis viennent les places et la fin
//! (`play`). Le tirage des passages et les angles sont dans `schedule.rs` : ils ne lisent jamais
//! les joueurs.

use alloc::vec::Vec;

use crate::arena::Arena;
use crate::checksum::Checksum;
use crate::collision::{Obstacles, detect_surfaces};
use crate::geom::{Rect, Vec2};
use crate::input::{Button, Horizontal, StepInput, Vertical};
use crate::movement::{KitTuning, SHEET_TUNING};
use crate::player::{BODY_WIDTH, PlayerState, PlayerView, Pose};
use crate::rng::Rng;
use crate::sandbox::move_player;
use crate::trig::ANGLE_TURN;
use crate::{MAX_PLAYERS, MiniGame, UNITS_PER_PIXEL};

mod schedule;
mod tuning;

pub use schedule::Beam;
use schedule::Schedule;

/// (P) Seed of every solo: the same passes for everyone, so that two times compare. The header of
/// the replay of a record has to carry this one.
pub const SOLO_SEED: u64 = 0;

/// Kit values of Hop: no bunnyhop, no ceiling hang. The dash, the double jump and the buttons
/// without a use are cut in `Hopper::advance`, not here.
const HOP_TUNING: KitTuning = KitTuning {
    bunnyhop: false,
    ceiling_hang: false,
    ..SHEET_TUNING
};

static HOP_SOLIDS: [Rect; 1] = [Rect {
    min: Vec2 {
        x: tuning::FLOOR_LEFT,
        y: tuning::FLOOR_TOP,
    },
    max: Vec2 {
        x: tuning::FLOOR_RIGHT,
        y: tuning::FLOOR_TOP + tuning::FLOOR_THICKNESS,
    },
}];

/// How far the ground of the simulation goes on past each end of the track, never drawn. The
/// kit forecasts the landing of a jump kept in memory over 6 steps and does not know the ends of
/// the track: 86.4 px at most, at 864 px/s, its fastest speed without a dash. Without this margin,
/// the forecast falls off the floor and the press is lost.
const GROUND_MARGIN: i32 = 100 * UNITS_PER_PIXEL;

/// The ground that the kit reads: the floor drawn, longer by `GROUND_MARGIN` at each end. No
/// body goes there (`keep_on_track`).
static GROUND: [Rect; 1] = [Rect {
    min: Vec2 {
        x: tuning::FLOOR_LEFT - GROUND_MARGIN,
        y: tuning::FLOOR_TOP,
    },
    max: Vec2 {
        x: tuning::FLOOR_RIGHT + GROUND_MARGIN,
        y: tuning::FLOOR_TOP + tuning::FLOOR_THICKNESS,
    },
}];

const HOP_FRAME: Rect = Rect {
    min: Vec2 { x: 0, y: 0 },
    max: Vec2 {
        x: tuning::FRAME_WIDTH,
        y: tuning::FRAME_HEIGHT,
    },
};

/// Outside `ArenaId`, like the courses of the Parkour. The game places its players itself, and
/// nobody falls (`keep_on_track`): `spawn` is the foot of the post, `bounds` the frame.
static HOP_ARENA: Arena = Arena {
    frame: HOP_FRAME,
    solids: &HOP_SOLIDS,
    spawn: Vec2 {
        x: tuning::POST_X,
        y: tuning::FLOOR_TOP,
    },
    bounds: HOP_FRAME,
};

/// What Godot may read about a beam in play. Angles in 1/4 096 of a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeamView {
    /// In `[0, one turn[`. Its sine is positive behind the players.
    pub angle: i32,
    /// May be out of `[0, one turn[`: from it to `angle` is the way really covered in the step.
    /// Equal to `angle` at the first step of a beam in play, and once the round is over.
    pub prev_angle: i32,
    /// Step of the last pass, 0 = none yet.
    pub last_pass: u32,
    /// Step of the next pass, 0 = not known.
    pub next_pass: u32,
}

/// What Godot may read about a player, besides its body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HopperView {
    /// 0 = still in play.
    pub eliminated_at: u32,
    /// 0 = not given yet. 1 is first, ties share a place.
    pub place: u8,
}

/// What Godot may read about the round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HopRoundView {
    /// Step E: one survivor or none; solo, the elimination. 0 = not yet, and for good when the
    /// safety end leaves several survivors.
    pub decided_at: u32,
    /// 0 until the round is over.
    pub over_at: u32,
    /// Versus only. A round over before it stays without it.
    pub sudden_death: bool,
    pub survivors: u8,
}

/// Angles of a beam in play, kept because a pass changes the path that gave the previous one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BeamAngles {
    prev: i32,
    now: i32,
}

impl BeamAngles {
    /// The angles of a step that ends at `now`, in `[0, ANGLE_TURN[`, after `before`. `prev` is
    /// the previous angle, moved by whole turns so that `now - prev` is the way really covered:
    /// the short one, since a beam covers less than a quarter of a turn per step. No previous
    /// step in play: nothing covered.
    fn after(before: Option<BeamAngles>, now: i32) -> Self {
        const HALF: i32 = ANGLE_TURN / 2;
        let covered = before.map_or(0, |before| {
            (now - before.now + HALF).rem_euclid(ANGLE_TURN) - HALF
        });
        Self {
            prev: now - covered,
            now,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Hopper {
    body: PlayerState,
    /// 0 = still in play.
    eliminated_at: u32,
    /// 0 = not given yet.
    place: u8,
}

impl Hopper {
    /// One step of a player in play: the kit, the ends of the track, then the crouch of Hop
    /// (spec 017, « Les commandes »): Down held on the ground = low box, from this very step.
    fn advance(&mut self, input: &StepInput, step: u32, obstacles: &Obstacles) {
        let body = &mut self.body;
        let down = input.direction.vertical == Vertical::Down;
        // Jump and direction only: no dash, no action, no parry.
        let mut input = StepInput {
            action: Button::default(),
            defense: Button::default(),
            parry: Button::default(),
            ..*input
        };
        // Low on the ground, the player brakes on the spot; the slide ignores the direction.
        if down && body.on_ground {
            input.direction.horizontal = Horizontal::None;
        }
        let (pose_before, pose_since_before) = (body.pose, body.pose_since);
        move_player(body, &input, step, obstacles, HOP_TUNING);
        // No double jump: the kit gives it back on the ground, so it is taken away after each
        // step, and never there at the next one.
        body.double_jump_ready = false;
        keep_on_track(body);
        if body.on_ground {
            if down && !body.sliding {
                body.low_box = true;
                body.pose = Pose::Slide;
                body.pose_since = if pose_before == Pose::Slide {
                    pose_since_before
                } else {
                    step
                };
            }
        } else if body.pose == Pose::Slide {
            // The kit keeps the pose of a slide jump, Down held, but the box stands: the high
            // beam would seem to kill a crouched player.
            body.pose = if body.vel.y < 0 {
                Pose::Jump
            } else {
                Pose::Fall
            };
        }
    }

    fn write_to(&self, sum: &mut Checksum) {
        let Hopper {
            body,
            eliminated_at,
            place,
        } = self;
        body.write_to(sum);
        sum.write_u32(*eliminated_at);
        sum.write_u8(*place);
    }
}

/// The body box stays above the floor drawn, from end to end: stopped there as by a wall, without
/// a wall to jump from. The ground goes on past the ends (`GROUND`), so it is never lost.
fn keep_on_track(body: &mut PlayerState) {
    let x = body.pos.x.clamp(
        tuning::FLOOR_LEFT + BODY_WIDTH / 2,
        tuning::FLOOR_RIGHT - BODY_WIDTH / 2,
    );
    if x != body.pos.x {
        body.place_x(x);
        body.vel.x = 0;
    }
}

/// `beam`, in the plane at this step, touches `body`: its box shares some height with a killing
/// band. Touching by the edge does not count, and neither does x: the beam covers the track.
fn touches(body: &PlayerState, beam: Beam) -> bool {
    let feet = tuning::FLOOR_TOP - body.pos.y;
    let head = feet + body.body_size().y;
    Hop::beam_bands(beam)
        .iter()
        .any(|&(bottom, top)| feet < top && bottom < head)
}

/// One round. One player alone plays solo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hop {
    step: u32,
    rng: Rng,
    hoppers: Vec<Hopper>,
    schedule: Schedule,
    /// Indexed by `Beam::index`, `None` when the beam is not in play.
    beams: [Option<BeamAngles>; Beam::COUNT],
    /// Passes already gone.
    passes: u32,
    /// Step E, 0 = not yet.
    decided_at: u32,
    /// 0 until the round is over.
    over_at: u32,
}

impl Hop {
    pub const MIN_PLAYERS: usize = 1;
    pub const MAX_PLAYERS: usize = MAX_PLAYERS;

    /// Panics unless `players` is 1 to 8. 1 player = solo.
    ///
    /// Starts: the floor is cut into N + 1 equal parts, the players stand at the N borders
    /// between them, from the left, in the order of the slots.
    pub fn new(players: usize, seed: u64) -> Self {
        assert!(
            (Self::MIN_PLAYERS..=Self::MAX_PLAYERS).contains(&players),
            "Hop takes {} to {} players, got {players}",
            Self::MIN_PLAYERS,
            Self::MAX_PLAYERS
        );
        let obstacles = Obstacles { solids: &GROUND };
        let parts = i32::try_from(players + 1).expect("at most 9 parts");
        let hoppers = (1..parts)
            .map(|border| {
                let spawn = Vec2 {
                    x: tuning::FLOOR_LEFT
                        + border * (tuning::FLOOR_RIGHT - tuning::FLOOR_LEFT) / parts,
                    y: tuning::FLOOR_TOP,
                };
                let mut body = PlayerState::spawned(spawn, 0);
                body.double_jump_ready = false;
                detect_surfaces(&mut body, &obstacles);
                Hopper {
                    body,
                    eliminated_at: 0,
                    place: 0,
                }
            })
            .collect();
        let mut rng = Rng::from_seed(seed);
        let schedule = Schedule::new(players > 1, &mut rng);
        Self {
            step: 0,
            rng,
            hoppers,
            schedule,
            beams: [None; Beam::COUNT],
            passes: 0,
            decided_at: 0,
            over_at: 0,
        }
    }

    pub fn arena(&self) -> &'static Arena {
        &HOP_ARENA
    }

    pub fn player_count(&self) -> usize {
        self.hoppers.len()
    }

    /// Panics if `slot` is not below the player count.
    pub fn player_view(&self, slot: usize) -> PlayerView {
        self.hoppers[slot].body.view()
    }

    /// Panics if `slot` is not below the player count.
    pub fn hopper_view(&self, slot: usize) -> HopperView {
        let Hopper {
            body: _,
            eliminated_at,
            place,
        } = self.hoppers[slot];
        HopperView {
            eliminated_at,
            place,
        }
    }

    pub fn round_view(&self) -> HopRoundView {
        // Once the round is over, the clock stops with it.
        let clock = if self.over_at == 0 {
            self.step
        } else {
            self.over_at
        };
        HopRoundView {
            decided_at: self.decided_at,
            over_at: self.over_at,
            sudden_death: self.versus() && clock >= tuning::SUDDEN_DEATH_STEP,
            survivors: self.survivors(),
        }
    }

    fn versus(&self) -> bool {
        self.hoppers.len() > 1
    }

    fn survivors(&self) -> u8 {
        let left = self.hoppers.iter().filter(|h| h.eliminated_at == 0).count();
        u8::try_from(left).expect("8 players at most")
    }

    /// `None` when the beam is not in play.
    pub fn beam_view(&self, beam: Beam) -> Option<BeamView> {
        self.beams[beam.index()].map(|angles| BeamView {
            angle: angles.now,
            prev_angle: angles.prev,
            last_pass: self.schedule.last_pass(beam),
            next_pass: self.schedule.next_pass(beam),
        })
    }

    /// Killing bands, (bottom, top) above the ground, in sub-pixels.
    pub fn beam_bands(beam: Beam) -> &'static [(i32, i32)] {
        match beam {
            Beam::Low => &tuning::LOW_BANDS,
            Beam::High => &tuning::HIGH_BANDS,
        }
    }

    /// ADR 0002 order: step, draw, players by increasing slot (their number first), then the
    /// rest of the game.
    fn write_to(&self, sum: &mut Checksum) {
        let Hop {
            step,
            rng,
            hoppers,
            schedule,
            beams,
            passes,
            decided_at,
            over_at,
        } = self;
        sum.write_u32(*step);
        rng.write_to(sum);
        sum.write_u32(u32::try_from(hoppers.len()).expect("at most 8 players"));
        for hopper in hoppers {
            hopper.write_to(sum);
        }
        schedule.write_to(sum);
        for angles in beams {
            sum.write_bool(angles.is_some());
            if let Some(BeamAngles { prev, now }) = angles {
                sum.write_i32(*prev);
                sum.write_i32(*now);
            }
        }
        sum.write_u32(*passes);
        sum.write_u32(*decided_at);
        sum.write_u32(*over_at);
    }
}

impl Hop {
    /// Draws and turns the beams for the step to come; returns the one in the plane. Once the
    /// round is over, they stay where they are.
    fn turn_beams(&mut self) -> Option<Beam> {
        if self.over_at != 0 {
            for angles in self.beams.iter_mut().flatten() {
                angles.prev = angles.now;
            }
            return None;
        }
        let step = self.step + 1;
        let in_plane = self.schedule.advance(step, &mut self.rng);
        for beam in [Beam::Low, Beam::High] {
            let angles = &mut self.beams[beam.index()];
            *angles = self
                .schedule
                .angle(beam, step)
                .map(|now| BeamAngles::after(*angles, now));
        }
        in_plane
    }

    /// The rules of one step, `in_plane` being the beam in the plane at this step. `advance`
    /// has checked the number of inputs.
    fn play(&mut self, inputs: &[StepInput], in_plane: Option<Beam>) {
        self.step += 1;
        let step = self.step;
        let over = self.over_at != 0;
        let obstacles = Obstacles { solids: &GROUND };
        for (hopper, input) in self.hoppers.iter_mut().zip(inputs) {
            if over || hopper.eliminated_at != 0 {
                // Frozen, inputs ignored.
                hopper.body.prev_pos = hopper.body.pos;
            } else {
                hopper.advance(input, step, &obstacles);
            }
        }
        if over {
            // Only the step goes on.
            return;
        }
        if let Some(beam) = in_plane {
            self.pass(beam);
        }
        self.end_round();
    }

    /// `beam` is in the plane: everyone it touches is eliminated at once and takes the same
    /// place, right after the survivors.
    fn pass(&mut self, beam: Beam) {
        self.passes += 1;
        for hopper in &mut self.hoppers {
            if hopper.eliminated_at == 0 && touches(&hopper.body, beam) {
                hopper.eliminated_at = self.step;
            }
        }
        let place = self.survivors() + 1;
        for hopper in &mut self.hoppers {
            if hopper.eliminated_at == self.step {
                hopper.place = place;
            }
        }
    }

    /// Decides the round, then ends it. Versus: decided with one survivor or none, over
    /// `CLOSING_STEPS` later so that a wrong prediction is corrected before the end, and at
    /// `SAFETY_END_STEP` at the latest. Solo: over at the elimination.
    fn end_round(&mut self) {
        let versus = self.versus();
        if self.decided_at == 0 && self.survivors() <= u8::from(versus) {
            self.decided_at = self.step;
        }
        let decided = self.decided_at != 0;
        let over = if versus {
            (decided && self.step >= self.decided_at + tuning::CLOSING_STEPS)
                || self.step >= tuning::SAFETY_END_STEP
        } else {
            decided
        };
        if over {
            self.over_at = self.step;
            for hopper in &mut self.hoppers {
                if hopper.eliminated_at == 0 {
                    hopper.place = 1;
                }
            }
        }
    }
}

impl MiniGame for Hop {
    fn advance(&mut self, inputs: &[StepInput]) {
        assert_eq!(
            inputs.len(),
            self.hoppers.len(),
            "one input per player is required"
        );
        // The draw never reads the players, nor they the angles: turning the beams before the
        // moves or after them gives the same state.
        let in_plane = self.turn_beams();
        self.play(inputs, in_plane);
    }

    fn step(&self) -> u32 {
        self.step
    }

    fn checksum(&self) -> u64 {
        let mut sum = Checksum::new();
        self.write_to(&mut sum);
        sum.finish()
    }

    /// Empty until the round is over, closing included, then the place of each slot.
    fn ranking(&self) -> Vec<u8> {
        if self.over_at == 0 {
            return Vec::new();
        }
        self.hoppers.iter().map(|h| h.place).collect()
    }

    /// False from the end of the step of the elimination, and for everyone from the end of the
    /// round. Panics if `slot` is not below the player count, even after the end.
    fn is_active(&self, slot: usize) -> bool {
        // The slot first: `over_at` alone would hide a wrong one.
        self.hoppers[slot].eliminated_at == 0 && self.over_at == 0
    }
}

#[cfg(test)]
mod tests;
