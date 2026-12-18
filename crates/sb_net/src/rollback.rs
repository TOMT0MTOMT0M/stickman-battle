//! Exécution des requêtes de GGRS sur un mini-jeu (ADR 0007, pièces 3 et 4). Générique sur le
//! contrat `MiniGame` (ADR 0006) : rien ici ne connaît le bac à sable.

use std::fmt;
use std::marker::PhantomData;

use ggrs::{Frame, GgrsRequest, InputStatus};
use sb_sim::{MAX_PLAYERS, MiniGame, StepInput};

use crate::input::{HeldPredictor, NetInput};

/// Identifies a remote machine. Provisional: milestone 3 decides whether it is the Steam id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PeerId(pub u64);

/// GGRS configuration of a mini-game `G`: the whole game is the saved state, cloned.
pub struct SbConfig<G>(PhantomData<fn() -> G>);

impl<G: MiniGame + 'static> ggrs::Config for SbConfig<G> {
    type Input = NetInput;
    type InputPredictor = HeldPredictor;
    type State = G;
    type Address = PeerId;
}

/// A GGRS request for the mini-game `G`.
pub type Request<G> = GgrsRequest<SbConfig<G>>;

/// An inconsistency between GGRS and the game. The caller stops the game, as for a panic of
/// the simulation (ADR 0002): never resume on a doubtful state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollbackError {
    /// The player count given by the caller is 0 or above `MAX_PLAYERS`.
    PlayerCount { players: usize },
    /// GGRS asks to save frame `frame`, but the game has simulated `step` steps.
    SaveFrame { frame: Frame, step: u32 },
    /// GGRS asks to load frame `frame` from a cell that holds no state.
    EmptyCell { frame: Frame },
    /// GGRS asks to load frame `frame`, but the state in the cell has simulated `step` steps.
    LoadFrame { frame: Frame, step: u32 },
    /// GGRS gives `got` inputs for a step of `expected` players.
    InputCount { expected: usize, got: usize },
}

impl fmt::Display for RollbackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::PlayerCount { players } => {
                write!(f, "{players} players, expected 1 to {MAX_PLAYERS}")
            }
            Self::SaveFrame { frame, step } => {
                write!(f, "save of frame {frame} requested at step {step}")
            }
            Self::EmptyCell { frame } => write!(f, "load of frame {frame} from an empty cell"),
            Self::LoadFrame { frame, step } => {
                write!(f, "load of frame {frame} found a state at step {step}")
            }
            Self::InputCount { expected, got } => {
                write!(f, "{got} inputs for a step of {expected} players")
            }
        }
    }
}

impl std::error::Error for RollbackError {}

/// Runs the requests of a GGRS session on `game`, in order: save (clone, checksum widened to
/// `u128`), load (the game becomes the saved clone), advance. GGRS frame `f` is the state after
/// `f` steps. `players` is the player count of `game`, which the `MiniGame` trait does not
/// expose: a wrong count is the caller's bug, and `advance` panics on it.
///
/// A `Disconnected` player gets the empty input; invalid bits give the empty input too.
///
/// On error, `game` is exactly as before the call, whatever requests already ran. The cells
/// already saved by this call keep their new state: the caller stops the session anyway.
pub fn apply_requests<G: MiniGame + 'static>(
    game: &mut G,
    players: usize,
    requests: Vec<Request<G>>,
) -> Result<(), RollbackError> {
    run_requests(game, players, requests, |_, _| {})
}

