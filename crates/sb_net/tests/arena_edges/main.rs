//! Les bords des deux arènes à étages sous de vraies sessions (spec 016, critères 10 et 17), en
//! complément de `sabre_arena_session.rs` et de `last_stand_arena_session.rs`, où les prédictions
//! se trompent surtout sur « Haut », sans effet sur le déplacement :
//!
//! - `roof` : une manche entière sur Le Toit suspendu entre 3 puis 5 sessions ;
//! - `ledges` : Les Corniches, la fermeture des murs, et une manche qui redémarre alors que les murs
//!   sont à mi-course (au chrono, murs en marche ; à la dernière touche, murs arrêtés).
//!
//! Un **bord** est un pas où l'arène change. Juste avant lui, chaque joueur change de direction ou
//! saute (`turn`) : les autres machines, qui répètent sa dernière entrée connue, le montrent alors
//! au mauvais endroit. Une sonde note la place de chaque joueur, au px près, à chaque pas simulé
//! (`places`) : un test exige la **position montrée à tort** avant le rollback, sur les deux pas du
//! bord, et sa correction par ce rollback (`wrong_moves`), pour un départ à gauche, à droite et un
//! saut. Un rollback sur une entrée sans effet ne compte pas.

#[path = "../common/mod.rs"]
mod common;

mod ledges;
mod roof;

use std::any::Any;

use common::Draw;
use common::duel::{Flags, Logged, StepLog};
use common::sync::{SyncSettings, assert_not_idle, delayed, run_sync_test, straight_sums};
use sb_net::INPUT_DELAY;
use sb_sim::{Button, Horizontal, MiniGame, PlayerView, Pose, StepInput};

const PX: i32 = 256;

/// Bits of one coordinate of a player: px, from `ORIGIN`.
const COORDINATE_BITS: usize = 12;
const ORIGIN: i32 = -1000;
/// First of the bits that say who is in the pose of a jump, one per slot: 5 players at most.
const JUMPS: usize = 5 * 2 * COORDINATE_BITS;

/// The place of each player, and who jumps, as the flags of a pass.
fn places(views: impl Iterator<Item = PlayerView>) -> Flags {
    let coordinate = |units: i32| {
        let px = (units / PX - ORIGIN).clamp(0, (1 << COORDINATE_BITS) - 1);
        Flags::from(px.unsigned_abs())
    };
    let mut flags = 0;
    for (slot, view) in views.enumerate() {
        assert!(slot < 5, "the places of 5 players at most fit");
        let at = 2 * COORDINATE_BITS * slot;
        flags |= coordinate(view.pos.x) << at;
        flags |= coordinate(view.pos.y) << (at + COORDINATE_BITS);
        flags |= Flags::from(view.pose == Pose::Jump) << (JUMPS + slot);
    }
    flags
}

/// `(x, y)` of `slot` in px, from `ORIGIN`.
fn place(flags: Flags, slot: usize) -> (Flags, Flags) {
    let mask = (1 << COORDINATE_BITS) - 1;
    let bits = flags >> (2 * COORDINATE_BITS * slot);
    (bits & mask, (bits >> COORDINATE_BITS) & mask)
}

fn jumps(flags: Flags, slot: usize) -> bool {
    flags & (1 << (JUMPS + slot)) != 0
}

/// A rollback that loaded a state from before the step just before an edge, seen on those two
/// steps, `[edge - 1, edge]`: what was shown before it, and what it replayed.
struct Correction {
    shown: [Flags; 2],
    replayed: [Flags; 2],
}

/// The rollbacks of `log` across `edge`, in order.
fn corrections(log: &StepLog, edge: u32) -> Vec<Correction> {
    let mut found = Vec::new();
    let mut latest: Vec<Flags> = vec![0; log.last.len() + 1];
    let both = |latest: &[Flags]| [latest[edge as usize - 1], latest[edge as usize]];
    let mut highest = 0;
    let mut index = 0;
    while let Some(first) = log.passes.get(index) {
        let shown = both(&latest);
        let mut last = first.step;
        latest[first.step as usize] = first.flags;
        index += 1;
        if first.step > highest {
            highest = first.step;
            continue;
        }
        while let Some(next) = log.passes.get(index)
            && next.step == last + 1
            && next.step <= highest
        {
            latest[next.step as usize] = next.flags;
            last = next.step;
            index += 1;
        }
        if first.step < edge && last >= edge {
            found.push(Correction {
                shown,
                replayed: both(&latest),
            });
        }
    }
    found
}

/// Names of what `wrong_moves` counts.
const MOVES: [&str; 3] = ["left", "right", "jump"];

/// For each move of `MOVES`, the players that a rollback of `log` across `edge` took from a wrong
/// place to the true one (`truth[i]` after step `i + 1`): shown elsewhere just before the edge,
/// although they had really gone further left, further right, or up in a jump; and shown elsewhere at
/// the edge too, unless the edge puts everyone back to their starts (`resets`).
fn wrong_moves(
    log: &StepLog,
    truth: &[Flags],
    edge: u32,
    players: usize,
    resets: bool,
) -> [usize; 3] {
    let real = [truth[edge as usize - 2], truth[edge as usize - 1]];
    let mut moves = [0; 3];
    for correction in corrections(log, edge) {
        for slot in 0..players {
            let wrong = |i: usize| place(correction.shown[i], slot) != place(real[i], slot);
            let right = |i: usize| place(correction.replayed[i], slot) == place(real[i], slot);
            if !(wrong(0) && right(0) && right(1) && (resets || wrong(1))) {
                continue;
            }
            let (shown, real_place) = (place(correction.shown[0], slot), place(real[0], slot));
            moves[0] += usize::from(real_place.0 < shown.0);
            moves[1] += usize::from(real_place.0 > shown.0);
            moves[2] += usize::from(real_place.1 < shown.1 && jumps(real[0], slot));
        }
    }
    moves
}

