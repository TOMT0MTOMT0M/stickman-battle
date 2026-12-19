//! Duel au sabre (spec 003, ADR 0009), 2 joueurs exactement.
//!
//! Tâche 1b : deux combattants qui bougent avec le kit complet (recharge du dash de 60 pas),
//! les entrées filtrées avant le kit, le temps mort du dash, le début du match, l'état et les vues
//! complets, la somme de contrôle. Tâche 2 : la garde, l'attaque et la feinte, la zone de coup,
//! le bloc et son recul, la touche, l'arrêt sur image et le replacement. Tâche 3 : la parade, le
//! désarmement, la parade ratée, le choc et l'ordre de résolution « parade, choc, bloc, touche ».
//! Tâche 4 : les manches, le chrono, la mort subite, la manche nulle, la fin du match et le
//! classement (critères 25 à 27).
//!
//! Spec 005, tâche 3 (critères 5 à 8, 11 et 13) : la parade a son propre bouton (`parry`, ADR
//! 0013) et s'ouvre sur son appui seulement, avec ou sans direction, au sol comme en l'air, en état
//! neutre, hors d'un dash et de son temps mort. Défense est toujours le dash du kit, avec ou sans
//! direction ; une parade qui s'ouvre au pas où Défense est pressée l'emporte : le dash ne part
//! pas. La parade ne pare jamais de dos. L'attaquant paré est étourdi 30 pas (`Stunned`) : ni
//! attaque, ni parade, ni dash, mais il se déplace et saute.
//!
//! Ordre d'un pas (ADR 0009 point 5) : `step += 1` ; changements de phase dus à ce pas (fin de
//! l'arrêt sur image, avec la fin de manche ou de match qu'il annonce, puis replacement ; fin de
//! manche au chrono ; fin du neutre) ; hors de `Fighting`, le kit ne tourne pas et chaque joueur
//! reçoit `prev_pos = pos` ; en combat, pour chaque combattant dans l'ordre des emplacements,
//! entrées filtrées puis kit, puis temps mort du dash, puis retour à la place de départ s'il a
//! quitté les limites ; puis, les deux déplacés, les actions du Sabre de chacun (garde, fin des
//! actions minutées, feinte, attaque) ; puis la résolution des coups pour les deux en même temps :
//! les contacts et leur issue sont tous lus avant le moindre effet, donc le résultat ne dépend
//! pas de l'ordre des emplacements ; enfin le chrono de la manche.
//!
//! Manches (convention de la spec 003). Une touche au pas 100 qui finit la manche (touches à 0,
//! ou toute touche en mort subite) : arrêt sur image aux pas 101 à 104 ; au pas 105, la manche est
//! comptée, les touches reviennent à 3, le chrono à 2 700, `round` augmente, les joueurs sont
//! replacés ; neutre aux pas 105 à 128, combat au pas 129. Si la manche finit le match, la phase
//! passe à `Over` au pas 105 et `ranking()` se remplit. Le chrono baisse de 1 à la fin de chaque
//! pas de combat ; s'il passe à 0 à la fin du pas 100 (après la résolution des coups), celui qui a
//! le plus de touches gagne la manche, sans arrêt sur image : au pas 101, la manche est comptée et
//! les joueurs replacés, neutre aux pas 101 à 124, combat au pas 125 (ou `Over` au pas 101). À
//! égalité, mort subite. Une touche au dernier pas du chrono compte d'abord ; le chrono est jugé
//! à la fin de son arrêt sur image (pas 105). Manche nulle (deux touches au même pas qui mettent
//! les deux à 0, ou deux touches au même pas en mort subite) : comme une manche finie, mais
//! personne ne marque, `round` n'augmente pas et `last_round_winner` vaut 255.
//!
//! Aucun champ n'est ajouté pour les manches : une manche finie se lit dans l'état (touches à 0,
//! mort subite, chrono à 0 hors de la mort subite), et le classement dans `rounds_won`.
//!
//! Compter les images (convention de la spec 003) : dash déclenché au pas 100, dash aux pas 100
//! à 108, temps mort aux pas 109 à 114 ; un dash-saut qui met fin au dash au pas 104 donne un
//! temps mort aux pas 105 à 110. `dash_rest_left` vaut 6 à la fin du dernier pas de dash, et
//! baisse de 1 à la fin de chaque pas de temps mort. Début du match : neutre aux pas 1 à 24,
//! combat à partir du pas 25. Attaque pressée au pas 100 : préparation aux pas 100 à 108, coup
//! actif aux pas 109 à 111, récupération aux pas 112 à 126, neutre au pas 127 ; une garde changée
//! au pas 104 la prolonge jusqu'au pas 114 (actif aux pas 115 à 117, `action_since` = 104).
//! Touche au pas 100 : arrêt sur image aux pas 101 à 104, replacement au pas 105, neutre aux pas
//! 105 à 128, combat au pas 129. Parade pressée au pas 100 : fenêtre aux pas 100 à 106 ; ratée,
//! vulnérable aux pas 107 à 124, neutre au pas 125 ; réussie au pas 103, défenseur neutre au pas
//! 104, attaquant étourdi aux pas 104 à 133, neutre au pas 134. Choc au pas 100 : les deux en
//! récupération aux pas 101 à 115, neutres au pas 116.
//!
//! (H) Une parade réussie ou un choc au pas 100 écrit les actions suivantes dès la résolution du
//! pas 100, avec `action_since` = 101, leur premier pas (comme `phase_since` pour l'arrêt sur
//! image) : `action_since` peut donc dépasser le pas affiché d'une unité.

