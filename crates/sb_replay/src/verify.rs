//! Rejeu de vérification (ADR 0017, point 4 ; spec 007, critères 9, 12 et 13) : un replay est
//! rejoué **en entier**, depuis le pas 0, par le même rejeu gardé que le fantôme ([`Ghost`]), et
//! la vérification rend ce que la simulation a calculé : la somme de l'état final et le
//! classement final. Aucune valeur de résultat n'est lue dans le fichier, pas même le dernier
//! point de contrôle.
//!
//! La vérification ne décide rien : ni ce qu'est un record valide, ni ce que vaut un classement.
//! Elle prouve seulement que ces entrées, avec ce tirage et ces règles, donnent ce résultat, pas
//! qu'un humain les a jouées (limite de l'ADR 0008).
//!
//! Refus, dans l'ordre de l'ADR 0017 (point 2) : fichier trop gros, format (dont une autre
//! `SIM_VERSION`), trop de pas, création de la relecture, puis point de contrôle faux ou panique
//! de la simulation. La garde contre les paniques couvre la création du jeu, chaque pas et les
//! deux lectures finales.

use sb_sim::MiniGame;

use crate::ghost::guard;
use crate::{Ghost, GhostStatus, Header, Limits, Refusal, Replay};

/// What the simulation computed by playing a whole replay back. `header` and `steps` are read
/// in the file; `final_state` and `ranking` are computed, never read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedRun {
    pub header: Header,
    /// Steps of the replay, all played.
    pub steps: u32,
    /// `checksum()` of the game after the last step (of the game at step 0 for a replay of 0
    /// steps).
    pub final_state: u64,
    /// `ranking()` of that game: `ranking[slot]` is the place of the slot; empty for a game that
    /// is not over, which is still a success.
    pub ranking: Vec<u8>,
}

/// Plays back a replay file that does not come from this build, from step 0 to its end, on the
/// game created from its header, and gives what the simulation computed. Refuses it, without
/// panicking whatever the bytes, in the order of ADR 0017: `TooLarge` (before reading a byte),
/// `Format` (another `SIM_VERSION` included, before any step), `TooLong` (before any step),
/// `Playback`, then `Diverged` (no partial result) or `Panicked`.
pub fn verify_replay(bytes: &[u8], limits: Limits) -> Result<VerifiedRun, Refusal> {
    let ghost = Ghost::from_bytes(bytes, limits)?;
    play_to_end(ghost).map(|(run, _game)| run)
}

/// Plays back `replay` on `game`, under the conditions of [`crate::Playback::new`] (`game` at
/// step 0, created with the players, the seed and the options of the header), and gives the
/// verified run with the game after the last step. Only the 24 hour ceiling of the playback
/// applies: the replay is already read.
pub fn verify_replay_with<G: MiniGame>(
    replay: Replay,
    game: G,
) -> Result<(VerifiedRun, G), Refusal> {
    play_to_end(Ghost::new(replay, game)?)
}

/// Plays every step of a ghost just created (at step 0), comparing every checkpoint, then reads
/// the checksum and the ranking under the guard. A panic while reading them is reported at the
/// last step, whose state is read.
pub(crate) fn play_to_end<G: MiniGame>(mut ghost: Ghost<G>) -> Result<(VerifiedRun, G), Refusal> {
    let header = *ghost.replay().header();
    let steps = ghost.total_steps();
    match ghost.advance_to(steps) {
        GhostStatus::Finished => {}
        status => {
            return Err(status
                .refusal()
                .expect("a ghost played up to its last step is not running"));
        }
    }
    let game = ghost.into_game().expect("a finished ghost holds its game");
    let (final_state, ranking) = guard(|| (game.checksum(), game.ranking()), steps)?;
    let run = VerifiedRun {
        header,
        steps,
        final_state,
        ranking,
    };
    Ok((run, game))
}

#[cfg(test)]
mod tests {
    //! Critère 13 de la spec 007 sur un petit jeu de test : un compteur qui panique au pas
    //! choisi, ou en rendant son classement, et dont la partie finit au pas choisi.

    use core::num::NonZeroU16;

    use sb_sim::{ArenaId, Button, StepInput};

    use super::*;
    use crate::{Checkpoint, Divergence, GameSetup, PlaybackError, Recorder};

