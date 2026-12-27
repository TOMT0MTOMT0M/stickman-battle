//! Hop, de 1 à 8 joueurs (spec 017, ADR 0026) : un laser bas à sauter, un laser haut à passer
//! baissé, le dernier debout gagne ; seul, le score est le temps tenu.
//!
//! Socle (tâche 0) : l'état, les vues, l'arène, et des joueurs qui bougent avec le kit de Hop.
//! Personne n'est éliminé et la manche ne finit pas : les règles (bords de la piste, accroupi,
//! lasers, places, fin) sont la tâche 2.

use alloc::vec::Vec;

use crate::arena::Arena;
use crate::checksum::Checksum;
use crate::collision::{Obstacles, detect_surfaces};
use crate::geom::{Rect, Vec2};
use crate::input::{Button, StepInput};
use crate::movement::{KitTuning, SHEET_TUNING};
use crate::player::{PlayerState, PlayerView};
use crate::rng::Rng;
use crate::sandbox::move_player;
use crate::{MAX_PLAYERS, MiniGame};

// Unused until the draw (task 1) and the rules (task 2): task 2 removes both permissions.
#[allow(dead_code)]
mod schedule;
#[allow(dead_code)]
mod tuning;

pub use schedule::Beam;
use schedule::Schedule;

/// Kit values of Hop: no bunnyhop, no ceiling hang. The dash, the double jump and the buttons
/// without a use are cut in `advance`, not here.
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

const HOP_FRAME: Rect = Rect {
    min: Vec2 { x: 0, y: 0 },
    max: Vec2 {
        x: tuning::FRAME_WIDTH,
        y: tuning::FRAME_HEIGHT,
    },
};

/// Outside `ArenaId`, like the courses of the Parkour. The game places its players itself, and
/// nobody falls: `spawn` is the foot of the post, `bounds` the frame.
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
    /// Step E: one survivor or none. 0 = not yet.
    pub decided_at: u32,
    /// 0 until the round is over.
    pub over_at: u32,
    pub sudden_death: bool,
    pub survivors: u8,
}

/// Angles of a beam in play, kept because a pass changes the path that gave the previous one.
#[allow(dead_code)] // Built by task 2, which removes this permission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BeamAngles {
    prev: i32,
    now: i32,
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
        let obstacles = Obstacles {
            solids: HOP_ARENA.solids,
        };
        let parts = i32::try_from(players + 1).expect("at most 9 parts");
        let hoppers = (1..parts)
            .map(|border| {
                let spawn = Vec2 {
                    x: tuning::FLOOR_LEFT
                        + border * (tuning::FLOOR_RIGHT - tuning::FLOOR_LEFT) / parts,
                    y: tuning::FLOOR_TOP,
                };
                let mut body = PlayerState::spawned(spawn, 0);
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
        let survivors = self.hoppers.iter().filter(|h| h.eliminated_at == 0).count();
        HopRoundView {
            decided_at: self.decided_at,
            over_at: self.over_at,
            // Skeleton: task 2.
            sudden_death: false,
            survivors: u8::try_from(survivors).expect("8 players at most"),
        }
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

impl MiniGame for Hop {
    fn advance(&mut self, inputs: &[StepInput]) {
        assert_eq!(
            inputs.len(),
            self.hoppers.len(),
            "one input per player is required"
        );
        self.step += 1;
        let obstacles = Obstacles {
            solids: HOP_ARENA.solids,
        };
        for (hopper, input) in self.hoppers.iter_mut().zip(inputs) {
            // Jump and direction only: no dash, no action, no parry, no double jump.
            let input = StepInput {
                action: Button::default(),
                defense: Button::default(),
                parry: Button::default(),
                ..*input
            };
            hopper.body.double_jump_ready = false;
            move_player(&mut hopper.body, &input, self.step, &obstacles, HOP_TUNING);
        }
        // Skeleton: task 2 reads the beam in the plane, then the angles.
        let _in_plane = self.schedule.advance(self.step, &mut self.rng);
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
