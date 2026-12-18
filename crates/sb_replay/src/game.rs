//! Liste des jeux qu'un replay sait décrire : numéro du jeu dans l'en-tête, puis ses options
//! (ADR 0008). Le jeu 0 est le bac à sable ; ses options font 1 octet, le numéro de l'arène.
//! Les numéros écrits ici ne changent plus : un nouveau jeu ou une nouvelle arène prend le
//! numéro suivant.

use sb_sim::ArenaId;

use crate::ReplayError;

/// Game number of the sandbox in the header.
pub const SANDBOX_GAME_ID: u8 = 0;

/// The game a replay plays, with its options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameSetup {
    /// Sandbox of milestone 1 (game 0). Options: one byte, the arena number.
    Sandbox { arena: ArenaId },
}

impl GameSetup {
    /// Game number written in the header.
    pub fn game_id(self) -> u8 {
        match self {
            GameSetup::Sandbox { .. } => SANDBOX_GAME_ID,
        }
    }

    /// Option bytes written after the options length.
    pub(crate) fn options(self) -> Vec<u8> {
        match self {
            GameSetup::Sandbox { arena } => vec![arena_number(arena)],
        }
    }

    /// Content checks of the game and its options, in the order of ADR 0008: unknown game,
    /// then unexpected options length, then unknown arena.
    pub(crate) fn decode(game: u8, options: &[u8]) -> Result<Self, ReplayError> {
        match game {
            SANDBOX_GAME_ID => {
                let &[arena] = options else {
                    return Err(ReplayError::UnexpectedOptionsLength {
                        game,
                        length: u16::try_from(options.len()).unwrap_or(u16::MAX),
                    });
                };
                let arena = arena_from_number(arena).ok_or(ReplayError::UnknownArena(arena))?;
                Ok(GameSetup::Sandbox { arena })
            }
            _ => Err(ReplayError::UnknownGame(game)),
        }
    }
}

/// Arena number in the sandbox options. Same numbers as `ArenaId` (ADR 0006 section 4),
/// written out so that a new arena does not compile until it has its number here.
pub fn arena_number(arena: ArenaId) -> u8 {
    match arena {
        ArenaId::TestArena => 0,
        ArenaId::TestTrack => 1,
    }
}

/// Inverse of [`arena_number`]. `None` for an unknown number.
pub fn arena_from_number(number: u8) -> Option<ArenaId> {
    match number {
        0 => Some(ArenaId::TestArena),
        1 => Some(ArenaId::TestTrack),
        _ => None,
    }
}