    /// Counts the jumps of each player. Over from step `over_at` (ranking: one place per player,
    /// the most jumps first, ties shared); panics while playing step `panic_at`, or in
    /// `ranking()` if `ranking_panics`.
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Counter {
        step: u32,
        jumps: Vec<u64>,
        over_at: Option<u32>,
        panic_at: Option<u32>,
        ranking_panics: bool,
    }

    impl Counter {
        fn new() -> Self {
            Counter {
                step: 0,
                jumps: vec![0; PLAYERS],
                over_at: None,
                panic_at: None,
                ranking_panics: false,
            }
        }
    }

    impl MiniGame for Counter {
        fn advance(&mut self, inputs: &[StepInput]) {
            assert_eq!(inputs.len(), self.jumps.len());
            for (count, input) in self.jumps.iter_mut().zip(inputs) {
                *count += u64::from(input.jump.pressed);
            }
            if self.panic_at == Some(self.step + 1) {
                panic!("counter panics at step {}", self.step + 1);
            }
            self.step += 1;
        }

        fn step(&self) -> u32 {
            self.step
        }

        fn checksum(&self) -> u64 {
            self.jumps.iter().fold(u64::from(self.step), |sum, &count| {
                sum.rotate_left(17) ^ count
            })
        }

        fn ranking(&self) -> Vec<u8> {
            if self.ranking_panics {
                panic!("no ranking");
            }
            if self.over_at.is_none_or(|over| self.step < over) {
                return Vec::new();
            }
            self.jumps
                .iter()
                .map(|mine| {
                    let ahead = self.jumps.iter().filter(|other| *other > mine).count();
                    u8::try_from(ahead + 1).unwrap()
                })
                .collect()
        }
    }

    const PLAYERS: usize = 2;

    fn header() -> Header {
        Header {
            game: GameSetup::Sandbox {
                arena: ArenaId::TestArena,
            },
            players: PLAYERS as u8,
            seed: 11,
            checkpoint_interval: NonZeroU16::new(10).unwrap(),
        }
    }

    /// Player 0 jumps every second step, player 1 every third.
    fn inputs(steps: u32) -> Vec<Vec<StepInput>> {
        (1..=steps)
            .map(|step| {
                (0..PLAYERS)
                    .map(|slot| StepInput {
                        jump: Button {
                            pressed: step.is_multiple_of([2, 3][slot]),
                            held: false,
                        },
                        ..StepInput::default()
                    })
                    .collect()
            })
            .collect()
    }

    fn record(inputs: &[Vec<StepInput>]) -> Replay {
        let mut game = Counter::new();
        let mut recorder = Recorder::new(header()).unwrap();
        for step_inputs in inputs {
            game.advance(step_inputs);
            recorder
                .record(game.step(), step_inputs, game.checksum())
                .unwrap();
        }
        recorder.finish()
    }

    fn played(inputs: &[Vec<StepInput>], game: Counter) -> Counter {
        let mut game = game;
        for step_inputs in inputs {
            game.advance(step_inputs);
        }
        game
    }

    #[test]
    fn a_whole_replay_gives_what_the_simulation_computed() {
        let inputs = inputs(45);
        let game = Counter {
            over_at: Some(40),
            ..Counter::new()
        };
        let direct = played(&inputs, game.clone());
        let (run, last) = verify_replay_with(record(&inputs), game).unwrap();
        assert_eq!(last, direct);
        assert_eq!(
            run,
            VerifiedRun {
                header: header(),
                steps: 45,
                final_state: direct.checksum(),
                ranking: vec![1, 2],
            }
        );
    }

    #[test]
    fn a_game_not_over_gives_an_empty_ranking_and_succeeds() {
        let inputs = inputs(25);
        let (run, _) = verify_replay_with(record(&inputs), Counter::new()).unwrap();
        assert_eq!(run.ranking, Vec::<u8>::new());
        assert_eq!(run.steps, 25);
        assert_eq!(run.final_state, played(&inputs, Counter::new()).checksum());
    }

    #[test]
    fn a_replay_of_0_steps_gives_the_game_at_step_0() {
        let (run, last) = verify_replay_with(record(&[]), Counter::new()).unwrap();
        assert_eq!(last, Counter::new());
        assert_eq!(run.steps, 0);
        assert_eq!(run.final_state, Counter::new().checksum());
        assert!(run.ranking.is_empty());
    }

