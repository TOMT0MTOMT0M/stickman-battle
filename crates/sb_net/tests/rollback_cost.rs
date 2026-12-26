//! Coût du rollback (spec 002, critère 13), mesuré à 8 joueurs sur le bac à sable, à 2 joueurs
//! sur le Duel au sabre (spec 003, critère 41) et à 8 joueurs sur Last Stand (spec 006,
//! critère 28, tâche 23), avec `apply_requests` et de vraies
//! `GameStateCell`, sur un jeu déjà en mouvement (10 s d'entrées tirées) :
//!
//! - un rollback complet, comme GGRS l'envoie avec `max_prediction` de 8 : 1 chargement, puis
//!   9 pas, avec une sauvegarde avant chacun sauf le premier (8 sauvegardes). C'est le pire cas
//!   de GGRS en début de session ; ensuite, il rejoue 8 pas au plus : la mesure est un majorant,
//!   prise sur un état et des entrées toujours les mêmes, donc avec des caches chauds ;
//! - une image sans rollback : 1 sauvegarde et 1 pas. C'est le chemin où `apply_requests` clone
//!   le jeu une fois de plus pour pouvoir le remettre en cas d'erreur (ADR 0007).
//!
//! Médiane sur 1 000 répétitions : le bac à sable dans l'arène et sur la piste, le Sabre, puis
//! Last Stand. La limite ne porte que sur la médiane, qu'une machine occupée par autre chose
//! déplace peu ; le 10e et le 90e centile, affichés à côté, disent si la mesure a été dérangée.
//! En release, chaque médiane doit rester sous 2 ms (H), un huitième d'une image de 16,7 ms ; en
//! debug, le test mesure et affiche sans limite. Le Sabre a la même limite (spec 003,
//! critère 41) : 10 s d'entrées tirées l'ont mis en combat au début de la mesure, phase où le kit
//! tourne. Last Stand aussi (spec 006, critère 28) : 10 s d'une manche du pilote l'ont mené au
//! premier rétrécissement, les 8 joueurs encore en jeu, dont la moitié au moins frappe, charge ou
//! pare ; les 9 pas rejoués contiennent une projection. Les mesures sont sur une ligne qui commence
//! par `rollback-cost:`, visible avec `cargo test -p sb_net --test rollback_cost -- --nocapture`.
//!
//! Seul ce test est dans ce fichier : `cargo test` lance les fichiers de test l'un après
//! l'autre, donc aucun autre test de `sb_net` ne tourne pendant la mesure. L'horloge est permise
//! ici : c'est un test de `sb_net`, pas de `sb_sim`. Les durées sont des nanosecondes entières.

mod common;

use std::time::Instant;

use common::last_stand::round::{Event, events, round_inputs};
use common::{DRAWN_SEED, advance, drawn_inputs, load, save};
use ggrs::{Frame, GameStateCell, GgrsRequest};
use sb_net::{MAX_PREDICTION, Request, apply_requests};
use sb_sim::{
    ArenaId, ContenderAction, LastStand, MAX_PLAYERS, MatchPhase, MiniGame, Sabre, Sandbox,
    StepInput,
};

const GAME_SEED: u64 = 0x5eed_0013;

/// Steps played before the measure, so that the stickmen are moving: 10 s.
const WARM_UP_STEPS: usize = 600;

/// Steps of inputs a measure needs.
const STEPS: usize = WARM_UP_STEPS + MAX_PREDICTION + 1 + REPETITIONS;

/// Seed of the pilot of Last Stand: chosen among the first 2 000 for a state at the end of the warm
/// up as busy as the test requires. 1825 since the parry window of 14 steps (`SIM_VERSION` 11): with
/// 47, no player acted any more. 7 of the 8 players act, two knockbacks in the replayed steps.
const PILOT_SEED: u64 = 1825;

/// Repetitions of each measure; the median is kept.
const REPETITIONS: usize = 1000;

/// Highest median of each measure in release, in nanoseconds (H): 2 ms, an eighth of a frame.
const MAX_MEDIAN_NANOS: u128 = 2_000_000;

fn frame(step: usize) -> Frame {
    Frame::try_from(step).unwrap()
}

/// Median of a measure and its 10th and 90th percentiles, in nanoseconds.
struct Spread {
    median: u128,
    low: u128,
    high: u128,
}

impl Spread {
    fn of(mut durations: Vec<u128>) -> Self {
        durations.sort_unstable();
        let at = |tenths: usize| durations[durations.len() * tenths / 10];
        Spread {
            median: at(5),
            low: at(1),
            high: at(9),
        }
    }
}

impl std::fmt::Display for Spread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} us (10th to 90th percentile {} to {} us)",
            micros(self.median),
            micros(self.low),
            micros(self.high)
        )
    }
}

/// `nanos` written in microseconds, with three decimals, without floating point.
fn micros(nanos: u128) -> String {
    format!("{}.{:03}", nanos / 1000, nanos % 1000)
}

/// Runs `requests` on `game` and returns how long `apply_requests` took, in nanoseconds.
fn timed<G: MiniGame + 'static>(game: &mut G, players: usize, requests: Vec<Request<G>>) -> u128 {
    let start = Instant::now();
    apply_requests(game, players, requests).unwrap();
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

