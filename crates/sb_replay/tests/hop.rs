//! Replays de Hop (spec 017, critère 11, tâche 4) : jeu 4, de 1 à 8 joueurs, options vides. D'abord
//! le format et l'enveloppe, puis le temps vérifié d'un solo (`verify_survival`) : chaque refus, son
//! texte et son ordre, et le temps, égal à celui d'une simulation directe. Les replays figés
//! (`hop.sbr`, `hop-solo.sbr`) sont dans `frozen_replays.rs`.
//!
//! Les fichiers retouchés le sont en mémoire, empreinte recalculée. Aucun test ne lit l'horloge.

mod common;

use common::{hop::round, record_with_simulation};
use sb_replay::{
    BuildError, CheckStatus, Checkpoint, DEFAULT_CHECKPOINT_INTERVAL, Fnv1a64, Game, GameSetup,
    HOP_GAME_ID, Header, Limits, MAX_SURVIVAL_STEPS, PlaybackError, RecordError, RecordRefusal,
    Recorder, Refusal, Replay, ReplayError, SurvivalRefusal, Verdict, VerifyStatus,
    check_replay_bytes, checkpoint_steps, play_back, verify_record, verify_record_bytes,
    verify_replay, verify_survival,
};
use sb_sim::{HOP_SOLO_SEED, Hop, MiniGame, SIM_VERSION, SabreArenaId, StepInput};

// Header offsets (ADR 0008).
const SIM_VERSION_AT: usize = 6;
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

fn solo_header() -> Header {
    header(1, HOP_SOLO_SEED)
}

/// Steps from which the player of each solo lets go.
const SOLOS: [u32; 4] = [0, 500, 1500, 3000];

/// Inputs of a solo whose player lets go at `stops_at`, up to its elimination, and the step of it.
fn solo(stops_at: u32) -> (Vec<Vec<StepInput>>, u32) {
    let (inputs, game) = round(HOP_SOLO_SEED, u64::from(stops_at), &[stops_at], 0, 4000);
    let eliminated_at = game.hopper_view(0).eliminated_at;
    assert_eq!(eliminated_at, game.step());
    assert!(
        eliminated_at >= stops_at,
        "the pilot fell before letting go"
    );
    (inputs, eliminated_at)
}

fn solo_bytes(stops_at: u32) -> Vec<u8> {
    record_with_simulation(solo_header(), &solo(stops_at).0).to_bytes()
}

/// A file whose structure and content are right but whose checkpoints are not those of its inputs,
/// made without playing anything.
fn unplayed(header: Header, steps: u32) -> Vec<u8> {
    let checkpoints = checkpoint_steps(steps, header.checkpoint_interval)
        .map(|step| Checkpoint {
            step,
            state: 0,
            digest: 0,
        })
        .collect();
    Replay::new(header, idle(header.players, steps as usize), checkpoints)
        .unwrap()
        .to_bytes()
}

