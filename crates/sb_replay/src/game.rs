//! Liste des jeux qu'un replay sait décrire : numéro du jeu dans l'en-tête, puis ses options
//! (ADR 0008). Le jeu 0 est le bac à sable ; ses options font 1 octet, le numéro de l'arène.
//! Le jeu 1 est le Duel au sabre (spec 003, ADR 0009) : 2 joueurs exactement.
//! Le jeu 2 est Last Stand (spec 006, critère 21 ; ADR 0015, point 10) : de 2 à 8 joueurs.
//! Options des jeux 1 et 2 (spec 016, ADR 0025) : vides pour l'arène plate, sinon 1 octet, le
//! numéro de l'arène. Un octet nul est refusé : l'arène plate ne s'écrit que d'une façon.
//! Le jeu 3 est le Parkour, « Flow » à l'écran (spec 007, critère 28 ; ADR 0023, point 8) : 9
//! octets d'options, le numéro du parcours puis son empreinte, et 1 joueur exactement.
//! Le jeu 4 est Hop (spec 017, critère 11) : options vides, de 1 à 8 joueurs, 1 = solo.
//! Les numéros écrits ici ne changent plus : un nouveau jeu ou une nouvelle arène prend le
//! numéro suivant.
//!
//! [`Game`] crée le jeu d'après l'en-tête et le fait tourner par le contrat `MiniGame`.
//! Ajouter un jeu : une variante à [`GameSetup`] et à [`Game`], puis les branches que le
//! compilateur réclame (numéro, options, lecture, création, délégation du contrat). Rien
//! d'autre ne change : l'enregistreur et la relecture ne connaissent que `MiniGame`.

use sb_sim::{
    ArenaId, CourseId, Hop, LastStand, LastStandArenaId, MAX_PLAYERS, MiniGame, Parkour, Sabre,
    SabreArenaId, Sandbox, StepInput,
};

use crate::error::PlayerCountRefusal;
use crate::{Header, PlaybackError, ReplayError};

/// Game number of the sandbox in the header.
pub const SANDBOX_GAME_ID: u8 = 0;

/// Game number of the sabre duel in the header (spec 003, criterion 10).
pub const SABRE_GAME_ID: u8 = 1;

/// Game number of Last Stand in the header (spec 006, criterion 21).
pub const LAST_STAND_GAME_ID: u8 = 2;

/// Game number of the Parkour in the header (spec 007, criterion 28).
pub const PARKOUR_GAME_ID: u8 = 3;

/// Game number of Hop in the header (spec 017, criterion 11).
pub const HOP_GAME_ID: u8 = 4;

/// The game a replay plays, with its options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameSetup {
    /// Sandbox of milestone 1 (game 0). Options: one byte, the arena number.
    Sandbox { arena: ArenaId },
    /// Sabre duel (game 1). Options: none for the flat arena, else one byte, its number;
    /// exactly 2 players.
    Sabre { arena: SabreArenaId },
    /// Last Stand (game 2). Options as for the sabre duel; 2 to 8 players.
    LastStand { arena: LastStandArenaId },
    /// One run of the Parkour (game 3). Options: the course number, then its print, 8 bytes in
    /// little endian; exactly 1 player.
    Parkour { course: CourseId },
    /// Hop (game 4). No options; 1 to 8 players, 1 plays solo.
    Hop,
}

impl GameSetup {
    /// Game number written in the header.
    pub fn game_id(self) -> u8 {
        match self {
            GameSetup::Sandbox { .. } => SANDBOX_GAME_ID,
            GameSetup::Sabre { .. } => SABRE_GAME_ID,
            GameSetup::LastStand { .. } => LAST_STAND_GAME_ID,
            GameSetup::Parkour { .. } => PARKOUR_GAME_ID,
            GameSetup::Hop => HOP_GAME_ID,
        }
    }

    /// Fewest and most players of the game, both included (ADR 0015, point 10).
    pub fn player_range(self) -> (u8, u8) {
        match self {
            GameSetup::Sandbox { .. } => (1, MAX_PLAYERS as u8),
            GameSetup::Sabre { .. } => (Sabre::PLAYERS as u8, Sabre::PLAYERS as u8),
            GameSetup::LastStand { .. } => {
                (LastStand::MIN_PLAYERS as u8, LastStand::MAX_PLAYERS as u8)
            }
            GameSetup::Parkour { .. } => (Parkour::PLAYERS as u8, Parkour::PLAYERS as u8),
            GameSetup::Hop => (Hop::MIN_PLAYERS as u8, Hop::MAX_PLAYERS as u8),
        }
    }

    /// The exact player count the game requires; `None`: it takes several counts
    /// ([`GameSetup::player_range`]).
    pub fn required_players(self) -> Option<u8> {
        let (min, max) = self.player_range();
        (min == max).then_some(min)
    }

