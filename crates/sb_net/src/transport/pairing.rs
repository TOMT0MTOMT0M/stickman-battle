//! Mise en relation sans lobby à N joueurs (spec 006, critère 30 ; ADR 0014, point 6). Aucun
//! Steam ici : tout se compile et se teste sans la feature `steam`.
//!
//! Chaque machine reçoit la **même liste** d'identifiants Steam 64 bits (de 2 à `MAX_PLAYERS`,
//! la sienne comprise) et en déduit, sans rien échanger :
//!
//! - l'emplacement de chaque joueur : son rang dans la liste triée par ordre croissant ;
//! - la graine du match : l'empreinte FNV-1a 64 bits de la concaténation des identifiants triés,
//!   chacun en 8 octets petit-boutiste.
//!
//! À 2 identifiants, c'est exactement le duel de `SteamPairing` (ADR 0012, point 4), qui passe
//! par ce calcul. L'ordre dans lequel une machine reçoit la liste n'a aucun effet ; une liste
//! différente d'une machine à l'autre n'est pas détectée ici (ADR 0014, conséquences).
//!
//! La liste se lit d'un texte d'argument (identifiants séparés par des virgules,
//! `parse_id_list`) ou du contenu d'un fichier (un identifiant par ligne, `parse_id_file`). Ces
//! fonctions ne vérifient que la lecture des nombres : le nombre d'identifiants, les doublons et
//! la présence du joueur local sont vérifiés par `RoomPairing::new`.

use std::fmt;

use sb_sim::MAX_PLAYERS;

use crate::PeerId;

/// The players of a match, as every machine computes them from the same list of identifiers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomPairing {
    /// Slot of the local player: its rank in the sorted list.
    pub local_slot: usize,
    /// The other players and their slots, as `DuelSession::new` takes them, by increasing slot.
    pub peers: Vec<(usize, PeerId)>,
    /// Seed of the match, the same on every machine.
    pub seed: u64,
}

impl RoomPairing {
    /// The match of `local` among `ids`, which lists every player, `local` included, in any
    /// order. Refused if `ids` holds fewer than 2 or more than `MAX_PLAYERS` identifiers, the same
    /// identifier twice, or not `local`.
    pub fn new(local: PeerId, ids: &[PeerId]) -> Result<Self, PairingError> {
        if ids.len() < 2 {
            return Err(PairingError::TooFew { count: ids.len() });
        }
        if ids.len() > MAX_PLAYERS {
            return Err(PairingError::TooMany { count: ids.len() });
        }
        let mut sorted = ids.to_vec();
        sorted.sort_unstable();
        if let Some(pair) = sorted.windows(2).find(|pair| pair[0] == pair[1]) {
            return Err(PairingError::Duplicate(pair[0]));
        }
        let local_slot = sorted
            .iter()
            .position(|&id| id == local)
            .ok_or(PairingError::LocalMissing(local))?;
        let peers = sorted
            .iter()
            .copied()
            .enumerate()
            .filter(|&(slot, _)| slot != local_slot)
            .collect();
        let bytes: Vec<u8> = sorted.iter().flat_map(|id| id.0.to_le_bytes()).collect();
        let seed = fnv1a_64(&bytes);
        Ok(RoomPairing {
            local_slot,
            peers,
            seed,
        })
    }

    /// Number of players in the match, the local player included.
    pub fn players(&self) -> usize {
        self.peers.len() + 1
    }
}

/// Why a list of identifiers does not make a match. Its `Display` is a sentence for the player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PairingError {
    /// Fewer than 2 identifiers.
    TooFew { count: usize },
    /// More than `MAX_PLAYERS` identifiers.
    TooMany { count: usize },
    /// This identifier is listed more than once.
    Duplicate(PeerId),
    /// The local player's identifier is not in the list.
    LocalMissing(PeerId),
    /// An item of the list is not a 64-bit unsigned number. `line`: its line in a file, counted
    /// from 1 (`None` in an argument); `text`: the item as read, trimmed.
    Unreadable { line: Option<usize>, text: String },
}

