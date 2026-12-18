//! Duel au sabre (spec 003, ADR 0009), 2 joueurs exactement.
//!
//! Tâche 1b : deux combattants qui bougent avec le kit complet (recharge du dash de 60 pas),
//! les entrées filtrées avant le kit, le temps mort du dash, le début du match, l'état et les vues
//! complets, la somme de contrôle. La garde, l'attaque, le bloc, la touche, la parade, le choc,
//! les manches et le chrono arrivent aux tâches 2 à 4 : leurs champs existent déjà dans l'état et
//! dans la somme, à leurs valeurs neutres (garde haute, état neutre, 3 touches, chrono à 2 700,
//! manche 1, aucun gagnant, classement vide).
//!
//! Ordre d'un pas (ADR 0009 point 5) : `step += 1` ; changement de phase dû à ce pas ; hors de
//! `Fighting`, le kit ne tourne pas et chaque joueur reçoit `prev_pos = pos` ; en combat, pour
//! chaque combattant dans l'ordre des emplacements, entrées filtrées puis kit, puis temps mort du
//! dash, puis retour à la place de départ s'il a quitté les limites.
//!
//! Compter les images (convention de la spec 003) : dash déclenché au pas 100, dash aux pas 100
//! à 108, temps mort aux pas 109 à 114 ; un dash-saut qui met fin au dash au pas 104 donne un
//! temps mort aux pas 105 à 110. `dash_rest_left` vaut 6 à la fin du dernier pas de dash, et
//! baisse de 1 à la fin de chaque pas de temps mort. Début du match : neutre aux pas 1 à 24,
//! combat à partir du pas 25.

use crate::arena::{Arena, ArenaId, SABRE_FLOOR_TOP_PX};
use crate::checksum::Checksum;
use crate::collision::{Obstacles, detect_surfaces};
use crate::geom::Vec2;
use crate::input::{Button, Horizontal, StepInput};
use crate::movement::KitTuning;
use crate::player::{Facing, PlayerState, PlayerView};
use crate::rng::Rng;
use crate::sandbox::move_player;
use crate::{MiniGame, UNITS_PER_PIXEL};
use alloc::vec::Vec;

/// Kit values of the sabre duel: a dash cooldown of 60 images, 1 s (ADR 0009 point 3,
/// criterion 6).
const SABRE_TUNING: KitTuning = KitTuning { dash_cooldown: 60 };

/// Rest after a dash, in images (criterion 8).
const DASH_REST_STEPS: u8 = 6;

/// (H) Images of the neutral phase at the start of the match: steps 1 to 24, fighting from
/// step 25 (convention of spec 003).
const NEUTRAL_STEPS: u32 = 24;

/// Steps of a round on the clock, 45 s (criterion 26).
const ROUND_STEPS: u16 = 2700;

/// Touches of each fighter at the start of a round (criterion 19).
const TOUCHES: u8 = 3;

/// `last_round_winner` before the first round won, or after a drawn round.
const NO_SLOT: u8 = 255;

/// x of the feet of each slot at the start, in px (criterion 5): 440 and 840 px from the inner
/// face of the left wall (x = 16), 400 px apart. The feet stand on the floor (y = 616).
const START_X_PX: [i32; 2] = [456, 856];

/// (H) Facing of each slot at the start: player 0 looks right, player 1 looks left
/// (criterion 5).
const START_FACING: [Facing; 2] = [Facing::Right, Facing::Left];

/// Guard of a fighter, and level of an attack. Numbers never change.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guard {
    High = 0,
    Low = 1,
}

/// What a fighter does, besides moving. The rest after a dash is not one of them: it runs
/// beside (`dash_rest_left`). Numbers never change.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FighterAction {
    Neutral = 0,
    Preparation = 1,
    Active = 2,
    Recovery = 3,
    Parry = 4,
    ParryMissed = 5,
    Disarmed = 6,
}

