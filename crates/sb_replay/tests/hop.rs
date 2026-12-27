//! Replays de Hop (spec 017, critère 11, tâche 4) : jeu 4, de 1 à 8 joueurs, options vides.

mod common;

use common::record_with_simulation;
use sb_replay::{
    BuildError, CheckStatus, DEFAULT_CHECKPOINT_INTERVAL, Fnv1a64, Game, GameSetup, HOP_GAME_ID,
    Header, Limits, PlaybackError, RecordError, Recorder, Replay, ReplayError, Verdict,
    VerifyStatus, check_replay_bytes, play_back, verify_record_bytes, verify_replay,
};
use sb_sim::{Hop, MiniGame, SIM_VERSION, StepInput};

// Header offsets (ADR 0008).
const GAME_AT: usize = 10;
const PLAYERS_AT: usize = 11;
const OPTIONS_LENGTH_AT: usize = 20;
const OPTIONS_AT: usize = 22;

const SEED: u64 = 0x5eed_0017;

// ---------------------------------------------------------------------------------------------
// Utilities.

fn header(players: u8, seed: u64) -> Header {
    Header {
        game: GameSetup::Hop,
        players,
        seed,
        checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
    }
}

/// Nobody presses anything: everyone falls at the first pass, step 240.
fn idle(players: u8, steps: usize) -> Vec<Vec<StepInput>> {
    vec![vec![StepInput::default(); usize::from(players)]; steps]
}

/// Rewrites the file hash after a change by hand.
fn rehash(bytes: &mut [u8]) {
    let body = bytes.len() - 8;
    let hash = Fnv1a64::hash(&bytes[..body]);
    bytes[body..].copy_from_slice(&hash.to_le_bytes());
}

// ---------------------------------------------------------------------------------------------
// The header, the game it creates, the playback.

#[test]
fn a_replay_of_hop_writes_and_reads_back_without_options() {
    assert_eq!(HOP_GAME_ID, 4);
    for players in 1..=8 {
        let replay = record_with_simulation(header(players, SEED), &idle(players, 300));
        let bytes = replay.to_bytes();
        assert_eq!((bytes[GAME_AT], bytes[PLAYERS_AT]), (4, players));
        assert_eq!(bytes[OPTIONS_LENGTH_AT..OPTIONS_AT], [0, 0]);
        let back = Replay::from_bytes(&bytes).unwrap();
        assert_eq!(back, replay);
        assert_eq!(back.header(), &header(players, SEED));
        assert_eq!(back.to_bytes(), bytes);
        assert_eq!(play_back(&back), Ok(Verdict::Identical));
        let run = verify_replay(&bytes, Limits::UNLIMITED).unwrap();
        // All together at the first pass: all first.
        assert_eq!(run.ranking, vec![1; usize::from(players)]);
    }
}

#[test]
fn a_header_gives_a_hop_at_step_0() {
    for players in 1..=8 {
        let game = Game::from_header(&header(players, SEED)).unwrap();
        let bare = Hop::new(usize::from(players), SEED);
        assert_eq!(game.as_hop(), Some(&bare));
        assert_eq!(game, Game::Hop(bare));
        assert!(game.as_sandbox().is_none() && game.as_sabre().is_none());
        assert!(game.as_last_stand().is_none() && game.as_parkour().is_none());
    }
}

#[test]
fn options_are_refused() {
    let bytes = record_with_simulation(header(2, SEED), &idle(2, 5)).to_bytes();
    for options in [&[0][..], &[1], &[0; 9], &[255; 300]] {
        let length = u16::try_from(options.len()).unwrap();
        let mut changed = bytes.clone();
        changed[OPTIONS_LENGTH_AT..OPTIONS_AT].copy_from_slice(&length.to_le_bytes());
        changed.splice(OPTIONS_AT..OPTIONS_AT, options.iter().copied());
        rehash(&mut changed);
        assert_eq!(
            Replay::from_bytes(&changed),
            Err(ReplayError::UnexpectedOptionsLength { game: 4, length })
        );
    }
}

#[test]
fn hop_takes_1_to_8_players() {
    assert_eq!(GameSetup::Hop.player_range(), (1, 8));
    assert_eq!(GameSetup::Hop.required_players(), None);
    for players in [0, 9, 255] {
        let header = header(players, SEED);
        assert_eq!(
            Game::from_header(&header),
            Err(PlaybackError::PlayerCount(players))
        );
        assert_eq!(
            Recorder::new(header).unwrap_err(),
            RecordError::PlayerCount(players)
        );
        assert_eq!(
            Replay::new(header, idle(players, 3), Vec::new()),
            Err(BuildError::PlayerCount(players))
        );
    }
}

// The contract goes through the envelope.
#[test]
fn the_envelope_plays_like_the_bare_game() {
    let mut game = Game::from_header(&header(3, SEED)).unwrap();
    let mut bare = Hop::new(3, SEED);
    for inputs in idle(3, 300) {
        game.advance(&inputs);
        bare.advance(&inputs);
        assert_eq!(game.step(), bare.step());
        assert_eq!(game.checksum(), bare.checksum());
        assert_eq!(game.ranking(), bare.ranking());
        for slot in 0..3 {
            assert_eq!(game.bot_input(slot), bare.bot_input(slot));
            assert_eq!(game.is_active(slot), bare.is_active(slot));
        }
    }
    assert_eq!(game, Game::Hop(bare));
}

// ---------------------------------------------------------------------------------------------
// The tools.

#[test]
fn the_tools_name_the_game_and_give_the_ranking() {
    let bytes = record_with_simulation(header(2, SEED), &idle(2, 300)).to_bytes();
    let report = check_replay_bytes("hop.sbr", &bytes);
    assert_eq!(report.status, CheckStatus::Identical, "{}", report.text);
    assert_eq!(
        report.text,
        "Fichier : hop.sbr\n\
         Jeu : Hop\n\
         Arène : piste de Hop\n\
         Joueurs : 2\n\
         Pas : 300\n\
         Points de contrôle : 5, tous les 60 pas\n\
         Résultat : identique\n\
         Classement : 1, 1\n"
    );
    let sum = verify_replay(&bytes, Limits::UNLIMITED)
        .unwrap()
        .final_state;
    let report = verify_record_bytes("hop.sbr", &bytes);
    assert_eq!(report.status, VerifyStatus::Verified, "{}", report.text);
    assert_eq!(
        report.text,
        format!(
            "Fichier : hop.sbr\n\
             Version de la simulation : {SIM_VERSION}\n\
             Jeu : Hop\n\
             Arène : piste de Hop\n\
             Joueurs : 2\n\
             Pas : 300\n\
             Résultat : vérifié\n\
             Classement : 1, 1\n\
             Somme finale : {sum:016x}\n"
        )
    );
}
