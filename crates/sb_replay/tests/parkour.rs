//! Replays du Parkour, « Flow » à l'écran (spec 007, critère 28, tâche 12 ; ADR 0023, point 8) :
//! jeu 3, un joueur, 9 octets d'options (numéro du parcours, puis son empreinte). D'abord chaque
//! refus, son texte et son ordre : ceux du contenu, puis ceux de `verify_record`. Ensuite le temps
//! vérifié, égal à celui d'une simulation directe, et la sortie des deux outils. Le replay figé
//! (`parkour-test.sbr`) est dans `frozen_replays.rs`.
//!
//! Les essais entiers viennent du pilote de `sb_sim` (`tests/parkour/pilot.rs`) ; les fichiers
//! retouchés le sont en mémoire, empreinte recalculée. Aucun test ne lit l'horloge.

#[path = "../../sb_sim/tests/parkour/pilot.rs"]
mod pilot;

mod common;

use std::num::NonZeroU16;
use std::path::PathBuf;
use std::process::{Command, Output};

use common::{frozen_path, record_with_simulation};
use pilot::{new_run, run_inputs};
use sb_replay::{
    BuildError, CheckStatus, Checkpoint, DEFAULT_CHECKPOINT_INTERVAL, Fnv1a64, Game, GameSetup,
    Ghost, Header, Limits, PARKOUR_GAME_ID, PlaybackError, RecordError, RecordRefusal, Recorder,
    Refusal, Replay, ReplayError, SABRE_GAME_ID, VerifyStatus, check_replay_bytes,
    checkpoint_steps, verify_record, verify_record_bytes, verify_replay,
};
use sb_sim::{
    CourseId, Horizontal, MAX_GATES, MAX_RUN_STEPS, MiniGame, PARKOUR_SOLO_SEED, Parkour,
    RunStatus, SIM_VERSION, StepInput,
};
use sb_sim::{LastStandArenaId, SabreArenaId};

// Header offsets (ADR 0008).
const FORMAT_VERSION_AT: usize = 4;
const SIM_VERSION_AT: usize = 6;
const GAME_AT: usize = 10;
const PLAYERS_AT: usize = 11;
const OPTIONS_LENGTH_AT: usize = 20;
const OPTIONS_AT: usize = 22;
const OPTIONS_LENGTH: usize = 9;

/// Runs of the pilot: seed, steps of its walk, how the run ends (`FROZEN_PARKOUR_RUN`, `sb_sim`).
const FINISHED: [(u64, u32); 3] = [(0, 0), (25, 1200), (3, 2400)];
const SPIKED: (u64, u32) = (43, 1200);

// ---------------------------------------------------------------------------------------------
// Utilities.

fn header() -> Header {
    Header {
        game: GameSetup::Parkour {
            course: CourseId::Test,
        },
        players: 1,
        seed: PARKOUR_SOLO_SEED,
        checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
    }
}

fn record(inputs: &[StepInput]) -> Replay {
    let inputs: Vec<Vec<StepInput>> = inputs.iter().map(|&input| vec![input]).collect();
    record_with_simulation(header(), &inputs)
}

/// A run of the pilot, with `after_over` steps after its end.
fn pilot_run((seed, wander): (u64, u32), after_over: u32) -> (Vec<StepInput>, RunStatus) {
    let (inputs, _, status) = run_inputs(seed, wander, 0, after_over);
    (inputs, status)
}

/// The file of the shortest run that reaches the finish.
fn finished_bytes() -> Vec<u8> {
    let (inputs, status) = pilot_run(FINISHED[0], 0);
    assert_eq!(status, RunStatus::Finished);
    record(&inputs).to_bytes()
}

fn idle(steps: u32) -> Vec<StepInput> {
    vec![StepInput::default(); steps as usize]
}

/// Holds Left, out of the course by its left side.
fn leaving() -> Vec<StepInput> {
    let mut left = StepInput::default();
    left.direction.horizontal = Horizontal::Left;
    vec![left; 200]
}

