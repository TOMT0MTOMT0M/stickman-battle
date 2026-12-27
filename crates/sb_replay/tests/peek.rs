//! Lecture de l'en-tête seul (spec 007, critère 10 ; ADR 0017, point 1) : `Replay::peek` lit la
//! structure et l'empreinte du fichier, sans contrôle de contenu, avec les mêmes erreurs que
//! `Replay::from_bytes` pour les deux premières étapes. Fichiers figés lus sans être modifiés ;
//! les copies retouchées le sont en mémoire, empreinte recalculée quand le test le dit.

mod common;

use common::frozen_path;
use sb_replay::{
    FORMAT_VERSION, GameSetup, Replay, ReplayError, ReplayInfo, SABRE_GAME_ID, SANDBOX_GAME_ID,
    arena_number, same_rules,
};
use sb_sim::SIM_VERSION;
use sb_sim::{LastStandArenaId, SabreArenaId};

/// Offsets in the header (ADR 0008).
const SIM_VERSION_AT: usize = 6;
const GAME_AT: usize = 10;

const ACCEPTED: [&str; 7] = [
    "arena.sbr",
    "track.sbr",
    "sabre.sbr",
    "last_stand.sbr",
    "parkour-test.sbr",
    "hop.sbr",
    "hop-solo.sbr",
];

fn frozen(file: &str) -> Vec<u8> {
    let path = frozen_path(file);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Rewrites the file hash after the bytes were changed by hand.
fn rehash(bytes: &mut [u8]) {
    let body = bytes.len() - 8;
    let hash = fnv(&bytes[..body]);
    bytes[body..].copy_from_slice(&hash.to_le_bytes());
}

/// SplitMix64, for the damaged files.
struct Gen(u64);

impl Gen {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(n).unwrap()).unwrap()
    }
}

fn is_content_error(error: ReplayError) -> bool {
    matches!(
        error,
        ReplayError::SimVersion { .. }
            | ReplayError::UnknownGame(_)
            | ReplayError::UnexpectedOptionsLength { .. }
            | ReplayError::UnknownArena(_)
            | ReplayError::UnknownCourse(_)
            | ReplayError::CoursePrint { .. }
            | ReplayError::PlayerCount(_)
            | ReplayError::GamePlayerCount { .. }
            | ReplayError::GamePlayerRange { .. }
            | ReplayError::InvalidInputBits { .. }
    )
}

/// The fields of an accepted replay, as `peek` must give them.
fn info_of(replay: &Replay) -> ReplayInfo {
    let header = replay.header();
    let options = match header.game {
        GameSetup::Sandbox { arena } => vec![arena_number(arena)],
        GameSetup::Sabre { arena } if arena != SabreArenaId::Flat => vec![arena as u8],
        GameSetup::LastStand { arena } if arena != LastStandArenaId::Flat => vec![arena as u8],
        GameSetup::Sabre { .. } | GameSetup::LastStand { .. } => Vec::new(),
        GameSetup::Parkour { course } => {
            let mut options = vec![course as u8];
            options.extend(course.data().print.to_le_bytes());
            options
        }
        GameSetup::Hop => Vec::new(),
    };
    ReplayInfo {
        format_version: FORMAT_VERSION,
        sim_version: SIM_VERSION,
        game: header.game.game_id(),
        options,
        players: header.players,
        seed: header.seed,
        step_count: replay.step_count(),
        checkpoint_interval: header.checkpoint_interval,
    }
}

/// ADR 0017, point 1: the same error for structure and file hash; a content refusal when only
/// `from_bytes` refuses; the same fields when both read. Returns which of the three cases it
/// was: 0 both refuse, 1 only `from_bytes` refuses, 2 both read.
fn assert_peek_agrees(bytes: &[u8], what: &str) -> usize {
    match (Replay::peek(bytes), Replay::from_bytes(bytes)) {
        (Err(peeked), read) => {
            assert!(!is_content_error(peeked), "{what}: {peeked:?}");
            assert_eq!(read, Err(peeked), "{what}");
            0
        }
        (Ok(_), Err(read)) => {
            assert!(is_content_error(read), "{what}: {read:?}");
            1
        }
        (Ok(info), Ok(replay)) => {
            assert_eq!(info, info_of(&replay), "{what}");
            2
        }
    }
}

#[test]
fn peek_gives_the_header_of_every_accepted_frozen_replay() {
    for file in ACCEPTED {
        let bytes = frozen(file);
        let replay = Replay::from_bytes(&bytes).unwrap();
        let info = Replay::peek(&bytes).unwrap();
        assert_eq!(info, info_of(&replay), "{file}");
        assert!(same_rules(info.sim_version), "{file}");
        // Same bytes, same answer.
        assert_eq!(Replay::peek(&bytes), Ok(info), "{file}");
    }
    let sabre = Replay::peek(&frozen("sabre.sbr")).unwrap();
    assert_eq!((sabre.game, sabre.players), (SABRE_GAME_ID, 2));
    let arena = Replay::peek(&frozen("arena.sbr")).unwrap();
    assert_eq!((arena.game, arena.players), (SANDBOX_GAME_ID, 8));
}