/// Phase of the match. Outside `Fighting`, the kit does not run and the inputs are ignored.
/// Numbers never change.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchPhase {
    Fighting = 0,
    HitStop = 1,
    Neutral = 2,
    Over = 3,
}

/// Everything Godot may read about a fighter, besides its `PlayerView` (ADR 0009).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FighterView {
    pub guard: Guard,
    pub action: FighterAction,
    /// Step at which the action started (restarts on a feint).
    pub action_since: u32,
    /// Level of the current attack, meaningful from `Preparation` to `Recovery`.
    pub attack_level: Guard,
    /// 3 at the start of a round.
    pub touches_left: u8,
    pub rounds_won: u8,
    /// Step of the last touch received, 0 = never.
    pub hit_at: u32,
    /// Step of the last block made, 0 = never.
    pub blocked_at: u32,
    /// Step of the last successful parry made, 0 = never.
    pub parried_at: u32,
    /// Step of the last clash, 0 = never.
    pub clashed_at: u32,
    /// Steps left of the rest after a dash, 0 = none; runs beside `action`.
    pub dash_rest_left: u8,
    /// 60 in the sabre duel: Godot fills the dash bar with it.
    pub dash_cooldown_max: u8,
}

/// Everything Godot may read about the match (ADR 0009).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchView {
    pub phase: MatchPhase,
    /// Step at which the phase started.
    pub phase_since: u32,
    /// 1 for the first round.
    pub round: u8,
    /// 2 700 at the start of a round.
    pub round_steps_left: u16,
    pub sudden_death: bool,
    /// Slot, 255 = none yet or drawn round.
    pub last_round_winner: u8,
}

/// One fighter: its movement state (the kit's), then what the sabre adds. The checksum writes
/// the fields in declaration order.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Fighter {
    body: PlayerState,
    guard: Guard,
    action: FighterAction,
    action_since: u32,
    attack_level: Guard,
    touches_left: u8,
    rounds_won: u8,
    hit_at: u32,
    blocked_at: u32,
    parried_at: u32,
    clashed_at: u32,
    /// Rest after a dash (criterion 8): 6 at the end of the last step of a dash, lowered by 1 at
    /// the end of each step of rest; the kit gets the empty input while it is not 0.
    dash_rest_left: u8,
}

/// The sabre duel. Its state is a few hundred bytes, no heap (criterion 9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sabre {
    step: u32,
    rng: Rng,
    fighters: [Fighter; 2],
    phase: MatchPhase,
    phase_since: u32,
    round: u8,
    round_steps_left: u16,
    sudden_death: bool,
    last_round_winner: u8,
}

impl Sabre {
    pub const PLAYERS: usize = 2;

    /// Panics unless `players` is 2 (ADR 0006 convention of creation, criterion 4).
    pub fn new(players: usize, seed: u64) -> Self {
        assert!(
            players == Self::PLAYERS,
            "the sabre duel takes {} players, got {players}",
            Self::PLAYERS
        );
        Self {
            step: 0,
            rng: Rng::from_seed(seed),
            fighters: [Fighter::new(0, 0), Fighter::new(1, 0)],
            phase: MatchPhase::Neutral,
            // The neutral phase covers steps 1 to 24 (convention of spec 003).
            phase_since: 1,
            round: 1,
            round_steps_left: ROUND_STEPS,
            sudden_death: false,
            last_round_winner: NO_SLOT,
        }
    }