use crate::arena::{Arena, ArenaId, SABRE_FLOOR_TOP_PX};
use crate::checksum::Checksum;
use crate::collision::{Obstacles, detect_surfaces, push_x};
use crate::geom::{Rect, Vec2};
use crate::input::{Button, StepInput, Vertical};
use crate::movement::KitTuning;
use crate::player::{BODY_HEIGHT, Facing, PlayerState, PlayerView};
use crate::rng::Rng;
use crate::sandbox::move_player;
use crate::{MiniGame, UNITS_PER_PIXEL};
use alloc::vec::Vec;
use core::cmp::Ordering;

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

/// Attack (criterion 12, convention): 9 images of preparation, 3 of active hit, 15 of recovery.
const PREPARATION_STEPS: u32 = 9;
const ACTIVE_STEPS: u32 = 3;
const RECOVERY_STEPS: u32 = 15;

/// (H) Feint (criterion 13): each guard change during the preparation adds 6 images to what is
/// left of it, with no limit on the number of feints.
const FEINT_STEPS: u32 = 6;

/// (H) Width of the hit zone, from the middle of the body towards the facing (criterion 15).
const HIT_REACH: i32 = 110 * UNITS_PER_PIXEL;

/// (H) Recoil of a blocking fighter, in one go, towards the facing of the attacker
/// (criterion 17).
const BLOCK_PUSH: i32 = 120 * UNITS_PER_PIXEL;

/// Parry window (criterion 20, convention): steps 100 to 106 for a parry pressed at step 100.
const PARRY_STEPS: u32 = 7;

/// Missed parry (criterion 22, convention): vulnerable at steps 107 to 124.
const PARRY_MISSED_STEPS: u32 = 18;

/// Stunned after a parried hit (spec 005 criterion 8, 0.5 s): steps 104 to 133 for a parry at
/// step 103.
const STUN_STEPS: u32 = 30;

/// (H) Recoil of each fighter in a clash, in one go, opposite to its own facing (criterion 23).
const CLASH_PUSH: i32 = 150 * UNITS_PER_PIXEL;

/// Hit stop after a touch: steps 101 to 104 for a touch at step 100 (criterion 19, convention).
const HIT_STOP_STEPS: u32 = 4;