/// A file whose structure and content are right but whose only checkpoint is not the one of its
/// inputs, made without playing anything.
fn unplayed(game: GameSetup, players: u8, steps: u32) -> Vec<u8> {
    let interval = NonZeroU16::MAX;
    let header = Header {
        game,
        players,
        checkpoint_interval: interval,
        ..header()
    };
    let checkpoints = checkpoint_steps(steps, interval)
        .map(|step| Checkpoint {
            step,
            state: 0,
            digest: 0,
        })
        .collect();
    let inputs = vec![vec![StepInput::default(); usize::from(players)]; steps as usize];
    Replay::new(header, &inputs, checkpoints)
        .unwrap()
        .to_bytes()
}

/// Rewrites the file hash after a change by hand.
fn rehash(bytes: &mut [u8]) {
    let body = bytes.len() - 8;
    let hash = Fnv1a64::hash(&bytes[..body]);
    bytes[body..].copy_from_slice(&hash.to_le_bytes());
}

/// `bytes`, a file of the Parkour, with other options.
fn with_options(bytes: &[u8], options: &[u8]) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    let length = u16::try_from(options.len()).unwrap();
    bytes[OPTIONS_LENGTH_AT..OPTIONS_AT].copy_from_slice(&length.to_le_bytes());
    bytes.splice(
        OPTIONS_AT..OPTIONS_AT + OPTIONS_LENGTH,
        options.iter().copied(),
    );
    rehash(&mut bytes);
    bytes
}

fn with_sim_version(mut bytes: Vec<u8>, version: u32) -> Vec<u8> {
    bytes[SIM_VERSION_AT..SIM_VERSION_AT + 4].copy_from_slice(&version.to_le_bytes());
    rehash(&mut bytes);
    bytes
}

fn options(course: u8, print: u64) -> Vec<u8> {
    let mut options = vec![course];
    options.extend(print.to_le_bytes());
    options
}

fn test_print() -> u64 {
    CourseId::Test.data().print
}

fn format_error(error: ReplayError) -> RecordRefusal {
    RecordRefusal::Replay(Refusal::Format(error))
}

/// `bytes` is refused with `error` by every reader, before any step.
fn refused_by_every_reader(bytes: &[u8], error: ReplayError) {
    let unlimited = Limits::UNLIMITED;
    assert_eq!(Replay::from_bytes(bytes), Err(error));
    assert_eq!(verify_replay(bytes, unlimited), Err(Refusal::Format(error)));
    assert_eq!(verify_record(bytes, unlimited), Err(format_error(error)));
    assert_eq!(
        Ghost::from_bytes(bytes, unlimited).unwrap_err(),
        Refusal::Format(error)
    );
    let text = format!("Fichier : f.sbr\nRefusé : {}\n", error.message_fr());
    let checked = check_replay_bytes("f.sbr", bytes);
    assert_eq!((checked.status, checked.text), (CheckStatus::Refused, text));
    let verified = verify_record_bytes("f.sbr", bytes);
    assert_eq!(verified.status, VerifyStatus::Refused, "{}", verified.text);
    let last = format!("\nRefusé : {}\n", error.message_fr());
    assert!(verified.text.ends_with(&last), "{}", verified.text);
}

// ---------------------------------------------------------------------------------------------
// Refusals of the content.

#[test]
fn options_of_another_length_are_refused() {
    let bytes = finished_bytes();
    let whole = options(255, test_print());
    let mut longer = whole.clone();
    longer.push(0);
    for options in [&[][..], &whole[..1], &whole[..8], &longer, &[255; 300]] {
        let length = u16::try_from(options.len()).unwrap();
        refused_by_every_reader(
            &with_options(&bytes, options),
            ReplayError::UnexpectedOptionsLength { game: 3, length },
        );
    }
}

