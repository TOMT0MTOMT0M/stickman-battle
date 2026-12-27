//! Les arènes de Last Stand ajoutées après Le Toit suspendu, sous GGRS à 8 joueurs (spec 016,
//! critère 17) : un test par arène.
//!
//! Une manche en deux temps, jouée par un pilote qui lit une partie jouée d'une traite recevant les
//! entrées avec le délai de la session :
//!
//! 1. tout le monde se promène aux entrées tirées, ramené vers le milieu près des bouts, avec
//!    quelques coups : chaque sol sert, et des sols disparaissent sous des joueurs ;
//! 2. après le dernier palier, tout le monde se bat jusqu'à la fin de la manche.
//!
//! La manche passe sous une `SyncTestSession` (retours en arrière de 2 et de 7 images), puis entre
//! 8 `GroupSession` en mémoire (retard, gigue, 5 % de perte). Ce qui arrive est lu dans la partie
//! jouée d'une traite ; la session de test rejoue tous ces pas, et des rollbacks entre les machines
//! doivent traverser ce qui dure (100 pas et plus) et chaque palier.

mod common;

use std::time::Duration;

use common::Draw;
use common::group::Group;
use common::sync::{SyncSettings, assert_not_idle, delayed, run_sync_test, straight_sums};
use sb_net::transport::memory::LinkSettings;
use sb_net::{INPUT_DELAY, MAX_PREDICTION};
use sb_replay::GameSetup;
use sb_sim::{
    BODY_WIDTH, Button, Horizontal, LastStand, LastStandArenaId, MiniGame, Rect, StepInput,
    UNITS_PER_PIXEL, Vertical,
};

const GAME_SEED: u64 = 0x5eed_0166;
const MESH_SEED: u64 = 0x0016_0068;
const PLAYERS: usize = 8;
const MAX_STEPS: usize = 12_000;
/// Seeds of the pilot tried.
const SEEDS: u64 = 100;
const AFTER_OVER: usize = 60;
const DEADLINE: Duration = Duration::from_secs(600);
const SYNC_TOURS: usize = 400;
/// Steps of the changes of the floors.
const CHANGES: [u32; 5] = [600, 1200, 1800, 2400, 3000];
/// Everyone fights from here on.
const BRAWL_FROM: u32 = 3120;
const PX: i32 = UNITS_PER_PIXEL;

/// The floors of `arena` at `step`.
fn floors(arena: LastStandArenaId, step: u32) -> &'static [Rect] {
    let stage = CHANGES.iter().filter(|&&at| at <= step).count();
    arena.data().floors[stage]
}

/// The horizontal direction that keeps `x` 60 px away from the ends that the next second leaves.
fn held_back(arena: LastStandArenaId, step: u32, x: i32) -> Option<Horizontal> {
    let next = floors(arena, step + 60);
    let left = next.iter().map(|r| r.min.x).min().unwrap();
    let right = next.iter().map(|r| r.max.x).max().unwrap();
    if x < left + 60 * PX {
        Some(Horizontal::Right)
    } else if x > right - 60 * PX {
        Some(Horizontal::Left)
    } else {
        None
    }
}

/// Drawn moves and a strike now and then: each draw is held from 1 to 30 steps.
fn wander(draw: &mut Draw, last: StepInput, left: &mut u32) -> StepInput {
    let mut input = last;
    if *left == 0 {
        *left = 1 + draw.below(30);
        input.direction.horizontal =
            [Horizontal::None, Horizontal::Left, Horizontal::Right][draw.below(3) as usize];
        input.direction.vertical =
            [Vertical::None, Vertical::Up, Vertical::Down][draw.below(3) as usize];
        let held = draw.below(3) != 0;
        input.jump = Button {
            pressed: held && !last.jump.held,
            held,
        };
    } else {
        input.jump.pressed = false;
    }
    input.action = Button {
        pressed: draw.below(150) == 0,
        held: false,
    };
    *left -= 1;
    input
}

