//! Déterminisme de Last Stand (spec 006, critère 20, tâche 21), par l'interface publique seule :
//! des manches entières à 2, 3, 5 et 8 joueurs, jusqu'à la mort subite et à la fin, à sommes
//! figées, les mêmes sous Windows et Linux, en debug et en release. Les entrées viennent du
//! pilote de `last_stand/round.rs`, partagé avec `sb_replay` et `sb_net`.
//!
//! Les tests de `sb_sim` sur l'état privé (`games/last_stand/tests.rs`) couvrent le reste du
//! critère 20 : taille de l'état, somme sensible à chaque champ, tirages longs.

#[path = "last_stand/round.rs"]
mod round;

use round::{Event, Events, count, events, named, round_inputs};
use sb_sim::{LastStand, MiniGame, SIM_VERSION, StepInput};

/// Seed of the game of every frozen round.
const GAME_SEED: u64 = 0x5eed_0021;

/// Steps played after the end of the round, where only the step goes on.
const AFTER_OVER: u32 = 60;

/// A round longer than this is stuck.
const MAX_STEPS: usize = 12_000;

/// The frozen rounds: number of players, and seed of the pilot. Seeds chosen among the first 40
/// for rounds that go through every event of `Event::ALL`; with 5 and 8 players, two players are
/// also eliminated at the same step (the tie break of criterion 9), the last two at 5. With the
/// parry window of 14 steps (`SIM_VERSION` 11), the seeds 7, 13 and 2 of 3, 5 and 8 players no longer
/// went through all of that: no ledge grab with 7 and 13, no two eliminated together with 13 and 2.
const ROUNDS: [(usize, u64); 4] = [(2, 8), (3, 18), (5, 38), (8, 20)];

fn new_game(players: usize) -> LastStand {
    LastStand::new(players, GAME_SEED)
}

