//! Transport Steam (spec 003, critères 52 à 54 ; ADR 0012). Deux parties :
//!
//! - **Sans Steam**, toujours compilée et testée : l'identifiant d'application (480, Spacewar,
//!   `STEAM_APP_ID`), la mise en relation sans lobby (`SteamPairing` : emplacement d'après les
//!   deux identifiants Steam, graine du match) et le choix des demandes de session acceptées
//!   (`accepts_session`). Le format, les limites, les compteurs et le filtrage par pair sont ceux
//!   du module `wire`, communs avec l'UDP.
//! - **Avec Steam**, derrière la feature `steam` seulement (`SteamClient`, `SteamPeerSocket`,
//!   `SteamError`) : l'initialisation de Steam et un `NonBlockingSocket<PeerId>` au-dessus de
//!   `ISteamNetworkingMessages`. Sans la feature, rien de Steam n'est compilé ni lié.
//!
//! `PeerId` y est l'identifiant Steam 64 bits du joueur.
//!
//! Mise en relation (ADR 0012, point 4, provisoire jusqu'au lobby du jalon 6) : chaque joueur
//! lance le jeu avec l'identifiant Steam de l'autre. L'emplacement 0 va au plus petit des deux
//! identifiants ; la graine est l'empreinte FNV-1a 64 bits des 16 octets des deux identifiants,
//! le plus petit d'abord, chacun en petit-boutiste. Les deux machines calculent la même chose
//! sans rien échanger.

use crate::PeerId;

#[cfg(feature = "steam")]
mod client;

#[cfg(feature = "steam")]
pub use client::{SteamClient, SteamError, SteamPeerSocket, SteamStats};

/// Steam application identifier: Valve's public test application (Spacewar), the only one used
/// until the demo (ADR 0012, point 3).
pub const STEAM_APP_ID: u32 = 480;

/// A duel between the local player and one peer, both known by their 64-bit Steam identifier,
/// as both machines compute it without exchanging anything (ADR 0012, point 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SteamPairing {
    /// Slot of the local player: 0 if its identifier is the smaller one, else 1.
    pub local_slot: usize,
    /// The peer and its slot, as `DuelSession::new` takes them.
    pub peer: (usize, PeerId),
    /// Seed of the match, the same on both machines.
    pub seed: u64,
}

impl SteamPairing {
    /// The duel of `local` against `peer`; `None` if they are the same identifier (a player
    /// cannot play against itself, and both machines would take slot 0).
    pub fn new(local: PeerId, peer: PeerId) -> Option<Self> {
        if local == peer {
            return None;
        }
        let (low, high) = if local.0 < peer.0 {
            (local, peer)
        } else {
            (peer, local)
        };
        let local_slot = usize::from(local == high);
        let mut bytes = [0; 16];
        bytes[..8].copy_from_slice(&low.0.to_le_bytes());
        bytes[8..].copy_from_slice(&high.0.to_le_bytes());
        Some(SteamPairing {
            local_slot,
            peer: (1 - local_slot, peer),
            seed: fnv1a_64(&bytes),
        })
    }
}

/// Whether a session request from `remote` (`None`: not a Steam identifier) is accepted when
/// `expected` is the awaited peer: from it only (ADR 0012, point 2).
pub fn accepts_session(expected: PeerId, remote: Option<PeerId>) -> bool {
    remote == Some(expected)
}

/// FNV-1a, 64 bits.
fn fnv1a_64(bytes: &[u8]) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    bytes.iter().fold(OFFSET, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(PRIME)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Identifiants de forme Steam (univers public, compte individuel), inventés pour le test.
    const LOW: PeerId = PeerId(0x0110_0001_0000_0001);
    const HIGH: PeerId = PeerId(0x0110_0001_0000_0002);

    #[test]
    fn the_app_id_is_spacewar() {
        assert_eq!(STEAM_APP_ID, 480);
    }

    // Vecteurs de référence publiés de FNV-1a 64 bits.
    #[test]
    fn fnv1a_follows_the_reference() {
        assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a_64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);
    }

    // Emplacement d'après les deux identifiants (critère 54) : le plus petit prend 0, et les
    // deux machines tombent d'accord sur les emplacements et la graine.
    #[test]
    fn both_machines_compute_the_same_duel() {
        let on_low = SteamPairing::new(LOW, HIGH).unwrap();
        let on_high = SteamPairing::new(HIGH, LOW).unwrap();
        assert_eq!(on_low.local_slot, 0);
        assert_eq!(on_low.peer, (1, HIGH));
        assert_eq!(on_high.local_slot, 1);
        assert_eq!(on_high.peer, (0, LOW));
        assert_eq!(on_low.seed, on_high.seed);
    }

    // Graine du match (critère 54) : l'empreinte des 16 octets, le plus petit identifiant
    // d'abord ; elle change avec l'un ou l'autre identifiant.
    #[test]
    fn the_seed_is_the_fnv1a_of_both_identifiers_in_order() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&LOW.0.to_le_bytes());
        bytes.extend_from_slice(&HIGH.0.to_le_bytes());
        let seed = SteamPairing::new(HIGH, LOW).unwrap().seed;
        assert_eq!(seed, fnv1a_64(&bytes));
        let other = PeerId(HIGH.0 + 1);
        assert_ne!(SteamPairing::new(LOW, other).unwrap().seed, seed);
        assert_ne!(SteamPairing::new(other, HIGH).unwrap().seed, seed);
        // Valeur figée, calculée hors de Rust : une graine qui change casserait un duel entre
        // deux versions du jeu.
        assert_eq!(seed, 0x871c_0562_8948_a75e, "{seed:#x}");
    }

    #[test]
    fn a_player_cannot_be_its_own_peer() {
        assert_eq!(SteamPairing::new(LOW, LOW), None);
        assert_eq!(SteamPairing::new(PeerId(0), PeerId(0)), None);
    }

    // Les extrêmes ne débordent pas.
    #[test]
    fn extreme_identifiers_pair() {
        let pairing = SteamPairing::new(PeerId(u64::MAX), PeerId(0)).unwrap();
        assert_eq!(pairing.local_slot, 1);
        assert_eq!(pairing.peer, (0, PeerId(0)));
    }

    // Demandes de session (critère 54) : acceptées de l'adversaire attendu seulement.
    #[test]
    fn only_the_expected_peer_opens_a_session() {
        assert!(accepts_session(HIGH, Some(HIGH)));
        assert!(!accepts_session(HIGH, Some(LOW)));
        assert!(!accepts_session(HIGH, None));
    }
}
