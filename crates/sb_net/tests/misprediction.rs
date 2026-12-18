//! Prédiction fausse et correction, sans session GGRS dans la boucle (spec 002, critère 12).
//! `SyncTestSession` n'appelle jamais le prédicteur (ADR 0007) : ce test rejoue à la main ce
//! que vit un joueur local en ligne, avec les requêtes qu'une session P2P lui enverrait.
//!
//! Le joueur 0 est local : ses entrées sont toujours vraies. Les autres sont distants. À chaque
//! image, depuis le dernier pas confirmé `c` :
//!
//! - branche prédite : de 1 à 8 pas (nombre tiré, graine fixe), chacun précédé d'une
//!   sauvegarde ; les joueurs distants reçoivent, au statut `Predicted`, la prédiction de
//!   `HeldPredictor` à partir de leur dernière entrée confirmée, celle du pas `c`. Comme dans
//!   `ggrs` 0.13.0 (`src/input_queue.rs`) : `predict` est appelé une fois sur la dernière entrée
//!   reçue, puis la même valeur est répétée ; sans entrée reçue (pas 0), c'est l'entrée vide,
//!   sans appeler le prédicteur ;
//! - correction : les vraies entrées arrivent. Comme une session P2P (`adjust_gamestate`,
//!   `src/sessions/p2p_session.rs`), un seul appel charge la première image fausse `f`, celle
//!   d'avant le premier pas mal prédit, puis rejoue de là avec les vraies entrées, une
//!   sauvegarde avant chaque pas sauf le premier. Quand `f` est après `c`, l'état chargé a été
//!   sauvegardé pendant la branche prédite, après des pas prédits justes. Sans prédiction
//!   fausse, rien n'est chargé. Le pas confirmé devient `c + k`.
//!
//! Tout passe par `apply_requests` avec de vraies `GameStateCell`, dans un anneau de
//! `MAX_PREDICTION + 1` cellules. Ce test simplifie une session P2P sur trois points : les
//! joueurs distants ont tous reçu les mêmes pas, le rejeu a toujours toutes les vraies entrées
//! (jamais de seconde prédiction), et la sauvegarde de l'image courante au seuil de prédiction
//! n'est pas modélisée (une branche n'utilise que 8 des 9 cellules). Une vraie session P2P
//! attend le jalon 3.
//!
//! - La ligne vraie redonne, à chaque pas, les sommes d'une partie jouée d'une traite, et le
//!   même état final.
//! - Le test ne passe pas à vide : il compte les prédictions fausses et les pas où la branche
//!   prédite a une autre somme que la ligne vraie, et exige qu'ils soient nombreux.
//! - Contre-épreuve : sans la correction (ni chargement ni rejeu), on garde la branche prédite,
//!   et les sommes ne sont plus celles d'une partie jouée d'une traite.
//! - Une prédiction juste (touches tenues, aucun nouvel appui) ne change rien.

mod common;

use common::sync::straight_sums;
use common::{DRAWN_SEED, DRAWN_STEPS, Draw, advance, drawn_inputs, load, save};
use ggrs::{Frame, GameStateCell, GgrsRequest, InputPredictor, InputStatus};
use sb_net::{HeldPredictor, MAX_PREDICTION, NetInput, apply_requests};
use sb_sim::{ArenaId, Button, Horizontal, MAX_PLAYERS, MiniGame, Sandbox, StepInput};

const GAME_SEED: u64 = 0x5eed_0004;

/// Seed of the number of predicted steps of each image.
const LOOKAHEAD_SEED: u64 = 0x100c_a4ead;

/// The local player: their inputs are always true.
const LOCAL: usize = 0;

const ARENAS: [ArenaId; 2] = [ArenaId::TestArena, ArenaId::TestTrack];

