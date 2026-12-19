//! Transports de la session pair à pair (ADR 0010, point 4). Chacun est un
//! `NonBlockingSocket<PeerId>` de GGRS : envoi et réception sans attente, non fiable, sans ordre.
//!
//! - `memory` : deux bouts dans un même processus, pour les tests de `sb_net` et du pont.
//! - `mesh` : de 2 à 8 bouts dans un même processus, avec coupures et compteurs par lien, pour
//!   les tests à N joueurs (spec 006).
//! - `udp` : un socket UDP non bloquant et une table `PeerId` → adresse, pour le duel sur la
//!   boucle locale et ses tests.
//! - `steam` : le relais Steam (ADR 0012). Sa partie Steam n'existe qu'avec la feature `steam`.
//! - `wire` : format, limites, compteurs et filtrage par pair, communs à l'UDP et à Steam.
//! - `pairing` : la mise en relation sans lobby à N joueurs (`RoomPairing`), sans Steam.

pub mod memory;
<<<<<<< HEAD
pub mod pairing;
=======
pub mod mesh;
>>>>>>> origin/main
pub mod steam;
pub mod udp;
pub mod wire;
