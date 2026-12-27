//! Last Stand sous GGRS (spec 006, tâches 21 et 23) : les manches tirées par le pilote de
//! `crates/sb_sim/tests/last_stand/round.rs`, partagé avec `sb_sim` et `sb_replay`, et ce que les
//! rollbacks d'un journal ont traversé, compté événement par événement.

use std::any::Any;

use sb_net::INPUT_DELAY;
use sb_sim::{ContenderAction, LastStand, MAX_PLAYERS, MiniGame, StepInput};

use super::duel::{Flags, StepLog};
use super::sync::delayed;

#[path = "../../../sb_sim/tests/last_stand/round.rs"]
pub mod round;

use round::{Event, Events, round_inputs};

/// A round longer than this is stuck.
const MAX_STEPS: usize = 12_000;

/// A whole round of Last Stand as a session under GGRS plays it, and the same round played
/// straight through: the truth of the tests.
pub struct Round {
    /// `inputs[i][slot]`: input number `i` of `slot`, as `drawn_inputs` gives them.
    pub inputs: Vec<Vec<StepInput>>,
    /// The inputs as the game receives them: `INPUT_DELAY` steps later.
    pub received: Vec<Vec<StepInput>>,
    /// Checksum after each step of `received`, and what the probe reads at that step: its
    /// events, and the open parry windows (`probed`).
    pub sums: Vec<u64>,
    pub events: Vec<Events>,
    /// Step at which the round ends.
    pub over_at: u32,
    /// The game after the last step of `received`.
    pub end: LastStand,
}

/// Draws a round of `players` players and plays it straight through, `after_over` steps after its
/// end included.
pub fn whole_round(players: usize, game_seed: u64, draw_seed: u64, after_over: usize) -> Round {
    let (inputs, over_at) = round_inputs(
        players,
        game_seed,
        draw_seed,
        INPUT_DELAY,
        u32::try_from(after_over).unwrap(),
        MAX_STEPS,
    );
    assert_ne!(over_at, 0, "the round is not over after {MAX_STEPS} steps");
    let received = delayed(&inputs, INPUT_DELAY);
    let mut end = LastStand::new(players, game_seed);
    let mut sums = Vec::with_capacity(received.len());
    let mut all = Vec::with_capacity(received.len());
    for step in &received {
        end.advance(step);
        sums.push(end.checksum());
        all.push(probed(&end));
    }
    assert_eq!(end.round_view().over_at, over_at);
    Round {
        inputs,
        received,
        sums,
        events: all,
        over_at,
        end,
    }
}

/// The events a drawn fight (`drawn_fight`) is there to go through, whatever its length.
pub const FIGHT_EVENTS: [Event; 9] = [
    Event::StrikeNormal,
    Event::StrikeUp,
    Event::StrikeDown,
    Event::Charge,
    Event::ChargedStrike,
    Event::Parry,
    Event::MissedParry,
    Event::Knockback,
    Event::Elimination,
];

/// What the probe reads after each step of `received`, the inputs as `game` (never advanced) gets
/// them, played straight through. Panics if one of `FIGHT_EVENTS` never happens.
pub fn fight_events(
    mut game: LastStand,
    received: &[Vec<StepInput>],
    context: &str,
) -> Vec<Events> {
    let events: Vec<Events> = received
        .iter()
        .map(|step| {
            game.advance(step);
            probed(&game)
        })
        .collect();
    let counts = round::count(&events);
    eprintln!("{context}: {}", round::named(&counts));
    for event in FIGHT_EVENTS {
        assert!(
            counts[event as usize] > 0,
            "{context}: no {event:?} in the fight"
        );
    }
    events
}

/// First bit of the open parry windows, one bit per slot, after the bits of the events.
const PARRYING: usize = 8 * Event::ALL.len();

/// The events of the last step of `game`, and the players whose parry window is open after it.
fn probed(game: &LastStand) -> Flags {
    let mut flags = round::events(game);
    for slot in 0..game.player_count() {
        if game.contender_view(slot).action == ContenderAction::Parry {
            flags |= 1 << (PARRYING + slot);
        }
    }
    flags
}

/// The probe of the logs (`StepLog::probe`): `probed` of the game under the session.
pub fn last_stand_probe(game: &dyn Any) -> Flags {
    probed(
        game.downcast_ref::<LastStand>()
            .expect("the game under the session is Last Stand"),
    )
}

/// What the rollbacks of a log went through, against the events of the confirmed round.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Crossed {
    /// Rollbacks, and the steps they replayed.
    pub rollbacks: usize,
    pub replayed: usize,
    /// For each event of `Event::ALL`: rollbacks that loaded a state from before the step of an
    /// event of the confirmed round, then replayed that step and saw the same event, for the same
    /// player.
    pub through: [u32; Event::ALL.len()],
    /// For each event: events (one player at one step) that the first pass of a step got wrong,
    /// missing or invented, and that the rollbacks put right.
    pub corrected: [u32; Event::ALL.len()],
    /// Rollbacks that loaded a state where the window of a parry of the confirmed round was
    /// already open, then replayed the steps up to the strike it sends back, and saw it there.
    pub inside_parry_window: u32,
}

/// Reads the rollbacks of `log` against `truth`, the events of the round played straight through
/// (`truth[i]` after step `i + 1`). The last pass of every step of `truth` must have the events
/// of `truth`: panics otherwise.
pub fn crossed(log: &StepLog, truth: &[Events], context: &str) -> Crossed {
    let last = log.last_flags();
    assert!(last.len() >= truth.len(), "{context}");
    let wrong = last.iter().zip(truth).position(|(a, b)| a != b);
    assert_eq!(wrong, None, "{context}: first step with other events");

    let mut first: Vec<Option<Flags>> = vec![None; log.last.len()];
    for pass in &log.passes {
        first[pass.step as usize - 1].get_or_insert(pass.flags);
    }
    let mut crossed = Crossed::default();
    for (first, truth) in first.iter().zip(truth) {
        let wrong = first.unwrap() ^ truth;
        for (count, event) in crossed.corrected.iter_mut().zip(Event::ALL) {
            *count += (wrong & event.mask()).count_ones();
        }
    }
    for rollback in log.rollbacks() {
        crossed.rollbacks += 1;
        crossed.replayed += rollback.flags.len();
        let seen = rollback
            .flags
            .iter()
            .zip(&truth[(rollback.from as usize - 1).min(truth.len())..])
            .fold(0, |seen, (flags, truth)| seen | (flags & truth));
        for (count, event) in crossed.through.iter_mut().zip(Event::ALL) {
            *count += u32::from(seen & event.mask() != 0);
        }
        crossed.inside_parry_window += u32::from((0..MAX_PLAYERS).any(|slot| {
            let parry = 1 << (8 * Event::Parry as usize + slot);
            rollback.resumes_window(truth, 1 << (PARRYING + slot), parry)
        }));
    }
    crossed
}