/// What a local player lived online, from the requests run on their game.
struct Online {
    /// `sums[i]`: checksum after step `start + i + 1` on the line the game kept (the corrected
    /// one, unless the correction is turned off), where `start` is the step of the game when
    /// `play_online` was called.
    sums: Vec<u64>,
    /// `predicted_sums[i]`: checksum after step `start + i + 1` on the predicted branch.
    predicted_sums: Vec<u64>,
    /// Inputs of remote players that were predicted, over every predicted step.
    predictions: usize,
    /// Predicted inputs that were not the true input.
    mispredictions: usize,
    /// Images, each with its predicted branch (and its correction, if turned on).
    images: usize,
    /// Shortest and longest predicted branch, in steps.
    shortest: usize,
    longest: usize,
    /// Corrections: images with a wrong prediction, which loaded and replayed.
    loads: usize,
    /// Corrections that loaded a state saved during the predicted branch, after predicted
    /// steps that were right.
    late_loads: usize,
}

impl Online {
    /// Steps where the predicted branch had another checksum than `truth`.
    fn divergent_steps(&self, truth: &[u64]) -> usize {
        self.predicted_sums
            .iter()
            .zip(truth)
            .filter(|(a, b)| a != b)
            .count()
    }
}

fn frame(step: usize) -> Frame {
    Frame::try_from(step).unwrap()
}

/// Plays `game` from its current step to `inputs.len()` steps as a local player online
/// (`inputs[i][slot]` is the input of step `i + 1`; the steps already played are confirmed).
/// With `correct`, each image ends with a load and a replay of the true inputs; without, the
/// game keeps its predicted branch.
fn play_online<G: MiniGame + 'static>(
    game: &mut G,
    players: usize,
    inputs: &[Vec<StepInput>],
    correct: bool,
) -> Online {
    let cells: Vec<GameStateCell<G>> = (0..=MAX_PREDICTION)
        .map(|_| GameStateCell::default())
        .collect();
    let cell = |step: usize| &cells[step % cells.len()];
    let mut lookahead = Draw(LOOKAHEAD_SEED);
    let mut online = Online {
        sums: Vec::new(),
        predicted_sums: Vec::new(),
        predictions: 0,
        mispredictions: 0,
        images: 0,
        shortest: usize::MAX,
        longest: 0,
        loads: 0,
        late_loads: 0,
    };
    let mut confirmed = game.step() as usize;
    while confirmed < inputs.len() {
        let wanted = 1 + lookahead.below(u32::try_from(MAX_PREDICTION).unwrap()) as usize;
        let steps = wanted.min(inputs.len() - confirmed);

        // Predicted branch. The prediction of each remote player: `predict` once on their last
        // confirmed input, then repeated; the empty input when none was received.
        let guess: Vec<NetInput> = match confirmed.checked_sub(1) {
            Some(last) => inputs[last]
                .iter()
                .map(|&input| HeldPredictor::predict(NetInput::from(input)))
                .collect(),
            None => vec![NetInput::default(); players],
        };
        let branch = confirmed..confirmed + steps;
        // First step of the branch with a wrong prediction: GGRS loads the frame before it.
        let mut first_wrong = None;
        for (step, truth) in branch.clone().zip(&inputs[branch]) {
            let step_inputs: Vec<(NetInput, InputStatus)> = (0..players)
                .map(|slot| {
                    if slot == LOCAL {
                        return (NetInput::from(truth[slot]), InputStatus::Confirmed);
                    }
                    online.predictions += 1;
                    if StepInput::from(guess[slot]) != truth[slot] {
                        online.mispredictions += 1;
                        first_wrong.get_or_insert(step);
                    }
                    (guess[slot], InputStatus::Predicted)
                })
                .collect();
            let requests = vec![
                save(cell(step), frame(step)),
                GgrsRequest::AdvanceFrame {
                    inputs: step_inputs,
                },
            ];
            apply_requests(game, players, requests).unwrap();
            online.predicted_sums.push(game.checksum());
        }

        let branch_sums = &online.predicted_sums[online.predicted_sums.len() - steps..];
        match first_wrong {
            Some(wrong) if correct => {
                // The true inputs arrived: one call loads the first incorrect frame, saved
                // before the first wrong step, and replays from there. The steps before it
                // were predicted right: their checksums are already the true ones.
                online
                    .sums
                    .extend_from_slice(&branch_sums[..wrong - confirmed]);
                let mut requests = vec![load(cell(wrong), frame(wrong))];
                let replay = wrong..confirmed + steps;
                for (step, truth) in replay.clone().zip(&inputs[replay]) {
                    if step > wrong {
                        requests.push(save(cell(step), frame(step)));
                    }
                    requests.push(advance(truth));
                }
                apply_requests(game, players, requests).unwrap();
                for step in wrong + 1..confirmed + steps {
                    let saved = cell(step).load().expect("saved during the replay");
                    assert_eq!(saved.step() as usize, step);
                    online.sums.push(saved.checksum());
                }
                online.sums.push(game.checksum());
                online.loads += 1;
                if wrong > confirmed {
                    online.late_loads += 1;
                }
            }
            // No wrong prediction, or no correction: the game keeps its predicted branch.
            _ => online.sums.extend_from_slice(branch_sums),
        }
        online.shortest = online.shortest.min(steps);
        online.longest = online.longest.max(steps);
        confirmed += steps;
        online.images += 1;
        assert_eq!(game.step() as usize, confirmed);
    }
    online
}