fn assert_every_move(moves: [usize; 3], context: &str) {
    println!("{context}: players shown at a wrong place, {MOVES:?}: {moves:?}");
    for (name, count) in MOVES.iter().zip(moves) {
        assert!(
            count > 0,
            "{context}: no wrong place put right after \"{name}\""
        );
    }
}

fn add<const N: usize>(totals: &mut [usize; N], counts: [usize; N]) {
    for (total, count) in totals.iter_mut().zip(counts) {
        *total += count;
    }
}

/// What the probe reads after each step of the game played straight through.
fn truth_of<G: MiniGame + 'static>(
    mut game: G,
    received: &[Vec<StepInput>],
    probe: fn(&dyn Any) -> Flags,
) -> Vec<Flags> {
    received
        .iter()
        .map(|inputs| {
            game.advance(inputs);
            probe(&game)
        })
        .collect()
}

/// The sync test of `inputs` from `game`, 2 and 7 steps back at each frame: no difference with the
/// game played straight through, and a rollback across each of `edges`, which sees the truth there.
fn assert_sync<G>(
    game: &G,
    inputs: &[Vec<StepInput>],
    edges: &[u32],
    probe: fn(&dyn Any) -> Flags,
    name: &str,
) where
    G: MiniGame + PartialEq + std::fmt::Debug + 'static,
{
    let received = delayed(inputs, INPUT_DELAY);
    let mut end = game.clone();
    let sums = straight_sums(&mut end, &received);
    let truth = truth_of(game.clone(), &received, probe);
    for check_distance in [2, 7] {
        let settings = SyncSettings {
            players: inputs[0].len(),
            check_distance,
            input_delay: INPUT_DELAY,
        };
        let context = format!("{name}, {settings:?}");
        let (mut logged, log) = Logged::new(game.clone());
        log.borrow_mut().probe = Some(probe);
        let run = run_sync_test(&mut logged, settings, inputs)
            .unwrap_or_else(|failure| panic!("{context}: {failure:?}"));
        assert_not_idle(&run, settings, inputs.len(), &context);
        assert!(run.inputs == received, "{context}: inputs received");
        let wrong = run.sums.iter().zip(&sums).position(|(a, b)| a != b);
        assert_eq!(wrong, None, "{context}: first step with another sum");
        assert_eq!(run.sums.len(), inputs.len(), "{context}");
        assert_eq!(logged.game, end, "{context}");
        for &edge in edges {
            let across = corrections(&log.borrow(), edge);
            assert!(!across.is_empty(), "{context}: nothing across step {edge}");
            let real = [truth[edge as usize - 2], truth[edge as usize - 1]];
            for correction in across {
                assert!(correction.replayed == real, "{context}: step {edge}");
            }
        }
    }
}

fn go(horizontal: Horizontal) -> StepInput {
    let mut input = StepInput::default();
    input.direction.horizontal = horizontal;
    input
}

fn toward(from: i32, to: i32, margin: i32) -> Horizontal {
    if (to - from).abs() <= margin {
        Horizontal::None
    } else if to > from {
        Horizontal::Right
    } else {
        Horizontal::Left
    }
}

const PRESS: Button = Button {
    pressed: true,
    held: true,
};
const HOLD: Button = Button {
    pressed: false,
    held: true,
};

/// What a player does just before an edge.
#[derive(Clone, Copy)]
enum Turn {
    /// Right, then left.
    Left,
    /// Left, then right.
    Right,
    /// Nothing, then a jump.
    Jump,
    /// Left, then right with a jump.
    RightJump,
}

/// The input of a player `before` steps before an edge (negative after it), or `None` far from it.
/// The change comes 3 steps before the edge: with links of 5 to 7 tours and an input delay of 2, it
/// reaches the others when they have already simulated the edge.
fn turn(kind: Turn, before: i32) -> Option<StepInput> {
    let changed = match before {
        4..=6 => false,
        -3..=3 => true,
        _ => return None,
    };
    let mut input = go(match (kind, changed) {
        (Turn::Left, false) | (Turn::Right | Turn::RightJump, true) => Horizontal::Right,
        (Turn::Left, true) | (Turn::Right | Turn::RightJump, false) => Horizontal::Left,
        (Turn::Jump, _) => Horizontal::None,
    });
    if changed && matches!(kind, Turn::Jump | Turn::RightJump) {
        input.jump = if before == 3 { PRESS } else { HOLD };
    }
    Some(input)
}

/// A player that runs back and forth without a rest: the direction changes every 3 to 8 steps.
#[derive(Clone, Copy, Default)]
struct Runner {
    going: Horizontal,
    steps_left: u32,
    jump_left: u32,
}

impl Runner {
    /// Runs between `low` and `high`, with a jump one step in `odds` (0: never).
    fn run(&mut self, draw: &mut Draw, x: i32, [low, high]: [i32; 2], odds: u32) -> StepInput {
        if self.steps_left == 0 {
            self.going = match self.going {
                Horizontal::Left => Horizontal::Right,
                Horizontal::None | Horizontal::Right => Horizontal::Left,
            };
            self.steps_left = 3 + draw.below(6);
        }
        self.steps_left -= 1;
        let mut input = go(if x < low {
            Horizontal::Right
        } else if x > high {
            Horizontal::Left
        } else {
            self.going
        });
        if self.jump_left > 0 {
            self.jump_left -= 1;
            input.jump = HOLD;
        } else if odds > 0 && draw.below(odds) == 0 {
            input.jump = PRESS;
            self.jump_left = 4 + draw.below(8);
        }
        input
    }
}