/// Walks to the nearest one and strikes.
fn brawl(draw: &mut Draw, game: &LastStand, slot: usize) -> StepInput {
    let x = game.player_view(slot).pos.x;
    let nearest = (0..PLAYERS)
        .filter(|&s| s != slot && game.contender_view(s).eliminated_at == 0)
        .map(|s| game.player_view(s).pos.x - x)
        .min_by_key(|gap| gap.abs())
        .unwrap_or(0);
    let mut input = StepInput::default();
    input.direction.horizontal = if nearest >= 0 {
        Horizontal::Right
    } else {
        Horizontal::Left
    };
    input.action.pressed = nearest.abs() < 80 * PX && draw.below(8) == 0;
    input.jump = Button {
        pressed: draw.below(90) == 0,
        held: true,
    };
    input
}

/// The inputs of a whole round, `inputs[i][slot]`, and the step at which it is over.
fn pilot(arena: LastStandArenaId, seed: u64) -> (Vec<Vec<StepInput>>, usize) {
    let mut draw = Draw(seed);
    let mut game = LastStand::in_arena(PLAYERS, GAME_SEED, arena);
    let mut last = [StepInput::default(); PLAYERS];
    let mut left = [0u32; PLAYERS];
    let mut up = [false; PLAYERS];
    let mut inputs: Vec<Vec<StepInput>> = Vec::new();
    let mut over_at = None;
    while over_at.is_none_or(|over| inputs.len() < over + AFTER_OVER + MAX_PREDICTION + 1) {
        assert!(inputs.len() < MAX_STEPS, "the round is not over");
        let step = game.step();
        let step_inputs: Vec<StepInput> = (0..PLAYERS)
            .map(|slot| {
                let mut input = if step < BRAWL_FROM {
                    last[slot] = wander(&mut draw, last[slot], &mut left[slot]);
                    last[slot]
                } else {
                    brawl(&mut draw, &game, slot)
                };
                if let Some(back) = held_back(arena, step, game.player_view(slot).pos.x) {
                    input.direction.horizontal = back;
                }
                // Out of the strikes, Up moves nobody: it only makes the predictions wrong, so that
                // rollbacks go through every part of the round.
                up[slot] ^= draw.below(4) == 0;
                if input.direction.vertical != Vertical::Down && !input.action.pressed {
                    input.direction.vertical = if up[slot] {
                        Vertical::Up
                    } else {
                        Vertical::None
                    };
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

/// The floor of `floors` on which a body with its feet at (`x`, `y`) stands, by its rank.
fn under(floors: &[Rect], x: i32, y: i32) -> Option<usize> {
    let half = BODY_WIDTH / 2;
    floors
        .iter()
        .position(|r| y == r.min.y && x + half > r.min.x && x - half < r.max.x)
}

/// What happens at each step of the round played straight through: a list of names.
fn events(arena: LastStandArenaId, received: &[Vec<StepInput>]) -> Vec<Vec<String>> {
    let mut game = LastStand::in_arena(PLAYERS, GAME_SEED, arena);
    received
        .iter()
        .map(|inputs| {
            let before: Vec<_> = (0..PLAYERS).map(|s| game.player_view(s)).collect();
            let was = floors(arena, game.step());
            let over = game.round_view().over_at;
            game.advance(inputs);
            let step = game.step();
            let now = floors(arena, step);
            let mut seen = Vec::new();
            for (slot, before) in before.iter().enumerate() {
                let p = game.player_view(slot);
                let c = game.contender_view(slot);
                if c.eliminated_at == step {
                    seen.push("elimination".to_owned());
                }
                if c.eliminated_at != 0 {
                    continue;
                }
                let stood = (before.vel.y == 0)
                    .then(|| under(was, before.pos.x, before.pos.y))
                    .flatten();
                let stands = (p.vel.y == 0)
                    .then(|| under(now, p.pos.x, p.pos.y))
                    .flatten();
                if let Some(floor) = stands {
                    seen.push(format!("stands on floor {floor}"));
                }
                if c.hit_at == step {
                    seen.push("hit".to_owned());
                    if stood.is_some_and(|floor| floor > 0) {
                        seen.push("hit on another floor than the main one".to_owned());
                    }
                }
                if was.len() != now.len()
                    && stood.is_some()
                    && under(now, before.pos.x, before.pos.y).is_none()
                {
                    seen.push("a floor vanishes under a player".to_owned());
                }
            }
            if over == 0 && game.round_view().over_at != 0 {
                seen.push("end of the round".to_owned());
            }
            seen
        })
        .collect()
}

/// Every event asked of `arena`. A floor covered by another one is never stood on.
fn asked(arena: LastStandArenaId) -> Vec<String> {
    let mut asked: Vec<String> = [
        "hit",
        "hit on another floor than the main one",
        "a floor vanishes under a player",
        "elimination",
        "end of the round",
    ]
    .map(str::to_owned)
    .to_vec();
    let first = arena.data().floors[0];
    for (k, floor) in first.iter().enumerate() {
        let covered = first
            .iter()
            .any(|r| r.max.y == floor.min.y && r.min.x < floor.max.x && floor.min.x < r.max.x);
        if !covered {
            asked.push(format!("stands on floor {k}"));
        }
    }
    asked
}

/// The first drawn round in which everything asked of `arena` happens.
fn full_round(arena: LastStandArenaId) -> (Vec<Vec<StepInput>>, usize) {
    for seed in 0..SEEDS {
        let (inputs, over_at) = pilot(arena, seed);
        let truth = events(arena, &delayed(&inputs[..over_at], INPUT_DELAY));
        let happens = |event: &String| truth.iter().any(|seen| seen.contains(event));
        if over_at > BRAWL_FROM as usize && asked(arena).iter().all(happens) {
            println!("{arena:?}: seed {seed}");
            return (inputs, over_at);
        }
    }
    panic!("{arena:?}: no full round in {SEEDS} seeds");
}

fn stays_synchronized(arena: LastStandArenaId) {
    let (inputs, over_at) = full_round(arena);
    let checked = over_at + AFTER_OVER;
    let target = checked + MAX_PREDICTION;
    let new_game = || LastStand::in_arena(PLAYERS, GAME_SEED, arena);

    let played = &inputs[..checked];
    let received = delayed(played, INPUT_DELAY);
    let truth = events(arena, &received);
    let mut end = new_game();
    let sums = straight_sums(&mut end, &received);
    let steps_with = |event: &String| truth.iter().filter(|seen| seen.contains(event)).count();
    for event in asked(arena) {
        let count = steps_with(&event);
        println!("{arena:?}, over at {over_at}: {event}: {count} steps");
        assert!(count > 0, "{arena:?}: never \"{event}\"");
    }

    for check_distance in [2, 7] {
        let settings = SyncSettings {
            players: PLAYERS,
            check_distance,
            input_delay: INPUT_DELAY,
        };
        let context = format!("{arena:?}, {settings:?}");
        let mut game = new_game();
        let run = run_sync_test(&mut game, settings, played)
            .unwrap_or_else(|failure| panic!("{context}: {failure:?}"));
        assert_not_idle(&run, settings, played.len(), &context);
        assert!(run.inputs == received, "{context}: inputs received");
        assert!(run.sums == sums, "{context}: sums");
        assert_eq!(game, end, "{context}");
    }

    let context = format!("{arena:?}, delay 4, jitter 2, loss 5 %");
    let inputs = inputs[..=target].to_vec();
    let expected = delayed(&inputs, INPUT_DELAY);
    let sums = straight_sums(&mut new_game(), &expected);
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
        GameSetup::LastStand { arena },
        GAME_SEED,
        (&expected, &sums),
        checked,
        &context,
    );
    assert!(group.link_totals().lost > 0, "{context}: no message lost");
    let rollbacks: Vec<_> = group
        .sides
        .iter()
        .flat_map(|side| side.log.borrow().rollbacks())
        .collect();
    for event in asked(arena) {
        let crossed = rollbacks
            .iter()
            .filter(|rollback| {
                truth
                    .iter()
                    .skip(rollback.from as usize - 1)
                    .take(rollback.flags.len())
                    .any(|seen| seen.contains(&event))
            })
            .count();
        println!("{context}: {crossed} rollbacks through \"{event}\"");
        assert!(
            crossed > 0 || steps_with(&event) < 100,
            "{context}: no rollback through \"{event}\""
        );
    }
    for change in CHANGES {
        let straddling = rollbacks
            .iter()
            .filter(|rollback| rollback.from < change && rollback.to >= change)
            .count();
        assert!(straddling > 0, "{context}: nothing straddles step {change}");
    }
}

#[test]
fn the_bleachers_stay_synchronized() {
    stays_synchronized(LastStandArenaId::Bleachers);
}

#[test]
fn the_stairs_stay_synchronized() {
    stays_synchronized(LastStandArenaId::Stairs);
}
