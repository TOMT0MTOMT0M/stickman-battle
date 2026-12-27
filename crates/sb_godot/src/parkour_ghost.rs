//! Fantôme du record local de Flow (spec 007, critère 31 ; tâche 18 ; ADR 0017). Sans Godot, donc
//! testable avec `cargo test`. Aucune règle ici : le fantôme rejoue le replay du record à côté de
//! l'essai, sans rien lui rendre.
//!
//! L'hôte de Flow tient un seul [`RecordGhost`] et l'appelle :
//! - [`RecordGhost::new`] à l'ouverture du parcours ;
//! - [`RecordGhost::prepare`] à chaque arrivée : un record battu est décodé là, pas à la relance ;
//! - [`RecordGhost::after_tick`] après chaque `ParkourSolo::tick`.
//!
//! Le fantôme est au même pas que l'essai : au départ pendant le compte à rebours et tant que le
//! joueur n'a pas bougé, puis un pas par pas joué. Quand l'essai s'arrête (arrivée, mort,
//! Recommencer), il continue seul jusqu'à l'essai suivant (P) et reste à l'arrivée.
//!
//! Replay refusé, écart ou panique : pas de fantôme jusqu'au prochain record, et la course
//! continue. La raison est dans [`RecordGhost::problem`].

// Wired to the screen of Flow by the second half of task 18.
#![cfg_attr(not(test), allow(dead_code))]

use std::panic::{AssertUnwindSafe, catch_unwind};

use sb_replay::{Game, GameSetup, Ghost, Limits};
use sb_sim::{CourseId, MiniGame, PlayerView, SoloTick};

use crate::anim_kit::{self, Animator, Kit};
use crate::game_loop::panic_message;
use crate::parkour_record::LocalRecord;
use crate::sabre_display;
use crate::skeleton::{self, Skeleton};
use crate::view;

/// Opacity of the whole ghost, drawn as one shape (style guide, mock-up 06).
pub const GHOST_OPACITY: f64 = 0.35;

/// A ghost ready to run, or why there is none; `Ok(None)` without a record.
type Prepared = Result<Option<Ghost<Game>>, String>;

/// The ghost of the record of one course, next to the attempts of a session.
#[derive(Debug)]
pub struct RecordGhost {
    course: CourseId,
    /// Replay of the last record prepared, refused or not: it is read only once.
    source: Option<Vec<u8>>,
    /// For the next attempt; the current one keeps the ghost it started with.
    next: Option<Prepared>,
    ghost: Option<Ghost<Game>>,
    /// The last call played a step of the ghost.
    moving: bool,
    problem: Option<String>,
}

impl RecordGhost {
    /// At the start of `course`, with its record if there is one.
    pub fn new(course: CourseId, record: Option<&LocalRecord>) -> Self {
        let mut ghost = RecordGhost {
            course,
            source: None,
            next: None,
            ghost: None,
            moving: false,
            problem: None,
        };
        ghost.start_attempt(record);
        ghost
    }

    /// Reads the replay of `record` for the next attempt, unless it is already read. To call at
    /// the finish, where the record changes.
    pub fn prepare(&mut self, record: Option<&LocalRecord>) {
        let replay = record.map(|record| record.replay.as_slice());
        if replay != self.source.as_deref() {
            self.source = replay.map(<[u8]>::to_vec);
            self.next = Some(replay.map_or(Ok(None), |bytes| read(bytes, self.course).map(Some)));
        }
    }

    /// To call after each `ParkourSolo::tick`, with what it returned, the step of its game and
    /// the current record.
    pub fn after_tick(&mut self, tick: SoloTick, run_step: u32, record: Option<&LocalRecord>) {
        self.moving = false;
        if tick.new_attempt {
            self.start_attempt(record);
            return;
        }
        if run_step == 0 {
            return;
        }
        let Some(ghost) = &mut self.ghost else {
            return;
        };
        let before = ghost.step();
        let target = if tick.played.is_some() {
            run_step
        } else {
            before.saturating_add(1)
        };
        let played = guarded(|| play_to(ghost, target));
        self.moving = ghost.step() != before;
        if let Err(why) = played {
            self.give_up(why);
        }
    }