/// [`apply_requests`], which tells `observer` about every step simulated (ADR 0007, point 4;
/// ADR 0010, `take_confirmed`): `observer(step, inputs, checksum)` once per advance, in the
/// order of the requests, with `game.step()` after the advance, the converted inputs (one per
/// player) and the checksum of the state after the advance.
///
/// The observer only hears about steps the game keeps: it is called once every request has
/// run without error. On error the game is put back as before the call, and the observer is not
/// called at all, even for the advances that ran before the faulty request.
pub fn apply_requests_observed<G, F>(
    game: &mut G,
    players: usize,
    requests: Vec<Request<G>>,
    mut observer: F,
) -> Result<(), RollbackError>
where
    G: MiniGame + 'static,
    F: FnMut(u32, &[StepInput], u64),
{
    let mut steps: Vec<(u32, [StepInput; MAX_PLAYERS], u64)> = Vec::new();
    run_requests(game, players, requests, |game, inputs| {
        let mut kept = [StepInput::default(); MAX_PLAYERS];
        kept[..inputs.len()].copy_from_slice(inputs);
        steps.push((game.step(), kept, game.checksum()));
    })?;
    for (step, inputs, checksum) in &steps {
        observer(*step, &inputs[..players], *checksum);
    }
    Ok(())
}

/// Runs `requests` as [`apply_requests`] says, and calls `advanced(game, inputs)` after each
/// advance, with the inputs given to `game.advance`.
fn run_requests<G, F>(
    game: &mut G,
    players: usize,
    requests: Vec<Request<G>>,
    mut advanced: F,
) -> Result<(), RollbackError>
where
    G: MiniGame + 'static,
    F: FnMut(&G, &[StepInput]),
{
    if players == 0 || players > MAX_PLAYERS {
        return Err(RollbackError::PlayerCount { players });
    }
    // The game before its first change by this call, to put back on error.
    let mut original: Option<G> = None;
    for request in requests {
        if let Err(error) = apply(game, players, request, &mut original, &mut advanced) {
            if let Some(original) = original {
                *game = original;
            }
            return Err(error);
        }
    }
    Ok(())
}

/// Runs one request. Checks everything before changing `game`; stores in `original` the game
/// as it was before the first change. Calls `advanced` after an advance.
fn apply<G: MiniGame + 'static>(
    game: &mut G,
    players: usize,
    request: Request<G>,
    original: &mut Option<G>,
    advanced: &mut impl FnMut(&G, &[StepInput]),
) -> Result<(), RollbackError> {
    match request {
        GgrsRequest::SaveGameState { cell, frame } => {
            let step = game.step();
            if !is_frame_of(frame, step) {
                return Err(RollbackError::SaveFrame { frame, step });
            }
            cell.save(frame, Some(game.clone()), Some(u128::from(game.checksum())));
        }
        GgrsRequest::LoadGameState { cell, frame } => {
            let loaded = cell.load().ok_or(RollbackError::EmptyCell { frame })?;
            let step = loaded.step();
            if !is_frame_of(frame, step) {
                return Err(RollbackError::LoadFrame { frame, step });
            }
            let previous = std::mem::replace(game, loaded);
            if original.is_none() {
                *original = Some(previous);
            }
        }
        GgrsRequest::AdvanceFrame { inputs } => {
            if inputs.len() != players {
                return Err(RollbackError::InputCount {
                    expected: players,
                    got: inputs.len(),
                });
            }
            let mut step_inputs = [StepInput::default(); MAX_PLAYERS];
            for (slot, &(input, status)) in step_inputs.iter_mut().zip(&inputs) {
                *slot = match status {
                    InputStatus::Disconnected => StepInput::default(),
                    InputStatus::Confirmed | InputStatus::Predicted => StepInput::from(input),
                };
            }
            if original.is_none() {
                *original = Some(game.clone());
            }
            game.advance(&step_inputs[..players]);
            advanced(game, &step_inputs[..players]);
        }
    }
    Ok(())
}