    /// The arena of the sabre duel (`ArenaId::Sabre`).
    pub fn arena(&self) -> &'static Arena {
        ArenaId::Sabre.data()
    }

    /// Panics unless `slot` is 0 or 1.
    pub fn player_view(&self, slot: usize) -> PlayerView {
        self.fighters[slot].body.view()
    }

    /// Panics unless `slot` is 0 or 1.
    pub fn fighter_view(&self, slot: usize) -> FighterView {
        let Fighter {
            body: _,
            guard,
            action,
            action_since,
            attack_level,
            touches_left,
            rounds_won,
            hit_at,
            blocked_at,
            parried_at,
            clashed_at,
            dash_rest_left,
        } = self.fighters[slot];
        FighterView {
            guard,
            action,
            action_since,
            attack_level,
            touches_left,
            rounds_won,
            hit_at,
            blocked_at,
            parried_at,
            clashed_at,
            dash_rest_left,
            dash_cooldown_max: SABRE_TUNING.dash_cooldown,
        }
    }

    pub fn match_view(&self) -> MatchView {
        MatchView {
            phase: self.phase,
            phase_since: self.phase_since,
            round: self.round,
            round_steps_left: self.round_steps_left,
            sudden_death: self.sudden_death,
            last_round_winner: self.last_round_winner,
        }
    }

    /// ADR 0002 order: step, draw, players by increasing slot (each one its body, then the
    /// fields of the sabre), then the rest of the game.
    pub(crate) fn write_to(&self, sum: &mut Checksum) {
        let Sabre {
            step,
            rng,
            fighters,
            phase,
            phase_since,
            round,
            round_steps_left,
            sudden_death,
            last_round_winner,
        } = self;
        sum.write_u32(*step);
        rng.write_to(sum);
        for fighter in fighters {
            fighter.write_to(sum);
        }
        phase.write_to(sum);
        sum.write_u32(*phase_since);
        sum.write_u8(*round);
        sum.write_u16(*round_steps_left);
        sum.write_bool(*sudden_death);
        sum.write_u8(*last_round_winner);
    }
}

impl MiniGame for Sabre {
    fn advance(&mut self, inputs: &[StepInput]) {
        assert_eq!(
            inputs.len(),
            Self::PLAYERS,
            "one input per player is required"
        );
        self.step += 1;
        let step = self.step;

        // Phase change due at this step: the neutral phase lasts 24 images.
        if self.phase == MatchPhase::Neutral && step - self.phase_since >= NEUTRAL_STEPS {
            self.phase = MatchPhase::Fighting;
            self.phase_since = step;
        }

        if self.phase != MatchPhase::Fighting {
            // The kit does not run, the inputs are ignored, nothing to interpolate.
            for fighter in &mut self.fighters {
                fighter.body.prev_pos = fighter.body.pos;
            }
            return;
        }

        // Each fighter moves, in slot order (ADR 0002).
        for (slot, (fighter, input)) in self.fighters.iter_mut().zip(inputs).enumerate() {
            fighter.step(slot, input, step);
        }
        // Tasks 2 to 4: guard, attack, parry, the hits resolved for both at once, the clock.
    }

    fn step(&self) -> u32 {
        self.step
    }

    fn checksum(&self) -> u64 {
        let mut sum = Checksum::new();
        self.write_to(&mut sum);
        sum.finish()
    }

    /// Empty until the end of the match (task 4).
    fn ranking(&self) -> Vec<u8> {
        Vec::new()
    }
}

impl Fighter {
    /// The fighter of `slot` at its start, at creation (`step` = 0).
    fn new(slot: usize, step: u32) -> Self {
        Self {
            body: start_body(slot, step),
            guard: Guard::High,
            action: FighterAction::Neutral,
            action_since: 0,
            attack_level: Guard::High,
            touches_left: TOUCHES,
            rounds_won: 0,
            hit_at: 0,
            blocked_at: 0,
            parried_at: 0,
            clashed_at: 0,
            dash_rest_left: 0,
        }
    }

