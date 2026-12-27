//! Coût d'un rollback de 8 images sur les arènes à étages, à côté de l'arène plate du même jeu
//! (spec 016, critère 17), sur le modèle de `rollback_cost.rs` : un chargement, 9 pas, avec une
//! sauvegarde avant chacun sauf le premier, comme GGRS l'envoie avec `max_prediction` de 8.
//! Médiane sur 1 000 répétitions, sous 2 ms en release ; en debug, le test mesure sans limite.
//! Sabre à 2, Last Stand à 8.
//!
//! L'état mesuré n'est pas tiré d'une graine choisie à la main : le test prend le premier, parmi
//! des parties d'entrées tirées, qui est chargé. Sabre : en combat. Last Stand : les 8 en jeu, la
//! moitié en action, une projection dans les pas rejoués, et sur une arène à étages, un joueur sur
//! un étage (toit, gradin ou marche) ou la tête contre lui.
//!
//! Seul ce test est dans ce fichier, pour qu'aucun autre ne tourne pendant la mesure.

mod common;

use std::time::Instant;

use common::{DRAWN_SEED, advance, drawn_fight, drawn_inputs, load, save};
use ggrs::{Frame, GameStateCell};
use sb_net::{MAX_PREDICTION, Request, apply_requests};
use sb_sim::{
    BODY_HEIGHT, ContenderAction, LastStand, LastStandArenaId, MatchPhase, MiniGame, Sabre,
    SabreArenaId, StepInput,
};

const GAME_SEED: u64 = 0x5eed_0162;
const PLAYERS: usize = 8;
const REPETITIONS: usize = 1000;
const MAX_MEDIAN_NANOS: u128 = 2_000_000;
/// Steps played at least before a measure, as in `rollback_cost.rs`: 10 s.
const WARM_UP: usize = 600;
/// Steps of each fight searched after the warm up, and fights tried.
const FIGHT_STEPS: usize = 600;
const FIGHTS: u64 = 500;

fn frame(step: usize) -> Frame {
    Frame::try_from(step).unwrap()
}

/// Whether the steps replayed from `warm` make a heavy rollback.
fn busy(warm: &LastStand, replayed: &[Vec<StepInput>]) -> bool {
    let acting = (0..PLAYERS)
        .filter(|&slot| warm.contender_view(slot).action != ContenderAction::Neutral)
        .count();
    if acting * 2 < PLAYERS {
        return false;
    }
    let mut game = warm.clone();
    let mut hit = false;
    // The floors but the main platform: their heights are the same at every stage.
    let others = &warm.arena_id().data().floors[1][1..];
    let mut on_other = others.is_empty();
    for step in replayed {
        game.advance(step);
        for slot in 0..PLAYERS {
            hit |= game.contender_view(slot).hit_at == game.step();
            // Feet on one of them, or head against its underside (on the roof: 380 and 492 px).
            let y = game.player_view(slot).pos.y;
            on_other |= others
                .iter()
                .any(|floor| y == floor.min.y || y == floor.max.y + BODY_HEIGHT);
        }
    }
    hit && on_other && usize::from(game.round_view().in_play) == PLAYERS
}

/// The first fight of `arena` and the first step of it from which the replayed steps are busy.
/// Before the fight, everyone stands still for `WARM_UP` steps: the 8 are still in play, and the
/// first shrink is behind.
fn busy_state(arena: LastStandArenaId) -> (Vec<Vec<StepInput>>, usize) {
    let mut warm = LastStand::in_arena(PLAYERS, GAME_SEED, arena);
    let idle = vec![vec![StepInput::default(); PLAYERS]; WARM_UP];
    for step in &idle {
        warm.advance(step);
    }
    for seed in 0..FIGHTS {
        let fight = drawn_fight(seed, warm.clone(), PLAYERS, FIGHT_STEPS);
        let mut game = warm.clone();
        for from in 0..FIGHT_STEPS - MAX_PREDICTION - 1 {
            if busy(&game, &fight[from..=from + MAX_PREDICTION]) {
                return ([idle, fight].concat(), WARM_UP + from);
            }
            game.advance(&fight[from]);
        }
    }
    panic!("{arena:?}: no busy state in {FIGHTS} fights");
}

/// Measures a rollback from step `from` of `game` (never advanced), prints it, and in release
/// holds its median under the limit.
fn measure<G>(mut game: G, inputs: &[Vec<StepInput>], from: usize, context: &str)
where
    G: MiniGame + PartialEq + Clone + std::fmt::Debug + 'static,
{
    let players = inputs[0].len();
    let mut reference = game.clone();
    for step in &inputs[..=from + MAX_PREDICTION] {
        reference.advance(step);
    }
    for step in &inputs[..from] {
        game.advance(step);
    }
    let cells: Vec<GameStateCell<G>> = (0..=MAX_PREDICTION)
        .map(|_| GameStateCell::default())
        .collect();
    let cell = |step: usize| &cells[step % cells.len()];
    apply_requests(&mut game, players, vec![save(cell(from), frame(from))]).unwrap();

    let mut durations: Vec<u128> = (0..REPETITIONS)
        .map(|_| {
            let mut requests: Vec<Request<G>> = vec![load(cell(from), frame(from))];
            for (step, input) in inputs
                .iter()
                .enumerate()
                .skip(from)
                .take(MAX_PREDICTION + 1)
            {
                if step > from {
                    requests.push(save(cell(step), frame(step)));
                }
                requests.push(advance(input));
            }
            let start = Instant::now();
            apply_requests(&mut game, players, requests).unwrap();
            start.elapsed().as_nanos()
        })
        .collect();
    assert_eq!(game, reference, "{context}: the rollback replays the game");

    durations.sort_unstable();
    let at = |tenths: usize| durations[REPETITIONS * tenths / 10];
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    println!(
        "rollback-cost: {context}, {players} players, from step {from}, {profile}, median of \
         {REPETITIONS}: rollback (1 load, 8 saves, 9 steps) {} ns (10th to 90th percentile {} to \
         {} ns)",
        at(5),
        at(1),
        at(9)
    );
    if !cfg!(debug_assertions) {
        assert!(at(5) < MAX_MEDIAN_NANOS, "{context}: median {} ns", at(5));
    }
}

#[test]
fn a_rollback_of_8_frames_on_the_new_arenas_costs_less_than_2_ms() {
    let inputs = drawn_inputs(DRAWN_SEED, Sabre::PLAYERS, WARM_UP + FIGHT_STEPS);
    for arena in SabreArenaId::ALL {
        let new_game = || Sabre::in_arena(Sabre::PLAYERS, GAME_SEED, arena);
        let mut game = new_game();
        let mut from = 0;
        while from < WARM_UP || game.match_view().phase != MatchPhase::Fighting {
            game.advance(&inputs[from]);
            from += 1;
        }
        measure(new_game(), &inputs, from, &format!("Sabre {arena:?}"));
    }
    for arena in LastStandArenaId::ALL {
        let (inputs, from) = busy_state(arena);
        let game = LastStand::in_arena(PLAYERS, GAME_SEED, arena);
        measure(game, &inputs, from, &format!("Last Stand {arena:?}"));
    }
}