// Critère 12 : après chaque prédiction fausse, le chargement et le rejeu redonnent la partie
// jouée d'une traite, pas par pas, et le test prouve qu'il y avait bien des prédictions fausses
// qui changeaient les sommes.
#[test]
fn load_and_replay_correct_every_wrong_prediction() {
    let inputs = drawn_inputs(DRAWN_SEED, MAX_PLAYERS, DRAWN_STEPS);
    for arena in ARENAS {
        let mut reference = Sandbox::new(MAX_PLAYERS, GAME_SEED, arena);
        let reference_sums = straight_sums(&mut reference, &inputs);

        let mut game = Sandbox::new(MAX_PLAYERS, GAME_SEED, arena);
        let online = play_online(&mut game, MAX_PLAYERS, &inputs, true);
        let divergent = online.divergent_steps(&reference_sums);
        println!(
            "misprediction: {arena:?}, {MAX_PLAYERS} players, {DRAWN_STEPS} steps, {} images: \
             {} wrong predictions out of {}, {divergent} steps where the predicted branch had \
             another checksum, {} corrections of which {} loaded a state saved during the \
             predicted branch",
            online.images,
            online.mispredictions,
            online.predictions,
            online.loads,
            online.late_loads
        );

        let first_wrong = online
            .sums
            .iter()
            .zip(&reference_sums)
            .position(|(a, b)| a != b);
        assert_eq!(first_wrong, None, "{arena:?}: first step with another sum");
        assert_eq!(online.sums.len(), DRAWN_STEPS, "{arena:?}");
        assert_eq!(game, reference, "{arena:?}");

        // Not idle: the images predicted 1 to 8 steps, many predictions were wrong, and they
        // changed many checksums before the correction.
        assert_eq!(online.predicted_sums.len(), DRAWN_STEPS, "{arena:?}");
        assert!(
            online.images > DRAWN_STEPS / MAX_PREDICTION && online.images < DRAWN_STEPS / 2,
            "{arena:?}: {} images",
            online.images
        );
        assert_eq!(online.predictions, DRAWN_STEPS * (MAX_PLAYERS - 1));
        assert_eq!(
            (online.shortest, online.longest),
            (1, MAX_PREDICTION),
            "{arena:?}"
        );
        // Most images had a wrong prediction, and some loaded a state saved after predicted
        // steps that were right, as GGRS does.
        assert!(
            online.loads * 2 > online.images,
            "{arena:?}: {} loads",
            online.loads
        );
        assert!(
            online.late_loads > 0,
            "{arena:?}: no load during a predicted branch"
        );
        assert!(
            online.mispredictions * 10 > online.predictions,
            "{arena:?}: {} wrong predictions out of {}",
            online.mispredictions,
            online.predictions
        );
        assert!(
            divergent * 2 > DRAWN_STEPS,
            "{arena:?}: {divergent} divergent steps"
        );
    }
}