/// Plays `inputs` from the step of `game` to `last` included; checksum after each step.
fn play(game: &mut LastStand, inputs: &[Vec<StepInput>], last: usize) -> Vec<u64> {
    let mut sums = Vec::new();
    while (game.step() as usize) < last {
        game.advance(&inputs[game.step() as usize]);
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

/// Frozen values of the rounds of `ROUNDS`, for `SIM_VERSION` 12 (the same as for 11:
/// the flat arena keeps its sums, spec 016): number of players, step at which the round ends, checksum of
/// the state after the last step (`AFTER_OVER` steps later), and `digest` of the checksums, one
/// per step. The same on Windows and Linux, in debug and in release (spec 006, criterion 20).
///
/// After a change of the rules of Last Stand (bump `SIM_VERSION`, ADR 0002 and ADR 0015 point
/// 11), the failure message of `whole_rounds_are_deterministic_and_frozen` prints the new values
/// to copy here; the procedure of `SIM_VERSION` then records the frozen replays of `sb_replay`
/// again, `last_stand.sbr` included.
const FROZEN_LAST_STAND_RUN: [(usize, u32, u64, u64); 4] = [
    (2, 4938, 0x4477_9d55_0315_0ac1, 0x6c9e_dbe7_fc15_8127),
    (3, 4545, 0x1ca2_fbee_769a_f710, 0xa58f_a258_3659_25d7),
    (5, 4361, 0x735a_f031_214f_b29f, 0x6a1b_b606_52b5_5ac7),
    (8, 4938, 0x2d01_5e29_e496_c558, 0x3356_7662_167e_d880),
];

// Critère 20 : à 2, 3, 5 et 8 joueurs, une manche entière. Le pilote, relancé, tire les mêmes
// entrées ; ces entrées, passées par le format compact (`to_bits`, `from_bits`), donnent deux
// fois les mêmes sommes à chaque pas et le même état ; sauvegarde au milieu de la manche, suite,
// restauration et reprise ; rollback : une partie sauvegardée au milieu joue 120 pas d'une autre
// branche, est écrasée par la sauvegarde et reprend à l'identique. Enfin le pas de la fin, la
// somme du dernier état et l'empreinte des sommes sont figés.
#[test]
fn whole_rounds_are_deterministic_and_frozen() {
    let mut actual = Vec::new();
    for (players, draw_seed) in ROUNDS {
        let draw = |seed| round_inputs(players, GAME_SEED, seed, 0, AFTER_OVER, MAX_STEPS);
        let (inputs, over_at) = draw(draw_seed);
        assert_eq!(draw(draw_seed), (inputs.clone(), over_at), "{players}");
        assert_eq!(inputs.len(), (over_at + AFTER_OVER) as usize, "{players}");
        let inputs: Vec<Vec<StepInput>> = inputs
            .iter()
            .map(|step| {
                step.iter()
                    .map(|input| StepInput::from_bits(input.to_bits()).unwrap())
                    .collect()
            })
            .collect();
        let steps = inputs.len();

        let mut end = new_game(players);
        let sums = play(&mut end, &inputs, steps);
        let mut again = new_game(players);
        assert_eq!(play(&mut again, &inputs, steps), sums, "{players} players");
        assert_eq!(again, end, "{players} players");
        assert_eq!(end.round_view().over_at, over_at, "{players} players");
        let mut ranking = end.ranking();
        ranking.sort_unstable();
        assert!(
            ranking
                .iter()
                .copied()
                .eq(1..=u8::try_from(players).unwrap()),
            "{players} players: {ranking:?}"
        );

        let middle = over_at as usize / 2;
        let mut game = new_game(players);
        let head = play(&mut game, &inputs, middle);
        let saved = game.clone();
        let tail = play(&mut game, &inputs, steps);
        assert_eq!([&head[..], &tail[..]].concat(), sums, "{players} players");
        let mut restored = saved.clone();
        assert_eq!(play(&mut restored, &inputs, steps), tail, "{players}");
        assert_eq!(restored, end, "{players} players");

        // Rollback: the live game plays another branch, then the save is loaded into it.
        let (other, _) = draw(draw_seed + 1);
        let mut live = saved.clone();
        let branch = play(&mut live, &other, middle + 120);
        assert_ne!(branch, tail[..120], "{players}: the branch must differ");
        live.clone_from(&saved);
        assert_eq!(play(&mut live, &inputs, steps), tail, "{players} players");
        assert_eq!(live, end, "{players} players");

        actual.push((players, over_at, end.checksum(), digest(&sums)));
    }

    assert_eq!(
        SIM_VERSION, 12,
        "new simulation version: freeze the new values below"
    );
    let new_values: String = actual
        .iter()
        .map(|(players, over_at, state, digest)| {
            format!("    ({players}, {over_at}, 0x{state:016x}, 0x{digest:016x}),\n")
        })
        .collect();
    assert_eq!(
        actual, FROZEN_LAST_STAND_RUN,
        "the frozen rounds of Last Stand changed. These sums also depend on the test harness \
         (last_stand/round.rs, ROUNDS, AFTER_OVER): if only the harness changed, copy the new \
         sums without bumping SIM_VERSION. If the simulation changed on purpose (SIM_VERSION \
         bumped), copy into FROZEN_LAST_STAND_RUN:\n{new_values}"
    );
}

// Les manches figées ne sont pas à vide : chacune traverse, lu dans les vues pas après pas, les
// trois coups, la charge et le coup chargé, la parade réussie et ratée, la projection, l'accroche,
// les cinq paliers, l'élimination de tous les joueurs sauf un, la mort subite et la fin.
#[test]
fn the_frozen_rounds_go_through_every_rule() {
    for (players, draw_seed) in ROUNDS {
        let (inputs, over_at) =
            round_inputs(players, GAME_SEED, draw_seed, 0, AFTER_OVER, MAX_STEPS);
        let mut game = new_game(players);
        let mut seen: Vec<Events> = Vec::new();
        for step in &inputs {
            game.advance(step);
            seen.push(events(&game));
            assert_eq!(game.ranking().is_empty(), game.step() < over_at);
        }
        let counts = count(&seen);
        println!("{players} players, over at {over_at}: {}", named(&counts));
        for (event, count) in Event::ALL.iter().zip(counts) {
            let expected = match event {
                Event::Shrink => Some(5),
                Event::SuddenDeath | Event::Over => Some(1),
                Event::Elimination => Some(u32::try_from(players - 1).unwrap()),
                _ => None,
            };
            match expected {
                Some(expected) => assert_eq!(count, expected, "{players} players: {event:?}"),
                None => assert!(count > 0, "{players} players: no {event:?}"),
            }
        }
        // The tie break of criterion 9 at 5 and 8 players.
        let mut out: Vec<u32> = (0..players)
            .map(|slot| game.contender_view(slot).eliminated_at)
            .filter(|&at| at != 0)
            .collect();
        out.sort_unstable();
        let together = out.windows(2).any(|pair| pair[0] == pair[1]);
        assert_eq!(together, players >= 5, "{players} players: {out:?}");
        if players == 5 {
            // The last two eliminated fall together: the tie break decides the second place.
            assert_eq!(out[out.len() - 2], out[out.len() - 1], "{out:?}");
        }
    }
}
