//! Critère 7 de la spec 002 sur une longue partie : 8 joueurs, 3 600 pas d'entrées tirées,
//! dans l'arène et sur la piste, tout passe par `apply_requests`. À chaque image, détour de 0 à
//! 8 pas avec d'autres entrées depuis une sauvegarde, puis chargement : le jeu est égal à ce
//! qu'il était, et la partie finit avec les mêmes sommes, pas par pas, qu'une partie jouée
//! d'une traite.

mod common;

use common::{DRAWN_SEED, DRAWN_STEPS, advance, drawn_inputs, load, save};
use ggrs::{Frame, GameStateCell};
use sb_net::{MAX_PREDICTION, apply_requests};
use sb_sim::{ArenaId, MAX_PLAYERS, MiniGame, Sandbox};

const GAME_SEED: u64 = 0x5eed_0002;

#[test]
fn save_detour_and_load_give_back_the_game_over_a_long_run() {
    let inputs = drawn_inputs(DRAWN_SEED, MAX_PLAYERS, DRAWN_STEPS);
    let detours = drawn_inputs(DRAWN_SEED + 1, MAX_PLAYERS, DRAWN_STEPS + MAX_PREDICTION);
    for arena in [ArenaId::TestArena, ArenaId::TestTrack] {
        let mut reference = Sandbox::new(MAX_PLAYERS, GAME_SEED, arena);
        let reference_sums: Vec<u64> = inputs
            .iter()
            .map(|step_inputs| {
                reference.advance(step_inputs);
                reference.checksum()
            })
            .collect();

        let mut game = Sandbox::new(MAX_PLAYERS, GAME_SEED, arena);
        let cell = GameStateCell::default();
        let mut sums = Vec::new();
        let (mut loads, mut compared, mut changed) = (0, 0, 0);
        for (i, step_inputs) in inputs.iter().enumerate() {
            let frame = Frame::try_from(i).unwrap();
            let detour = i % (MAX_PREDICTION + 1);
            if detour > 0 {
                let before = game.clone();
                let mut requests = vec![save(&cell, frame)];
                requests.extend(detours[i..i + detour].iter().map(|d| advance(d)));
                apply_requests(&mut game, MAX_PLAYERS, requests).unwrap();
                assert_eq!(game.step() as usize, i + detour);
                // The detour took another branch: its checksum is not the one of the game.
                if let Some(&sum) = reference_sums.get(i + detour - 1) {
                    compared += 1;
                    if game.checksum() != sum {
                        changed += 1;
                    }
                }
                apply_requests(&mut game, MAX_PLAYERS, vec![load(&cell, frame)]).unwrap();
                assert_eq!(game, before, "{arena:?}, frame {frame}, detour {detour}");
                loads += 1;
            }
            apply_requests(&mut game, MAX_PLAYERS, vec![advance(step_inputs)]).unwrap();
            sums.push(game.checksum());
        }
        assert_eq!(
            loads,
            DRAWN_STEPS - DRAWN_STEPS.div_ceil(MAX_PREDICTION + 1)
        );
        assert!(compared > loads * 9 / 10);
        assert!(
            changed * 10 > compared * 9,
            "{arena:?}: {changed} of {compared}"
        );
        assert_eq!(sums, reference_sums, "{arena:?}");
        assert_eq!(game, reference, "{arena:?}");
    }
}
