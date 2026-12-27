//! Déterminisme du Parkour (spec 007, critère 22, tâche 11, ADR 0023 point 9), par l'interface
//! publique seule : des essais entiers sur le parcours de test, jusqu'à l'arrivée ou à la mort sur
//! les piques, à statut, sommes, temps et temps de passage figés, les mêmes sous Windows et Linux,
//! en debug et en release. Les entrées viennent du pilote de `parkour/pilot.rs`, partagé avec `sb_net`.
//!
//! Les tests de `sb_sim` sur l'état privé (`games/parkour/tests.rs`) couvrent le reste : règles une
//! par une, autres fins, taille de l'état, somme sensible à chaque champ, `ParkourSolo`.

#[path = "parkour/pilot.rs"]
mod pilot;

use pilot::{POSES, new_run, run_inputs};
use sb_sim::{MAX_GATES, MiniGame, Parkour, RunStatus, SIM_VERSION, StepInput};

/// Steps played after the end of the run, where only the step goes on.
const AFTER_OVER: u32 = 60;

/// The frozen runs: seed of the pilot, and steps of its walk before it goes to the finish. The
/// first one goes straight there. The others were chosen among the first 100 seeds for runs that go
/// through the eleven poses, and reach the finish after their walk, but for the last one: it dies on
/// the spikes during its walk, so that the rule of the spikes is frozen too.
const RUNS: [(u64, u32); 5] = [(0, 0), (25, 1200), (53, 1200), (3, 2400), (43, 1200)];

/// Plays `inputs` from the step of `game` to `last` included; checksum after each step.
fn play(game: &mut Parkour, inputs: &[StepInput], last: usize) -> Vec<u64> {
    let mut sums = Vec::new();
    while (game.step() as usize) < last {
        game.advance(&[inputs[game.step() as usize]]);
        sums.push(game.checksum());
    }
    sums
}

