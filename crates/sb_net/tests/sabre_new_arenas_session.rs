//! Les arènes du Sabre ajoutées après Les Corniches, sous GGRS (spec 016, critère 17) : un test
//! par arène.
//!
//! Une partie en deux temps, jouée par un pilote qui lit une partie jouée d'une traite recevant les
//! entrées avec le délai de la session :
//!
//! 1. les deux joueurs se promènent aux entrées tirées, sans attaquer : ils se tiennent sur chaque
//!    étage et se suspendent dessous, et les murs se ferment jusqu'au bout ;
//! 2. ils se battent jusqu'à la fin du match.
//!
//! La partie passe sous une `SyncTestSession` (retours en arrière de 2 et de 7 images), puis entre
//! deux `DuelSession` en mémoire (retard, gigue, 5 % de perte). Ce qui arrive est lu dans la partie
//! jouée d'une traite ; la session de test rejoue tous ces pas, et des rollbacks entre les deux
//! machines doivent traverser ce qui dure (100 pas et plus).

mod common;

use std::time::Duration;

use common::Draw;
use common::duel::{Behaviour, Duel};
use common::sync::{SyncSettings, assert_not_idle, delayed, run_sync_test, straight_sums};
use sb_net::transport::memory::LinkSettings;
use sb_net::{INPUT_DELAY, MAX_PREDICTION};
use sb_replay::GameSetup;
use sb_sim::{
    BODY_HEIGHT, BODY_WIDTH, Button, Horizontal, MatchPhase, MiniGame, Pose, Rect, Sabre,
    SabreArenaId, StepInput, UNITS_PER_PIXEL, Vertical,
};

const GAME_SEED: u64 = 0x5eed_0165;
const LINK_SEED: u64 = 0x0016_0057;
const PLAYERS: usize = Sabre::PLAYERS;
const MAX_STEPS: usize = 20_000;
/// Seeds of the pilot tried.
const SEEDS: u64 = 100;
const AFTER_OVER: usize = 60;
const DEADLINE: Duration = Duration::from_secs(300);
const SYNC_TOURS: usize = 200;
/// Advance of the walls when they are closed, in steps.
const WALLS_CLOSED: u16 = 600;
const PX: i32 = UNITS_PER_PIXEL;

/// Drawn moves without any button of the fight: each draw is held from 1 to 30 steps.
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
    *left -= 1;
    input
}

/// Chases the other one, jumps up to it, strikes within reach.
fn fight(draw: &mut Draw, game: &Sabre, slot: usize) -> StepInput {
    let me = game.player_view(slot).pos;
    let other = game.player_view(1 - slot).pos;
    let mut input = StepInput::default();
    if (other.x - me.x).abs() > 60 * PX || draw.below(3) == 0 {
        input.direction.horizontal = if other.x > me.x {
            Horizontal::Right
        } else {
            Horizontal::Left
        };
    }
    input.jump = Button {
        pressed: draw.below(40) == 0,
        held: true,
    };
    input.action.pressed = draw.below(8) == 0;
    input
}

/// The inputs of the game, `inputs[i][slot]`, and the step at which the match is over.
fn pilot(arena: SabreArenaId, seed: u64) -> (Vec<Vec<StepInput>>, usize) {
    let mut draw = Draw(seed);
    let mut game = Sabre::in_arena(PLAYERS, GAME_SEED, arena);
    let mut last = [StepInput::default(); PLAYERS];
    let mut left = [0u32; PLAYERS];
    let mut calm = true;
    let mut inputs: Vec<Vec<StepInput>> = Vec::new();
    let mut over_at = None;
    while over_at.is_none_or(|over| inputs.len() < over + AFTER_OVER + MAX_PREDICTION + 1) {
        assert!(inputs.len() < MAX_STEPS, "the match is not over");
        calm &= game.walls_view().advance_steps < WALLS_CLOSED;
        for slot in 0..PLAYERS {
            last[slot] = if calm {
                wander(&mut draw, last[slot], &mut left[slot])
            } else {
                fight(&mut draw, &game, slot)
            };
        }
        inputs.push(last.to_vec());
        let received = inputs.len().checked_sub(INPUT_DELAY + 1).map_or_else(
            || vec![StepInput::default(); PLAYERS],
            |i| inputs[i].clone(),
        );
        game.advance(&received);
        if over_at.is_none() && game.match_view().phase == MatchPhase::Over {
            over_at = Some(game.step() as usize);
        }
    }
    (inputs, over_at.unwrap())
}