/// Rounds won that win the match (criterion 25).
const ROUNDS_TO_WIN: u8 = 3;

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
    /// Stunned after a parried hit (spec 005 criterion 8); called disarmed before spec 005, same
    /// number.
    Stunned = 6,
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
    /// Slot, 255 = none yet or drawn round. (H) In the `Over` phase, the winner of the last
    /// round, so the winner of the match (a drawn round never ends it).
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
    /// Last step of the current timed action (`Preparation`, `Active`, `Recovery`): the next
    /// step starts the following one. 0 in `Neutral`. A feint pushes it back by 6.
    action_end: u32,
    attack_level: Guard,
    /// The current attack already gave its contact: its remaining active steps do nothing
    /// (criterion 16). Back to false at each new attack.
    attack_landed: bool,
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

/// What a contact does, in the order of criterion 24: parry, clash, block, touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Parry,
    Clash,
    Block,
    Touch,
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
            action_end: _,
            attack_level,
            attack_landed: _,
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

    /// Resolution of the hits of a fighting step, for both fighters at once (ADR 0009 point 5):
    /// every contact and its outcome are read from the state left by both moves and both
    /// actions, before any effect, so the result does not depend on the slot order. `resting`:
    /// each fighter rests after a dash during this step.
    ///
    /// Each contact is resolved in the order of criterion 24: parry, clash, block, touch. A
    /// parrying fighter has no hit, so a parry and a clash never meet; a fighter in its active
    /// hit is not neutral, so it never blocks. Two live hits at the same level, one of them
    /// giving a contact, are one clash for both (criterion 23); at different levels, each one is
    /// resolved on its own: the one that gives a contact touches, and two contacts at once are
    /// two touches.
    fn resolve_hits(&mut self, resting: [bool; 2], step: u32) {
        let outcomes: [Option<Outcome>; 2] = core::array::from_fn(|attacker| {
            let defender = 1 - attacker;
            let (a, d) = (&self.fighters[attacker], &self.fighters[defender]);
            if !a.gives_contact(d) {
                return None;
            }
            Some(
                if d.action == FighterAction::Parry && !resting[defender] && d.faces(a) {
                    // (H) The window parries both levels (criterion 20). (H) It does not parry
                    // during a rest after a dash (criterion 8: no parry in the rest), even when
                    // opened before, nor from behind (spec 005 criterion 6): the contact is then
                    // a touch, as on any defender that is not neutral.
                    Outcome::Parry
                } else if d.hit_is_live() && d.attack_level == a.attack_level {
                    Outcome::Clash
                } else if d.blocks(a.attack_level, resting[defender]) {
                    Outcome::Block
                } else {
                    Outcome::Touch
                },
            )
        });

        // A clash seen from one side is a clash for both: the other side gives no contact or
        // sees the same clash.
        if outcomes.contains(&Some(Outcome::Clash)) {
            for fighter in &mut self.fighters {
                fighter.clash(step);
            }
            return;
        }

        let mut touched = false;
        for (attacker, outcome) in outcomes.into_iter().enumerate() {
            let Some(outcome) = outcome else { continue };
            let defender = 1 - attacker;
            // One contact per attack (criterion 16).
            self.fighters[attacker].attack_landed = true;
            match outcome {
                Outcome::Parry => {
                    // The attacker is stunned for the 30 next steps (spec 005 criterion 8); the
                    // defender is neutral from the next step (criteria 20 and 21, convention).
                    self.fighters[attacker].stun(step);
                    let d = &mut self.fighters[defender];
                    d.parried_at = step;
                    d.set_neutral(step + 1);
                    // (H) The rest after a dash of the defender goes back to 0, so that the
                    // counter pressed at the next step always starts (criterion 21).
                    d.dash_rest_left = 0;
                }
                Outcome::Clash => unreachable!("a clash is resolved for both at once"),
                Outcome::Block => {
                    // (H) Pushed towards the facing of the attacker, whatever the positions, in
                    // one go, stopped by a wall (criterion 17).
                    let push = match self.fighters[attacker].body.facing {
                        Facing::Right => BLOCK_PUSH,
                        Facing::Left => -BLOCK_PUSH,
                    };
                    let d = &mut self.fighters[defender];
                    push_x(&mut d.body, &obstacles(), push);
                    d.blocked_at = step;
                }
                Outcome::Touch => {
                    let d = &mut self.fighters[defender];
                    // A touch that brings `touches_left` to 0 ends the round, at the end of the
                    // hit stop (`end_hit_stop`). A fighter always has a touch left while fighting.
                    d.touches_left = d.touches_left.saturating_sub(1);
                    d.hit_at = step;
                    touched = true;
                }
            }
        }

        if touched {
            // The attacks in progress are cancelled (criterion 19); the hit stop covers the 4
            // next steps. (H) `phase_since` is the first step of the phase, as at the start of
            // the match.
            for fighter in &mut self.fighters {
                fighter.set_neutral(step);
            }
            self.phase = MatchPhase::HitStop;
            self.phase_since = step + 1;
        }
    }

    /// The slot with more touches left, `None` on a tie.
    fn leader(&self) -> Option<usize> {
        match self.fighters[0]
            .touches_left
            .cmp(&self.fighters[1].touches_left)
        {
            Ordering::Greater => Some(0),
            Ordering::Less => Some(1),
            Ordering::Equal => None,
        }
    }

    /// End of the hit stop, at `step` (105 for a touch at step 100). A touch that brings a
    /// fighter to 0, or any touch in sudden death, ends the round (criteria 25 and 26): the
    /// fighter with more touches left wins it, and a tie is a drawn round (criterion 27, H: two
    /// touches at the same step that bring both to 0, or two touches at the same step in sudden
    /// death). Otherwise, after a touch at the last step of the clock, the clock is judged now
    /// (edge case "the touch counts, then the clock is judged"): the leader wins the round, a tie
    /// starts the sudden death. Then, unless the match is over, both go back to their starts
    /// and the neutral phase begins.
    fn end_hit_stop(&mut self, step: u32) {
        let round_over = self.sudden_death || self.fighters.iter().any(|f| f.touches_left == 0);
        if round_over || self.round_steps_left == 0 {
            match self.leader() {
                None if !round_over => {
                    // (H) The sudden death starts at the replacement, with no pause of its own.
                    self.sudden_death = true;
                }
                winner => {
                    if self.count_round(winner, step) {
                        return;
                    }
                }
            }
        }
        self.restart(step);
    }

    /// End of the round on the clock, at `step` (101 when the clock reached 0 at the end of step
    /// 100), with no hit stop (convention). A tie never gets here: it started the sudden death
    /// when the clock reached 0. (H) The actions in progress are cancelled, as by a touch.
    fn end_on_clock(&mut self, step: u32) {
        for fighter in &mut self.fighters {
            fighter.set_neutral(step);
        }
        if !self.count_round(self.leader(), step) {
            self.restart(step);
        }
    }

    /// Counts a round at `step`: won by `winner`, or drawn (`None`). Returns true when it ends
    /// the match: the phase is then `Over` from `step` and `ranking()` is filled (criterion 25).
    /// (H) In `Over`, everything else stays as at the end of the round: the touches, `round`,
    /// the clock and `sudden_death` are not reset, nobody is replaced, and `last_round_winner`
    /// is the winner of the match. Otherwise the next round (or the drawn round, replayed)
    /// starts: 3 touches each, the clock at 2 700, no sudden death, and `round` goes up unless
    /// the round was drawn (criterion 27, convention).
    fn count_round(&mut self, winner: Option<usize>, step: u32) -> bool {
        match winner {
            Some(slot) => {
                let fighter = &mut self.fighters[slot];
                fighter.rounds_won += 1;
                self.last_round_winner = if slot == 0 { 0 } else { 1 };
                if fighter.rounds_won >= ROUNDS_TO_WIN {
                    self.phase = MatchPhase::Over;
                    self.phase_since = step;
                    return true;
                }
                self.round += 1;
            }
            None => self.last_round_winner = NO_SLOT,
        }
        for fighter in &mut self.fighters {
            fighter.touches_left = TOUCHES;
        }
        self.round_steps_left = ROUND_STEPS;
        self.sudden_death = false;
        false
    }

    /// Both fighters back at their starts at `step` (H: the sheet says "pushed 400 px apart"),
    /// and the neutral phase of 24 images begins.
    fn restart(&mut self, step: u32) {
        for (slot, fighter) in self.fighters.iter_mut().enumerate() {
            fighter.replace(slot, step);
        }
        self.phase = MatchPhase::Neutral;
        self.phase_since = step;
    }

    /// The clock of the round, at the end of a fighting step, after the hits (criterion 26):
    /// it goes down by 1, and stops in sudden death. When it reaches 0 with the fighters tied,
    /// the sudden death starts at once, with no pause (H); with a leader, the round is counted
    /// at the next step (`end_on_clock`). After a touch at this step, the clock is judged at the
    /// end of the hit stop instead (`end_hit_stop`).
    fn tick_clock(&mut self) {
        if self.sudden_death || self.round_steps_left == 0 {
            return;
        }
        self.round_steps_left -= 1;
        if self.round_steps_left == 0
            && self.phase == MatchPhase::Fighting
            && self.leader().is_none()
        {
            self.sudden_death = true;
        }
    }
}

