//! Conduite d'une session de test de synchronisation GGRS (`SyncTestSession`, spec 002,
//! critères 8 à 11, puis 9 et 20 à la tâche 7) sur n'importe quel `MiniGame`.
//!
//! Lu dans le code de `ggrs` 0.13.0 (`src/sessions/sync_test_session.rs`) :
//!
//! - chaque `advance_frame` de l'image `c` rend, si `c > check_distance`, un chargement de
//!   l'image `c - check_distance` puis `check_distance` avances (avec une sauvegarde avant
//!   chacune, sauf la première), puis toujours la sauvegarde de l'image `c` et l'avance de
//!   premier passage, en dernier ;
//! - les sommes sont comparées au début de l'appel suivant, sur les images
//!   `c + 1 - check_distance` à `c + 1` : la première somme vue pour une image est retenue, toute
//!   sauvegarde suivante de la même image doit la redonner. Une différence rend
//!   `GgrsError::MismatchedChecksum` (la doc de `SyncTestSession` parle d'une panique, le code
//!   rend une erreur) ;
//! - toutes les entrées sont locales et confirmées : le prédicteur n'est jamais appelé.
//!
//! Le dernier appel ne compare que ce que l'appel d'avant a rejoué. La conduite fait donc un
//! appel de plus après le dernier pas, pour comparer aussi le dernier rejeu, et jette ses
//! requêtes : le jeu s'arrête au dernier pas des entrées.

use ggrs::{GameStateCell, GgrsError, GgrsRequest, InputStatus, SessionBuilder};
use sb_net::{MAX_PREDICTION, NetInput, RollbackError, SbConfig, apply_requests};
use sb_sim::{MiniGame, StepInput};

/// Settings of one sync test session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SyncSettings {
    pub players: usize,
    pub check_distance: usize,
    pub input_delay: usize,
}

/// What a sync test session did, seen from the requests it sent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncRun {
    /// `sums[i]`: checksum of the game after `i + 1` steps, at the first pass.
    pub sums: Vec<u64>,
    /// `inputs[i]`: inputs of step `i + 1` at the first pass, as the game received them.
    pub inputs: Vec<Vec<StepInput>>,
    /// Save requests, first passes and resimulations.
    pub saves: usize,
    /// Load requests: one per rollback.
    pub loads: usize,
    /// Advance requests that resimulate a step already played (after a load).
    pub resimulated: usize,
    /// Inputs whose status was not `Confirmed`, over every advance request.
    pub unconfirmed: usize,
    /// Saved cells whose checksum was not `Some` after `apply_requests`.
    pub missing_checksums: usize,
}

/// Why a sync test session stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncFailure {
    /// GGRS refused a call; `step` is the number of steps the driver had given.
    Session { step: usize, error: GgrsError },
    /// `apply_requests` refused the requests of the call that gave input `step`.
    Rollback { step: usize, error: RollbackError },
}

/// Runs `game` through a `SyncTestSession` with `max_prediction` = `sb_net::MAX_PREDICTION`,
/// one call per element of `inputs` (`inputs[i][slot]`, as `drawn_inputs` gives them), every
/// request run by `apply_requests`. Then one more call, whose requests are dropped, to check
/// the last resimulation. `game` ends after `inputs.len()` steps, unless the session fails.
pub fn run_sync_test<G: MiniGame + 'static>(
    game: &mut G,
    settings: SyncSettings,
    inputs: &[Vec<StepInput>],
) -> Result<SyncRun, SyncFailure> {
    let session_error = |step, error| SyncFailure::Session { step, error };
    let mut session = SessionBuilder::<SbConfig<G>>::new()
        .with_num_players(settings.players)
        .map_err(|error| session_error(0, error))?
        .with_max_prediction_window(MAX_PREDICTION)
        .with_check_distance(settings.check_distance)
        .with_input_delay(settings.input_delay)
        .start_synctest_session()
        .map_err(|error| session_error(0, error))?;

    let mut run = SyncRun::default();
    let empty = vec![StepInput::default(); settings.players];
    for (step, step_inputs) in inputs.iter().chain([&empty]).enumerate() {
        for (handle, &input) in step_inputs.iter().enumerate() {
            session
                .add_local_input(handle, NetInput::from(input))
                .map_err(|error| session_error(step, error))?;
        }
        let requests = session
            .advance_frame()
            .map_err(|error| session_error(step, error))?;
        if step == inputs.len() {
            break;
        }

        let mut cells: Vec<GameStateCell<G>> = Vec::new();
        let mut advances = Vec::new();
        for request in &requests {
            match request {
                GgrsRequest::SaveGameState { cell, .. } => cells.push(cell.clone()),
                GgrsRequest::LoadGameState { .. } => run.loads += 1,
                GgrsRequest::AdvanceFrame { inputs } => {
                    run.unconfirmed += inputs
                        .iter()
                        .filter(|(_, status)| *status != InputStatus::Confirmed)
                        .count();
                    advances.push(inputs);
                }
            }
        }
        // The last advance is the first pass; the others resimulate.
        let (first_pass, resimulated) = advances.split_last().expect("every call advances");
        run.resimulated += resimulated.len();
        let first_pass: Vec<StepInput> = first_pass
            .iter()
            .map(|&(input, _)| StepInput::from(input))
            .collect();

        apply_requests(game, settings.players, requests)
            .map_err(|error| SyncFailure::Rollback { step, error })?;
        run.saves += cells.len();
        run.missing_checksums += cells
            .iter()
            .filter(|cell| !format!("{cell:?}").contains("checksum: Some("))
            .count();
        run.inputs.push(first_pass);
        run.sums.push(game.checksum());
    }
    Ok(run)
}

/// The session of `steps` steps really rolled back and compared: one load per image past
/// `check_distance`, `check_distance` resimulated steps per load, every save with a checksum,
/// no prediction.
pub fn assert_not_idle(run: &SyncRun, settings: SyncSettings, steps: usize, context: &str) {
    let distance = settings.check_distance;
    let loads = steps - 1 - distance;
    assert_eq!(run.loads, loads, "{context}: loads");
    assert_eq!(
        run.resimulated,
        loads * distance,
        "{context}: resimulated steps"
    );
    assert_eq!(
        run.saves,
        steps + loads * (distance - 1),
        "{context}: saves"
    );
    assert_eq!(
        run.missing_checksums, 0,
        "{context}: saves without checksum"
    );
    assert_eq!(run.unconfirmed, 0, "{context}: a sync test never predicts");
}

/// Checksums of a game played straight through with `inputs`: `sums[i]` after `i + 1` steps.
pub fn straight_sums<G: MiniGame>(game: &mut G, inputs: &[Vec<StepInput>]) -> Vec<u64> {
    inputs
        .iter()
        .map(|step_inputs| {
            game.advance(step_inputs);
            game.checksum()
        })
        .collect()
}

/// Inputs as a session with an input delay of `delay` frames gives them to the game: the
/// empty input for the first `delay` steps, then `inputs`, cut to the same length.
pub fn delayed(inputs: &[Vec<StepInput>], delay: usize) -> Vec<Vec<StepInput>> {
    let players = inputs.first().map_or(0, Vec::len);
    std::iter::repeat_n(vec![StepInput::default(); players], delay)
        .chain(inputs.iter().cloned())
        .take(inputs.len())
        .collect()
}