    /// Refuses a player count outside 1 to 8, then one that the game does not take.
    pub(crate) fn check_players(self, players: u8) -> Result<(), PlayerCountRefusal> {
        if !(1..=MAX_PLAYERS).contains(&usize::from(players)) {
            return Err(PlayerCountRefusal::OutOfBounds(players));
        }
        let (min, max) = self.player_range();
        if (min..=max).contains(&players) {
            return Ok(());
        }
        let game = self.game_id();
        Err(if min == max {
            PlayerCountRefusal::Exact {
                game,
                expected: min,
                got: players,
            }
        } else {
            PlayerCountRefusal::Range {
                game,
                min,
                max,
                got: players,
            }
        })
    }

    /// Option bytes written after the options length.
    pub(crate) fn options(self) -> Vec<u8> {
        match self {
            GameSetup::Sandbox { arena } => vec![arena_number(arena)],
            GameSetup::Sabre {
                arena: SabreArenaId::Flat,
            }
            | GameSetup::LastStand {
                arena: LastStandArenaId::Flat,
            } => Vec::new(),
            GameSetup::Sabre { arena } => vec![arena as u8],
            GameSetup::LastStand { arena } => vec![arena as u8],
            GameSetup::Parkour { course } => {
                let mut options = vec![course as u8];
                options.extend_from_slice(&course.data().print.to_le_bytes());
                options
            }
            GameSetup::Hop => Vec::new(),
        }
    }

    /// Content checks of the game and its options, in the order of ADR 0008: unknown game,
    /// then unexpected options length, then unknown arena; for the Parkour, unknown course, then
    /// a print that is not the one of this build (ADR 0023, point 8).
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
            SABRE_GAME_ID => {
                let arena = match arena_option(game, options)? {
                    None => SabreArenaId::Flat,
                    Some(number) => SabreArenaId::from_u8(number)
                        .filter(|&arena| arena != SabreArenaId::Flat)
                        .ok_or(ReplayError::UnknownArena(number))?,
                };
                Ok(GameSetup::Sabre { arena })
            }
            LAST_STAND_GAME_ID => {
                let arena = match arena_option(game, options)? {
                    None => LastStandArenaId::Flat,
                    Some(number) => LastStandArenaId::from_u8(number)
                        .filter(|&arena| arena != LastStandArenaId::Flat)
                        .ok_or(ReplayError::UnknownArena(number))?,
                };
                Ok(GameSetup::LastStand { arena })
            }
            PARKOUR_GAME_ID => {
                let &[number, p0, p1, p2, p3, p4, p5, p6, p7] = options else {
                    return Err(ReplayError::UnexpectedOptionsLength {
                        game,
                        length: u16::try_from(options.len()).unwrap_or(u16::MAX),
                    });
                };
                let course =
                    CourseId::from_number(number).ok_or(ReplayError::UnknownCourse(number))?;
                let recorded = u64::from_le_bytes([p0, p1, p2, p3, p4, p5, p6, p7]);
                let expected = course.data().print;
                if recorded != expected {
                    return Err(ReplayError::CoursePrint {
                        course: number,
                        recorded,
                        expected,
                    });
                }
                Ok(GameSetup::Parkour { course })
            }
            HOP_GAME_ID => {
                if !options.is_empty() {
                    return Err(ReplayError::UnexpectedOptionsLength {
                        game,
                        length: u16::try_from(options.len()).unwrap_or(u16::MAX),
                    });
                }
                Ok(GameSetup::Hop)
            }
            _ => Err(ReplayError::UnknownGame(game)),
        }
    }
}

/// The arena byte of the sabre duel and of Last Stand: none, or one. More is refused.
fn arena_option(game: u8, options: &[u8]) -> Result<Option<u8>, ReplayError> {
    match *options {
        [] => Ok(None),
        [number] => Ok(Some(number)),
        _ => Err(ReplayError::UnexpectedOptionsLength {
            game,
            length: u16::try_from(options.len()).unwrap_or(u16::MAX),
        }),
    }
}

/// A game created from a replay header, played through the `MiniGame` contract.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Game {
    Sandbox(Sandbox),
    Sabre(Sabre),
    LastStand(LastStand),
    Parkour(Parkour),
    Hop(Hop),
}

impl Game {
    /// The game of `header`, at step 0, with its players and its seed. Refuses a player count
    /// outside 1 to 8, then one that the game does not take, instead of panicking (a
    /// `Header` can be built by hand).
    pub fn from_header(header: &Header) -> Result<Self, PlaybackError> {
        header.game.check_players(header.players)?;
        let players = usize::from(header.players);
        Ok(match header.game {
            GameSetup::Sandbox { arena } => {
                Game::Sandbox(Sandbox::new(players, header.seed, arena))
            }
            GameSetup::Sabre { arena } => Game::Sabre(Sabre::in_arena(players, header.seed, arena)),
            GameSetup::LastStand { arena } => {
                Game::LastStand(LastStand::in_arena(players, header.seed, arena))
            }
            GameSetup::Parkour { course } => {
                Game::Parkour(Parkour::new(players, header.seed, course))
            }
            GameSetup::Hop => Game::Hop(Hop::new(players, header.seed)),
        })
    }

    /// The sandbox, if this is the sandbox, for the display.
    pub fn as_sandbox(&self) -> Option<&Sandbox> {
        match self {
            Game::Sandbox(sandbox) => Some(sandbox),
            Game::Sabre(_) | Game::LastStand(_) | Game::Parkour(_) | Game::Hop(_) => None,
        }
    }

