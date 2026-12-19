//! Mesure affichée de la piste technique (spec 007, critère 19 ; ADR 0017, point 3) : coût d'un
//! pas de fantôme à 8 joueurs et d'une vérification de 2 700 pas (45 s, H), sur le bac à sable à
//! 8 joueurs dans l'arène et sur la piste, avec des entrées tirées à graine fixe et enregistrées
//! ici par la simulation (aucun nouveau fichier figé).
//!
//! **Aucune limite n'est affirmée** (critère 19) et aucune assertion ne dépend d'une durée
//! (critère 17) : l'horloge est lue pour afficher, seulement. Ce qui est affirmé est déterministe :
//! le résultat de la vérification, le statut du fantôme et son compteur de pas simulés.
//! Les chiffres sont sur les lignes qui commencent par `record-cost:`, visibles avec
//! `cargo test -p sb_replay --release --test cost -- --nocapture` (la spec demande la release ;
//! le debug est affiché pour comparaison). Seul ce test est dans ce fichier : `cargo test` lance
//! les fichiers de test l'un après l'autre, donc aucun autre test de `sb_replay` ne tourne pendant
//! la mesure. Médianes sur quelques répétitions, durées en nanosecondes entières.

use std::time::Instant;

use sb_replay::{
    DEFAULT_CHECKPOINT_INTERVAL, Game, GameSetup, Ghost, GhostStatus, Header, Limits, Recorder,
    Replay, verify_replay,
};
use sb_sim::{ArenaId, Button, Horizontal, MAX_PLAYERS, MiniGame, StepInput};

/// Steps of the measured replay: 45 s, the longest course of the sheet (H).
const STEPS: u32 = 2700;

const SEED: u64 = 0x5eed_0007_0006_0019;

/// SplitMix64, for the drawn inputs.
struct Draw(u64);

impl Draw {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }
}

/// Drawn inputs of `players` players: directions kept for a while, jumps and buttons now and
/// then, so that the stickmen move (`inputs[step - 1][slot]`).
fn drawn_inputs(seed: u64, players: usize, steps: u32) -> Vec<Vec<StepInput>> {
    let mut draw = Draw(seed);
    let mut last = vec![StepInput::default(); players];
    (0..steps)
        .map(|_| {
            for input in &mut last {
                if draw.below(20) == 0 {
                    input.direction.horizontal =
                        [Horizontal::None, Horizontal::Left, Horizontal::Right]
                            [usize::try_from(draw.below(3)).unwrap()];
                }
                let jump = draw.below(8) == 0;
                input.jump = Button {
                    pressed: jump && !input.jump.held,
                    held: jump,
                };
                input.action.pressed = draw.below(50) == 0;
            }
            last.clone()
        })
        .collect()
}

/// A replay of `STEPS` steps, 8 players in `arena`, recorded by the simulation.
fn recorded(arena: ArenaId) -> Vec<u8> {
    let header = Header {
        game: GameSetup::Sandbox { arena },
        players: u8::try_from(MAX_PLAYERS).unwrap(),
        seed: SEED,
        checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
    };
    let mut game = Game::from_header(&header).unwrap();
    let mut recorder = Recorder::new(header).unwrap();
    for inputs in drawn_inputs(SEED ^ arena as u64, MAX_PLAYERS, STEPS) {
        game.advance(&inputs);
        recorder
            .record(game.step(), &inputs, game.checksum())
            .unwrap();
    }
    recorder.finish().to_bytes()
}

fn median(mut nanos: Vec<u128>) -> u128 {
    nanos.sort_unstable();
    nanos[nanos.len() / 2]
}

/// `nanos` in microseconds, three decimals, without floating point.
fn micros(nanos: u128) -> String {
    format!("{}.{:03}", nanos / 1000, nanos % 1000)
}

// Spec 007, criterion 19: displayed, no limit asserted.
#[test]
fn the_cost_of_a_ghost_step_and_of_a_verification_is_displayed() {
    let (profile, repetitions) = if cfg!(debug_assertions) {
        ("debug", 3)
    } else {
        ("release", 30)
    };
    for arena in [ArenaId::TestArena, ArenaId::TestTrack] {
        let bytes = recorded(arena);
        let context = format!("{arena:?}, {MAX_PLAYERS} players, {STEPS} steps");
        let expected = verify_replay(&bytes, Limits::UNLIMITED).unwrap();
        assert_eq!(expected.steps, STEPS);

        // Verification of the whole file, reading included.
        let verifications: Vec<u128> = (0..repetitions)
            .map(|_| {
                let start = Instant::now();
                let run = verify_replay(&bytes, Limits::UNLIMITED);
                let nanos = start.elapsed().as_nanos();
                assert_eq!(run.as_ref(), Ok(&expected), "{context}");
                nanos
            })
            .collect();

        // Ghost, one step per call as a game would drive it; a rewind between two passes.
        let mut ghost = Ghost::from_bytes(&bytes, Limits::UNLIMITED).unwrap();
        let mut steps = Vec::new();
        let mut passes = Vec::new();
        for _ in 0..repetitions {
            ghost.rewind();
            let pass = Instant::now();
            for step in 1..=STEPS {
                let start = Instant::now();
                ghost.advance_to(step);
                steps.push(start.elapsed().as_nanos());
            }
            passes.push(pass.elapsed().as_nanos());
            assert_eq!(ghost.status(), &GhostStatus::Finished, "{context}");
            let game = ghost.game().unwrap();
            assert_eq!(game.checksum(), expected.final_state, "{context}");
        }
        // Deterministic count: exactly the steps asked for, never one more.
        assert_eq!(
            ghost.simulated_steps(),
            u64::from(STEPS) * u64::try_from(repetitions).unwrap(),
            "{context}"
        );
        assert_eq!(
            Replay::from_bytes(&bytes).unwrap().step_count(),
            ghost.total_steps()
        );

        println!(
            "record-cost: {context}, {profile}, {} bytes, median of {repetitions}: \
             verify_replay {} us; ghost pass of {STEPS} steps {} us; ghost step \
             (advance_to(step + 1)), median of {} steps, {} us",
            bytes.len(),
            micros(median(verifications)),
            micros(median(passes)),
            steps.len(),
            micros(median(steps)),
        );
    }
}
