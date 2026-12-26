//! Le Toit suspendu, l'arène à étages de Last Stand, sous GGRS à 8 joueurs (spec 016,
//! critère 17).
//!
//! Une manche entière, jouée par un pilote qui lit une partie jouée d'une traite recevant les
//! entrées avec le délai de la session :
//!
//! 1. deux joueurs montent sur le toit, y restent et s'y frappent ; un troisième saute sous le
//!    toit et s'y cogne ; les autres se tiennent au milieu de la plateforme ;
//! 2. le toit rétrécit, puis disparaît sous les deux joueurs, à 50 s ;
//! 3. tout le monde se bat jusqu'à la fin de la manche.
//!
//! La manche passe sous une `SyncTestSession` (retours en arrière de 2 et de 7 images), puis entre
//! 8 `GroupSession` en mémoire (retard, gigue, 5 % de perte). Les événements sont lus dans la
//! partie confirmée et comptés, et des rollbacks doivent rejouer des pas qui les contiennent.
//! Avant la mêlée, le pilote fait basculer « Haut » hors des coups, sans effet sur le
//! déplacement : les prédictions se trompent, et les rollbacks traversent aussi le toit.

mod common;

use std::time::Duration;

use common::Draw;
use common::duel::{Logged, StepLog};
use common::group::Group;
use common::sync::{SyncSettings, assert_not_idle, delayed, run_sync_test, straight_sums};
use sb_net::transport::memory::LinkSettings;
use sb_net::{INPUT_DELAY, MAX_PREDICTION};
use sb_replay::GameSetup;
use sb_sim::{Button, Horizontal, LastStand, LastStandArenaId, MiniGame, StepInput, Vertical};

const ARENA: LastStandArenaId = LastStandArenaId::HangingRoof;
const GAME_SEED: u64 = 0x5eed_0161;
const PILOT_SEED: u64 = 161;
const MESH_SEED: u64 = 0x0016_0018;
const PLAYERS: usize = 8;
const MAX_STEPS: usize = 12_000;
const AFTER_OVER: usize = 60;
const DEADLINE: Duration = Duration::from_secs(600);
const SYNC_TOURS: usize = 400;

const PX: i32 = 256;
const FLOOR: i32 = 560 * PX;
const ROOF: i32 = 380 * PX;
/// Feet of a stickman whose head is against the underside of the roof (396 px + 96 px).
const BUMP: i32 = 492 * PX;
const MIDDLE: i32 = 838 * PX;
/// Last step at which a player on the roof strikes: both then stay there until it vanishes.
const LAST_ROOF_STRIKE: u32 = 2200;
/// Step from which everyone fights, after the roof is gone (step 3 000).
const BRAWL_FROM: u32 = 3120;

const EVENTS: [&str; 9] = [
    "a player stands on the roof",
    "a hit on the roof",
    "a head bumps under the roof",
    "the roof shrinks",
    "the roof vanishes under a player",
    "a player lands on the platform after that",
    "elimination",
    "end of the round",
    "a player on the roof through step 600",
];

fn new_game() -> LastStand {
    LastStand::in_arena(PLAYERS, GAME_SEED, ARENA)
}

fn toward(from: i32, to: i32) -> Horizontal {
    if (to - from).abs() <= 20 * PX {
        Horizontal::None
    } else if to > from {
        Horizontal::Right
    } else {
        Horizontal::Left
    }
}

fn press() -> Button {
    Button {
        pressed: true,
        held: true,
    }
}

fn hold() -> Button {
    Button {
        pressed: false,
        held: true,
    }
}

/// What the pilot remembers of one player.
#[derive(Clone, Copy, Default)]
struct Memory {
    /// Steps before the next jump press: the pilot sees its own press two steps late.
    wait: u8,
    doubled: bool,
    /// Steps before the next strike.
    cooldown: u16,
    up: bool,
}

