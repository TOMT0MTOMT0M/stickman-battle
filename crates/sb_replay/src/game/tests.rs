//! Options d'arène du Sabre et de Last Stand (spec 016 critère 4, ADR 0025).

use std::num::NonZeroU16;

use super::*;

fn setups() -> Vec<(GameSetup, Vec<u8>)> {
    let mut setups = Vec::new();
    for arena in SabreArenaId::ALL {
        let bytes = if arena == SabreArenaId::Flat {
            Vec::new()
        } else {
            vec![arena as u8]
        };
        setups.push((GameSetup::Sabre { arena }, bytes));
    }
    for arena in LastStandArenaId::ALL {
        let bytes = if arena == LastStandArenaId::Flat {
            Vec::new()
        } else {
            vec![arena as u8]
        };
        setups.push((GameSetup::LastStand { arena }, bytes));
    }
    setups
}

#[test]
fn the_arena_options_round_trip_and_create_the_game_in_its_arena() {
    for (setup, bytes) in setups() {
        assert_eq!(setup.options(), bytes);
        assert_eq!(GameSetup::decode(setup.game_id(), &bytes), Ok(setup));
        let header = Header {
            game: setup,
            players: 2,
            seed: 16,
            checkpoint_interval: NonZeroU16::new(60).unwrap(),
        };
        let game = Game::from_header(&header).unwrap();
        match setup {
            GameSetup::Sabre { arena } => assert_eq!(game.as_sabre().unwrap().arena_id(), arena),
            GameSetup::LastStand { arena } => {
                assert_eq!(game.as_last_stand().unwrap().arena_id(), arena);
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn a_null_or_unknown_arena_byte_and_a_longer_option_are_refused() {
    for game in [SABRE_GAME_ID, LAST_STAND_GAME_ID] {
        for number in [0, 4, 15, 255] {
            assert_eq!(
                GameSetup::decode(game, &[number]),
                Err(ReplayError::UnknownArena(number))
            );
        }
        for options in [&[1, 0][..], &[0, 0], &[1, 1, 1]] {
            assert_eq!(
                GameSetup::decode(game, options),
                Err(ReplayError::UnexpectedOptionsLength {
                    game,
                    length: u16::try_from(options.len()).unwrap(),
                })
            );
        }
    }
}
