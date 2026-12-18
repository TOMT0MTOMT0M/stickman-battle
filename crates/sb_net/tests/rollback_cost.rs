//! Coût du rollback (spec 002, critère 13), mesuré à 8 joueurs avec `apply_requests` et de
//! vraies `GameStateCell`, sur un jeu déjà en mouvement (10 s d'entrées tirées) :
//!
//! - un rollback complet, comme GGRS l'envoie avec `max_prediction` de 8 : 1 chargement, puis
//!   9 pas, avec une sauvegarde avant chacun sauf le premier (8 sauvegardes). C'est le pire cas
//!   de GGRS en début de session ; ensuite, il rejoue 8 pas au plus : la mesure est un majorant,
//!   prise sur un état et des entrées toujours les mêmes, donc avec des caches chauds ;
//! - une image sans rollback : 1 sauvegarde et 1 pas. C'est le chemin où `apply_requests` clone
//!   le jeu une fois de plus pour pouvoir le remettre en cas d'erreur (ADR 0007).
//!
//! Médiane sur 1 000 répétitions, dans l'arène et sur la piste. En release, chaque médiane doit
//! rester sous 2 ms (H), un huitième d'une image de 16,7 ms ; en debug, le test mesure et
//! affiche sans limite. Les mesures sont sur une ligne qui commence par `rollback-cost:`,
//! visible avec `cargo test -p sb_net --test rollback_cost -- --nocapture`.
//!
//! Seul ce test est dans ce fichier : `cargo test` lance les fichiers de test l'un après
//! l'autre, donc aucun autre test de `sb_net` ne tourne pendant la mesure. L'horloge est permise
//! ici : c'est un test de `sb_net`, pas de `sb_sim`. Les durées sont des nanosecondes entières.

mod common;

use std::time::Instant;

use common::{DRAWN_SEED, advance, drawn_inputs, load, save};
use ggrs::{Frame, GameStateCell, GgrsRequest};
use sb_net::{MAX_PREDICTION, Request, apply_requests};
use sb_sim::{ArenaId, MAX_PLAYERS, MiniGame, Sandbox, StepInput};

const GAME_SEED: u64 = 0x5eed_0013;

/// Steps played before the measure, so that the stickmen are moving: 10 s.
const WARM_UP_STEPS: usize = 600;

/// Repetitions of each measure; the median is kept.
const REPETITIONS: usize = 1000;

/// Highest median of each measure in release, in nanoseconds (H): 2 ms, an eighth of a frame.
const MAX_MEDIAN_NANOS: u128 = 2_000_000;

fn frame(step: usize) -> Frame {
    Frame::try_from(step).unwrap()
}

/// Median of `durations`, in nanoseconds.
fn median(mut durations: Vec<u128>) -> u128 {
    durations.sort_unstable();
    durations[durations.len() / 2]
}

/// `nanos` written in microseconds, with three decimals, without floating point.
fn micros(nanos: u128) -> String {
    format!("{}.{:03}", nanos / 1000, nanos % 1000)
}

/// Runs `requests` on `game` and returns how long `apply_requests` took, in nanoseconds.
fn timed<G: MiniGame + 'static>(game: &mut G, requests: Vec<Request<G>>) -> u128 {
    let start = Instant::now();
    apply_requests(game, MAX_PLAYERS, requests).unwrap();
    start.elapsed().as_nanos()
}

/// Requests of a full rollback from frame `from`: 1 load, 8 saves, 9 steps.
fn rollback_requests<G: MiniGame + 'static>(
    cells: &[GameStateCell<G>],
    from: usize,
    inputs: &[Vec<StepInput>],
) -> Vec<Request<G>> {
    let mut requests = vec![load(&cells[from % cells.len()], frame(from))];
    for step in from..=from + MAX_PREDICTION {
        if step > from {
            requests.push(save(&cells[step % cells.len()], frame(step)));
        }
        requests.push(advance(&inputs[step]));
    }
    requests
}

/// Median durations of a full rollback and of a frame without rollback, in nanoseconds.
fn measure(arena: ArenaId) -> (u128, u128) {
    let steps = WARM_UP_STEPS + MAX_PREDICTION + 1 + REPETITIONS;
    let inputs = drawn_inputs(DRAWN_SEED, MAX_PLAYERS, steps);
    let mut reference = Sandbox::new(MAX_PLAYERS, GAME_SEED, arena);
    for step_inputs in &inputs[..WARM_UP_STEPS + MAX_PREDICTION + 1] {
        reference.advance(step_inputs);
    }

    let mut game = Sandbox::new(MAX_PLAYERS, GAME_SEED, arena);
    for step_inputs in &inputs[..WARM_UP_STEPS] {
        apply_requests(&mut game, MAX_PLAYERS, vec![advance(step_inputs)]).unwrap();
    }
    let cells: Vec<GameStateCell<Sandbox>> = (0..=MAX_PREDICTION)
        .map(|_| GameStateCell::default())
        .collect();
    let from = WARM_UP_STEPS;
    let first_save = save(&cells[from % cells.len()], frame(from));
    apply_requests(&mut game, MAX_PLAYERS, vec![first_save]).unwrap();

    // The measured rollback is the one GGRS sends: 1 load, 8 saves, 9 steps.
    let requests = rollback_requests(&cells, from, &inputs);
    let count = |kind: fn(&Request<Sandbox>) -> bool| requests.iter().filter(|r| kind(r)).count();
    assert_eq!(count(|r| matches!(r, GgrsRequest::LoadGameState { .. })), 1);
    assert_eq!(
        count(|r| matches!(r, GgrsRequest::SaveGameState { .. })),
        MAX_PREDICTION
    );
    assert_eq!(
        count(|r| matches!(r, GgrsRequest::AdvanceFrame { .. })),
        MAX_PREDICTION + 1
    );

    // Each repetition loads the same frame and replays the same 9 steps.
    let rollbacks: Vec<u128> = (0..REPETITIONS)
        .map(|_| {
            let requests = rollback_requests(&cells, from, &inputs);
            timed(&mut game, requests)
        })
        .collect();
    assert_eq!(game, reference, "{arena:?}: the rollback replays the game");

    // Frames without rollback, one after the other, from where the rollback ended.
    let frames: Vec<u128> = (0..REPETITIONS)
        .map(|_| {
            let step = game.step() as usize;
            let requests = vec![
                save(&cells[step % cells.len()], frame(step)),
                advance(&inputs[step]),
            ];
            timed(&mut game, requests)
        })
        .collect();
    assert_eq!(game.step() as usize, steps);

    (median(rollbacks), median(frames))
}

// Critère 13 : coût d'un rollback complet et d'une image sans rollback, à 8 joueurs.
#[test]
fn a_rollback_of_8_frames_costs_less_than_2_ms() {
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    for arena in [ArenaId::TestArena, ArenaId::TestTrack] {
        let (rollback, frame) = measure(arena);
        println!(
            "rollback-cost: {arena:?}, {MAX_PLAYERS} players, {profile}, median of \
             {REPETITIONS}: rollback (1 load, 8 saves, 9 steps) {} us, frame without rollback \
             (1 save, 1 step) {} us",
            micros(rollback),
            micros(frame)
        );
        if !cfg!(debug_assertions) {
            for (what, nanos) in [("rollback", rollback), ("frame", frame)] {
                assert!(
                    nanos < MAX_MEDIAN_NANOS,
                    "{arena:?}: median of a {what}: {} us, limit {} us",
                    micros(nanos),
                    micros(MAX_MEDIAN_NANOS)
                );
            }
        }
    }
}
