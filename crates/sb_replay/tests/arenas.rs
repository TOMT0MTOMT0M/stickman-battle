//! Spec 016, critère 4 : un replay sur chaque arène s'écrit, se relit et se rejoue à l'identique.

mod common;

use common::record_with_simulation;
use sb_replay::{DEFAULT_CHECKPOINT_INTERVAL, GameSetup, Header, Playback, Replay, Verdict};
use sb_sim::{LastStandArenaId, SabreArenaId, StepInput};

/// Inputs drawn from a small fixed generator, held 8 steps.
fn drawn(players: usize, steps: usize) -> Vec<Vec<StepInput>> {
    let mut state = 16u64;
    let mut held = vec![StepInput::default(); players];
    (0..steps)
        .map(|step| {
            if step % 8 == 0 {
                for input in &mut held {
                    state = state
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1);
                    let bits = u16::try_from(state >> 52).unwrap();
                    *input = StepInput::from_bits(bits).unwrap_or_default();
                }
            }
            held.clone()
        })
        .collect()
}

#[test]
fn a_replay_of_each_arena_plays_back_identically_in_its_arena() {
    let sabre = SabreArenaId::ALL.map(|arena| (GameSetup::Sabre { arena }, 2));
    let last_stand = LastStandArenaId::ALL.map(|arena| (GameSetup::LastStand { arena }, 8));
    for (setup, players) in sabre.into_iter().chain(last_stand) {
        let header = Header {
            game: setup,
            players,
            seed: 16,
            checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
        };
        let inputs = drawn(usize::from(players), 900);
        let replay = record_with_simulation(header, &inputs);
        let back = Replay::from_bytes(&replay.to_bytes()).unwrap();
        assert_eq!(back.header().game, setup);
        let mut playback = Playback::from_replay(back).unwrap();
        assert_eq!(playback.run_to_end(), Verdict::Identical, "{setup:?}");
        match setup {
            GameSetup::Sabre { arena } => {
                assert_eq!(playback.game().as_sabre().unwrap().arena_id(), arena);
            }
            GameSetup::LastStand { arena } => {
                assert_eq!(playback.game().as_last_stand().unwrap().arena_id(), arena);
            }
            _ => unreachable!(),
        }
    }
}
