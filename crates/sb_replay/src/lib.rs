//! Replays de Stickman Battle : le tirage et les entrées d'une partie, que la simulation
//! déterministe rejoue à l'identique (ADR 0008, spec 002). Les fantômes arrivent au jalon 5.
//! Dépend de `sb_sim` seulement.
//!
//! Tâche 5a : le type [`Replay`], son écriture en octets et sa lecture avec refus.
//! Tâche 5b : l'enregistreur ([`Recorder`]), la création du jeu d'après l'en-tête ([`Game`]) et
//! la relecture qui fait tourner la simulation ([`Playback`], [`play_back`]).
//! Tâche 6 : la lecture du format texte du replay de référence de la spec 001 ([`TextReplay`]),
//! les entrées de référence décalées ([`shifted_reference_inputs`]) et l'outil `replay-check`
//! ([`replay_check`], binaire `src/bin/replay-check.rs`).
//!
//! Spec 007, tâche 2 (ADR 0017) : la lecture de l'en-tête seul ([`Replay::peek`],
//! [`ReplayInfo`]), le refus unique du fantôme et de la vérification ([`Refusal`], [`Limits`])
//! et les textes français publics des refus (`message_fr`).
//! Spec 007, tâche 3 (ADR 0017) : le lecteur de fantôme ([`Ghost`], [`GhostStatus`]) sur le rejeu
//! gardé contre les paniques, et [`Playback::into_replay`].
//! Spec 007, tâche 4 (ADR 0017) : le rejeu de vérification ([`verify_replay`],
//! [`verify_replay_with`], [`VerifiedRun`]) sur ce même rejeu gardé.
//! Spec 007, tâche 5 (ADR 0017) : l'outil `record-verify` ([`record_verify`], binaire
//! `src/bin/record-verify.rs`).
//!
//! Spec 006, tâche 16 (ADR 0015, point 10) : Last Stand est le jeu 2, de 2 à 8 joueurs
//! ([`GameSetup::player_range`]).
//!
//! Spec 007, tâche 12 (ADR 0023, point 8) : le Parkour est le jeu 3, à un joueur, et son temps
//! vérifié ([`verify_record`], [`VerifiedRecord`], [`RecordRefusal`]).
//! Spec 007, critère 33 (ADR 0022, point 6) : le temps du créateur d'un parcours
//! ([`creator_time_ms`]).
//!
//! Spec 017, tâche 4 : Hop est le jeu 4, de 1 à 8 joueurs, et le temps tenu d'un solo est vérifié
//! ([`verify_survival`], [`VerifiedSurvival`], [`SurvivalRefusal`]).

mod check;
mod creator;
mod error;
mod fnv;
mod format;
mod game;
mod ghost;
mod playback;
mod record;
mod recorder;
mod refusal;
mod survival;
mod text;
mod verify;
mod verify_tool;

pub use check::{CheckReport, CheckStatus, USAGE, check_replay_bytes, replay_check};
pub use creator::creator_time_ms;
pub use error::{BuildError, PlaybackError, RecordError, ReplayError};
pub use fnv::Fnv1a64;
pub use format::{
    Checkpoint, DEFAULT_CHECKPOINT_INTERVAL, Header, InputRun, MAGIC, MAX_RUN_LENGTH, Replay,
    ReplayInfo, checkpoint_steps,
};
pub use game::{
    Game, GameSetup, HOP_GAME_ID, LAST_STAND_GAME_ID, PARKOUR_GAME_ID, SABRE_GAME_ID,
    SANDBOX_GAME_ID, arena_from_number, arena_number,
};
pub use ghost::{Ghost, GhostStatus};
pub use playback::{
    Advance, Divergence, MAX_PLAYBACK_STEPS, Playback, Verdict, play_back, play_back_with,
};
pub use record::{RecordRefusal, VerifiedRecord, verify_record};
pub use recorder::Recorder;
pub use refusal::{Limits, Refusal};
pub use survival::{MAX_SURVIVAL_STEPS, SurvivalRefusal, VerifiedSurvival, verify_survival};
pub use text::{REFERENCE_TEXT_INTERVAL, TextError, TextReplay, shifted_reference_inputs};
pub use verify::{VerifiedRun, verify_replay, verify_replay_with};
pub use verify_tool::{
    RECORD_VERIFY_USAGE, VerifyReport, VerifyStatus, record_verify, verify_record_bytes,
};

/// Version of the replay file format (ADR 0008).
pub const FORMAT_VERSION: u16 = 1;

/// A replay only plays back with the rules it was recorded with (ADR 0002, ADR 0008). With
/// [`Replay::peek`], the public question « can this build play this file back? »
/// (`same_rules(info.sim_version)`).
pub fn same_rules(recorded_sim_version: u32) -> bool {
    recorded_sim_version == sb_sim::SIM_VERSION
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_current_simulation_version_plays_back() {
        assert!(same_rules(sb_sim::SIM_VERSION));
        assert!(!same_rules(sb_sim::SIM_VERSION + 1));
        assert!(!same_rules(0));
    }

    #[test]
    fn fnv1a64_matches_the_published_vectors() {
        assert_eq!(Fnv1a64::hash(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(Fnv1a64::hash(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(Fnv1a64::hash(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn arena_numbers_round_trip_and_match_arena_id() {
        for arena in [
            sb_sim::ArenaId::TestArena,
            sb_sim::ArenaId::TestTrack,
            sb_sim::ArenaId::Sabre,
            sb_sim::ArenaId::LastStand,
        ] {
            assert_eq!(arena_number(arena), arena as u8);
            assert_eq!(arena_from_number(arena_number(arena)), Some(arena));
        }
        // Spec 003, criterion 2: the arena of the sabre is number 2.
        assert_eq!(arena_number(sb_sim::ArenaId::Sabre), 2);
        // ADR 0015, point 6: the frame of Last Stand is number 3.
        assert_eq!(arena_number(sb_sim::ArenaId::LastStand), 3);
        for number in 4..=u8::MAX {
            assert_eq!(arena_from_number(number), None);
        }
    }

    #[test]
    fn checkpoint_steps_add_the_last_step_once() {
        let every = |n| core::num::NonZeroU16::new(n).unwrap();
        assert_eq!(checkpoint_steps(0, every(60)).count(), 0);
        assert_eq!(
            checkpoint_steps(125, every(60)).collect::<Vec<_>>(),
            [60, 120, 125]
        );
        assert_eq!(
            checkpoint_steps(120, every(60)).collect::<Vec<_>>(),
            [60, 120]
        );
        assert_eq!(checkpoint_steps(3, every(60)).collect::<Vec<_>>(), [3]);
        assert_eq!(checkpoint_steps(3, every(1)).collect::<Vec<_>>(), [1, 2, 3]);
        let last = checkpoint_steps(u32::MAX, every(u16::MAX)).last();
        assert_eq!(last, Some(u32::MAX));
        assert_eq!(
            checkpoint_steps(u32::MAX, every(u16::MAX)).count(),
            usize::try_from(u32::MAX.div_ceil(u32::from(u16::MAX))).unwrap()
        );
    }
}
