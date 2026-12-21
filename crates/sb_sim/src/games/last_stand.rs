//! Last Stand (ex-« Roi de la plateforme »), de 2 à 8 joueurs (spec 006, ADR 0015 partie A ;
//! noms décidés par Tom le 21/12/2026).
//!
//! Tâche 11, le squelette (critères 1 à 9 et 20) : création de 2 à 8 joueurs, départs tirés au
//! sort, kit sans dash ni bunnyhop ni accroche au plafond, plateforme qui rétrécit par paliers
//! avec son annonce, élimination sous le bas du cadre, classement sans égalité, mort subite (son
//! multiplicateur seulement : il ne s'appliquera qu'avec les coups, tâche 12), somme et vues.
//! Les coups, la parade, l'accroche au rebord et la charge viennent avec les tâches 12 à 15.
//!
//! Cadre (Tom, 21/12, T7) : 1 676 × 943 px de simulation. Plateforme de départ de 1 400 px de
//! large et 16 px d'épaisseur, centrée en x, dessus à 560 px (Hugo, 20/12, réponse 18). Rien
//! d'autre n'est solide. Un joueur dont la boîte est entièrement sous 943 px est éliminé ; aucune
//! limite sur les côtés ni en haut (P, critère 8).
//!
//! Rétrécissement (Hugo, 20/12, réponse 3) : 105 px de chaque côté, d'un coup, aux pas 600,
//! 1 200, 1 800 et 2 400 (1 190, 980, 770 puis 560 px de large), puis 300 px au pas 3 000. Le
//! palier du pas 600 est le premier pas simulé avec la nouvelle largeur ; il est annoncé dans la
//! vue à la fin des pas 540 à 599, et ainsi de suite, le pas 3 000 compris. La plateforme ne
//! dépend que du numéro du pas : elle se calcule depuis lui, sans champ dans l'état (H), comme le
//! multiplicateur de la mort subite (critère 7).
//!
//! Ordre d'un pas (ADR 0015 point 9) : `step += 1` ; manche finie : seul le pas avance, chaque
//! corps reçoit `prev_pos = pos` ; sinon, la plateforme de ce pas (le palier dû à ce pas, avant
//! tout déplacement) ; chaque joueur en jeu, dans l'ordre des emplacements, entrée filtrée
//! (Défense retirée : pas de dash) puis kit contre la seule plateforme, et la sortie de la
//! plateforme s'il l'a quittée à ce pas ; un éliminé garde son corps figé ; puis les éliminations
//! de ce pas, toutes à la fois ; puis la fin de la manche. Aucun résultat ne dépend de l'ordre des
//! emplacements : chaque joueur ne lit que son corps et la plateforme.
//!
//! Sol qui disparaît (Hugo, 20/12, réponse 20 ; série 2, n° 25) : le jeu ne relit pas les
//! contacts après un palier (H). Comme pour le kit partout ailleurs, le contact détecté à la fin
//! du pas 599 sert au pas 600 : un joueur dont le sol disparaît au pas 600 saute encore du sol à
//! ce pas, perd le sol à la fin du pas 600 et a son délai de grâce (coyote) de 5 pas, aux pas 601
//! à 605, exactement comme s'il avait marché hors du bord au pas 600.
//!
//! Élimination au pas 100 : le joueur est éliminé à la fin du pas 100 (`eliminated_at` = 100),
//! son corps ne bouge plus à partir du pas 101, ses entrées sont ignorées. Les éliminés d'un même
//! pas prennent les dernières places libres, départagés par la dernière sortie de la plateforme
//! la plus tardive, puis par le plus de poussées, puis par le tirage de la partie (critère 9).
//! La manche finit à la fin du pas où il reste au plus un joueur en jeu ; le dernier en jeu est
//! premier.

use crate::arena::{
    Arena, ArenaId, LAST_STAND_HEIGHT_PX, LAST_STAND_PLATFORM_TOP_PX, LAST_STAND_WIDTH_PX,
};
use crate::checksum::Checksum;
use crate::collision::{Obstacles, detect_surfaces};
use crate::geom::{Rect, Vec2};
use crate::input::{Button, StepInput};
use crate::movement::{KitTuning, SHEET_TUNING};
use crate::player::{Facing, PlayerState, PlayerView};
use crate::rng::Rng;
use crate::sandbox::move_player;
use crate::{MAX_PLAYERS, MiniGame, UNITS_PER_PIXEL};
use alloc::vec::Vec;

const PX: i32 = UNITS_PER_PIXEL;