fn refused(refusal: Refusal) -> Result<sb_replay::VerifiedSurvival, SurvivalRefusal> {
    Err(SurvivalRefusal::Replay(refusal))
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
// The verified time of a solo.

// The time is the one of a direct simulation, at the step of the elimination as after more steps.
#[test]
fn the_verified_time_is_the_one_of_a_direct_simulation() {
    let mut times = Vec::new();
    for stops_at in SOLOS {
        let (mut inputs, eliminated_at) = solo(stops_at);
        for more in [0, 1, 60] {
            inputs.resize((eliminated_at + more) as usize, vec![StepInput::default()]);
            let mut game = Hop::new(1, HOP_SOLO_SEED);
            for step in &inputs {
                game.advance(step);
            }
            let bytes = record_with_simulation(solo_header(), &inputs).to_bytes();
            let verified = verify_survival(&bytes, Limits::UNLIMITED).unwrap();
            assert_eq!(
                Ok(&verified.run),
                verify_replay(&bytes, Limits::UNLIMITED).as_ref()
            );
            assert_eq!(verified.run.steps, eliminated_at + more);
            assert_eq!(verified.run.final_state, game.checksum());
            assert_eq!(verified.run.ranking, [1]);
            assert_eq!(verified.eliminated_at, eliminated_at);
            assert_eq!(
                verified.time_ms,
                i32::try_from(eliminated_at * 50 / 3).unwrap()
            );
            // Determinism: a second verification gives the same.
            assert_eq!(
                verify_survival(&bytes, Limits::UNLIMITED),
                Ok(verified.clone())
            );
            times.push(verified.time_ms);
        }
    }
    // Nobody jumps: the first pass, step 240, 4 seconds.
    assert_eq!(times[0], 4000);
    assert!(
        times.is_sorted() && times.last() > Some(&50_000),
        "{times:?}"
    );
}

#[test]
fn a_file_too_large_is_refused_before_reading_it() {
    let limits = Limits {
        max_bytes: 99,
        ..Limits::UNLIMITED
    };
    assert_eq!(
        verify_survival(&[0; 100], limits),
        refused(Refusal::TooLarge {
            bytes: 100,
            max: 99
        })
    );
}

// Before the ceiling of steps and before the content, as for the Parkour.
#[test]
fn another_game_is_refused_before_the_length_and_the_content() {
    let sabre = Header {
        game: GameSetup::Sabre {
            arena: SabreArenaId::Flat,
        },
        ..header(2, SEED)
    };
    let long = unplayed(sabre, MAX_SURVIVAL_STEPS + 1);
    let mut old = long.clone();
    old[SIM_VERSION_AT] ^= 1;
    rehash(&mut old);
    for bytes in [long, old] {
        assert_eq!(
            verify_survival(&bytes, Limits::UNLIMITED),
            Err(SurvivalRefusal::NotASurvivalGame { game: 1 })
        );
    }
    let refusal = SurvivalRefusal::NotASurvivalGame { game: 1 };
    assert_eq!(
        refusal.message_fr(),
        "le jeu 1 n'a pas de record de temps tenu"
    );
    assert_eq!(refusal.to_string(), "game 1 has no survival record");
    // And the record of the Parkour does not take a Hop.
    assert_eq!(
        verify_record(&solo_bytes(0), Limits::UNLIMITED),
        Err(RecordRefusal::NotARecordGame { game: 4 })
    );
}

#[test]
fn the_format_comes_before_the_length() {
    let mut old = unplayed(solo_header(), MAX_SURVIVAL_STEPS + 1);
    old[SIM_VERSION_AT..SIM_VERSION_AT + 4].copy_from_slice(&(SIM_VERSION + 1).to_le_bytes());
    rehash(&mut old);
    assert_eq!(
        verify_survival(&old, Limits::UNLIMITED),
        refused(Refusal::Format(ReplayError::SimVersion {
            recorded: SIM_VERSION + 1,
            expected: SIM_VERSION
        }))
    );
    assert_eq!(
        verify_survival(b"", Limits::UNLIMITED),
        refused(Refusal::Format(ReplayError::Truncated))
    );
}

// A solo has no end: the length of the file is bounded here, before any step.
#[test]
fn a_solo_longer_than_one_hour_is_refused_before_any_step() {
    assert_eq!(MAX_SURVIVAL_STEPS, 216_000);
    // Its checkpoints are false: played, it would diverge. The length comes before the seed.
    let long = unplayed(header(1, HOP_SOLO_SEED + 1), MAX_SURVIVAL_STEPS + 1);
    for (asked, max) in [
        (Limits::UNLIMITED.max_steps, MAX_SURVIVAL_STEPS),
        (MAX_SURVIVAL_STEPS + 1, MAX_SURVIVAL_STEPS),
        // A lower limit of the caller holds.
        (100, 100),
    ] {
        let limits = Limits {
            max_steps: asked,
            ..Limits::UNLIMITED
        };
        assert_eq!(
            verify_survival(&long, limits),
            refused(Refusal::TooLong {
                steps: MAX_SURVIVAL_STEPS + 1,
                max
            })
        );
    }
}

#[test]
fn a_solo_of_one_hour_is_verified() {
    let bytes =
        record_with_simulation(solo_header(), &idle(1, MAX_SURVIVAL_STEPS as usize)).to_bytes();
    let verified = verify_survival(&bytes, Limits::UNLIMITED).unwrap();
    assert_eq!(
        (verified.run.steps, verified.time_ms),
        (MAX_SURVIVAL_STEPS, 4000)
    );
}

// Criterion 11: two players or another seed are no record. Both before any step: the checkpoints
// of these files are false.
#[test]
fn several_players_or_another_seed_are_refused_before_any_step() {
    for players in 2..=8 {
        let expected = SurvivalRefusal::NotSolo { players };
        for seed in [HOP_SOLO_SEED, SEED] {
            assert_eq!(
                verify_survival(&unplayed(header(players, seed), 300), Limits::UNLIMITED),
                Err(expected.clone())
            );
        }
    }
    for seed in [1, SEED, u64::MAX] {
        assert_eq!(
            verify_survival(&unplayed(header(1, seed), 300), Limits::UNLIMITED),
            Err(SurvivalRefusal::WrongSeed { seed })
        );
    }
    // The same files, played for good, are right for `verify_replay` and still no record.
    for (header, expected) in [
        (
            header(2, HOP_SOLO_SEED),
            SurvivalRefusal::NotSolo { players: 2 },
        ),
        (header(1, 7), SurvivalRefusal::WrongSeed { seed: 7 }),
    ] {
        let bytes = record_with_simulation(header, &idle(header.players, 300)).to_bytes();
        assert!(verify_replay(&bytes, Limits::UNLIMITED).is_ok());
        assert_eq!(verify_survival(&bytes, Limits::UNLIMITED), Err(expected));
    }
    let refusal = SurvivalRefusal::NotSolo { players: 2 };
    assert_eq!(
        refusal.message_fr(),
        "un record se joue seul, ce replay a 2 joueurs"
    );
    assert_eq!(
        refusal.to_string(),
        "a record is played alone, this replay has 2 players"
    );
    let refusal = SurvivalRefusal::WrongSeed { seed: 7 };
    assert_eq!(
        refusal.message_fr(),
        "un record se joue avec la graine 0, ce replay a la 7"
    );
    assert_eq!(
        refusal.to_string(),
        "a record is played with the seed 0, this replay has 7"
    );
}

// A changed input is caught by the checkpoints, before the missing elimination.
#[test]
fn a_false_checkpoint_is_a_divergence() {
    let (mut inputs, eliminated_at) = solo(500);
    let original = record_with_simulation(solo_header(), &inputs);
    // The player holds until the end instead of letting go.
    let (longer, _) = solo(1500);
    inputs.clone_from_slice(&longer[..eliminated_at as usize]);
    let forged = Replay::new(solo_header(), &inputs, original.checkpoints().to_vec())
        .unwrap()
        .to_bytes();
    let refusal = verify_replay(&forged, Limits::UNLIMITED).unwrap_err();
    assert!(matches!(refusal, Refusal::Diverged(_)), "{refusal:?}");
    assert_eq!(
        verify_survival(&forged, Limits::UNLIMITED),
        refused(refusal)
    );
    let report = verify_record_bytes("hop.sbr", &forged);
    assert_eq!(report.status, VerifyStatus::Diverged, "{}", report.text);
    assert!(!report.text.contains("Temps"), "{}", report.text);
}

#[test]
fn a_player_still_standing_is_refused_for_a_record_only() {
    let (inputs, eliminated_at) = solo(500);
    for steps in [0, 1, eliminated_at - 1] {
        let bytes = record_with_simulation(solo_header(), &inputs[..steps as usize]).to_bytes();
        let run = verify_replay(&bytes, Limits::UNLIMITED).unwrap();
        assert_eq!((run.steps, run.ranking), (steps, vec![]));
        let refusal = verify_survival(&bytes, Limits::UNLIMITED).unwrap_err();
        assert_eq!(refusal, SurvivalRefusal::StillStanding { steps });
        assert_eq!(
            refusal.message_fr(),
            format!("le joueur est encore debout à la fin du replay ({steps} pas)")
        );
        let report = verify_record_bytes("hop.sbr", &bytes);
        assert_eq!(report.status, VerifyStatus::Refused, "{}", report.text);
        let last = format!("\nRefusé : {}\n", refusal.message_fr());
        assert!(report.text.ends_with(&last), "{}", report.text);
    }
}

// Whatever the bytes, no reader panics, and a changed byte never gives a time out of nothing.
#[test]
fn a_hostile_file_never_panics() {
    let bytes = solo_bytes(0);
    let read = |bytes: &[u8]| {
        let _ = verify_record_bytes("hostile.sbr", bytes);
        let _ = check_replay_bytes("hostile.sbr", bytes);
        if let Ok(verified) = verify_survival(bytes, Limits::UNLIMITED) {
            let mut game = Hop::new(1, HOP_SOLO_SEED);
            for inputs in Replay::from_bytes(bytes).unwrap().steps() {
                game.advance(inputs);
            }
            assert_eq!(verified.eliminated_at, game.hopper_view(0).eliminated_at);
        }
    };
    for len in 0..bytes.len() {
        assert!(verify_survival(&bytes[..len], Limits::UNLIMITED).is_err());
        read(&bytes[..len]);
    }
    for at in 0..bytes.len() - 8 {
        for mask in [0x01, 0x80, 0xff] {
            let mut changed = bytes.clone();
            changed[at] ^= mask;
            // First with the old file hash, then with the right one.
            assert!(verify_survival(&changed, Limits::UNLIMITED).is_err());
            rehash(&mut changed);
            read(&changed);
        }
    }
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

#[test]
fn record_verify_shows_the_time_of_a_solo() {
    let (inputs, eliminated_at) = solo(1500);
    let bytes = record_with_simulation(solo_header(), &inputs).to_bytes();
    let verified = verify_survival(&bytes, Limits::UNLIMITED).unwrap();
    let ms = verified.time_ms;
    let report = verify_record_bytes("solo.sbr", &bytes);
    assert_eq!(report.status, VerifyStatus::Verified, "{}", report.text);
    assert_eq!(
        report.text,
        format!(
            "Fichier : solo.sbr\n\
             Version de la simulation : {SIM_VERSION}\n\
             Jeu : Hop\n\
             Arène : piste de Hop\n\
             Joueurs : 1\n\
             Pas : {eliminated_at}\n\
             Résultat : vérifié\n\
             Classement : 1\n\
             Somme finale : {:016x}\n\
             Temps : {},{:03} s ({ms} ms)\n",
            verified.run.final_state,
            ms / 1000,
            ms % 1000
        )
    );
    // Another seed: a right replay, no record.
    let bytes = record_with_simulation(header(1, 7), &idle(1, 300)).to_bytes();
    let report = verify_record_bytes("solo.sbr", &bytes);
    assert_eq!(report.status, VerifyStatus::Refused, "{}", report.text);
    assert_eq!(report.status.exit_code(), 2);
    assert!(
        report
            .text
            .ends_with("\nRefusé : un record se joue avec la graine 0, ce replay a la 7\n"),
        "{}",
        report.text
    );
}