/// Steps from `since` to `step`, 0 when `since` is after `step` (`phase_since` and
/// `action_since` may be the step after the one shown).
fn elapsed(step: u32, since: u32) -> u32 {
    step.saturating_sub(since)
}

#[cfg(test)]
impl Sabre {
    pub(crate) fn player_mut(&mut self, slot: usize) -> &mut PlayerState {
        &mut self.fighters[slot].body
    }

    /// Puts the fighter of `slot` at `pos`, still, remainders at 0, its contacts detected:
    /// standing on the floor, or at rest in the air as at the apex of a jump. The facing is
    /// kept.
    pub(crate) fn place(&mut self, slot: usize, pos: Vec2) {
        let p = &mut self.fighters[slot].body;
        (p.pos, p.prev_pos, p.vel) = (pos, pos, Vec2::default());
        (p.rem_x, p.rem_y) = (0, 0);
        detect_surfaces(p, &obstacles());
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

        // Phase changes due at this step. The hit stop lasts 4 images; at its end, the round or
        // the match may end, then both fighters go back to their starts and the neutral phase
        // begins; it lasts 24 images. A clock that reached 0 at the end of the last step, with a
        // leader, ends the round now, with no hit stop.
        if self.phase == MatchPhase::HitStop && elapsed(step, self.phase_since) >= HIT_STOP_STEPS {
            self.end_hit_stop(step);
        } else if self.phase == MatchPhase::Fighting
            && self.round_steps_left == 0
            && !self.sudden_death
        {
            self.end_on_clock(step);
        }
        if self.phase == MatchPhase::Neutral && elapsed(step, self.phase_since) >= NEUTRAL_STEPS {
            self.phase = MatchPhase::Fighting;
            self.phase_since = step;
        }

        if self.phase != MatchPhase::Fighting {
            // The kit does not run, the inputs are ignored, nothing to interpolate. After the
            // end of the match (`Over`), only the step goes on (H).
            for fighter in &mut self.fighters {
                fighter.body.prev_pos = fighter.body.pos;
            }
            return;
        }

        // Each fighter moves, in slot order (ADR 0002).
        let mut moved = [Moved::default(); 2];
        for (slot, (fighter, input)) in self.fighters.iter_mut().zip(inputs).enumerate() {
            moved[slot] = fighter.step(slot, input, step);
        }
        let resting = moved.map(|m| m.resting);
        // Then the actions of the sabre, once both have moved; their order does not matter, each
        // one only reads its own fighter.
        for ((fighter, input), moved) in self.fighters.iter_mut().zip(inputs).zip(moved) {
            fighter.act(input, moved, step);
        }
        // The hits, resolved for both at once.
        self.resolve_hits(resting, step);
        // Then the clock of the round, after the hits of this step.
        self.tick_clock();
    }