/// Kit values of Last Stand (spec 006 criterion 3, T1 decided by Tom on 21/12): no bunnyhop,
/// no hang under the platform; the full running speed (no charge yet, task 15). The dash is cut
/// by filtering Defense, not here; the coyote time stays at 5 steps.
const LAST_STAND_TUNING: KitTuning = KitTuning {
    bunnyhop: false,
    ceiling_hang: false,
    ..SHEET_TUNING
};

/// x of the middle of the frame, where the platform is centred: 838 px.
const MIDDLE_X: i32 = LAST_STAND_WIDTH_PX * PX / 2;

/// Width of the platform at the start, 1 400 px (criterion 4).
const START_WIDTH: i32 = 1400 * PX;

/// Thickness of the platform, 16 px (Hugo, 20/12, answer 18).
const THICKNESS: i32 = 16 * PX;

/// Top of the platform, 560 px under the top of the frame (answer 18).
const PLATFORM_TOP: i32 = LAST_STAND_PLATFORM_TOP_PX * PX;

/// A player whose box is entirely under this line is eliminated: the bottom of the frame,
/// 943 px (criterion 8, Hugo, 20/12, series 2, no. 20 b).
const ELIMINATION_LINE: i32 = LAST_STAND_HEIGHT_PX * PX;

/// Each of the first four steps of the shrinking takes 105 px off each side, at once (answer 3).
const SHRINK_PER_SIDE: i32 = 105 * PX;

/// Width of the platform after its last step, 300 px (criterion 5).
const MIN_WIDTH: i32 = 300 * PX;

/// Steps at which the width changes (criterion 5): every 10 s from step 600, then the minimal
/// width at step 3 000 (50 s). Each one is the first step simulated with the new width.
const CHANGE_STEPS: [u32; 5] = [600, 1200, 1800, 2400, 3000];

/// The band about to disappear is announced during the 60 steps before each change (criterion
/// 6): at the end of steps 540 to 599 for the change of step 600.
const ANNOUNCE_STEPS: u32 = 60;

/// Step from which the round goes on in sudden death, 70 s (criterion 7).
const SUDDEN_DEATH_STEP: u32 = 4200;

/// Knockback multiplier, in thousandths, outside the sudden death.
const PLAIN_PERMILLE: u32 = 1000;

/// Knockback multiplier at step 4 200, in thousandths: × 1.5 (criterion 7)...
const SUDDEN_DEATH_PERMILLE: u32 = 1500;

/// ...then + 0.25 every 300 steps (5 s), without a cap (P, spec 006 open point 1).
const SUDDEN_DEATH_RAISE_PERMILLE: u32 = 250;
const SUDDEN_DEATH_RAISE_STEPS: u32 = 300;

/// The platform at the end of the last step, read by Godot at each image (ADR 0015 point 5).
/// Units, y downwards, like `PlayerView`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlatformView {
    /// Left edge at the end of the previous step: Godot interpolates as for `prev_pos`. The
    /// platform shrinks at once, so it is always `left` (nothing to interpolate, ADR 0015 point 5).
    pub prev_left: i32,
    /// Right edge at the end of the previous step, always `right`.
    pub prev_right: i32,
    /// Left edge, included: 138 px at the start.
    pub left: i32,
    /// Right edge, excluded: 1 538 px at the start.
    pub right: i32,
    /// Top of the platform, 560 px.
    pub top: i32,
    /// Underside of the platform, 576 px.
    pub bottom: i32,
    /// Edges after the announced change: the bands `[left, next_left[` and
    /// `[next_right, right[` are about to disappear. Equal to `left` and `right` when no change
    /// is announced.
    pub next_left: i32,
    pub next_right: i32,
    /// Step at which the announced change takes effect, 0 = none announced.
    pub change_at: u32,
}

/// Everything Godot may read about a player of Last Stand, besides its `PlayerView`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContenderView {
    /// Step at the end of which the player was eliminated, 0 = in play.
    pub eliminated_at: u32,
    /// Step at the end of which the player last left the platform, 0 = never (criterion 9).
    pub left_platform_at: u32,
    /// Hits that made someone fall (criterion 9); 0 until the hits exist (task 12).
    pub pushes: u8,
    /// Place in the round, 1 is first; 0 while it is not known yet.
    pub place: u8,
}