    /// The sabre duel, if this is the sabre duel, for the display (its views, ADR 0009).
    pub fn as_sabre(&self) -> Option<&Sabre> {
        match self {
            Game::Sabre(sabre) => Some(sabre),
            Game::Sandbox(_) | Game::LastStand(_) | Game::Parkour(_) | Game::Hop(_) => None,
        }
    }

    /// Last Stand, if this is Last Stand, for the display (its views, ADR 0015).
    pub fn as_last_stand(&self) -> Option<&LastStand> {
        match self {
            Game::LastStand(last_stand) => Some(last_stand),
            Game::Sandbox(_) | Game::Sabre(_) | Game::Parkour(_) | Game::Hop(_) => None,
        }
    }

    /// The run of the Parkour, if this is the Parkour, for its time and the display (its views,
    /// ADR 0023).
    pub fn as_parkour(&self) -> Option<&Parkour> {
        match self {
            Game::Parkour(parkour) => Some(parkour),
            Game::Sandbox(_) | Game::Sabre(_) | Game::LastStand(_) | Game::Hop(_) => None,
        }
    }

    /// Hop, if this is Hop, for its time and the display (its views, spec 017).
    pub fn as_hop(&self) -> Option<&Hop> {
        match self {
            Game::Hop(hop) => Some(hop),
            Game::Sandbox(_) | Game::Sabre(_) | Game::LastStand(_) | Game::Parkour(_) => None,
        }
    }
}

// Every method of the contract is forwarded: a forgotten one with a default value would answer
// that default without an error.
#[deny(clippy::missing_trait_methods)]
impl MiniGame for Game {
    fn advance(&mut self, inputs: &[StepInput]) {
        match self {
            Game::Sandbox(sandbox) => sandbox.advance(inputs),
            Game::Sabre(sabre) => sabre.advance(inputs),
            Game::LastStand(last_stand) => last_stand.advance(inputs),
            Game::Parkour(parkour) => parkour.advance(inputs),
            Game::Hop(hop) => hop.advance(inputs),
        }
    }

    fn step(&self) -> u32 {
        match self {
            Game::Sandbox(sandbox) => sandbox.step(),
            Game::Sabre(sabre) => sabre.step(),
            Game::LastStand(last_stand) => last_stand.step(),
            Game::Parkour(parkour) => parkour.step(),
            Game::Hop(hop) => hop.step(),
        }
    }

    fn checksum(&self) -> u64 {
        match self {
            Game::Sandbox(sandbox) => sandbox.checksum(),
            Game::Sabre(sabre) => sabre.checksum(),
            Game::LastStand(last_stand) => last_stand.checksum(),
            Game::Parkour(parkour) => parkour.checksum(),
            Game::Hop(hop) => hop.checksum(),
        }
    }

    fn ranking(&self) -> Vec<u8> {
        match self {
            Game::Sandbox(sandbox) => sandbox.ranking(),
            Game::Sabre(sabre) => sabre.ranking(),
            Game::LastStand(last_stand) => last_stand.ranking(),
            Game::Parkour(parkour) => parkour.ranking(),
            Game::Hop(hop) => hop.ranking(),
        }
    }

    fn bot_input(&self, slot: usize) -> StepInput {
        match self {
            Game::Sandbox(sandbox) => sandbox.bot_input(slot),
            Game::Sabre(sabre) => sabre.bot_input(slot),
            Game::LastStand(last_stand) => last_stand.bot_input(slot),
            Game::Parkour(parkour) => parkour.bot_input(slot),
            Game::Hop(hop) => hop.bot_input(slot),
        }
    }

    fn is_active(&self, slot: usize) -> bool {
        match self {
            Game::Sandbox(sandbox) => sandbox.is_active(slot),
            Game::Sabre(sabre) => sabre.is_active(slot),
            Game::LastStand(last_stand) => last_stand.is_active(slot),
            Game::Parkour(parkour) => parkour.is_active(slot),
            Game::Hop(hop) => hop.is_active(slot),
        }
    }
}

/// Arena number in the sandbox options. Same numbers as `ArenaId` (ADR 0006 section 4),
/// written out so that a new arena does not compile until it has its number here.
pub fn arena_number(arena: ArenaId) -> u8 {
    match arena {
        ArenaId::TestArena => 0,
        ArenaId::TestTrack => 1,
        ArenaId::Sabre => 2,
        // The frame of Last Stand (ADR 0015 point 6). The game itself is game 2, without options;
        // a sandbox there is valid and useless, nothing is solid (ADR 0015, consequences).
        ArenaId::LastStand => 3,
    }
}

/// Inverse of [`arena_number`]. `None` for an unknown number.
pub fn arena_from_number(number: u8) -> Option<ArenaId> {
    match number {
        0 => Some(ArenaId::TestArena),
        1 => Some(ArenaId::TestTrack),
        2 => Some(ArenaId::Sabre),
        3 => Some(ArenaId::LastStand),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