#[test]
fn an_unknown_course_is_refused() {
    let bytes = finished_bytes();
    for course in (0..=u8::MAX).filter(|&n| CourseId::from_number(n).is_none()) {
        assert_eq!(
            Replay::from_bytes(&with_options(&bytes, &options(course, test_print()))),
            Err(ReplayError::UnknownCourse(course))
        );
    }
    let error = ReplayError::UnknownCourse(0);
    refused_by_every_reader(&with_options(&bytes, &options(0, test_print())), error);
    assert_eq!(error.message_fr(), "parcours 0 inconnu");
    assert_eq!(error.to_string(), "unknown course 0");
}

#[test]
fn a_course_changed_since_the_recording_is_refused_with_both_prints() {
    let bytes = finished_bytes();
    let expected = test_print();
    for recorded in [0, 0xabc, expected ^ 1, expected ^ (1 << 63), u64::MAX] {
        let error = ReplayError::CoursePrint {
            course: 255,
            recorded,
            expected,
        };
        refused_by_every_reader(&with_options(&bytes, &options(255, recorded)), error);
    }
    let error = ReplayError::CoursePrint {
        course: 7,
        recorded: 0xabc,
        expected: 0xf5d8_fd21_edb7_38c0,
    };
    assert_eq!(
        error.message_fr(),
        "parcours 7 modifié depuis l'enregistrement (empreinte 0000000000000abc, ce build a \
         f5d8fd21edb738c0)"
    );
    assert_eq!(
        error.to_string(),
        "course 7 changed since the recording (print 0x0000000000000abc, this build has \
         0xf5d8fd21edb738c0)"
    );
}

// Another `SIM_VERSION`, then the options, then the course, then its print, then the players.
#[test]
fn the_refusals_of_the_content_keep_their_order() {
    // Two players and one more input at the end of the only run, before the only checkpoint (16
    // bytes) and the file hash (8 bytes).
    let mut two = unplayed(header().game, 1, 5);
    two[PLAYERS_AT] = 2;
    let end_of_run = two.len() - 24;
    two.splice(end_of_run..end_of_run, [0, 0]);
    rehash(&mut two);

    let next = SIM_VERSION + 1;
    refused_by_every_reader(
        &with_sim_version(with_options(&two, &[]), next),
        ReplayError::SimVersion {
            recorded: next,
            expected: SIM_VERSION,
        },
    );
    refused_by_every_reader(
        &with_options(&two, &[0; 8]),
        ReplayError::UnexpectedOptionsLength { game: 3, length: 8 },
    );
    refused_by_every_reader(
        &with_options(&two, &options(9, 1)),
        ReplayError::UnknownCourse(9),
    );
    refused_by_every_reader(
        &with_options(&two, &options(255, 1)),
        ReplayError::CoursePrint {
            course: 255,
            recorded: 1,
            expected: test_print(),
        },
    );
    refused_by_every_reader(
        &two,
        ReplayError::GamePlayerCount {
            game: 3,
            expected: 1,
            got: 2,
        },
    );
}

#[test]
fn any_other_player_count_than_1_is_refused_when_writing() {
    let game = header().game;
    assert_eq!(game.player_range(), (1, 1));
    assert_eq!(game.required_players(), Some(1));
    let refusals = |players: u8| {
        let header = Header {
            players,
            ..header()
        };
        let steps = vec![vec![StepInput::default(); usize::from(players)]; 3];
        (
            Game::from_header(&header).unwrap_err(),
            Recorder::new(header).unwrap_err(),
            Replay::new(header, &steps, Vec::new()).unwrap_err(),
        )
    };
    for got in 2..=8 {
        let (game, expected) = (3, 1);
        #[rustfmt::skip]
        assert_eq!(refusals(got), (
            PlaybackError::GamePlayerCount { game, expected, got },
            RecordError::GamePlayerCount { game, expected, got },
            BuildError::GamePlayerCount { game, expected, got },
        ));
    }
    for players in [0, 9] {
        assert_eq!(
            refusals(players),
            (
                PlaybackError::PlayerCount(players),
                RecordError::PlayerCount(players),
                BuildError::PlayerCount(players)
            )
        );
    }
}