/// Everything Godot may read about the round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoundView {
    /// Steps left until the sudden death, 4 200 at the start (70 s), 0 from step 4 200 on.
    /// Frozen at the end of the round.
    pub steps_left: u16,
    /// Players still in play.
    pub in_play: u8,
    /// Step at the end of which the round ended, 0 = in progress.
    pub over_at: u32,
    /// The round goes on after 70 s with several players in play (criterion 7).
    pub sudden_death: bool,
    /// Multiplier of the knockbacks of this step, in thousandths: 1 000, then 1 500 from step
    /// 4 200, + 250 every 300 steps (criterion 7). Frozen at the end of the round.
    pub knockback_permille: u32,
}

/// One player: its movement state (the kit's), then what Last Stand adds. The checksum writes
/// the fields in declaration order.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Contender {
    body: PlayerState,
    /// As in `ContenderView`.
    eliminated_at: u32,
    left_platform_at: u32,
    pushes: u8,
    place: u8,
}

/// Last Stand. Its state is a few hundred bytes for 8 players, the `Vec` included (criterion 20).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LastStand {
    step: u32,
    /// The draw of the game: the starts, the facing of a player in the middle, the last tie
    /// break of the ranking.
    rng: Rng,
    /// 2 to 8, in slot order, never shortened: an eliminated player keeps its slot.
    players: Vec<Contender>,
    /// Step at the end of which the round ended, 0 = in progress.
    over_at: u32,
}

impl LastStand {
    pub const MIN_PLAYERS: usize = 2;
    pub const MAX_PLAYERS: usize = MAX_PLAYERS;

    /// Panics unless `players` is 2 to 8 (criterion 1).
    ///
    /// Starts (criterion 2): the starting platform is cut into N + 1 equal parts, the N players
    /// stand at the N borders between them, the k-th from the left at k × 1 400 px / (N + 1) of
    /// the left edge (integer division in units). Which player stands where is drawn
    /// (Fisher-Yates, from the right). Everyone faces the middle; a player exactly in the middle
    /// (N odd) faces a side drawn after the places.
    pub fn new(players: usize, seed: u64) -> Self {
        assert!(
            (Self::MIN_PLAYERS..=Self::MAX_PLAYERS).contains(&players),
            "Last Stand takes {} to {} players, got {players}",
            Self::MIN_PLAYERS,
            Self::MAX_PLAYERS
        );
        let mut rng = Rng::from_seed(seed);
        // `order[k]`: slot of the k-th place from the left.
        let mut order = [0usize; MAX_PLAYERS];
        for (k, slot) in order.iter_mut().enumerate() {
            *slot = k;
        }
        shuffle(&mut rng, &mut order[..players]);
        let parts = i32::try_from(players + 1).expect("at most 9 parts");
        let platform = platform_at(0);
        let mut slots_x = [0i32; MAX_PLAYERS];
        for (k, &slot) in order[..players].iter().enumerate() {
            let border = i32::try_from(k + 1).expect("at most 8 borders");
            slots_x[slot] = platform.min.x + border * START_WIDTH / parts;
        }
        let mut contenders = Vec::with_capacity(players);
        for &x in &slots_x[..players] {
            let facing = match x.cmp(&MIDDLE_X) {
                core::cmp::Ordering::Less => Facing::Right,
                core::cmp::Ordering::Greater => Facing::Left,
                // (H) 0 faces left, 1 faces right.
                core::cmp::Ordering::Equal => {
                    if rng.below(2) == 0 {
                        Facing::Left
                    } else {
                        Facing::Right
                    }
                }
            };
            let mut body = PlayerState::spawned(Vec2 { x, y: PLATFORM_TOP }, 0);
            body.facing = facing;
            detect_surfaces(
                &mut body,
                &Obstacles {
                    solids: &[platform],
                },
            );
            contenders.push(Contender {
                body,
                eliminated_at: 0,
                left_platform_at: 0,
                pushes: 0,
                place: 0,
            });
        }
        Self {
            step: 0,
            rng,
            players: contenders,
            over_at: 0,
        }
    }

    pub fn player_count(&self) -> usize {
        self.players.len()
    }