    /// The ghost as drawn; `None`: nothing to draw. When its last call played no step, `prev_pos`
    /// is `pos`, so that it does not shake at the finish (as `ParkourSolo::player_view`).
    pub fn view(&self) -> Option<PlayerView> {
        let mut view = self.ghost.as_ref()?.game()?.as_parkour()?.player_view();
        if !self.moving {
            view.prev_pos = view.pos;
        }
        Some(view)
    }

    /// Steps played by the ghost, for its poses.
    pub fn step(&self) -> u32 {
        self.ghost.as_ref().map_or(0, Ghost::step)
    }

    /// Why the record has no ghost, in French, for the console.
    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    /// Back to the start: the ghost prepared since the last attempt, or the same one.
    fn start_attempt(&mut self, record: Option<&LocalRecord>) {
        // The record may also come from another window of the game, without a finish here.
        self.prepare(record);
        self.moving = false;
        match self.next.take() {
            Some(prepared) => {
                self.problem = None;
                match prepared {
                    Ok(ghost) => self.ghost = ghost,
                    Err(why) => self.give_up(why),
                }
            }
            None => {
                if let Some(ghost) = &mut self.ghost
                    && let Err(why) = guarded(|| {
                        ghost.rewind();
                        Ok(())
                    })
                {
                    self.give_up(why);
                }
            }
        }
    }

    fn give_up(&mut self, why: String) {
        self.ghost = None;
        self.moving = false;
        self.problem = Some(why);
    }
}

/// The ghost of a replay file. The record is written by this game and was verified when it was
/// read, hence no limit of size.
fn read(bytes: &[u8], course: CourseId) -> Result<Ghost<Game>, String> {
    let ghost = guarded(|| {
        Ghost::from_bytes(bytes, Limits::UNLIMITED).map_err(|refusal| refusal.message_fr())
    })?;
    if ghost.replay().header().game == (GameSetup::Parkour { course }) {
        Ok(ghost)
    } else {
        Err("le replay n'est pas celui de ce parcours".to_owned())
    }
}

/// Plays `ghost` to `step`; an error once it is stopped for good.
fn play_to<G: MiniGame>(ghost: &mut Ghost<G>, step: u32) -> Result<(), String> {
    match ghost.advance_to(step).refusal() {
        Some(refusal) => Err(refusal.message_fr()),
        None => Ok(()),
    }
}

/// `Ghost` already guards its steps; this one covers the rest (a rewind, a clone): the ghost
/// never stops the game.
fn guarded<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|payload| {
        Err(format!(
            "le fantôme s'est arrêté sur une erreur ({})",
            panic_message(payload.as_ref())
        ))
    })
}

/// The poses of the ghost over the frames, as those of the player in Flow.
#[derive(Default)]
pub struct GhostPose {
    animator: Animator,
    clock: f64,
}

impl GhostPose {
    /// At each new attempt: no transition from the finish to the start.
    pub fn reset(&mut self) {
        self.animator = Animator::default();
    }

    /// One frame of `delta` seconds, except in pause.
    pub fn advance(&mut self, view: &PlayerView, step: u32, delta: f64) {
        self.clock += anim_kit::clock_advance(delta);
        self.animator.set_wide(true);
        self.animator.advance(
            self.clock,
            Kit::default(),
            &skeleton::anim_of(view, step),
            step,
            view::interpolated_pos(view, 1.0),
        );
    }

    /// The body to draw, feet at the origin.
    pub fn skeleton(&self, view: &PlayerView, step: u32) -> Skeleton {
        anim_kit::compose_in(
            Kit::default(),
            self.animator.shown().copied(),
            None,
            &skeleton::anim_of(view, step),
            None,
            sabre_display::airborne(view.pose),
            step,
            true,
        )
        .0
    }
}

#[cfg(test)]
mod tests;