    fn step(&self) -> u32 {
        self.step
    }

    fn checksum(&self) -> u64 {
        let mut sum = Checksum::new();
        self.write_to(&mut sum);
        sum.finish()
    }

    /// Empty until the end of the match, then `[1, 2]` or `[2, 1]` (criterion 25, ADR 0009
    /// point 10): read from `rounds_won`, the winner of the match has more rounds.
    fn ranking(&self) -> Vec<u8> {
        if self.phase != MatchPhase::Over {
            return Vec::new();
        }
        let won = [self.fighters[0].rounds_won, self.fighters[1].rounds_won];
        (0..Self::PLAYERS)
            .map(|slot| 1 + u8::from(won[1 - slot] > won[slot]))
            .collect()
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
            action_end: 0,
            attack_level: Guard::High,
            attack_landed: false,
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
    /// knows the solids of the arena, so the two stickmen run through each other (H). Decides
    /// here, before the kit, whether a parry opens at this step, since an opening parry keeps
    /// the dash from starting (spec 005 criterion 13).
    fn step(&mut self, slot: usize, input: &StepInput, step: u32) -> Moved {
        let resting = self.dash_rest_left > 0;
        // The stun ends in `act`, after the moves: at its last step + 1 the fighter dashes again
        // (neutral at step 134 for a parry at step 103).
        let stunned = self.action == FighterAction::Stunned && step <= self.action_end;
        // Parry (spec 005 criterion 11): on the press of its own button only, never on the
        // button held alone (ADR 0013), whatever the direction, on the ground or in the air,
        // in the neutral state (the one `act` reaches at this step), out of the rest and out of
        // a dash in progress (edge case of spec 005). Action pressed at the same step attacks
        // instead (H, as before spec 005).
        let parries = input.parry.pressed
            && !input.action.pressed
            && !resting
            && self.body.dash_left == 0
            && self.neutral_at(step);
        // During the rest (criterion 8), the kit gets the empty input. Stunned (spec 005
        // criterion 8, P: it moves and jumps) or opening a parry (criterion 13: the parry wins),
        // the kit gets the input without Defense: no dash. (H) In the parry window and the
        // missed parry, the moves stay free, dash included (ADR 0009 point 4).
        let kit_input = if resting {
            StepInput::default()
        } else if stunned || parries {
            StepInput {
                defense: Button::default(),
                ..*input
            }
        } else {
            *input
        };

        // Read before the kit: a dash in progress, or one that may start at this step.
        let dash_left_before = self.body.dash_left;
        let cooldown_before = self.body.dash_cooldown;
        move_player(&mut self.body, &kit_input, step, &obstacles(), SABRE_TUNING);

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
        Moved { resting, parries }
    }

    /// The fighter is neutral at `step` once its timed action that ends before `step` has
    /// ended: the state `act` reaches at this step before a new attack or parry.
    fn neutral_at(&self, step: u32) -> bool {
        match self.action {
            FighterAction::Neutral => true,
            FighterAction::Recovery | FighterAction::ParryMissed | FighterAction::Stunned => {
                step > self.action_end
            }
            FighterAction::Preparation | FighterAction::Active | FighterAction::Parry => false,
        }
    }

    /// The actions of the sabre in a fighting step, once both fighters have moved: guard, end of
    /// a timed action, feint, new attack, new parry (ADR 0009 point 5). `moved`: what the move of
    /// this step decided (a step of rest after a dash, a parry that opens).
    fn act(&mut self, input: &StepInput, moved: Moved, step: u32) {
        let Moved { resting, parries } = moved;
        // (H) Low guard while Down is held, high otherwise; the change is immediate
        // (criterion 11).
        let guard = if input.direction.vertical == Vertical::Down {
            Guard::Low
        } else {
            Guard::High
        };
        let guard_changed = guard != self.guard;
        self.guard = guard;

        // The step after the last one of a timed action starts the next one (convention).
        if step > self.action_end {
            match self.action {
                FighterAction::Preparation => {
                    // (H) The level of the hit is the guard of its first active step, kept for
                    // its 3 steps (criterion 14).
                    self.begin(FighterAction::Active, step, ACTIVE_STEPS);
                    self.attack_level = guard;
                }
                FighterAction::Active => self.begin(FighterAction::Recovery, step, RECOVERY_STEPS),
                FighterAction::Recovery | FighterAction::ParryMissed | FighterAction::Stunned => {
                    self.set_neutral(step)
                }
                // The window closed without parrying: vulnerable for 18 images (criterion 22).
                FighterAction::Parry => {
                    self.begin(FighterAction::ParryMissed, step, PARRY_MISSED_STEPS);
                }
                FighterAction::Neutral => {}
            }
        }

        if self.action == FighterAction::Preparation {
            // A preparation started at an earlier step: a guard change is a feint (criterion
            // 13). A guard changed at the step of the press comes before the attack (ADR 0009
            // order: guard, then attack), so it is not a feint (H).
            if guard_changed {
                self.action_end = self.action_end.saturating_add(FEINT_STEPS);
                self.action_since = step;
            }
            // (H) During the preparation, the level shown is that of the guard: the one the hit
            // would have if it went now.
            self.attack_level = guard;
        }

        // Attack (criterion 12): Action pressed in the neutral state, out of the rest, on the
        // ground or in the air; the moves stay free (H). Pressed in any other state, it is
        // ignored, with no memory (H).
        if self.action == FighterAction::Neutral && !resting && input.action.pressed {
            self.begin(FighterAction::Preparation, step, PREPARATION_STEPS);
            self.attack_level = guard;
            self.attack_landed = false;
        }
        // Parry (spec 005 criterion 11), decided in `step` before the kit: the neutral state is
        // the one reached here, and Action pressed at the same step attacked above (H). (H) The
        // guard keeps following Down in every action, stunned included: it only sets the level
        // of a hit or of a block.
        if parries {
            debug_assert_eq!(
                self.action,
                FighterAction::Neutral,
                "decided by `neutral_at`"
            );
            self.begin(FighterAction::Parry, step, PARRY_STEPS);
        }
    }

    /// Stunned by a parry at `step` (spec 005 criterion 8), from the next step for 30 images.
    /// (H) A dash in progress stops dead (its count and its speed back to 0), with no rest after
    /// it (the stun lasts longer). The kit's values do not change.
    fn stun(&mut self, step: u32) {
        self.begin(FighterAction::Stunned, step + 1, STUN_STEPS);
        if self.body.dash_left > 0 {
            self.body.dash_left = 0;
            self.body.vel = Vec2::default();
        }
    }

    /// Clash at `step` (criterion 23): (H) pushed 150 px opposite to its own facing, in one go,
    /// stopped by a wall, as by a block; (H) then in recovery from the next step, as after a
    /// hit (steps 101 to 115 for a clash at step 100). Its hit gives no other contact.
    fn clash(&mut self, step: u32) {
        let push = match self.body.facing {
            Facing::Right => -CLASH_PUSH,
            Facing::Left => CLASH_PUSH,
        };
        push_x(&mut self.body, &obstacles(), push);
        self.clashed_at = step;
        self.attack_landed = true;
        self.begin(FighterAction::Recovery, step + 1, RECOVERY_STEPS);
    }

    /// Starts `action` at `step`, for `steps` images.
    fn begin(&mut self, action: FighterAction, step: u32, steps: u32) {
        self.action = action;
        self.action_since = step;
        self.action_end = step + steps - 1;
    }

    /// Back to the neutral state at `step`.
    fn set_neutral(&mut self, step: u32) {
        self.action = FighterAction::Neutral;
        self.action_since = step;
        self.action_end = 0;
    }

    /// Replacement at `step` (after a touch, or for a new round): a fresh body at the start of
    /// `slot`. (H) The rest after a dash goes back to 0 with the other cooldowns; the guard, the
    /// score and the signals are kept, and the action is already neutral since the touch or the
    /// end of the round on the clock.
    fn replace(&mut self, slot: usize, step: u32) {
        self.body = start_body(slot, step);
        self.dash_rest_left = 0;
    }

    /// Hit zone of the attack of this fighter (criterion 15, H): 110 px wide from the middle of
    /// the body, on the side of the facing of the kit; the upper half of the standing box for a
    /// high hit, the lower half for a low one, measured from the feet of the attacker.
    fn hit_zone(&self) -> Rect {
        let Vec2 { x, y } = self.body.pos;
        let (x0, x1) = match self.body.facing {
            Facing::Right => (x, x + HIT_REACH),
            Facing::Left => (x - HIT_REACH, x),
        };
        let half = BODY_HEIGHT / 2;
        let (y0, y1) = match self.attack_level {
            Guard::High => (y - BODY_HEIGHT, y - half),
            Guard::Low => (y - half, y),
        };
        Rect {
            min: Vec2 { x: x0, y: y0 },
            max: Vec2 { x: x1, y: y1 },
        }
    }

    /// The attack of this fighter touches the body of `defender` at this step (criteria 15
    /// and 16): an active hit that has not given its contact yet, whose zone overlaps the box
    /// of the defender (28 × 96, or 28 × 48 in a slide).
    fn gives_contact(&self, defender: &Fighter) -> bool {
        self.hit_is_live() && self.hit_zone().overlaps(&defender.body.body_box())
    }

    /// An active hit that has not given its contact yet (criterion 16): only such a hit can
    /// clash (criterion 23).
    fn hit_is_live(&self) -> bool {
        self.action == FighterAction::Active && !self.attack_landed
    }

    /// This fighter faces `attacker` (spec 005 criterion 6 and edge case "back to back"): it
    /// looks the other way from the attacker, and towards it (or both at the same x). Only such a
    /// fighter parries.
    fn faces(&self, attacker: &Fighter) -> bool {
        let (me, them) = (self.body.pos.x, attacker.body.pos.x);
        self.body.facing != attacker.body.facing
            && match self.body.facing {
                Facing::Right => them >= me,
                Facing::Left => them <= me,
            }
    }

    /// This fighter blocks a hit of `level` (criterion 17): neutral, out of the rest, its guard
    /// at the level of the hit, (H) whatever its facing. (H) In preparation, active hit,
    /// recovery, stunned, missed parry or rest, it does not block.
    fn blocks(&self, level: Guard, resting: bool) -> bool {
        self.action == FighterAction::Neutral && !resting && self.guard == level
    }

    fn write_to(&self, sum: &mut Checksum) {
        let Fighter {
            body,
            guard,
            action,
            action_since,
            action_end,
            attack_level,
            attack_landed,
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
        sum.write_u32(*action_end);
        attack_level.write_to(sum);
        sum.write_bool(*attack_landed);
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
    detect_surfaces(&mut body, &obstacles());
    body
}

/// The solids of the arena of the sabre duel.
fn obstacles() -> Obstacles<'static> {
    Obstacles {
        solids: ArenaId::Sabre.data().solids,
    }
}

/// What the move of a fighting step decided for the actions of the sabre.
#[derive(Clone, Copy, Debug, Default)]
struct Moved {
    /// A step of rest after a dash.
    resting: bool,
    /// A parry opens at this step.
    parries: bool,
}

#[cfg(test)]
mod tests;