    /// The frame of Last Stand (`ArenaId::LastStand`), without a solid: the platform is in
    /// `platform_view`.
    pub fn arena(&self) -> &'static Arena {
        ArenaId::LastStand.data()
    }

    /// Panics if `slot` is not below the player count.
    pub fn player_view(&self, slot: usize) -> PlayerView {
        self.players[slot].body.view()
    }

    /// Panics if `slot` is not below the player count.
    pub fn contender_view(&self, slot: usize) -> ContenderView {
        let Contender {
            body: _,
            eliminated_at,
            left_platform_at,
            pushes,
            place,
        } = self.players[slot];
        ContenderView {
            eliminated_at,
            left_platform_at,
            pushes,
            place,
        }
    }

    /// The platform at the end of the last step, and the band announced (criteria 5 and 6).
    /// After the end of the round, the platform stays as it was and nothing is announced.
    pub fn platform_view(&self) -> PlatformView {
        let now = platform_at(self.clock_step());
        let announced = if self.over_at == 0 {
            CHANGE_STEPS
                .iter()
                .copied()
                .find(|&at| self.step < at && at - self.step <= ANNOUNCE_STEPS)
        } else {
            None
        };
        let next = announced.map_or(now, platform_at);
        PlatformView {
            prev_left: now.min.x,
            prev_right: now.max.x,
            left: now.min.x,
            right: now.max.x,
            top: now.min.y,
            bottom: now.max.y,
            next_left: next.min.x,
            next_right: next.max.x,
            change_at: announced.unwrap_or(0),
        }
    }

    pub fn round_view(&self) -> RoundView {
        let clock = self.clock_step();
        let in_play = self.players.iter().filter(|c| c.eliminated_at == 0).count();
        RoundView {
            steps_left: u16::try_from(SUDDEN_DEATH_STEP.saturating_sub(clock))
                .expect("4 200 at most"),
            in_play: u8::try_from(in_play).expect("8 players at most"),
            over_at: self.over_at,
            sudden_death: clock >= SUDDEN_DEATH_STEP,
            knockback_permille: knockback_permille(clock),
        }
    }

    /// The step that the clock, the platform and the sudden death read: the current one, or
    /// the last step of the round once it is over (only the step goes on after it).
    fn clock_step(&self) -> u32 {
        if self.over_at == 0 {
            self.step
        } else {
            self.over_at
        }
    }

    /// The players whose box is entirely under the bottom of the frame at the end of this step
    /// are eliminated, all at once (criteria 8 and 9). They take the last free places: those
    /// still in play before them are ranked ahead. Among them, the one who left the platform
    /// last is ahead, then the one with more pushes, then the draw of the game decides, the same
    /// on every machine. The round ends when at most one player is left in play; that one is
    /// first.
    fn eliminate(&mut self, step: u32) {
        let mut fallen = [0usize; MAX_PLAYERS];
        let mut count = 0;
        let mut in_play = 0;
        for (slot, c) in self.players.iter().enumerate() {
            if c.eliminated_at != 0 {
                continue;
            }
            in_play += 1;
            if c.body.body_box().min.y >= ELIMINATION_LINE {
                fallen[count] = slot;
                count += 1;
            }
        }
        if count == 0 {
            return;
        }
        let fallen = &mut fallen[..count];
        // Best first: left the platform later, then more pushes; the slot only makes the order
        // total before the draw shuffles each group still tied.
        let key = |c: &Contender| {
            (
                core::cmp::Reverse(c.left_platform_at),
                core::cmp::Reverse(c.pushes),
            )
        };
        fallen.sort_unstable_by_key(|&slot| (key(&self.players[slot]), slot));
        let mut start = 0;
        while start < count {
            let tie = key(&self.players[fallen[start]]);
            let end = start
                + fallen[start..]
                    .iter()
                    .take_while(|&&slot| key(&self.players[slot]) == tie)
                    .count();
            shuffle(&mut self.rng, &mut fallen[start..end]);
            start = end;
        }
        let left = in_play - count;
        for (rank, &slot) in fallen.iter().enumerate() {
            let c = &mut self.players[slot];
            c.eliminated_at = step;
            c.place = u8::try_from(left + 1 + rank).expect("8 places at most");
        }
        if left <= 1 {
            self.over_at = step;
            for c in &mut self.players {
                if c.eliminated_at == 0 {
                    c.place = 1;
                }
            }
        }
    }

    /// ADR 0002 order: step, draw, players by increasing slot (the length of the `Vec`, then
    /// each one: its body, then the fields of Last Stand), then the rest of the game.
    pub(crate) fn write_to(&self, sum: &mut Checksum) {
        let LastStand {
            step,
            rng,
            players,
            over_at,
        } = self;
        sum.write_u32(*step);
        rng.write_to(sum);
        sum.write_u32(u32::try_from(players.len()).expect("at most 8 players"));
        for c in players {
            c.write_to(sum);
        }
        sum.write_u32(*over_at);
    }
}