/// Slots 0 and 1: onto the roof, then strike each other there.
fn roof_player(game: &LastStand, slot: usize, memory: &mut Memory, draw: &mut Draw) -> StepInput {
    let p = game.player_view(slot);
    let (x, y) = (p.pos.x, p.pos.y);
    let mut input = StepInput::default();
    let Some(roof) = game.upper_floor_view(0) else {
        input.direction.horizontal = toward(x, MIDDLE + (slot as i32 * 2 - 1) * 60 * PX);
        return input;
    };
    let grounded = p.vel.y == 0 && (y == FLOOR || y == ROOF);
    let middle = (roof.left + roof.right) / 2;
    if grounded {
        memory.doubled = false;
    }
    if grounded && y == ROOF {
        input.direction.horizontal = toward(x, middle);
        let other = game.player_view(1 - slot).pos;
        let near = other.y == ROOF && (other.x - x).abs() < 70 * PX;
        if near && memory.cooldown == 0 && game.step() < LAST_ROOF_STRIKE && draw.below(8) == 0 {
            input.direction.horizontal = if other.x >= x {
                Horizontal::Right
            } else {
                Horizontal::Left
            };
            input.action = press();
            memory.cooldown = 120;
        }
    } else if grounded {
        let sides = [roof.left - 50 * PX, roof.right + 50 * PX];
        let takeoff = sides.into_iter().min_by_key(|&at| (at - x).abs()).unwrap();
        input.direction.horizontal = toward(x, takeoff);
        if (x - takeoff).abs() <= 30 * PX && memory.wait == 0 {
            input.jump = press();
            memory.wait = 8;
        }
    } else {
        input.jump = hold();
        let platform = game.platform_view();
        let off = x < platform.left || x > platform.right;
        if y < ROOF - 4 * PX || off {
            input.direction.horizontal = toward(x, middle);
        }
        // The second jump only beside the roof: above it, a press seen two steps late would jump
        // again from the roof just landed on.
        let beside = x + 14 * PX < roof.left || x - 14 * PX > roof.right;
        let short = beside && y > ROOF - 60 * PX;
        if !memory.doubled && memory.wait == 0 && p.vel.y >= 0 && (short || off) {
            input.jump = press();
            memory.doubled = true;
            memory.wait = 8;
        }
    }
    input
}

/// Slot 2 jumps under the roof; the others keep the middle of the platform.
fn floor_player(game: &LastStand, slot: usize, memory: &mut Memory, draw: &mut Draw) -> StepInput {
    let p = game.player_view(slot);
    let target = if slot == 2 {
        MIDDLE
    } else {
        (760 + 40 * (slot as i32 - 3)) * PX
    };
    let mut input = StepInput::default();
    input.direction.horizontal = toward(p.pos.x, target);
    let odds = if slot == 2 { 20 } else { 200 };
    if p.pos.y == FLOOR && p.vel.y == 0 && memory.wait == 0 && draw.below(odds) == 0 {
        input.jump = press();
        memory.wait = 30;
    } else if p.pos.y < FLOOR {
        input.jump = hold();
    }
    input
}

/// The final fight: everyone walks to the nearest one, stays off the edges and strikes.
fn brawler(game: &LastStand, slot: usize, memory: &mut Memory, draw: &mut Draw) -> StepInput {
    let platform = game.platform_view();
    let x = game.player_view(slot).pos.x;
    let nearest = (0..PLAYERS)
        .filter(|&s| s != slot && game.contender_view(s).eliminated_at == 0)
        .map(|s| game.player_view(s).pos.x - x)
        .min_by_key(|gap| gap.abs())
        .unwrap_or(0);
    let mut input = StepInput::default();
    input.direction.horizontal = if x < platform.left + 60 * PX {
        Horizontal::Right
    } else if x > platform.right - 60 * PX {
        Horizontal::Left
    } else if nearest >= 0 {
        Horizontal::Right
    } else {
        Horizontal::Left
    };
    if nearest.abs() < 80 * PX && memory.cooldown == 0 && draw.below(8) == 0 {
        input.action = press();
        memory.cooldown = 30;
    }
    if draw.below(90) == 0 {
        input.jump = press();
    }
    if draw.below(60) == 0 {
        input.parry = press();
    }
    input
}