/// FNV-1a 64 of the checksums of a run, little-endian bytes, one after the other (as in
/// `determinism.rs`).
fn digest(sums: &[u64]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in sums.iter().flat_map(|sum| sum.to_le_bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Step of the end, status, time, split times, checksum of the state after the last step
/// (`AFTER_OVER` steps later), and `digest` of the checksums, one per step.
type FrozenRun = (u32, RunStatus, i32, [i32; MAX_GATES], u64, u64);

/// Frozen values of the runs of `RUNS`, for `SIM_VERSION` 14 (the same as for 10: neither the
/// parry window nor the arenas exist here). The same on Windows and Linux, in debug and in release (spec 007,
/// criterion 22).
///
/// After a change of the rules of the Parkour (bump `SIM_VERSION`, ADR 0002 and ADR 0023 point
/// 9), or of the test course (ADR 0022, point 4), the failure message of
/// `whole_runs_are_deterministic_and_frozen` prints the new values to copy here.
const FROZEN_PARKOUR_RUN: [FrozenRun; 5] = [
    (
        281,
        RunStatus::Finished,
        4673,
        [1073, 2184, 3747, 0, 0],
        0x772f_0963_2d25_7603,
        0x91d5_066e_af9b_e589,
    ),
    (
        1374,
        RunStatus::Finished,
        22899,
        [1056, 11988, 13315, 0, 0],
        0xe895_23b0_c3a8_d649,
        0x6e24_81c6_8ebe_2764,
    ),
    (
        1366,
        RunStatus::Finished,
        22756,
        [995, 2487, 3647, 0, 0],
        0x37a7_4704_c47b_7251,
        0x8659_4a84_159d_0201,
    ),
    (
        2645,
        RunStatus::Finished,
        44081,
        [778, 1953, 2585, 0, 0],
        0x5094_8714_be7c_fd61,
        0x8afd_744a_e4da_e088,
    ),
    (
        847,
        RunStatus::Spiked,
        14116,
        [1298, 4125, 5863, 0, 0],
        0xff5f_f25b_5f88_e614,
        0x4fa7_5dbb_5f37_1be5,
    ),
];

// Des essais entiers. Le pilote, relancé, tire les mêmes entrées ; ces entrées, passées par le
// format compact (`to_bits`, `from_bits`), donnent deux fois les mêmes sommes à chaque pas et le
// même état ; sauvegarde au milieu de l'essai, suite, restauration et reprise ; rollback : une
// partie sauvegardée au milieu joue 120 pas d'une autre branche, est écrasée par la sauvegarde et
// reprend à l'identique. Enfin le pas de la fin, le statut, le temps, les temps de passage, la
// somme du dernier état et l'empreinte des sommes sont figés.
#[test]
fn whole_runs_are_deterministic_and_frozen() {
    let mut actual: Vec<FrozenRun> = Vec::new();
    for (draw_seed, wander) in RUNS {
        let context = format!("seed {draw_seed}, walk of {wander} steps");
        let draw = |seed| run_inputs(seed, wander, 0, AFTER_OVER);
        let (inputs, over_at, status) = draw(draw_seed);
        assert_eq!(
            draw(draw_seed),
            (inputs.clone(), over_at, status),
            "{context}"
        );
        assert_eq!(inputs.len(), (over_at + AFTER_OVER) as usize, "{context}");
        let inputs: Vec<StepInput> = inputs
            .iter()
            .map(|input| StepInput::from_bits(input.to_bits()).unwrap())
            .collect();
        let steps = inputs.len();

        let mut end = new_run();
        let sums = play(&mut end, &inputs, steps);
        let mut again = new_run();
        assert_eq!(play(&mut again, &inputs, steps), sums, "{context}");
        assert_eq!(again, end, "{context}");
        assert_eq!(end.run_view().status, status, "{context}");

        let middle = over_at as usize / 2;
        let mut game = new_run();
        let head = play(&mut game, &inputs, middle);
        let saved = game.clone();
        let tail = play(&mut game, &inputs, steps);
        assert_eq!([&head[..], &tail[..]].concat(), sums, "{context}");
        let mut restored = saved.clone();
        assert_eq!(play(&mut restored, &inputs, steps), tail, "{context}");
        assert_eq!(restored, end, "{context}");

        // Rollback: the live game plays another branch, then the save is loaded into it.
        let other: Vec<StepInput> = inputs.iter().rev().copied().collect();
        let mut live = saved.clone();
        let branch = play(&mut live, &other, middle + 120);
        assert_ne!(branch, tail[..120], "{context}: the branch must differ");
        live.clone_from(&saved);
        assert_eq!(play(&mut live, &inputs, steps), tail, "{context}");
        assert_eq!(live, end, "{context}");

        let view = end.run_view();
        actual.push((
            over_at,
            view.status,
            view.elapsed_ms,
            view.gate_ms,
            end.checksum(),
            digest(&sums),
        ));
    }

    assert_eq!(
        SIM_VERSION, 14,
        "new simulation version: freeze the new values below"
    );
    let new_values: String = actual
        .iter()
        .map(|(over_at, status, time, gates, state, digest)| {
            format!(
                "    ({over_at}, RunStatus::{status:?}, {time}, {gates:?}, \
                 0x{state:016x}, 0x{digest:016x}),\n"
            )
        })
        .collect();
    assert_eq!(
        actual, FROZEN_PARKOUR_RUN,
        "the frozen runs of the Parkour changed. These values also depend on the test harness \
         (parkour/pilot.rs, RUNS, AFTER_OVER): if only the harness changed, copy the new values \
         without bumping SIM_VERSION. If the simulation changed on purpose (SIM_VERSION bumped), \
         copy into FROZEN_PARKOUR_RUN:\n{new_values}"
    );
}

// Les essais figés ne sont pas à vide, lu dans les vues pas après pas : chaque point de passage
// est compté à son pas, avec un temps de ce pas, et la fin aussi. Seule l'arrivée est classée. Ceux
// qui se promènent passent par les onze poses et repassent en arrière un point déjà compté, sans
// rien changer.
#[test]
fn the_frozen_runs_go_through_every_rule() {
    for (draw_seed, wander) in RUNS {
        let context = format!("seed {draw_seed}, walk of {wander} steps");
        let (inputs, over_at, status) = run_inputs(draw_seed, wander, 0, AFTER_OVER);
        let mut game = new_run();
        let gates = game.course().gates;
        let mut seen = [0; POSES.len()];
        let mut back = 0;
        for input in inputs {
            let (before, x) = (game.run_view(), game.player_view().pos.x);
            game.advance(&[input]);
            let (view, me) = (game.run_view(), game.player_view());
            let step = i32::try_from(game.step()).unwrap();
            let of_this_step = (step - 1) * 50 / 3..=step * 50 / 3;

            let finished = status == RunStatus::Finished && game.step() >= over_at;
            assert_eq!(game.ranking().is_empty(), !finished, "{context}");
            for passed in before.gates_passed..view.gates_passed {
                let time = view.gate_ms[usize::from(passed)];
                assert!(of_this_step.contains(&time), "{context}: {view:?}");
            }
            if game.step() == over_at {
                assert!(of_this_step.contains(&view.elapsed_ms), "{context}");
            } else if game.step() > over_at {
                assert_eq!(view, before, "{context}: over");
                assert_eq!(me.prev_pos, me.pos, "{context}: over");
            }
            back += gates[..usize::from(before.gates_passed)]
                .iter()
                .filter(|gate| me.pos.x < gate.x && gate.x <= x)
                .count();
            seen[POSES.iter().position(|&pose| pose == me.pose).unwrap()] += 1;
        }
        println!("{context}: {status:?} at {over_at}, {back} gates passed back, {seen:?}");
        let view = game.run_view();
        assert_eq!(view.status, status, "{context}");
        assert_eq!(usize::from(view.gates_passed), gates.len(), "{context}");
        assert!(view.gate_ms[..gates.len()].is_sorted(), "{context}");
        if wander > 0 {
            let walked = over_at > wander;
            assert_eq!(walked, status == RunStatus::Finished, "{context}");
            assert!(back > 0, "{context}: no gate passed back");
            assert!(seen.iter().all(|&steps| steps > 0), "{context}: {seen:?}");
        }
    }
}