    #[test]
    fn the_result_is_computed_not_read_in_the_file() {
        // Same inputs, a game that plays them differently: every checkpoint differs, so the
        // replay is refused at the first one; nothing of the file is given as a result.
        let inputs = inputs(30);
        let replay = record(&inputs);
        let other = Counter {
            jumps: vec![1, 0],
            ..Counter::new()
        };
        let refused = verify_replay_with(replay.clone(), other.clone()).map(|(run, _)| run);
        let expected = replay.checkpoints()[0];
        let mut first_ten = other;
        for step_inputs in &inputs[..10] {
            first_ten.advance(step_inputs);
        }
        assert!(matches!(
            refused,
            Err(Refusal::Diverged(Divergence { index: 0, expected: e, actual }))
                if e == expected && actual.state == first_ten.checksum()
        ));
    }

    #[test]
    fn a_wrong_last_checkpoint_is_a_divergence_at_the_last_step() {
        let inputs = inputs(37);
        let recorded = record(&inputs);
        let mut checkpoints = recorded.checkpoints().to_vec();
        let last = checkpoints.len() - 1;
        checkpoints[last].digest ^= 1 << 40;
        let expected = checkpoints[last];
        let replay = Replay::new(*recorded.header(), &inputs, checkpoints).unwrap();
        assert_eq!(
            verify_replay_with(replay, Counter::new()).map(|(run, _)| run),
            Err(Refusal::Diverged(Divergence {
                index: last,
                expected,
                actual: Checkpoint {
                    digest: expected.digest ^ (1 << 40),
                    ..expected
                },
            }))
        );
        assert_eq!(expected.step, 37);
    }

    #[test]
    fn a_panic_while_playing_is_a_refusal() {
        let inputs = inputs(30);
        for step in [1, 17, 30] {
            let game = Counter {
                panic_at: Some(step),
                ..Counter::new()
            };
            assert_eq!(
                verify_replay_with(record(&inputs), game).map(|(run, _)| run),
                Err(Refusal::Panicked {
                    step,
                    message: format!("counter panics at step {step}"),
                })
            );
        }
    }

    #[test]
    fn a_panic_while_reading_the_ranking_is_a_refusal_at_the_last_step() {
        let game = Counter {
            ranking_panics: true,
            ..Counter::new()
        };
        assert_eq!(
            verify_replay_with(record(&inputs(12)), game).map(|(run, _)| run),
            Err(Refusal::Panicked {
                step: 12,
                message: "no ranking".to_owned(),
            })
        );
    }

    #[test]
    fn a_panic_while_creating_is_a_refusal_at_step_0() {
        /// A game whose clone panics: the ghost clones the game at step 0.
        #[derive(Debug)]
        struct BadClone;
        impl Clone for BadClone {
            fn clone(&self) -> Self {
                panic!("no clone")
            }
        }
        impl MiniGame for BadClone {
            fn advance(&mut self, _: &[StepInput]) {}
            fn step(&self) -> u32 {
                0
            }
            fn checksum(&self) -> u64 {
                0
            }
            fn ranking(&self) -> Vec<u8> {
                Vec::new()
            }
        }
        assert_eq!(
            verify_replay_with(record(&inputs(3)), BadClone).map(|(run, _)| run),
            Err(Refusal::Panicked {
                step: 0,
                message: "no clone".to_owned(),
            })
        );
    }

    #[test]
    fn a_game_already_started_is_refused_by_the_playback() {
        let inputs = inputs(5);
        let started = played(&inputs[..2], Counter::new());
        assert_eq!(
            verify_replay_with(record(&inputs), started).map(|(run, _)| run),
            Err(Refusal::Playback(PlaybackError::GameNotAtStart { step: 2 }))
        );
    }

    // Determinism: two verifications of the same replay give the same result.
    #[test]
    fn two_verifications_agree() {
        let inputs = inputs(53);
        let game = Counter {
            over_at: Some(50),
            ..Counter::new()
        };
        let first = verify_replay_with(record(&inputs), game.clone()).unwrap();
        let second = verify_replay_with(record(&inputs), game).unwrap();
        assert_eq!(first, second);
    }
}