/// What happens at each step of the game played straight through: a list of names, without order.
fn events(arena: SabreArenaId, received: &[Vec<StepInput>]) -> Vec<Vec<String>> {
    let mut game = Sabre::in_arena(PLAYERS, GAME_SEED, arena);
    let beside = |x: i32, solid: &Rect| x > solid.min.x && x < solid.max.x;
    received
        .iter()
        .map(|inputs| {
            let before: Vec<_> = (0..PLAYERS).map(|s| game.player_view(s)).collect();
            let (advance, round) = (game.walls_view().advance_steps, game.match_view().round);
            game.advance(inputs);
            let walls = game.walls_view();
            let mut seen = Vec::new();
            for (slot, before) in before.iter().enumerate() {
                let p = game.player_view(slot);
                for (k, solid) in game.inner_solids().iter().enumerate() {
                    if !beside(p.pos.x, solid) {
                        continue;
                    }
                    if p.pos.y == solid.min.y && p.vel.y == 0 {
                        seen.push(format!("stands on solid {k}"));
                    }
                    if p.pose == Pose::Ceiling && p.pos.y == solid.max.y + BODY_HEIGHT {
                        seen.push(format!("hangs under solid {k}"));
                    }
                }
                let half = BODY_WIDTH / 2;
                if walls.advance_steps > advance
                    && before.pos.x != p.pos.x
                    && (p.pos.x - half == walls.left || p.pos.x + half == walls.right)
                {
                    seen.push("a wall pushes a player".to_owned());
                }
                if game.fighter_view(slot).hit_at == game.step() {
                    seen.push("touch".to_owned());
                }
            }
            if walls.advance_steps == WALLS_CLOSED && advance < WALLS_CLOSED {
                seen.push("walls closed to the end".to_owned());
            }
            if walls.advance_steps > advance {
                seen.push("the walls advance".to_owned());
            }
            if game.match_view().round > round {
                seen.push("new round".to_owned());
            }
            seen
        })
        .collect()
}

/// Every event asked of `arena`: each inner solid used on both sides, the walls, the fight.
fn asked(arena: SabreArenaId) -> Vec<String> {
    let mut asked: Vec<String> = [
        "a wall pushes a player",
        "touch",
        "the walls advance",
        "walls closed to the end",
        "new round",
    ]
    .map(str::to_owned)
    .to_vec();
    for k in 0..arena.data().inner.len() {
        asked.push(format!("stands on solid {k}"));
        asked.push(format!("hangs under solid {k}"));
    }
    asked
}

/// The first drawn game in which everything asked of `arena` happens, and its seed.
fn full_game(arena: SabreArenaId) -> (Vec<Vec<StepInput>>, usize) {
    for seed in 0..SEEDS {
        let (inputs, over_at) = pilot(arena, seed);
        let truth = events(arena, &delayed(&inputs[..over_at], INPUT_DELAY));
        let happens = |event: &String| truth.iter().any(|seen| seen.contains(event));
        if asked(arena).iter().all(happens) {
            println!("{arena:?}: seed {seed}");
            return (inputs, over_at);
        }
    }
    panic!("{arena:?}: no full game in {SEEDS} seeds");
}

fn stays_synchronized(arena: SabreArenaId) {
    let (inputs, over_at) = full_game(arena);
    let checked = over_at + AFTER_OVER;
    let target = checked + MAX_PREDICTION;
    let new_game = || Sabre::in_arena(PLAYERS, GAME_SEED, arena);

    let played = &inputs[..checked];
    let received = delayed(played, INPUT_DELAY);
    let truth = events(arena, &received);
    let mut end = new_game();
    let sums = straight_sums(&mut end, &received);
    for event in asked(arena) {
        let count = truth.iter().filter(|seen| seen.contains(&event)).count();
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

    let context = format!("{arena:?}, delay 5, jitter 2, loss 5 %");
    let inputs = inputs[..=target].to_vec();
    let expected = delayed(&inputs, INPUT_DELAY);
    let sums = straight_sums(&mut new_game(), &expected);
    let link = LinkSettings {
        // Well over the input delay of 2 frames: rollbacks of several steps.
        delay_tours: 5,
        jitter_tours: 2,
        loss_percent: 0,
    };
    let mut duel = Duel::new(new_game(), inputs, link, LINK_SEED);
    duel.synchronize(SYNC_TOURS);
    duel.link.set_settings(LinkSettings {
        loss_percent: 5,
        ..link
    });
    duel.play_until(target as u32, DEADLINE, |_| [Behaviour::Play; 2]);
    duel.assert_confirmed_steps(&expected[..checked], &sums[..checked], &context);
    duel.assert_confirmed_replays(
        GameSetup::Sabre { arena },
        GAME_SEED,
        (&expected, &sums),
        checked,
        true,
        &context,
    );
    assert!(duel.link.stats().lost > 0, "{context}: no message lost");
    let rollbacks: Vec<_> = duel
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
        // The rollbacks of a session depend a little on the clock of the machine: only what lasts is
        // asked of them. The sync test replays every step.
        let steps = truth.iter().filter(|seen| seen.contains(&event)).count();
        assert!(
            crossed > 0 || steps < 100,
            "{context}: no rollback through \"{event}\""
        );
    }
}

#[test]
fn the_dojo_stays_synchronized() {
    stays_synchronized(SabreArenaId::Dojo);
}

#[test]
fn the_well_stays_synchronized() {
    stays_synchronized(SabreArenaId::Well);
}