// `Replay::peek` reads the header of a file that the content checks refuse.
#[test]
fn peek_does_not_check_the_course() {
    let bytes = finished_bytes();
    for options in [vec![], options(0, 7), options(255, 7), vec![1; 40]] {
        let info = Replay::peek(&with_options(&bytes, &options)).unwrap();
        assert_eq!((info.game, info.options), (PARKOUR_GAME_ID, options));
    }
}

// ---------------------------------------------------------------------------------------------
// Refusals of `verify_record`, in their order.

#[test]
fn a_file_too_large_is_refused_before_reading_it() {
    let garbage = [0; 100];
    let limits = Limits {
        max_bytes: 99,
        ..Limits::UNLIMITED
    };
    let refusal = RecordRefusal::Replay(Refusal::TooLarge {
        bytes: 100,
        max: 99,
    });
    assert_eq!(verify_record(&garbage, limits), Err(refusal.clone()));
    // Before the game, too.
    let sabre = unplayed(
        GameSetup::Sabre {
            arena: SabreArenaId::Flat,
        },
        2,
        200,
    );
    let max = sabre.len() - 1;
    let limits = Limits {
        max_bytes: max,
        ..limits
    };
    assert_eq!(
        verify_record(&sabre, limits),
        Err(RecordRefusal::Replay(Refusal::TooLarge {
            bytes: max + 1,
            max
        }))
    );
    assert_eq!(
        refusal.message_fr(),
        "fichier de 100 octets, la limite est de 99 octets"
    );
}

#[test]
fn an_unreadable_file_is_refused_by_the_format() {
    for (bytes, error) in [
        (&b""[..], ReplayError::Truncated),
        (&b"ABCD"[..], ReplayError::UnknownMagic(*b"ABCD")),
    ] {
        assert_eq!(
            verify_record(bytes, Limits::UNLIMITED),
            Err(format_error(error))
        );
    }
    // The game of a damaged file is not read.
    let mut damaged = unplayed(
        GameSetup::Sabre {
            arena: SabreArenaId::Flat,
        },
        2,
        5,
    );
    damaged[OPTIONS_LENGTH_AT - 1] ^= 1;
    assert!(matches!(
        verify_record(&damaged, Limits::UNLIMITED),
        Err(RecordRefusal::Replay(Refusal::Format(
            ReplayError::FileHashMismatch { .. }
        )))
    ));
}

// ADR 0023, point 8: before the ceiling of steps, or a long match would be « too long »; before
// the content too.
#[test]
fn another_game_is_refused_before_the_length_and_the_content() {
    let limits = Limits {
        max_steps: 10,
        ..Limits::UNLIMITED
    };
    let long = unplayed(
        GameSetup::Sabre {
            arena: SabreArenaId::Flat,
        },
        2,
        MAX_RUN_STEPS + 1,
    );
    assert!(verify_replay(&long, limits).is_err());
    let mut unknown = finished_bytes();
    unknown[GAME_AT] = 9;
    rehash(&mut unknown);
    let old = std::fs::read(frozen_path("sabre-sim2.sbr")).unwrap();
    let arena = std::fs::read(frozen_path("arena.sbr")).unwrap();
    for (bytes, game) in [
        (long, SABRE_GAME_ID),
        (old, SABRE_GAME_ID),
        (arena, 0),
        (
            unplayed(
                GameSetup::LastStand {
                    arena: LastStandArenaId::Flat,
                },
                8,
                20,
            ),
            2,
        ),
        (unknown, 9),
    ] {
        for limits in [limits, Limits::UNLIMITED] {
            assert_eq!(
                verify_record(&bytes, limits),
                Err(RecordRefusal::NotARecordGame { game })
            );
        }
    }
    let refusal = RecordRefusal::NotARecordGame { game: 1 };
    assert_eq!(refusal.message_fr(), "le jeu 1 n'a pas de record de temps");
    assert_eq!(refusal.to_string(), "game 1 has no time record");
}

