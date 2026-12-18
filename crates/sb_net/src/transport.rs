//! Transports de la session pair à pair (ADR 0010, point 4). Chacun est un
//! `NonBlockingSocket<PeerId>` de GGRS : envoi et réception sans attente, non fiable, sans ordre.
//!
//! - `memory` : deux bouts dans un même processus, pour les tests de `sb_net` et du pont.

pub mod memory;