impl fmt::Display for PairingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PairingError::TooFew { count } => write!(
                f,
                "liste de joueurs trop courte : {count} identifiant(s), il en faut au moins 2 \
                 (le vôtre compris)"
            ),
            PairingError::TooMany { count } => write!(
                f,
                "liste de joueurs trop longue : {count} identifiants, {MAX_PLAYERS} au plus \
                 (le vôtre compris)"
            ),
            PairingError::Duplicate(id) => write!(
                f,
                "l'identifiant {} figure deux fois dans la liste de joueurs",
                id.0
            ),
            PairingError::LocalMissing(id) => write!(
                f,
                "votre identifiant Steam ({}) n'est pas dans la liste de joueurs : toutes les \
                 machines doivent recevoir la même liste, chaque joueur compris",
                id.0
            ),
            PairingError::Unreadable { line, text } => {
                if let Some(line) = line {
                    write!(f, "ligne {line} : ")?;
                }
                if text.is_empty() {
                    write!(f, "identifiant vide dans la liste de joueurs")
                } else {
                    write!(
                        f,
                        "« {text} » n'est pas un identifiant Steam 64 bits (un nombre de 17 \
                         chiffres en général)"
                    )
                }
            }
        }
    }
}

impl std::error::Error for PairingError {}

/// Separator of the identifiers in an argument (`parse_id_list`).
pub const LIST_SEPARATOR: char = ',';

/// Reads the identifiers of an argument, separated by `LIST_SEPARATOR`, spaces around each one
/// ignored. An empty item (two separators in a row, one at either end, or an empty text) is
/// refused like any unreadable one.
pub fn parse_id_list(text: &str) -> Result<Vec<PeerId>, PairingError> {
    text.split(LIST_SEPARATOR)
        .map(|item| parse_id(item.trim(), None))
        .collect()
}

/// Reads the identifiers of a file's contents: one per line, spaces around it ignored. Empty
/// lines are skipped, and so is everything from a `#` to the end of its line (comment). A UTF-8
/// byte order mark at the start, as some Windows editors write, is ignored.
pub fn parse_id_file(contents: &str) -> Result<Vec<PeerId>, PairingError> {
    let contents = contents.strip_prefix('\u{feff}').unwrap_or(contents);
    contents
        .lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let item = line.split('#').next().unwrap_or_default().trim();
            (!item.is_empty()).then(|| parse_id(item, Some(index + 1)))
        })
        .collect()
}

/// One identifier, already trimmed: decimal digits only (no sign).
fn parse_id(item: &str, line: Option<usize>) -> Result<PeerId, PairingError> {
    if item.is_empty() || !item.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(unreadable(item, line));
    }
    item.parse().map(PeerId).map_err(|_| unreadable(item, line))
}

fn unreadable(item: &str, line: Option<usize>) -> PairingError {
    PairingError::Unreadable {
        line,
        text: item.to_owned(),
    }
}