#[test]
fn a_run_longer_than_the_ceiling_is_refused_before_any_step() {
    // Its checkpoint is false: played, it would diverge.
    let long = unplayed(header().game, 1, MAX_RUN_STEPS + 1);
    let too_long = |steps, max| Err(RecordRefusal::Replay(Refusal::TooLong { steps, max }));
    assert_eq!(
        verify_record(&long, Limits::UNLIMITED),
        too_long(MAX_RUN_STEPS + 1, MAX_RUN_STEPS)
    );
    let limits = |max_steps| Limits {
        max_steps,
        ..Limits::UNLIMITED
    };
    // A lower limit of the caller holds; a higher one does not lift the ceiling.
    assert_eq!(
        verify_record(&long, limits(100)),
        too_long(MAX_RUN_STEPS + 1, 100)
    );
    assert_eq!(
        verify_record(&long, limits(MAX_RUN_STEPS + 1)),
        too_long(MAX_RUN_STEPS + 1, MAX_RUN_STEPS)
    );
    // The content comes before the length.
    assert_eq!(
        verify_record(&with_options(&long, &options(1, 0)), Limits::UNLIMITED),
        Err(format_error(ReplayError::UnknownCourse(1)))
    );
    // `verify_replay` keeps its own limits.
    assert!(matches!(
        verify_replay(&long, Limits::UNLIMITED),
        Err(Refusal::Diverged(_))
    ));
}

// A wrong checkpoint comes before the missing finish.
#[test]
fn a_false_checkpoint_is_a_divergence() {
    let (mut inputs, _) = pilot_run(FINISHED[0], 0);
    let original = record(&inputs);
    for input in &mut inputs[30..50] {
        *input = StepInput::default();
    }
    let steps: Vec<Vec<StepInput>> = inputs.iter().map(|&input| vec![input]).collect();
    let forged = Replay::new(header(), steps, original.checkpoints().to_vec())
        .unwrap()
        .to_bytes();
    let refusal = verify_replay(&forged, Limits::UNLIMITED).unwrap_err();
    let Refusal::Diverged(divergence) = &refusal else {
        panic!("{refusal:?}");
    };
    assert_eq!(divergence.step(), 60);
    assert_eq!(
        verify_record(&forged, Limits::UNLIMITED),
        Err(RecordRefusal::Replay(refusal.clone()))
    );
    let report = verify_record_bytes("écart.sbr", &forged);
    assert_eq!(report.status, VerifyStatus::Diverged, "{}", report.text);
    assert_eq!(report.status.exit_code(), 1);
    assert!(report.text.contains("Jeu : Flow\n"), "{}", report.text);
    assert!(!report.text.contains("Temps"), "{}", report.text);
    let last = format!("\nRefusé : {}\n", refusal.message_fr());
    assert!(report.text.ends_with(&last), "{}", report.text);

    let idle = unplayed(header().game, 1, 5);
    assert!(matches!(
        verify_record(&idle, Limits::UNLIMITED),
        Err(RecordRefusal::Replay(Refusal::Diverged(_)))
    ));
}

