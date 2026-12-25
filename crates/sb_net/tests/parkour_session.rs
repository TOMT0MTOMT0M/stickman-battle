//! Parkour sous GGRS (spec 007, tâche 11 ; ADR 0023, point 12, ligne « Déterminisme »).
//!
//! **Test de synchronisation** : des essais entiers sur le parcours de test, sous une
//! `SyncTestSession` (`common/sync.rs`), sans réseau, à un joueur. Le jeu est en solo : ce test ne
//! prouve pas une session, il prouve que l'état se sauvegarde, se restaure et se rejoue sans rien
//! perdre, points de passage, arrivée et temps compris.
//!
//! Les entrées viennent du pilote de `crates/sb_sim/tests/parkour/pilot.rs`, qui lit un essai
//! recevant les entrées avec le délai de la session, comme sous GGRS : l'essai arrive donc bien au
//! bout. Passé les premières images, une `SyncTestSession` rejoue chaque pas `check_distance` fois :
//! les pas joués après la fin suffisent pour que l'arrivée le soit aussi, ce que le test compte.

mod common;

#[path = "../../sb_sim/tests/parkour/pilot.rs"]
mod pilot;

use common::duel::Logged;
use common::sync::{SyncSettings, assert_not_idle, delayed, run_sync_test, straight_sums};
use pilot::{POSES, new_run, run_inputs};
use sb_net::INPUT_DELAY;
use sb_sim::{MiniGame, Parkour, RunStatus, StepInput};

/// Steps played after the end of the run, more than the longest check distance.
const AFTER_OVER: u32 = 60;

/// Seed of the pilot, and steps of its walk: straight to the finish, then a run through the eleven
/// poses, chosen among the first 100 seeds with the delay of a session.
const RUNS: [(u64, u32); 2] = [(0, 0), (19, 1200)];

#[test]
fn sync_test_passes_on_whole_runs() {
    for (draw_seed, wander) in RUNS {
        let (inputs, over_at, status) = run_inputs(draw_seed, wander, INPUT_DELAY, AFTER_OVER);
        assert_eq!(status, RunStatus::Finished, "seed {draw_seed}");
        assert!(over_at > wander, "seed {draw_seed}: the walk was cut short");
        let inputs: Vec<Vec<StepInput>> = inputs.into_iter().map(|input| vec![input]).collect();
        let steps = inputs.len();
        let received = delayed(&inputs, INPUT_DELAY);
        let mut end = new_run();
        let sums = straight_sums(&mut end, &received);
        assert_eq!(end.run_view().gates_passed, 3, "seed {draw_seed}");
        if wander > 0 {
            let mut game = new_run();
            let seen: Vec<_> = received
                .iter()
                .map(|step| {
                    game.advance(step);
                    game.player_view().pose
                })
                .collect();
            let missing: Vec<_> = POSES.iter().filter(|pose| !seen.contains(pose)).collect();
            assert!(missing.is_empty(), "seed {draw_seed}: never {missing:?}");
        }

        for check_distance in [2, 7] {
            let settings = SyncSettings {
                players: Parkour::PLAYERS,
                check_distance,
                input_delay: INPUT_DELAY,
            };
            let context = format!("Parkour, seed {draw_seed}, {settings:?}");
            let (mut game, log) = Logged::new(new_run());
            let run = run_sync_test(&mut game, settings, &inputs)
                .unwrap_or_else(|failure| panic!("{context}: {failure:?}"));
            assert_not_idle(&run, settings, steps, &context);
            assert!(run.inputs == received, "{context}: inputs received");
            let wrong = run.sums.iter().zip(&sums).position(|(a, b)| a != b);
            assert_eq!(wrong, None, "{context}: first step with another sum");
            assert_eq!(run.sums.len(), steps, "{context}");
            assert_eq!(game.game, end, "{context}");

            // The step of the finish: a first pass, then once per rollback that goes over it.
            let passes = log
                .borrow()
                .passes
                .iter()
                .filter(|p| p.step == over_at)
                .count();
            assert_eq!(passes, 1 + check_distance, "{context}: finish replayed");
        }
    }
}