    /// One fighting step of the fighter of `slot`: inputs filtered, kit, rest after a dash,
    /// bounds. The whole kit applies (criterion 6), the ground slide included (H); the kit only
    /// knows the solids of the arena, so the two stickmen run through each other (H).
    fn step(&mut self, slot: usize, input: &StepInput, step: u32) {
        let resting = self.dash_rest_left > 0;
        // During the rest, the kit gets the empty input (criterion 8).
        let kit_input = if resting {
            StepInput::default()
        } else {
            kit_input(input)
        };

        // Read before the kit: a dash in progress, or one that may start at this step.
        let dash_left_before = self.body.dash_left;
        let cooldown_before = self.body.dash_cooldown;
        let obstacles = Obstacles {
            solids: ArenaId::Sabre.data().solids,
        };
        move_player(&mut self.body, &kit_input, step, &obstacles, SABRE_TUNING);

        if resting {
            self.dash_rest_left -= 1;
        }
        // This step was a step of dash: one already running, or one started here (the cooldown
        // goes from 0 to 59, which nothing else does). If it is its last one (9th move, or a
        // dash-jump), the rest covers the 6 next steps.
        let dashed = dash_left_before > 0 || (cooldown_before == 0 && self.body.dash_cooldown > 0);
        if dashed && self.body.dash_left == 0 {
            self.dash_rest_left = DASH_REST_STEPS;
        }

        // Edge case "out of the bounds": impossible in the closed arena; if it happens, back to
        // the start of the slot, from a fresh body. (H) The rest after a dash goes back to 0 with
        // the other cooldowns; the rest of the sabre state is kept.
        if ArenaId::Sabre.data().is_out(&self.body.body_box()) {
            self.body = start_body(slot, step);
            self.dash_rest_left = 0;
        }
    }

    fn write_to(&self, sum: &mut Checksum) {
        let Fighter {
            body,
            guard,
            action,
            action_since,
            attack_level,
            touches_left,
            rounds_won,
            hit_at,
            blocked_at,
            parried_at,
            clashed_at,
            dash_rest_left,
        } = self;
        body.write_to(sum);
        guard.write_to(sum);
        action.write_to(sum);
        sum.write_u32(*action_since);
        attack_level.write_to(sum);
        sum.write_u8(*touches_left);
        sum.write_u8(*rounds_won);
        sum.write_u32(*hit_at);
        sum.write_u32(*blocked_at);
        sum.write_u32(*parried_at);
        sum.write_u32(*clashed_at);
        sum.write_u8(*dash_rest_left);
    }
}

impl Guard {
    fn write_to(&self, sum: &mut Checksum) {
        sum.write_u8(*self as u8);
    }
}

impl FighterAction {
    fn write_to(&self, sum: &mut Checksum) {
        sum.write_u8(*self as u8);
    }
}

impl MatchPhase {
    fn write_to(&self, sum: &mut Checksum) {
        sum.write_u8(*self as u8);
    }
}

/// Feet of `slot` at its start, in units.
fn start_pos(slot: usize) -> Vec2 {
    Vec2 {
        x: START_X_PX[slot] * UNITS_PER_PIXEL,
        y: SABRE_FLOOR_TOP_PX * UNITS_PER_PIXEL,
    }
}

/// A fresh body at the start of `slot`: standing still, cooldowns at 0, `prev_pos` = `pos`,
/// facing of the slot, contacts detected. `pose_since` = `step`.
fn start_body(slot: usize, step: u32) -> PlayerState {
    let mut body = PlayerState::spawned(start_pos(slot), step);
    body.facing = START_FACING[slot];
    detect_surfaces(
        &mut body,
        &Obstacles {
            solids: ArenaId::Sabre.data().solids,
        },
    );
    body
}

/// The input given to the kit in a fighting step, out of the rest (criterion 7): Defense with a
/// horizontal direction, diagonals included (H), is a dash of the kit; Defense without one is
/// never given to the kit (a parry, task 3).
fn kit_input(input: &StepInput) -> StepInput {
    let mut kit = *input;
    if input.direction.horizontal == Horizontal::None {
        kit.defense = Button::default();
    }
    kit
}

#[cfg(test)]
mod tests;