/// Whether GGRS frame `frame` is the state after `step` steps. Never panics: a negative frame
/// or a step beyond `Frame` is simply not a match.
fn is_frame_of(frame: Frame, step: u32) -> bool {
    u32::try_from(frame).is_ok_and(|frame| frame == step)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ggrs::{GameStateCell, NULL_FRAME};
    use sb_sim::{ArenaId, Button, Horizontal, Sandbox};

    /// Small test game: counts its steps and remembers every input it received.
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Tally {
        players: usize,
        step: u32,
        received: Vec<Vec<StepInput>>,
    }

    impl Tally {
        fn new(players: usize) -> Self {
            Tally {
                players,
                step: 0,
                received: Vec::new(),
            }
        }
    }

    impl MiniGame for Tally {
        fn advance(&mut self, inputs: &[StepInput]) {
            assert_eq!(
                inputs.len(),
                self.players,
                "advance called with a wrong count"
            );
            self.step += 1;
            self.received.push(inputs.to_vec());
        }

        fn step(&self) -> u32 {
            self.step
        }

        fn checksum(&self) -> u64 {
            let bits = self
                .received
                .iter()
                .flatten()
                .map(|i| u64::from(i.to_bits()));
            bits.fold(u64::from(self.step), |sum, b| {
                sum.wrapping_mul(0x0000_0100_0000_01b3) ^ b
            })
        }

        fn ranking(&self) -> Vec<u8> {
            Vec::new()
        }
    }

    fn jump() -> StepInput {
        StepInput {
            jump: Button {
                pressed: true,
                held: true,
            },
            ..StepInput::default()
        }
    }

    fn right() -> StepInput {
        let mut input = StepInput::default();
        input.direction.horizontal = Horizontal::Right;
        input
    }

    fn save<G: MiniGame + 'static>(cell: &GameStateCell<G>, frame: Frame) -> Request<G> {
        GgrsRequest::SaveGameState {
            cell: cell.clone(),
            frame,
        }
    }

    fn load<G: MiniGame + 'static>(cell: &GameStateCell<G>, frame: Frame) -> Request<G> {
        GgrsRequest::LoadGameState {
            cell: cell.clone(),
            frame,
        }
    }

    fn advance<G: MiniGame + 'static>(inputs: &[StepInput]) -> Request<G> {
        GgrsRequest::AdvanceFrame {
            inputs: inputs
                .iter()
                .map(|&input| (NetInput::from(input), InputStatus::Confirmed))
                .collect(),
        }
    }

    /// The checksum a cell holds, read from its `Debug` output: `ggrs` 0.13.0 keeps the getter
    /// private, and its version is pinned.
    fn saved_checksum<T>(cell: &GameStateCell<T>) -> String {
        let text = format!("{cell:?}");
        let start = text.find("checksum: ").expect("checksum in Debug") + "checksum: ".len();
        text[start..]
            .split([',', ' ', '}'])
            .next()
            .unwrap()
            .to_owned()
    }

    // Critère 7 : sauvegarde (clone et somme élargie), avance, chargement, égalité.
    #[test]
    fn save_advance_load_gives_back_the_saved_game() {
        let mut game = Sandbox::new(2, 7, ArenaId::TestArena);
        apply_requests(&mut game, 2, vec![advance(&[right(), jump()])]).unwrap();
        let saved = game.clone();
        let cell = GameStateCell::default();
        apply_requests(&mut game, 2, vec![save(&cell, 1)]).unwrap();
        assert_eq!(game, saved, "a save does not change the game");
        assert_eq!(*cell.data().unwrap(), saved);
        assert_eq!(
            saved_checksum(&cell),
            format!("Some({})", u128::from(saved.checksum()))
        );

        let steps = (0..30).map(|_| advance(&[jump(), right()])).collect();
        apply_requests(&mut game, 2, steps).unwrap();
        assert_eq!(game.step(), 31);
        assert_ne!(game, saved);

        apply_requests(&mut game, 2, vec![load(&cell, 1)]).unwrap();
        assert_eq!(game, saved);
        assert_eq!(game.checksum(), saved.checksum());
        assert_eq!(*cell.data().unwrap(), saved, "a load keeps the saved state");
    }

    // Critère 7 sur le petit jeu de test : générique sur `MiniGame`, dans un seul appel comme
    // GGRS les envoie (chargement d'abord, puis avances et sauvegardes).
    #[test]
    fn requests_run_in_order_on_any_mini_game() {
        let mut game = Tally::new(3);
        let cells: Vec<GameStateCell<Tally>> = (0..4).map(|_| GameStateCell::default()).collect();
        let first = vec![
            save(&cells[0], 0),
            advance(&[jump(), right(), jump()]),
            save(&cells[1], 1),
            advance(&[right(), right(), right()]),
        ];
        apply_requests(&mut game, 3, first).unwrap();
        assert_eq!(game.step(), 2);
        let at_one = cells[1].load().unwrap();
        assert_eq!(at_one.received, vec![vec![jump(), right(), jump()]]);

        let resimulation = vec![
            load(&cells[1], 1),
            advance(&[jump(), jump(), jump()]),
            save(&cells[2], 2),
            advance(&[right(), jump(), right()]),
        ];
        apply_requests(&mut game, 3, resimulation).unwrap();
        assert_eq!(game.step(), 3);
        assert_eq!(
            game.received,
            vec![
                vec![jump(), right(), jump()],
                vec![jump(), jump(), jump()],
                vec![right(), jump(), right()],
            ]
        );
        assert_eq!(cells[2].load().unwrap().step(), 2);
    }

    // Cas limite : sauvegarde d'une autre image que `game.step()`.
    #[test]
    fn saving_another_frame_is_an_error() {
        let mut game = Sandbox::new(2, 1, ArenaId::TestArena);
        apply_requests(&mut game, 2, vec![advance(&[right(), right()])]).unwrap();
        let before = game.clone();
        for frame in [0, 2, NULL_FRAME, Frame::MIN, Frame::MAX] {
            let cell = GameStateCell::default();
            let error = apply_requests(&mut game, 2, vec![save(&cell, frame)]);
            assert_eq!(error, Err(RollbackError::SaveFrame { frame, step: 1 }));
            assert_eq!(game, before);
            assert!(cell.data().is_none(), "nothing saved at frame {frame}");
        }
    }

    // Cas limite : chargement d'une cellule vide.
    #[test]
    fn loading_an_empty_cell_is_an_error() {
        let mut game = Sandbox::new(2, 1, ArenaId::TestTrack);
        let before = game.clone();
        let cell = GameStateCell::default();
        let error = apply_requests(&mut game, 2, vec![load(&cell, 0)]);
        assert_eq!(error, Err(RollbackError::EmptyCell { frame: 0 }));
        assert_eq!(game, before);
    }

    // Cas limite : chargement d'un état dont `step()` n'est pas l'image demandée.
    #[test]
    fn loading_a_state_of_another_frame_is_an_error() {
        let mut game = Sandbox::new(2, 1, ArenaId::TestArena);
        let mut other = game.clone();
        for _ in 0..3 {
            other.advance(&[jump(), jump()]);
        }
        let cell = GameStateCell::default();
        cell.save(5, Some(other), None);
        let before = game.clone();
        for frame in [5, 0, NULL_FRAME] {
            let error = apply_requests(&mut game, 2, vec![load(&cell, frame)]);
            assert_eq!(error, Err(RollbackError::LoadFrame { frame, step: 3 }));
            assert_eq!(game, before);
        }
    }

    // Cas limite : nombre d'entrées différent de `players`, sans appeler `advance` (le bac à
    // sable comme le jeu de test paniqueraient).
    #[test]
    fn a_wrong_input_count_is_an_error_without_advancing() {
        let mut game = Sandbox::new(3, 1, ArenaId::TestArena);
        let before = game.clone();
        for count in [0, 2, 4, 8] {
            let inputs = vec![right(); count];
            let error = apply_requests(&mut game, 3, vec![advance(&inputs)]);
            assert_eq!(
                error,
                Err(RollbackError::InputCount {
                    expected: 3,
                    got: count
                })
            );
            assert_eq!(game, before);
        }
    }

    #[test]
    fn a_player_count_out_of_range_is_an_error() {
        for players in [0, MAX_PLAYERS + 1] {
            let mut game = Tally::new(players);
            let error = apply_requests(&mut game, players, vec![advance(&[])]);
            assert_eq!(error, Err(RollbackError::PlayerCount { players }));
            assert_eq!(game, Tally::new(players));
        }
    }

    // Cas limite : `Disconnected` donne l'entrée vide ; `Predicted` et `Confirmed` donnent
    // l'entrée reçue ; des bits invalides donnent l'entrée vide.
    #[test]
    fn statuses_and_invalid_bits_give_the_expected_inputs() {
        let mut game = Tally::new(4);
        let inputs = vec![
            (NetInput::from(jump()), InputStatus::Confirmed),
            (NetInput::from(jump()), InputStatus::Predicted),
            (NetInput::from(jump()), InputStatus::Disconnected),
            (NetInput(u16::MAX), InputStatus::Confirmed),
        ];
        apply_requests(&mut game, 4, vec![GgrsRequest::AdvanceFrame { inputs }]).unwrap();
        assert_eq!(
            game.received,
            vec![vec![
                jump(),
                jump(),
                StepInput::default(),
                StepInput::default()
            ]]
        );
    }

    // En cas d'erreur, le jeu est celui d'avant l'appel, même si des requêtes ont déjà tourné.
    #[test]
    fn an_error_puts_back_the_game_of_before_the_call() {
        let mut game = Tally::new(2);
        apply_requests(&mut game, 2, vec![advance(&[jump(), jump()])]).unwrap();
        let before = game.clone();
        let cell = GameStateCell::default();
        let empty = GameStateCell::default();
        let failing: [(Vec<Request<Tally>>, RollbackError); 4] = [
            (
                vec![advance(&[right(), right()]), advance(&[right()])],
                RollbackError::InputCount {
                    expected: 2,
                    got: 1,
                },
            ),
            (
                vec![
                    save(&cell, 1),
                    advance(&[right(), right()]),
                    load(&empty, 1),
                ],
                RollbackError::EmptyCell { frame: 1 },
            ),
            (
                vec![
                    save(&cell, 1),
                    advance(&[right(), right()]),
                    load(&cell, 1),
                    advance(&[jump(), jump()]),
                    save(&cell, 3),
                ],
                RollbackError::SaveFrame { frame: 3, step: 2 },
            ),
            (
                vec![
                    load(&cell, 1),
                    advance(&[right(), right()]),
                    advance(&[right(), right(), right()]),
                ],
                RollbackError::InputCount {
                    expected: 2,
                    got: 3,
                },
            ),
        ];
        // Each list fails at its last request, after earlier ones changed the game.
        for (requests, error) in failing {
            assert_eq!(apply_requests(&mut game, 2, requests), Err(error));
            assert_eq!(game, before);
        }
    }

    /// What an observer heard: `(step, inputs, checksum)` per call.
    type Heard = Vec<(u32, Vec<StepInput>, u64)>;

    fn observed<G: MiniGame + 'static>(
        game: &mut G,
        players: usize,
        requests: Vec<Request<G>>,
    ) -> (Result<(), RollbackError>, Heard) {
        let mut heard = Vec::new();
        let result = apply_requests_observed(game, players, requests, |step, inputs, sum| {
            heard.push((step, inputs.to_vec(), sum));
        });
        (result, heard)
    }

    // ADR 0010 : l'observateur entend chaque avance, dans l'ordre des requêtes, avec le pas
    // atteint, les entrées converties et la somme après le pas ; un rejeu après un chargement
    // redonne les pas rejoués. Le jeu et les cellules sont ceux qu'`apply_requests` donne.
    #[test]
    fn the_observer_hears_every_advance_in_order() {
        let mut game = Tally::new(2);
        let mut plain = Tally::new(2);
        let cells: Vec<GameStateCell<Tally>> = (0..3).map(|_| GameStateCell::default()).collect();
        let plain_cells: Vec<GameStateCell<Tally>> =
            (0..3).map(|_| GameStateCell::default()).collect();
        let calls = |cells: &[GameStateCell<Tally>]| {
            vec![
                vec![
                    save(&cells[0], 0),
                    advance(&[jump(), right()]),
                    save(&cells[1], 1),
                    GgrsRequest::AdvanceFrame {
                        inputs: vec![
                            (NetInput::from(right()), InputStatus::Predicted),
                            (NetInput::from(jump()), InputStatus::Disconnected),
                        ],
                    },
                ],
                vec![
                    load(&cells[1], 1),
                    GgrsRequest::AdvanceFrame {
                        inputs: vec![
                            (NetInput(u16::MAX), InputStatus::Confirmed),
                            (NetInput::from(jump()), InputStatus::Confirmed),
                        ],
                    },
                    save(&cells[2], 2),
                    advance(&[right(), right()]),
                ],
            ]
        };
        let mut heard = Vec::new();
        for requests in calls(&cells) {
            let (result, call) = observed(&mut game, 2, requests);
            result.unwrap();
            heard.push(call);
        }
        for requests in calls(&plain_cells) {
            apply_requests(&mut plain, 2, requests).unwrap();
        }
        assert_eq!(game, plain, "same game as without an observer");
        for (cell, plain_cell) in cells.iter().zip(&plain_cells) {
            assert_eq!(cell.load(), plain_cell.load());
            assert_eq!(saved_checksum(cell), saved_checksum(plain_cell));
        }

        // The checksums of the game after each step, recomputed by hand.
        let sum_after = |received: &[Vec<StepInput>]| {
            let mut tally = Tally::new(2);
            for inputs in received {
                tally.advance(inputs);
            }
            tally.checksum()
        };
        let empty = StepInput::default();
        let first = [vec![jump(), right()], vec![right(), empty]];
        let second = [
            vec![jump(), right()],
            vec![empty, jump()],
            vec![right(), right()],
        ];
        assert_eq!(
            heard,
            vec![
                vec![
                    (1, first[0].clone(), sum_after(&first[..1])),
                    (2, first[1].clone(), sum_after(&first[..2])),
                ],
                vec![
                    (2, second[1].clone(), sum_after(&second[..2])),
                    (3, second[2].clone(), sum_after(&second[..3])),
                ],
            ]
        );
        assert_eq!(heard[1][1].2, game.checksum());
    }

    // ADR 0010 : l'observateur n'entend que les pas que le jeu garde. En cas d'erreur, le jeu
    // redevient celui d'avant l'appel, et l'observateur n'est pas appelé du tout, même pour les
    // avances passées avant la requête fautive. Mêmes listes que le test précédent sur les
    // erreurs, et l'erreur avant toute requête.
    #[test]
    fn on_error_the_observer_hears_nothing() {
        let mut game = Tally::new(2);
        apply_requests(&mut game, 2, vec![advance(&[jump(), jump()])]).unwrap();
        let before = game.clone();
        let cell = GameStateCell::default();
        let empty = GameStateCell::default();
        let failing: [(Vec<Request<Tally>>, RollbackError); 3] = [
            (
                vec![advance(&[right(), right()]), advance(&[right()])],
                RollbackError::InputCount {
                    expected: 2,
                    got: 1,
                },
            ),
            (
                vec![
                    save(&cell, 1),
                    advance(&[right(), right()]),
                    advance(&[jump(), right()]),
                    load(&empty, 1),
                ],
                RollbackError::EmptyCell { frame: 1 },
            ),
            (
                vec![
                    save(&cell, 1),
                    advance(&[right(), right()]),
                    load(&cell, 1),
                    advance(&[jump(), jump()]),
                    save(&cell, 3),
                ],
                RollbackError::SaveFrame { frame: 3, step: 2 },
            ),
        ];
        for (requests, error) in failing {
            let (result, heard) = observed(&mut game, 2, requests);
            assert_eq!(result, Err(error));
            assert_eq!(game, before);
            assert_eq!(heard, Heard::new(), "{error}");
        }
        let (result, heard) = observed(&mut game, 0, vec![advance(&[])]);
        assert_eq!(result, Err(RollbackError::PlayerCount { players: 0 }));
        assert!(heard.is_empty());

        // After the errors, the observer hears the next call as usual.
        let (result, heard) = observed(&mut game, 2, vec![advance(&[right(), jump()])]);
        result.unwrap();
        assert_eq!(heard, vec![(2, vec![right(), jump()], game.checksum())]);
    }
}