// Critère 12, contre-épreuve : la même boucle sans la correction garde la branche prédite, et
// ne redonne pas la partie jouée d'une traite.
#[test]
fn without_the_load_the_predicted_branch_stays_wrong() {
    let inputs = drawn_inputs(DRAWN_SEED, MAX_PLAYERS, DRAWN_STEPS);
    for arena in ARENAS {
        let mut reference = Sandbox::new(MAX_PLAYERS, GAME_SEED, arena);
        let reference_sums = straight_sums(&mut reference, &inputs);

        let mut game = Sandbox::new(MAX_PLAYERS, GAME_SEED, arena);
        let online = play_online(&mut game, MAX_PLAYERS, &inputs, false);
        assert_eq!(online.sums, online.predicted_sums);
        let wrong = online.divergent_steps(&reference_sums);
        println!(
            "misprediction: {arena:?}, without the correction: {wrong} of {DRAWN_STEPS} steps with \
             another checksum than the game played straight through"
        );
        assert!(wrong * 2 > DRAWN_STEPS, "{arena:?}: {wrong} wrong steps");
        assert_ne!(game, reference, "{arena:?}");
    }
}

/// Inputs where every remote player presses jump with a direction at the first step, then
/// holds both without any new press; the local player plays drawn inputs.
fn held_inputs(steps: usize) -> Vec<Vec<StepInput>> {
    let local = drawn_inputs(DRAWN_SEED, 1, steps);
    let directions = [Horizontal::Right, Horizontal::Left, Horizontal::None];
    (0..steps)
        .map(|step| {
            (0..MAX_PLAYERS)
                .map(|slot| {
                    if slot == LOCAL {
                        return local[step][0];
                    }
                    let mut input = StepInput::default();
                    input.direction.horizontal = directions[slot % directions.len()];
                    input.jump = Button {
                        pressed: step == 0,
                        held: true,
                    };
                    input
                })
                .collect()
        })
        .collect()
}

// Critère 12 : une prédiction juste (touches tenues, aucun nouvel appui) ne change rien. La
// première image est jouée confirmée, comme le premier pas d'une partie dont les entrées sont
// arrivées : sans entrée reçue, GGRS prédit l'entrée vide, qui serait fausse ici.
#[test]
fn a_right_prediction_changes_nothing() {
    const STEPS: usize = 600;
    let inputs = held_inputs(STEPS);
    for arena in ARENAS {
        let mut reference = Sandbox::new(MAX_PLAYERS, GAME_SEED, arena);
        let reference_sums = straight_sums(&mut reference, &inputs);

        // The held keys matter: remote players without input give other checksums.
        let idle: Vec<Vec<StepInput>> = inputs
            .iter()
            .map(|step| {
                let mut idle = vec![StepInput::default(); MAX_PLAYERS];
                idle[LOCAL] = step[LOCAL];
                idle
            })
            .collect();
        let idle_sums = straight_sums(&mut Sandbox::new(MAX_PLAYERS, GAME_SEED, arena), &idle);
        assert_ne!(idle_sums.last(), reference_sums.last(), "{arena:?}");

        for correct in [true, false] {
            let context = format!("{arena:?}, correction {correct}");
            let mut game = Sandbox::new(MAX_PLAYERS, GAME_SEED, arena);
            apply_requests(&mut game, MAX_PLAYERS, vec![advance(&inputs[0])]).unwrap();
            let online = play_online(&mut game, MAX_PLAYERS, &inputs, correct);
            assert!(online.predictions > 0, "{context}");
            assert_eq!(online.mispredictions, 0, "{context}");
            assert_eq!(online.predicted_sums, reference_sums[1..], "{context}");
            assert_eq!(online.sums, reference_sums[1..], "{context}");
            assert_eq!(game, reference, "{context}");
        }
    }
}