#[cfg(test)]
impl LastStand {
    /// Puts the player of `slot` at `pos` (its feet), still, remainders at 0, its contacts
    /// detected against the platform of the last step. The facing is kept.
    pub(crate) fn place(&mut self, slot: usize, pos: Vec2) {
        let platform = platform_at(self.step);
        let p = &mut self.players[slot].body;
        (p.pos, p.prev_pos, p.vel) = (pos, pos, Vec2::default());
        (p.rem_x, p.rem_y) = (0, 0);
        detect_surfaces(
            p,
            &Obstacles {
                solids: &[platform],
            },
        );
    }
}

impl MiniGame for LastStand {
    fn advance(&mut self, inputs: &[StepInput]) {
        assert_eq!(
            inputs.len(),
            self.players.len(),
            "one input per player is required"
        );
        self.step += 1;
        let step = self.step;

        if self.over_at != 0 {
            // After the end of the round, only the step goes on (ADR 0015 point 9).
            for c in &mut self.players {
                c.body.prev_pos = c.body.pos;
            }
            return;
        }

        // The platform of this step: a change due at this step comes before any move.
        let solids = [platform_at(step)];
        let obstacles = Obstacles { solids: &solids };
        for (c, input) in self.players.iter_mut().zip(inputs) {
            if c.eliminated_at != 0 {
                // Frozen, inputs ignored (criterion 8).
                c.body.prev_pos = c.body.pos;
                continue;
            }
            // Defense does nothing (criterion 3): the kit never starts a dash.
            let kit_input = StepInput {
                defense: Button::default(),
                ..*input
            };
            let was_on_platform = c.body.on_ground;
            move_player(&mut c.body, &kit_input, step, &obstacles, LAST_STAND_TUNING);
            // The platform is the only solid: a ground lost is the platform left (criterion 9,
            // the last exit counts).
            if was_on_platform && !c.body.on_ground {
                c.left_platform_at = step;
            }
        }
        self.eliminate(step);
    }

    fn step(&self) -> u32 {
        self.step
    }

    fn checksum(&self) -> u64 {
        let mut sum = Checksum::new();
        self.write_to(&mut sum);
        sum.finish()
    }

    /// Empty until the end of the round, then the place of each slot, 1 to N, no tie
    /// (criterion 9).
    fn ranking(&self) -> Vec<u8> {
        if self.over_at == 0 {
            return Vec::new();
        }
        self.players.iter().map(|c| c.place).collect()
    }
}

impl Contender {
    fn write_to(&self, sum: &mut Checksum) {
        let Contender {
            body,
            eliminated_at,
            left_platform_at,
            pushes,
            place,
        } = self;
        body.write_to(sum);
        sum.write_u32(*eliminated_at);
        sum.write_u32(*left_platform_at);
        sum.write_u8(*pushes);
        sum.write_u8(*place);
    }
}

/// Multiplier of the knockbacks at `step`, in thousandths (criterion 7): 1 000 before step
/// 4 200, then 1 500, + 250 every 300 steps, without a cap: 1 750 at step 4 500, 2 000 at step
/// 4 800. Computed from the step, with no field in the state. The hits (task 12) multiply it
/// with the one of the charge.
pub(crate) fn knockback_permille(step: u32) -> u32 {
    match step.checked_sub(SUDDEN_DEATH_STEP) {
        None => PLAIN_PERMILLE,
        Some(since) => {
            SUDDEN_DEATH_PERMILLE + SUDDEN_DEATH_RAISE_PERMILLE * (since / SUDDEN_DEATH_RAISE_STEPS)
        }
    }
}

/// The platform simulated at `step` (criteria 4 and 5): 1 400 px wide at the start, centred in
/// the frame, 105 px less on each side at each of steps 600 to 2 400, 300 px from step 3 000.
fn platform_at(step: u32) -> Rect {
    let changes = CHANGE_STEPS.iter().filter(|&&at| at <= step).count();
    let half = if changes == CHANGE_STEPS.len() {
        MIN_WIDTH / 2
    } else {
        START_WIDTH / 2 - SHRINK_PER_SIDE * i32::try_from(changes).expect("4 at most")
    };
    Rect {
        min: Vec2 {
            x: MIDDLE_X - half,
            y: PLATFORM_TOP,
        },
        max: Vec2 {
            x: MIDDLE_X + half,
            y: PLATFORM_TOP + THICKNESS,
        },
    }
}

/// Fisher-Yates from the right, with exactly one draw per position but the first: the order of
/// `items` drawn with the draw of the game.
fn shuffle(rng: &mut Rng, items: &mut [usize]) {
    for i in (1..items.len()).rev() {
        let bound = u32::try_from(i + 1).expect("8 items at most");
        let j = rng.below(bound) as usize;
        items.swap(i, j);
    }
}

#[cfg(test)]
mod tests;