/// FNV-1a, 64 bits.
pub(crate) fn fnv1a_64(bytes: &[u8]) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    bytes.iter().fold(OFFSET, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(PRIME)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::steam::SteamPairing;

    // Identifiants de forme Steam (univers public, compte individuel), inventés pour le test.
    const fn id(account: u64) -> PeerId {
        PeerId(0x0110_0001_0000_0000 | account)
    }
    const LOW: PeerId = id(1);
    const HIGH: PeerId = id(2);

    fn eight() -> Vec<PeerId> {
        // Volontairement dans le désordre.
        [7, 3, 8, 1, 5, 2, 6, 4].map(id).to_vec()
    }

    fn bytes_of(sorted: &[PeerId]) -> Vec<u8> {
        sorted.iter().flat_map(|id| id.0.to_le_bytes()).collect()
    }

    // Critère 30 : à 2 identifiants, emplacement, pair et graine sont ceux de `SteamPairing`,
    // valeur figée comprise.
    #[test]
    fn two_identifiers_give_the_steam_duel() {
        let duels = [
            (LOW, HIGH),
            (HIGH, LOW),
            (PeerId(0), PeerId(u64::MAX)),
            (PeerId(u64::MAX), PeerId(0)),
            (id(0xffff_ffff), id(42)),
        ];
        for (local, peer) in duels {
            let duel = SteamPairing::new(local, peer).unwrap();
            for ids in [[local, peer], [peer, local]] {
                let room = RoomPairing::new(local, &ids).unwrap();
                assert_eq!(room.local_slot, duel.local_slot);
                assert_eq!(room.peers, vec![duel.peer]);
                assert_eq!(room.seed, duel.seed);
                assert_eq!(room.players(), 2);
            }
        }
        // La valeur figée du duel (ADR 0012), calculée hors de Rust.
        let room = RoomPairing::new(HIGH, &[HIGH, LOW]).unwrap();
        assert_eq!(room.seed, 0x871c_0562_8948_a75e, "{:#x}", room.seed);
    }

    // Emplacement = rang dans la liste triée ; pairs par emplacement croissant, sans le local.
    #[test]
    fn slots_are_the_ranks_in_the_sorted_list() {
        let ids = eight();
        for account in 1..=8 {
            let room = RoomPairing::new(id(account), &ids).unwrap();
            let slot = usize::try_from(account - 1).unwrap();
            assert_eq!(room.local_slot, slot);
            assert_eq!(room.players(), 8);
            let expected: Vec<_> = (1..=8)
                .filter(|&other| other != account)
                .map(|other| (usize::try_from(other - 1).unwrap(), id(other)))
                .collect();
            assert_eq!(room.peers, expected);
        }
    }

    // Toutes les machines tombent d'accord, quel que soit l'ordre de leur liste.
    #[test]
    fn every_machine_and_every_order_agree() {
        let ids = eight();
        let reference = RoomPairing::new(id(1), &ids).unwrap().seed;
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        let mut reversed = sorted.clone();
        reversed.reverse();
        for list in [&ids, &sorted, &reversed] {
            for &local in list.iter() {
                let room = RoomPairing::new(local, list).unwrap();
                assert_eq!(room.seed, reference);
                // Chaque emplacement est pris une fois, par le même joueur sur chaque machine.
                let mut all = room.peers.clone();
                all.push((room.local_slot, local));
                all.sort_unstable();
                let by_slot: Vec<_> = sorted.iter().copied().enumerate().collect();
                assert_eq!(all, by_slot);
            }
        }
    }

    // Graine : FNV-1a des identifiants triés, 8 octets petit-boutiste chacun ; elle change avec
    // chaque identifiant et avec le nombre de joueurs.
    #[test]
    fn the_seed_is_the_fnv1a_of_the_sorted_identifiers() {
        let three = [id(9), id(3), id(5)];
        let seed = RoomPairing::new(id(5), &three).unwrap().seed;
        assert_eq!(seed, fnv1a_64(&bytes_of(&[id(3), id(5), id(9)])));
        assert_ne!(
            RoomPairing::new(id(5), &[id(9), id(4), id(5)])
                .unwrap()
                .seed,
            seed
        );
        assert_ne!(RoomPairing::new(id(5), &[id(3), id(5)]).unwrap().seed, seed);
        assert_ne!(
            RoomPairing::new(id(5), &[id(9), id(3), id(5), id(7)])
                .unwrap()
                .seed,
            seed
        );
        let ids = eight();
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        let seed = RoomPairing::new(id(4), &ids).unwrap().seed;
        assert_eq!(seed, fnv1a_64(&bytes_of(&sorted)));
    }

    #[test]
    fn too_few_or_too_many_identifiers_are_refused() {
        assert_eq!(
            RoomPairing::new(LOW, &[]),
            Err(PairingError::TooFew { count: 0 })
        );
        assert_eq!(
            RoomPairing::new(LOW, &[LOW]),
            Err(PairingError::TooFew { count: 1 })
        );
        let mut nine = eight();
        nine.push(id(9));
        assert_eq!(
            RoomPairing::new(id(1), &nine),
            Err(PairingError::TooMany { count: 9 })
        );
        assert!(RoomPairing::new(id(1), &nine[..8]).is_ok());
    }

    #[test]
    fn duplicates_and_a_missing_local_player_are_refused() {
        assert_eq!(
            RoomPairing::new(LOW, &[LOW, LOW]),
            Err(PairingError::Duplicate(LOW))
        );
        assert_eq!(
            RoomPairing::new(id(1), &[id(1), id(5), id(3), id(5)]),
            Err(PairingError::Duplicate(id(5)))
        );
        assert_eq!(
            RoomPairing::new(id(9), &eight()),
            Err(PairingError::LocalMissing(id(9)))
        );
    }

    #[test]
    fn an_argument_is_read() {
        assert_eq!(parse_id_list("1,2"), Ok(vec![PeerId(1), PeerId(2)]));
        let text = format!(" {} , {},{} ", HIGH.0, LOW.0, u64::MAX);
        assert_eq!(parse_id_list(&text), Ok(vec![HIGH, LOW, PeerId(u64::MAX)]));
        // Un seul identifiant se lit : c'est `RoomPairing::new` qui le refuse.
        assert_eq!(parse_id_list("7"), Ok(vec![PeerId(7)]));
    }

    #[test]
    fn an_unreadable_argument_is_refused() {
        let unreadable = |text: &str| {
            Err(PairingError::Unreadable {
                line: None,
                text: text.to_owned(),
            })
        };
        assert_eq!(parse_id_list(""), unreadable(""));
        assert_eq!(parse_id_list("1,,2"), unreadable(""));
        assert_eq!(parse_id_list("1,2,"), unreadable(""));
        assert_eq!(parse_id_list("1;2"), unreadable("1;2"));
        assert_eq!(parse_id_list("1, abc"), unreadable("abc"));
        assert_eq!(parse_id_list("+1,2"), unreadable("+1"));
        assert_eq!(parse_id_list("1,-2"), unreadable("-2"));
        assert_eq!(parse_id_list("1 2"), unreadable("1 2"));
        // 2^64 déborde.
        assert_eq!(
            parse_id_list("1,18446744073709551616"),
            unreadable("18446744073709551616")
        );
    }

    #[test]
    fn a_file_is_read() {
        let contents = format!(
            "\u{feff}# Groupe du test\r\n{}\r\n\r\n   {}   # en face\r\n#{}\n  # rien\n\n{}",
            id(3).0,
            id(1).0,
            id(7).0,
            id(2).0
        );
        assert_eq!(parse_id_file(&contents), Ok(vec![id(3), id(1), id(2)]));
        assert_eq!(parse_id_file(""), Ok(vec![]));
        assert_eq!(parse_id_file("# seulement un commentaire\n"), Ok(vec![]));
    }

    #[test]
    fn an_unreadable_file_line_is_refused() {
        let contents = format!("{}\n\n{} {}\n", id(1).0, id(2).0, id(3).0);
        assert_eq!(
            parse_id_file(&contents),
            Err(PairingError::Unreadable {
                line: Some(3),
                text: format!("{} {}", id(2).0, id(3).0),
            })
        );
        assert_eq!(
            parse_id_file("1\nSTEAM_0:1:2\n"),
            Err(PairingError::Unreadable {
                line: Some(2),
                text: "STEAM_0:1:2".to_owned(),
            })
        );
    }

    // Lecture puis mise en relation : un fichier et un argument dans un autre ordre donnent la
    // même partie.
    #[test]
    fn a_file_and_an_argument_give_the_same_match() {
        let file = format!("{}\n{}\n{}\n", id(5).0, id(1).0, id(3).0);
        let argument = format!("{},{},{}", id(3).0, id(5).0, id(1).0);
        let from_file = RoomPairing::new(id(3), &parse_id_file(&file).unwrap()).unwrap();
        let from_argument = RoomPairing::new(id(3), &parse_id_list(&argument).unwrap()).unwrap();
        assert_eq!(from_file, from_argument);
        assert_eq!(from_file.local_slot, 1);
    }

    // Chaque refus se lit en une phrase qui dit quoi corriger.
    #[test]
    fn every_refusal_reads_as_a_sentence() {
        let cases = [
            (PairingError::TooFew { count: 1 }, "au moins 2"),
            (PairingError::TooMany { count: 9 }, "8 au plus"),
            (PairingError::Duplicate(PeerId(77)), "77"),
            (PairingError::LocalMissing(PeerId(78)), "78"),
            (
                PairingError::Unreadable {
                    line: Some(4),
                    text: "abc".to_owned(),
                },
                "ligne 4 : « abc »",
            ),
            (
                PairingError::Unreadable {
                    line: None,
                    text: String::new(),
                },
                "identifiant vide",
            ),
        ];
        for (error, expected) in cases {
            let message = error.to_string();
            assert!(message.contains(expected), "{message}");
        }
    }
}