/// The inputs of a whole round, `inputs[i][slot]`, and the step at which it is over.
fn pilot() -> (Vec<Vec<StepInput>>, usize) {
    let mut draw = Draw(PILOT_SEED);
    let mut game = new_game();
    let mut memory = [Memory::default(); PLAYERS];
    let mut inputs: Vec<Vec<StepInput>> = Vec::new();
    let mut over_at = None;
    while over_at.is_none_or(|over| inputs.len() < over + AFTER_OVER + MAX_PREDICTION + 1) {
        assert!(inputs.len() < MAX_STEPS, "the round is not over");
        let step_inputs: Vec<StepInput> = memory
            .iter_mut()
            .enumerate()
            .map(|(slot, memory)| {
                memory.wait = memory.wait.saturating_sub(1);
                memory.cooldown = memory.cooldown.saturating_sub(1);
                if game.step() >= BRAWL_FROM {
                    return brawler(&game, slot, memory, &mut draw);
                }
                let mut input = if slot < 2 {
                    roof_player(&game, slot, memory, &mut draw)
                } else {
                    floor_player(&game, slot, memory, &mut draw)
                };
                if draw.below(8) == 0 {
                    memory.up = !memory.up;
                }
                // Never on a strike, which would become a strike upwards.
                if memory.up && !input.action.pressed {
                    input.direction.vertical = Vertical::Up;
                }
                input
            })
            .collect();
        inputs.push(step_inputs);
        let received = inputs.len().checked_sub(INPUT_DELAY + 1).map_or_else(
            || vec![StepInput::default(); PLAYERS],
            |i| inputs[i].clone(),
        );
        game.advance(&received);
        if over_at.is_none() && game.round_view().over_at != 0 {
            over_at = Some(game.step() as usize);
        }
    }
    (inputs, over_at.unwrap())
}

/// The events of each step of the round played straight through, one bit per name of `EVENTS`.
fn events(received: &[Vec<StepInput>]) -> Vec<u32> {
    let mut game = new_game();
    // Players the roof vanished under, not yet back on the platform.
    let mut falling = [false; PLAYERS];
    received
        .iter()
        .map(|inputs| {
            let before: Vec<_> = (0..PLAYERS).map(|s| game.player_view(s)).collect();
            let roof = game.upper_floor_view(0);
            let over = game.round_view().over_at;
            game.advance(inputs);
            let t = game.step();
            let now = game.upper_floor_view(0);
            let mut bits = 0;
            let mut set = |event: usize, on: bool| bits |= u32::from(on) << event;
            for (slot, before) in before.iter().enumerate() {
                let p = game.player_view(slot);
                let c = game.contender_view(slot);
                let alive = c.eliminated_at == 0;
                let stood = before.pos.y == ROOF && before.vel.y == 0;
                set(0, now.is_some() && alive && p.pos.y == ROOF && p.vel.y == 0);
                set(1, roof.is_some() && c.hit_at == t && stood);
                set(
                    2,
                    alive
                        && p.pos.y == BUMP
                        && now.is_some_and(|r| {
                            p.pos.x + 14 * PX > r.left && p.pos.x - 14 * PX < r.right
                        }),
                );
                if alive && stood && roof.is_some() && now.is_none() {
                    falling[slot] = true;
                    set(4, true);
                }
                if falling[slot] && alive && p.pos.y == FLOOR && p.vel.y == 0 {
                    falling[slot] = false;
                    set(5, true);
                }
                set(6, c.eliminated_at == t);
                set(8, t == 600 && stood && p.pos.y == ROOF);
            }
            set(
                3,
                matches!((roof, now), (Some(a), Some(b)) if b.right - b.left < a.right - a.left),
            );
            set(7, over == 0 && game.round_view().over_at != 0);
            bits
        })
        .collect()
}

fn count(truth: &[u32]) -> [usize; EVENTS.len()] {
    std::array::from_fn(|event| {
        truth
            .iter()
            .filter(|&&bits| bits & (1 << event) != 0)
            .count()
    })
}

/// For each event, the rollbacks of `log` that replayed a step where it happens.
fn crossed(log: &StepLog, truth: &[u32]) -> [usize; EVENTS.len()] {
    let mut crossed = [0; EVENTS.len()];
    for rollback in log.rollbacks() {
        let from = rollback.from as usize - 1;
        let steps = truth.iter().skip(from).take(rollback.flags.len());
        let seen = steps.fold(0, |seen, bits| seen | bits);
        for (event, total) in crossed.iter_mut().enumerate() {
            *total += usize::from(seen & (1 << event) != 0);
        }
    }
    crossed
}

/// The changes of the roof that rollbacks must straddle: its first shrink and its end.
const STRADDLED: [u32; 2] = [600, 3000];

/// Rollbacks of `log` that replayed both the step before `step` and `step` itself.
fn straddling(log: &StepLog, step: u32) -> usize {
    log.rollbacks()
        .iter()
        .filter(|rollback| rollback.from < step && rollback.to >= step)
        .count()
}