/// Every way of not reaching the finish: the inputs, the status, and what the text says of it.
fn runs_without_a_finish() -> [(Vec<StepInput>, RunStatus, &'static str); 5] {
    let (spiked, _) = pilot_run(SPIKED, 60);
    [
        (Vec::new(), RunStatus::Running, "encore en cours"),
        (idle(10), RunStatus::Running, "encore en cours"),
        (spiked, RunStatus::Spiked, "mort sur des piques"),
        (
            leaving(),
            RunStatus::OutOfBounds,
            "sorti des limites du parcours",
        ),
        (
            idle(MAX_RUN_STEPS),
            RunStatus::TimedOut,
            "5 minutes écoulées",
        ),
    ]
}

// Spec 007, critère 28 et cas limite : `verify_replay` réussit avec un classement vide,
// `verify_record` refuse.
#[test]
fn a_run_without_a_finish_is_refused_for_a_record_only() {
    for (inputs, status, words) in runs_without_a_finish() {
        let bytes = record(&inputs).to_bytes();
        let steps = u32::try_from(inputs.len()).unwrap();
        let run = verify_replay(&bytes, Limits::UNLIMITED).unwrap();
        assert_eq!((run.steps, run.ranking), (steps, vec![]), "{status:?}");

        let refusal = verify_record(&bytes, Limits::UNLIMITED).unwrap_err();
        assert_eq!(refusal, RecordRefusal::NoFinish { status, steps });
        let text = format!("l'essai n'atteint pas l'arrivée ({words}, replay de {steps} pas)");
        assert_eq!(refusal.message_fr(), text);

        let report = verify_record_bytes("essai.sbr", &bytes);
        assert_eq!(report.status, VerifyStatus::Refused, "{}", report.text);
        assert_eq!(report.status.exit_code(), 2);
        assert_eq!(
            report.text,
            format!(
                "Fichier : essai.sbr\n\
                 Version de la simulation : {SIM_VERSION}\n\
                 Jeu : Flow\n\
                 Arène : parcours 255 (Exemple)\n\
                 Joueurs : 1\n\
                 Pas : {steps}\n\
                 Refusé : {text}\n"
            )
        );
        // The replay itself is a good one.
        let report = check_replay_bytes("essai.sbr", &bytes);
        assert_eq!(report.status, CheckStatus::Identical, "{}", report.text);
    }
}

// Whatever the bytes, no reader panics, and a changed byte never gives a time out of nothing: the
// time is always the one of the inputs read.
#[test]
fn a_hostile_file_never_panics() {
    let bytes = finished_bytes();
    let read = |bytes: &[u8]| {
        let _ = verify_record_bytes("hostile.sbr", bytes);
        let _ = check_replay_bytes("hostile.sbr", bytes);
        if let Ok(record) = verify_record(bytes, Limits::UNLIMITED) {
            let replay = Replay::from_bytes(bytes).unwrap();
            assert_eq!(record.time_ms, direct_time(&replay));
        }
    };
    for len in 0..bytes.len() {
        assert!(verify_record(&bytes[..len], Limits::UNLIMITED).is_err());
        read(&bytes[..len]);
    }
    for at in 0..bytes.len() - 8 {
        for mask in [0x01, 0x80, 0xff] {
            let mut changed = bytes.clone();
            changed[at] ^= mask;
            // First with the old file hash, then with the right one.
            assert!(verify_record(&changed, Limits::UNLIMITED).is_err());
            rehash(&mut changed);
            read(&changed);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Written, read back, and the verified time.

/// The time that the game itself gives for the inputs of `replay`.
fn direct_time(replay: &Replay) -> i32 {
    let mut game = new_run();
    for inputs in replay.steps() {
        game.advance(inputs);
    }
    assert_eq!(game.run_view().status, RunStatus::Finished);
    game.run_view().elapsed_ms
}

#[test]
fn the_nine_option_bytes_write_and_read_back() {
    assert_eq!(PARKOUR_GAME_ID, 3);
    assert_eq!(header().game.game_id(), 3);
    let (inputs, _) = pilot_run(FINISHED[0], 10);
    let replay = record(&inputs);
    let bytes = replay.to_bytes();
    assert_eq!(bytes[FORMAT_VERSION_AT..SIM_VERSION_AT], [1, 0]);
    assert_eq!((bytes[GAME_AT], bytes[PLAYERS_AT]), (3, 1));
    assert_eq!(bytes[OPTIONS_LENGTH_AT..OPTIONS_AT], [9, 0]);
    // The number of the test course, then its print, in little endian (ADR 0022, point 4).
    assert_eq!(
        bytes[OPTIONS_AT..OPTIONS_AT + OPTIONS_LENGTH],
        [255, 0xc0, 0x38, 0xb7, 0xed, 0x21, 0xfd, 0xd8, 0xf5]
    );
    let back = Replay::from_bytes(&bytes).unwrap();
    assert_eq!(back, replay);
    assert_eq!(back.header(), &header());
    assert_eq!(back.to_bytes(), bytes);
    let info = Replay::peek(&bytes).unwrap();
    assert_eq!(
        (info.game, info.players, info.seed),
        (3, 1, PARKOUR_SOLO_SEED)
    );
    assert_eq!(info.options, options(255, test_print()));
}

#[test]
fn a_header_gives_a_parkour_at_step_0() {
    let game = Game::from_header(&header()).unwrap();
    assert_eq!(game, Game::Parkour(new_run()));
    assert_eq!(game.as_parkour(), Some(&new_run()));
    assert!(game.as_sandbox().is_none() && game.as_sabre().is_none());
    assert!(game.as_last_stand().is_none());
    let sabre = Header {
        game: GameSetup::Sabre {
            arena: SabreArenaId::Flat,
        },
        players: 2,
        ..header()
    };
    assert!(Game::from_header(&sabre).unwrap().as_parkour().is_none());
}

// Critère 28 : le temps vérifié est celui d'une simulation directe, au pas de l'arrivée comme
// après des pas en trop.
#[test]
fn the_verified_time_is_the_one_of_a_direct_simulation() {
    for run in FINISHED {
        let (inputs, over_at, status) = run_inputs(run.0, run.1, 0, 60);
        assert_eq!(status, RunStatus::Finished);
        let mut game = new_run();
        for &input in &inputs[..over_at as usize] {
            game.advance(&[input]);
        }
        let view = game.run_view();
        assert_eq!(game.ranking(), [1]);
        for steps in [over_at, over_at + 1, over_at + 60] {
            while game.step() < steps {
                game.advance(&[inputs[game.step() as usize]]);
            }
            let bytes = record(&inputs[..steps as usize]).to_bytes();
            let record = verify_record(&bytes, Limits::UNLIMITED).unwrap();
            assert_eq!(
                Ok(&record.run),
                verify_replay(&bytes, Limits::UNLIMITED).as_ref()
            );
            assert_eq!(record.run.steps, steps);
            assert_eq!(record.run.final_state, game.checksum());
            assert_eq!(record.run.ranking, [1]);
            assert_eq!(record.course, CourseId::Test);
            assert_eq!(record.time_ms, view.elapsed_ms);
            assert_eq!(record.gates_passed, view.gates_passed);
            assert_eq!(record.gate_ms, view.gate_ms);
            // Determinism: a second verification gives the same.
            assert_eq!(verify_record(&bytes, Limits::UNLIMITED), Ok(record));
        }
    }
}

// A run may last until the ceiling, included.
#[test]
fn a_record_of_the_longest_length_is_verified() {
    let (mut inputs, _) = pilot_run(FINISHED[0], 0);
    let time_ms = direct_time(&record(&inputs));
    inputs.resize(MAX_RUN_STEPS as usize, StepInput::default());
    let bytes = record(&inputs).to_bytes();
    let record = verify_record(&bytes, Limits::UNLIMITED).unwrap();
    assert_eq!((record.run.steps, record.time_ms), (MAX_RUN_STEPS, time_ms));
}

#[test]
fn two_recordings_of_the_same_run_give_the_same_file() {
    for run in FINISHED.into_iter().chain([SPIKED]) {
        let bytes = || record(&pilot_run(run, 60).0).to_bytes();
        assert_eq!(bytes(), bytes(), "{run:?}");
    }
}

// The contract goes through the envelope.
#[test]
fn the_envelope_plays_like_the_bare_run() {
    let mut game = Game::from_header(&header()).unwrap();
    let mut bare = Parkour::new(Parkour::PLAYERS, PARKOUR_SOLO_SEED, CourseId::Test);
    for input in pilot_run(FINISHED[0], 5).0 {
        game.advance(&[input]);
        bare.advance(&[input]);
        assert_eq!(game.step(), bare.step());
        assert_eq!(game.checksum(), bare.checksum());
        assert_eq!(game.ranking(), bare.ranking());
        assert_eq!(game.bot_input(0), bare.bot_input(0));
        assert_eq!(game.is_active(0), bare.is_active(0));
    }
    assert_eq!(bare.run_view().gate_ms.len(), MAX_GATES);
    assert_eq!(game, Game::Parkour(bare));
}

// ---------------------------------------------------------------------------------------------
// The tools.

fn run_tool(tool: &str, name: &str, bytes: &[u8]) -> (String, Output) {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, bytes).unwrap();
    let output = Command::new(tool).arg(&path).output().unwrap();
    (path.display().to_string(), output)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[test]
fn record_verify_shows_the_verified_time() {
    let bytes = finished_bytes();
    let record = verify_record(&bytes, Limits::UNLIMITED).unwrap();
    // 4673 ms, the first run of `FROZEN_PARKOUR_RUN`.
    let expected = |name: &str| {
        format!(
            "Fichier : {name}\n\
             Version de la simulation : {SIM_VERSION}\n\
             Jeu : Flow\n\
             Arène : parcours 255 (Exemple)\n\
             Joueurs : 1\n\
             Pas : 281\n\
             Résultat : vérifié\n\
             Classement : 1\n\
             Somme finale : {:016x}\n\
             Temps : 4,673 s (4673 ms)\n",
            record.run.final_state
        )
    };
    let report = verify_record_bytes("flow.sbr", &bytes);
    assert_eq!(report.status, VerifyStatus::Verified, "{}", report.text);
    assert_eq!(report.text, expected("flow.sbr"));

    let tool = env!("CARGO_BIN_EXE_record-verify");
    let (name, output) = run_tool(tool, "record-verify-flow.sbr", &bytes);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(text(&output.stdout), expected(&name));
    assert!(output.stderr.is_empty());
}

#[test]
fn record_verify_exits_with_2_without_a_finish() {
    let (spiked, _) = pilot_run(SPIKED, 0);
    let tool = env!("CARGO_BIN_EXE_record-verify");
    let (_, output) = run_tool(
        tool,
        "record-verify-spiked.sbr",
        &record(&spiked).to_bytes(),
    );
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = text(&output.stderr);
    assert!(
        stderr.ends_with(
            "Refusé : l'essai n'atteint pas l'arrivée (mort sur des piques, replay de 847 pas)\n"
        ),
        "{stderr}"
    );
    assert!(output.stdout.is_empty());
}

// The header of a refused file is shown by its numbers, as for the other games.
#[test]
fn record_verify_shows_the_number_of_a_refused_game() {
    let bytes = with_options(&finished_bytes(), &options(9, 0));
    assert_eq!(
        verify_record_bytes("f.sbr", &bytes).text,
        format!(
            "Fichier : f.sbr\nVersion de la simulation : {SIM_VERSION}\nJeu : 3\nJoueurs : 1\n\
             Pas : 281\nRefusé : parcours 9 inconnu\n"
        )
    );
}

#[test]
fn replay_check_names_the_game_and_the_course() {
    let report = check_replay_bytes("flow.sbr", &finished_bytes());
    assert_eq!(report.status, CheckStatus::Identical, "{}", report.text);
    assert_eq!(
        report.text,
        "Fichier : flow.sbr\n\
         Jeu : Flow\n\
         Arène : parcours 255 (Exemple)\n\
         Joueurs : 1\n\
         Pas : 281\n\
         Points de contrôle : 5, tous les 60 pas\n\
         Résultat : identique\n"
    );
}