/// Durations of a full rollback and of a frame without rollback on the game `new_game` makes for
/// `players` players, played with `inputs` (`STEPS` steps). Returns the game at the start of the
/// measure, for checks.
fn measure<G>(
    new_game: impl Fn() -> G,
    players: usize,
    inputs: &[Vec<StepInput>],
    context: &str,
) -> (Spread, Spread, G)
where
    G: MiniGame + PartialEq + std::fmt::Debug + 'static,
{
    assert_eq!(inputs.len(), STEPS, "{context}");
    let mut reference = new_game();
    for step_inputs in &inputs[..WARM_UP_STEPS + MAX_PREDICTION + 1] {
        reference.advance(step_inputs);
    }

    let mut game = new_game();
    for step_inputs in &inputs[..WARM_UP_STEPS] {
        apply_requests(&mut game, players, vec![advance(step_inputs)]).unwrap();
    }
    let warm = game.clone();
    let cells: Vec<GameStateCell<G>> = (0..=MAX_PREDICTION)
        .map(|_| GameStateCell::default())
        .collect();
    let from = WARM_UP_STEPS;
    let first_save = save(&cells[from % cells.len()], frame(from));
    apply_requests(&mut game, players, vec![first_save]).unwrap();

    // The measured rollback is the one GGRS sends: 1 load, 8 saves, 9 steps.
    let requests = rollback_requests(&cells, from, inputs);
    let count = |kind: fn(&Request<G>) -> bool| requests.iter().filter(|r| kind(r)).count();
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
            let requests = rollback_requests(&cells, from, inputs);
            timed(&mut game, players, requests)
        })
        .collect();
    assert_eq!(game, reference, "{context}: the rollback replays the game");

    // Frames without rollback, one after the other, from where the rollback ended.
    let frames: Vec<u128> = (0..REPETITIONS)
        .map(|_| {
            let step = game.step() as usize;
            let requests = vec![
                save(&cells[step % cells.len()], frame(step)),
                advance(&inputs[step]),
            ];
            timed(&mut game, players, requests)
        })
        .collect();
    assert_eq!(game.step() as usize, STEPS);

    (Spread::of(rollbacks), Spread::of(frames), warm)
}

/// Prints the measures of `context` and, in release, holds them under the limit.
fn report(context: &str, profile: &str, rollback: &Spread, frame: &Spread) {
    println!(
        "rollback-cost: {context}, {profile}, median of {REPETITIONS}: rollback (1 load, \
         8 saves, 9 steps) {rollback}, frame without rollback (1 save, 1 step) {frame}"
    );
    if !cfg!(debug_assertions) {
        for (what, nanos) in [("rollback", rollback.median), ("frame", frame.median)] {
            assert!(
                nanos < MAX_MEDIAN_NANOS,
                "{context}: median of a {what}: {} us, limit {} us",
                micros(nanos),
                micros(MAX_MEDIAN_NANOS)
            );
        }
    }
}

// Spec 002, critère 13 : coût d'un rollback complet et d'une image sans rollback, à 8 joueurs
// sur le bac à sable. Spec 003, critère 41 : le même coût, avec la même limite, sur le Sabre.
// Spec 006, critère 28 : de même sur Last Stand à 8 joueurs.
#[test]
fn a_rollback_of_8_frames_costs_less_than_2_ms() {
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    for arena in [ArenaId::TestArena, ArenaId::TestTrack] {
        let context = format!("{arena:?}, {MAX_PLAYERS} players");
        let new_game = || Sandbox::new(MAX_PLAYERS, GAME_SEED, arena);
        let inputs = drawn_inputs(DRAWN_SEED, MAX_PLAYERS, STEPS);
        let (rollback, frame, _) = measure(new_game, MAX_PLAYERS, &inputs, &context);
        report(&context, profile, &rollback, &frame);
    }

    let players = Sabre::PLAYERS;
    let context = format!("Sabre, {players} players");
    let inputs = drawn_inputs(DRAWN_SEED, players, STEPS);
    let new_game = || Sabre::new(players, GAME_SEED);
    let (rollback, frame, warm) = measure(new_game, players, &inputs, &context);
    // Le rollback mesuré part d'un état en combat, phase où le kit et les règles du Sabre
    // tournent ; rien ne garantit que chacun des 9 pas rejoués y reste (une touche ouvre un arrêt
    // sur image).
    assert_eq!(warm.match_view().phase, MatchPhase::Fighting, "{context}");
    report(&context, profile, &rollback, &frame);

    let players = MAX_PLAYERS;
    let context = format!("Last Stand, {players} players");
    let (inputs, _) = round_inputs(players, GAME_SEED, PILOT_SEED, 0, 0, STEPS);
    let new_game = || LastStand::new(players, GAME_SEED);
    let (rollback, frame, warm) = measure(new_game, players, &inputs, &context);
    // Le rollback mesuré est chargé : 8 joueurs en jeu, la moitié en action, le premier
    // rétrécissement et une projection dans les pas rejoués.
    assert!(busy(&warm, &inputs), "{context}: {warm:?}");
    report(&context, profile, &rollback, &frame);
}

/// Whether the rollback measured from `warm` is a heavy one: the 8 players in play, half of them
/// striking, charging or parrying, a knockback in the replayed steps.
fn busy(warm: &LastStand, inputs: &[Vec<StepInput>]) -> bool {
    let players = warm.player_count();
    let acting = (0..players)
        .filter(|&slot| warm.contender_view(slot).action != ContenderAction::Neutral)
        .count();
    let mut game = warm.clone();
    let mut seen = 0;
    for step in &inputs[WARM_UP_STEPS..=WARM_UP_STEPS + MAX_PREDICTION] {
        game.advance(step);
        seen |= events(&game);
    }
    usize::from(game.round_view().in_play) == players
        && acting * 2 >= players
        && seen & Event::Knockback.mask() != 0
}