fn named(counts: [usize; EVENTS.len()]) -> String {
    EVENTS
        .iter()
        .zip(counts)
        .map(|(name, count)| format!("{name}: {count}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn assert_all(counts: [usize; EVENTS.len()], context: &str) {
    for (name, count) in EVENTS.iter().zip(counts) {
        assert!(count > 0, "{context}: never \"{name}\" ({})", named(counts));
    }
    // The four shrinks of the roof, before it vanishes.
    assert!(
        counts[3] >= 4,
        "{context}: the roof shrank {} times",
        counts[3]
    );
}

#[test]
fn sync_test_passes_on_a_whole_round_under_the_hanging_roof() {
    let (mut inputs, over_at) = pilot();
    inputs.truncate(over_at + AFTER_OVER);
    let received = delayed(&inputs, INPUT_DELAY);
    let mut end = new_game();
    let sums = straight_sums(&mut end, &received);
    assert_eq!(end.ranking().len(), PLAYERS);
    let truth = events(&received);
    println!(
        "Hanging roof, {} steps, over at {over_at}, steps with each event: {}",
        inputs.len(),
        named(count(&truth))
    );
    assert_all(count(&truth), "Hanging roof");

    for check_distance in [2, 7] {
        let settings = SyncSettings {
            players: PLAYERS,
            check_distance,
            input_delay: INPUT_DELAY,
        };
        let context = format!("Hanging roof, {settings:?}");
        let (mut game, log) = Logged::new(new_game());
        let run = run_sync_test(&mut game, settings, &inputs)
            .unwrap_or_else(|failure| panic!("{context}: {failure:?}"));
        assert_not_idle(&run, settings, inputs.len(), &context);
        assert!(run.inputs == received, "{context}: inputs received");
        let wrong = run.sums.iter().zip(&sums).position(|(a, b)| a != b);
        assert_eq!(wrong, None, "{context}: first step with another sum");
        assert_eq!(run.sums.len(), inputs.len(), "{context}");
        assert_eq!(game.game, end, "{context}");
        // Shrinks are counted once per rollback here: only their presence is asked.
        let crossed = crossed(&log.borrow(), &truth);
        assert_all(crossed, &context);
        for step in STRADDLED {
            let straddling = straddling(&log.borrow(), step);
            assert!(straddling > 0, "{context}: nothing straddles step {step}");
        }
    }
}

#[test]
fn eight_sessions_stay_synchronized_over_a_whole_round_under_the_hanging_roof() {
    let context = "Hanging roof, delay 4, jitter 2, loss 5 %";
    let (mut inputs, over_at) = pilot();
    let checked = over_at + AFTER_OVER;
    let target = checked + MAX_PREDICTION;
    inputs.truncate(target + 1);
    let expected = delayed(&inputs, INPUT_DELAY);
    let sums = straight_sums(&mut new_game(), &expected);
    let truth = events(&expected[..checked]);

    let link = LinkSettings {
        // More than the input delay of 2 frames, so that rollbacks replay several steps.
        delay_tours: 4,
        jitter_tours: 2,
        loss_percent: 5,
    };
    let quiet = LinkSettings {
        loss_percent: 0,
        ..link
    };
    let mut group = Group::new(new_game(), PLAYERS, inputs, quiet, MESH_SEED);
    group.synchronize(SYNC_TOURS);
    group.mesh.set_defaults(link).unwrap();
    group.play_until(target as u32, DEADLINE);

    group.assert_confirmed(
        GameSetup::LastStand { arena: ARENA },
        GAME_SEED,
        (&expected, &sums),
        checked,
        context,
    );
    let mut totals = [0; EVENTS.len()];
    for (slot, side) in group.sides.iter().enumerate() {
        assert!(side.stats.rollbacks > 0, "{context}: side {slot}");
        assert!(group.divergent_steps(slot, &sums[..checked]) > 0);
        let crossed = crossed(&side.log.borrow(), &truth);
        for (total, count) in totals.iter_mut().zip(crossed) {
            *total += count;
        }
        println!("{context}, side {slot}: {:?}", side.stats);
    }
    assert!(group.link_totals().lost > 0, "{context}: no message lost");
    println!(
        "{context}: {checked} steps checked, {:?}; rollbacks through each event: {}",
        group.link_totals(),
        named(totals)
    );
    assert_all(totals, context);
    for step in STRADDLED {
        let total: usize = group
            .sides
            .iter()
            .map(|side| straddling(&side.log.borrow(), step))
            .sum();
        println!("{context}: {total} rollbacks straddle step {step}");
        assert!(total > 0, "{context}: nothing straddles step {step}");
    }
}