#[test]
fn peek_reads_a_replay_of_another_simulation_version() {
    // Spec 007, criterion 10: `sabre-sim2.sbr`, recorded with version 2.
    let bytes = frozen("sabre-sim2.sbr");
    let info = Replay::peek(&bytes).unwrap();
    assert_eq!(info.sim_version, 2);
    assert_eq!(info.format_version, FORMAT_VERSION);
    assert_eq!((info.game, info.players), (SABRE_GAME_ID, 2));
    assert!(!same_rules(info.sim_version));
    let refused = Replay::from_bytes(&bytes).unwrap_err();
    assert_eq!(
        refused,
        ReplayError::SimVersion {
            recorded: 2,
            expected: SIM_VERSION
        }
    );

    // A frozen file whose version is replaced by SIM_VERSION + 1, file hash recomputed.
    for file in ACCEPTED {
        let mut bytes = frozen(file);
        let next = SIM_VERSION + 1;
        bytes[SIM_VERSION_AT..SIM_VERSION_AT + 4].copy_from_slice(&next.to_le_bytes());
        rehash(&mut bytes);
        let info = Replay::peek(&bytes).unwrap();
        assert_eq!(info.sim_version, next, "{file}");
        assert!(!same_rules(info.sim_version), "{file}");
        let refused = Replay::from_bytes(&bytes).unwrap_err();
        assert_eq!(
            refused,
            ReplayError::SimVersion {
                recorded: next,
                expected: SIM_VERSION
            },
            "{file}"
        );
        let text = refused.message_fr();
        assert!(
            text.contains(&next.to_string()) && text.contains(&SIM_VERSION.to_string()),
            "{text}"
        );
        // Everything else is the header of the original file.
        let original = Replay::peek(&frozen(file)).unwrap();
        assert_eq!(
            info,
            ReplayInfo {
                sim_version: next,
                ..original
            },
            "{file}"
        );
    }
}

#[test]
fn peek_gives_the_number_of_an_unknown_game() {
    let mut bytes = frozen("arena.sbr");
    bytes[GAME_AT] = 7;
    rehash(&mut bytes);
    let info = Replay::peek(&bytes).unwrap();
    assert_eq!(info.game, 7);
    assert_eq!(info.options, [arena_number(sb_sim::ArenaId::TestArena)]);
    assert_eq!(Replay::from_bytes(&bytes), Err(ReplayError::UnknownGame(7)));
}

#[test]
fn peek_refuses_a_truncated_or_damaged_file_as_from_bytes_does() {
    let bytes = frozen("sabre.sbr");
    for len in 0..bytes.len() {
        let error = Replay::peek(&bytes[..len]).unwrap_err();
        assert_eq!(
            Replay::from_bytes(&bytes[..len]),
            Err(error),
            "length {len}"
        );
    }
    let mut damaged = bytes.clone();
    damaged[GAME_AT] ^= 1;
    let error = Replay::peek(&damaged).unwrap_err();
    assert!(matches!(error, ReplayError::FileHashMismatch { .. }));
    assert_eq!(Replay::from_bytes(&damaged), Err(error));

    let mut longer = bytes;
    longer.push(0);
    assert_eq!(
        Replay::peek(&longer),
        Err(ReplayError::TrailingBytes { extra: 1 })
    );
}

#[test]
fn peek_and_from_bytes_agree_on_damaged_files() {
    let mut draw = Gen(0x5eed_0007_0002);
    let mut cases = [0_u32; 3];
    for file in ACCEPTED.iter().chain(&["sabre-sim2.sbr"]) {
        let original = frozen(file);
        assert_eq!(
            assert_peek_agrees(&original, file),
            if *file == "sabre-sim2.sbr" { 1 } else { 2 }
        );
        for case in 0..300 {
            let mut bytes = original.clone();
            match case % 4 {
                // One byte changed, file hash kept: a hash refusal, or a structure one.
                0 => {
                    let at = draw.below(bytes.len());
                    bytes[at] ^= 1 << draw.below(8);
                }
                // One byte of the header changed, file hash recomputed: reaches the content.
                1 => {
                    let at = draw.below(24);
                    bytes[at] ^= 1 << draw.below(8);
                    rehash(&mut bytes);
                }
                // Any byte changed, file hash recomputed.
                2 => {
                    let at = draw.below(bytes.len() - 8);
                    bytes[at] = u8::try_from(draw.below(256)).unwrap();
                    rehash(&mut bytes);
                }
                // Cut anywhere.
                _ => bytes.truncate(draw.below(bytes.len())),
            }
            cases[assert_peek_agrees(&bytes, &format!("{file}, case {case}"))] += 1;
        }
    }
    // The damaged files reach each of the three cases.
    assert!(cases.iter().all(|&count| count > 0), "{cases:?}");
}

#[test]
fn peek_never_panics_on_arbitrary_bytes() {
    let mut draw = Gen(42);
    for len in 0..200 {
        let mut bytes: Vec<u8> = (0..len)
            .map(|_| u8::try_from(draw.below(256)).unwrap())
            .collect();
        if len >= 6 && draw.below(2) == 0 {
            bytes[..4].copy_from_slice(b"SBRP");
            bytes[4..6].copy_from_slice(&FORMAT_VERSION.to_le_bytes());
        }
        if len >= 8 {
            rehash(&mut bytes);
        }
        let _ = assert_peek_agrees(&bytes, &format!("{len} bytes"));
    }
}
