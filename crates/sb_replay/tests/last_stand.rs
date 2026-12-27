//! Replays de Last Stand (spec 006, critère 21, tâche 16 ; ADR 0015, point 10) : jeu 2, options
//! vides, de 2 à 8 joueurs. Une partie s'écrit, se relit et se rejoue avec les mêmes sommes et le
//! même classement ; un autre nombre de joueurs est refusé partout, sans panique ; l'en-tête seul,
//! le fantôme, `replay-check` et `record-verify` connaissent le jeu. Le replay figé
//! (`last_stand.sbr`, tâche 21) est dans `frozen_replays.rs`.

use std::path::PathBuf;
use std::process::Command;

use sb_replay::{
    BuildError, CheckStatus, Checkpoint, DEFAULT_CHECKPOINT_INTERVAL, Fnv1a64, Game, GameSetup,
    Ghost, GhostStatus, Header, LAST_STAND_GAME_ID, Limits, Playback, PlaybackError, RecordError,
    Recorder, Replay, ReplayError, Verdict, VerifyStatus, check_replay_bytes, play_back,
    verify_record_bytes, verify_replay,
};
use sb_sim::{Button, Horizontal, LastStand, MiniGame, SIM_VERSION, StepInput, Vertical};
use sb_sim::{LastStandArenaId, SabreArenaId};

const SEED: u64 = 0x1a57_57a4_d000_0002;
/// Player counts of the round trips.
const COUNTS: [u8; 4] = [2, 3, 5, 8];
/// Every player runs off the platform long before this step.
const STEPS: usize = 900;

// Header offsets (ADR 0008): game, players, options length.
const GAME_AT: usize = 10;
const PLAYERS_AT: usize = 11;
const OPTIONS_LENGTH_AT: usize = 20;

/// SplitMix64, for the drawn inputs.
struct Draw(u64);

impl Draw {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        ((self.next_u64() >> 32) * n) >> 32
    }
}

/// Drawn inputs: directions kept for a while, jumps, strikes (short and held) and parries. From
/// a step of its own, each player holds a side and falls, so that the round ends.
fn drawn_inputs(seed: u64, players: u8, steps: usize) -> Vec<Vec<StepInput>> {
    let mut draw = Draw(seed);
    let mut last = vec![StepInput::default(); usize::from(players)];
    (0..steps)
        .map(|index| {
            for (slot, input) in last.iter_mut().enumerate() {
                if draw.below(15) == 0 {
                    input.direction.horizontal =
                        [Horizontal::None, Horizontal::Left, Horizontal::Right]
                            [draw.below(3) as usize];
                }
                if draw.below(30) == 0 {
                    input.direction.vertical =
                        [Vertical::None, Vertical::Up, Vertical::Down][draw.below(3) as usize];
                }
                let tap = |held: bool, press: bool, keep: bool| Button {
                    pressed: press,
                    held: press || (held && keep),
                };
                input.jump = tap(input.jump.held, draw.below(25) == 0, draw.below(4) != 0);
                input.action = tap(input.action.held, draw.below(25) == 0, draw.below(12) != 0);
                input.defense = tap(input.defense.held, draw.below(40) == 0, false);
                if index > 200 + 40 * slot {
                    *input = StepInput::default();
                    input.direction.horizontal = Horizontal::Right;
                }
            }
            last.clone()
        })
        .collect()
}

fn header(players: u8) -> Header {
    Header {
        game: GameSetup::LastStand {
            arena: LastStandArenaId::Flat,
        },
        players,
        seed: SEED,
        checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
    }
}

/// Plays `inputs` on a Last Stand and records each step, as a game would; also returns the game
/// at the end and the checksum after each step.
fn record(players: u8, inputs: &[Vec<StepInput>]) -> (Replay, LastStand, Vec<u64>) {
    let mut game = LastStand::new(usize::from(players), SEED);
    let mut recorder = Recorder::new(header(players)).unwrap();
    let mut sums = Vec::new();
    for step_inputs in inputs {
        game.advance(step_inputs);
        sums.push(game.checksum());
        recorder
            .record(game.step(), step_inputs, game.checksum())
            .unwrap();
    }
    (recorder.finish(), game, sums)
}

fn drawn_replay(players: u8, steps: usize) -> (Replay, LastStand, Vec<u64>) {
    record(
        players,
        &drawn_inputs(100 + u64::from(players), players, steps),
    )
}

/// Rewrites the file hash after a change by hand.
fn rehash(bytes: &mut [u8]) {
    let body = bytes.len() - 8;
    let hash = Fnv1a64::hash(&bytes[..body]);
    bytes[body..].copy_from_slice(&hash.to_le_bytes());
}

fn places(ranking: &[u8]) -> String {
    ranking
        .iter()
        .map(u8::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

// ---------------------------------------------------------------------------------------------
// Written, read back, played back.

#[test]
fn a_last_stand_replay_writes_reads_back_and_plays_back_identically() {
    for players in COUNTS {
        let inputs = drawn_inputs(100 + u64::from(players), players, STEPS);
        let (replay, game, sums) = record(players, &inputs);
        // The round really ended, with a full ranking, and some strikes landed at 8.
        let mut ranking = game.ranking();
        ranking.sort_unstable();
        assert_eq!(ranking, (1..=players).collect::<Vec<_>>(), "{players}");
        if players == 8 {
            assert!((0..8).any(|slot| game.contender_view(slot).hit_at != 0));
        }

        // Written then read back: the same replay, the same bytes.
        let bytes = replay.to_bytes();
        let back = Replay::from_bytes(&bytes).unwrap();
        assert_eq!(back, replay, "{players}");
        assert_eq!(back.to_bytes(), bytes, "{players}");
        assert_eq!(back.header(), &header(players));
        assert!(back.steps().map(<[StepInput]>::to_vec).eq(inputs.clone()));
        assert_eq!((bytes[GAME_AT], bytes[PLAYERS_AT]), (2, players));
        assert_eq!(&bytes[OPTIONS_LENGTH_AT..OPTIONS_LENGTH_AT + 2], &[0, 0]);

        // Played back: the same sum at every step, the same game and ranking at the end.
        assert_eq!(play_back(&back), Ok(Verdict::Identical), "{players}");
        let mut stepped = Game::from_header(back.header()).unwrap();
        for (step_inputs, sum) in back.steps().zip(&sums) {
            stepped.advance(step_inputs);
            assert_eq!(stepped.checksum(), *sum, "{players}");
        }
        let mut playback = Playback::from_replay(back).unwrap();
        assert_eq!(playback.run_to_end(), Verdict::Identical);
        let end = playback.into_game();
        assert_eq!(end, stepped, "{players}");
        assert_eq!(end.step(), u32::try_from(STEPS).unwrap());
        assert_eq!(end.ranking(), game.ranking(), "{players}");
        assert_eq!(end.as_last_stand(), Some(&game));
        assert!(end.as_sabre().is_none() && end.as_sandbox().is_none());
        assert_eq!(end, Game::LastStand(game));
    }
}

// Déterminisme : même graine et mêmes entrées, deux exécutions, même fichier.
#[test]
fn two_recordings_of_the_same_game_give_the_same_file() {
    for players in COUNTS {
        let (a, game_a, sums_a) = drawn_replay(players, STEPS);
        let (b, game_b, sums_b) = drawn_replay(players, STEPS);
        assert_eq!(sums_a, sums_b, "{players}");
        assert_eq!(game_a, game_b, "{players}");
        assert_eq!(a.to_bytes(), b.to_bytes(), "{players}");
    }
}

#[test]
fn a_changed_last_stand_input_diverges() {
    let (replay, _, _) = drawn_replay(8, STEPS);
    let mut steps: Vec<Vec<StepInput>> = replay.steps().map(<[StepInput]>::to_vec).collect();
    for step in &mut steps[20..40] {
        step[7] = StepInput::default();
        step[7].jump.held = true;
        step[7].jump.pressed = true;
    }
    let forged = Replay::new(*replay.header(), steps, replay.checkpoints().to_vec()).unwrap();
    assert!(matches!(play_back(&forged), Ok(Verdict::Diverged(_))));
    let report = check_replay_bytes("écart.sbr", &forged.to_bytes());
    assert_eq!(report.status, CheckStatus::Diverged, "{}", report.text);
    // The ranking of a game that is not the recorded one is not shown.
    assert!(!report.text.contains("Classement"), "{}", report.text);
}

// ---------------------------------------------------------------------------------------------
// Player counts and options.

#[test]
fn the_number_and_the_player_range_of_each_game() {
    assert_eq!(LAST_STAND_GAME_ID, 2);
    assert_eq!(
        GameSetup::LastStand {
            arena: LastStandArenaId::Flat,
        }
        .game_id(),
        2
    );
    assert_eq!(
        GameSetup::LastStand {
            arena: LastStandArenaId::Flat,
        }
        .player_range(),
        (2, 8)
    );
    assert_eq!(
        GameSetup::LastStand {
            arena: LastStandArenaId::Flat,
        }
        .required_players(),
        None
    );
    assert_eq!(
        GameSetup::Sabre {
            arena: SabreArenaId::Flat,
        }
        .player_range(),
        (2, 2)
    );
    let arena = sb_sim::ArenaId::TestArena;
    assert_eq!(GameSetup::Sandbox { arena }.player_range(), (1, 8));
}

/// The three refusals made before any file exists: the game, the recorder, `Replay::new`.
fn refusals(game: GameSetup, players: u8) -> (PlaybackError, RecordError, BuildError) {
    let header = Header {
        game,
        ..header(players)
    };
    let steps = vec![vec![StepInput::default(); usize::from(players)]; 3];
    let checkpoints = vec![Checkpoint {
        step: 3,
        state: 0,
        digest: 0,
    }];
    (
        Game::from_header(&header).unwrap_err(),
        Recorder::new(header).unwrap_err(),
        Replay::new(header, &steps, checkpoints).unwrap_err(),
    )
}

#[test]
fn every_count_from_2_to_8_starts_and_the_others_are_refused_when_writing() {
    for players in 2..=8_u8 {
        let game = Game::from_header(&header(players)).unwrap();
        let direct = LastStand::new(usize::from(players), SEED);
        assert_eq!(game.as_last_stand(), Some(&direct));
        assert_eq!(game.step(), 0);
        assert!(game.ranking().is_empty());
        assert!(Recorder::new(header(players)).is_ok());
    }

    let (game, min, max, got) = (2, 2, 8, 1);
    let (playback, record, build) = refusals(
        GameSetup::LastStand {
            arena: LastStandArenaId::Flat,
        },
        1,
    );
    #[rustfmt::skip]
    assert_eq!(playback, PlaybackError::GamePlayerRange { game, min, max, got });
    #[rustfmt::skip]
    assert_eq!(record, RecordError::GamePlayerRange { game, min, max, got });
    #[rustfmt::skip]
    assert_eq!(build, BuildError::GamePlayerRange { game, min, max, got });
    let text = "1 player for game 2, which takes 2 to 8";
    assert_eq!(playback.to_string(), text);
    assert_eq!(record.to_string(), text);
    assert_eq!(build.to_string(), text);
    assert_eq!(
        playback.message_fr(),
        "1 joueur pour le jeu 2, qui en demande de 2 à 8"
    );

    // Outside 1 to 8, the older error comes first.
    for players in [0, 9] {
        assert_eq!(
            refusals(
                GameSetup::LastStand {
                    arena: LastStandArenaId::Flat,
                },
                players
            ),
            (
                PlaybackError::PlayerCount(players),
                RecordError::PlayerCount(players),
                BuildError::PlayerCount(players)
            )
        );
    }
}

/// A file of the sandbox with `players` players, turned by hand into game `game` with the
/// option bytes `options` (file hash computed again).
fn forged_file(game: u8, players: u8, options: &[u8]) -> Vec<u8> {
    let steps = vec![vec![StepInput::default(); usize::from(players)]; 2];
    let sandbox = Header {
        game: GameSetup::Sandbox {
            arena: sb_sim::ArenaId::TestArena,
        },
        ..header(players)
    };
    let checkpoint = Checkpoint {
        step: 2,
        state: 0,
        digest: 0,
    };
    let mut bytes = Replay::new(sandbox, &steps, vec![checkpoint])
        .unwrap()
        .to_bytes();
    bytes[GAME_AT] = game;
    let length = u16::try_from(options.len()).unwrap();
    bytes[OPTIONS_LENGTH_AT..OPTIONS_LENGTH_AT + 2].copy_from_slice(&length.to_le_bytes());
    let options_at = OPTIONS_LENGTH_AT + 2;
    bytes.splice(options_at..=options_at, options.iter().copied());
    rehash(&mut bytes);
    bytes
}

#[test]
fn a_file_with_a_wrong_count_or_with_options_is_refused_when_reading() {
    for players in 2..=8 {
        let read = Replay::from_bytes(&forged_file(2, players, &[])).unwrap();
        assert_eq!(read.header(), &header(players));
    }
    let one = forged_file(2, 1, &[]);
    assert_eq!(
        Replay::from_bytes(&one),
        Err(ReplayError::GamePlayerRange {
            game: 2,
            min: 2,
            max: 8,
            got: 1
        })
    );
    assert_eq!(
        check_replay_bytes("un.sbr", &one).text,
        "Fichier : un.sbr\nRefusé : 1 joueur pour le jeu 2, qui en demande de 2 à 8\n"
    );
    // 9 players: the count changed by hand, and one more input at the end of the only run, just
    // before the only checkpoint (16 bytes) and the file hash (8 bytes).
    let mut nine = forged_file(2, 8, &[]);
    nine[PLAYERS_AT] = 9;
    let checkpoints_at = nine.len() - 8 - 16;
    nine.splice(checkpoints_at..checkpoints_at, [0, 0]);
    rehash(&mut nine);
    assert_eq!(
        Replay::from_bytes(&nine),
        Err(ReplayError::PlayerCount(9)),
        "9 players"
    );
    assert_eq!(
        check_replay_bytes("neuf.sbr", &nine).text,
        "Fichier : neuf.sbr\nRefusé : 9 joueurs, attendu de 1 à 8\n"
    );
    for number in [0, 4] {
        assert_eq!(
            Replay::from_bytes(&forged_file(2, 8, &[number])),
            Err(ReplayError::UnknownArena(number))
        );
    }
    for options in [vec![0, 0], vec![1, 0]] {
        assert_eq!(
            Replay::from_bytes(&forged_file(2, 8, &options)),
            Err(ReplayError::UnexpectedOptionsLength {
                game: 2,
                length: u16::try_from(options.len()).unwrap()
            })
        );
    }
    // The sabre still takes exactly 2 players.
    assert!(Replay::from_bytes(&forged_file(1, 2, &[])).is_ok());
    for players in [1, 3, 5, 8] {
        assert_eq!(
            Replay::from_bytes(&forged_file(1, players, &[])),
            Err(ReplayError::GamePlayerCount {
                game: 1,
                expected: 2,
                got: players
            })
        );
    }
}

#[test]
fn a_damaged_or_truncated_file_is_refused_with_a_readable_text() {
    let bytes = drawn_replay(8, 200).0.to_bytes();
    let mut damaged = bytes.clone();
    let last_checkpoint_byte = damaged.len() - 9;
    damaged[last_checkpoint_byte] ^= 1;
    let report = check_replay_bytes("abîmé.sbr", &damaged);
    assert_eq!(report.status, CheckStatus::Refused);
    assert!(
        report.text.contains("Refusé : fichier abîmé (empreinte"),
        "{}",
        report.text
    );
    for len in 0..bytes.len() {
        assert!(Replay::from_bytes(&bytes[..len]).is_err(), "{len} bytes");
    }
    assert_eq!(
        check_replay_bytes("t.sbr", &bytes[..bytes.len() - 1]).text,
        "Fichier : t.sbr\nRefusé : fichier tronqué\n"
    );

    // The file hash is right, but a checksum of the game is not: the first difference is given.
    rehash(&mut damaged);
    let report = check_replay_bytes("somme.sbr", &damaged);
    assert_eq!(report.status, CheckStatus::Diverged, "{}", report.text);
    assert!(
        report
            .text
            .contains("Résultat : écart au point de contrôle 4 (pas 200)\n"),
        "{}",
        report.text
    );
}

// ---------------------------------------------------------------------------------------------
// The header alone, the ghost and the tools, at 8 players.

#[test]
fn peek_gives_the_header_of_a_last_stand() {
    let (replay, _, _) = drawn_replay(8, STEPS);
    let info = Replay::peek(&replay.to_bytes()).unwrap();
    assert_eq!((info.game, info.players), (LAST_STAND_GAME_ID, 8));
    assert!(info.options.is_empty());
    assert_eq!(info.sim_version, SIM_VERSION);
    assert_eq!(info.seed, SEED);
    assert_eq!(info.step_count, replay.step_count());
    // The header alone is given even when the count is one that the reading refuses.
    let one = Replay::peek(&forged_file(2, 1, &[])).unwrap();
    assert_eq!((one.game, one.players), (2, 1));
}

#[test]
fn the_ghost_of_a_last_stand_matches_the_direct_game_at_every_step() {
    let (replay, end, _) = drawn_replay(8, STEPS);
    let mut ghost = Ghost::from_bytes(&replay.to_bytes(), Limits::UNLIMITED).unwrap();
    let mut direct = LastStand::new(8, SEED);
    for (index, inputs) in replay.steps().enumerate() {
        direct.advance(inputs);
        ghost.advance_to(u32::try_from(index + 1).unwrap());
        let shown = ghost.game().and_then(Game::as_last_stand).unwrap();
        assert_eq!(shown, &direct, "step {}", index + 1);
        assert_eq!(shown.platform_view(), direct.platform_view());
        assert_eq!(shown.round_view(), direct.round_view());
        for slot in 0..8 {
            assert_eq!(shown.player_view(slot), direct.player_view(slot));
            assert_eq!(shown.contender_view(slot), direct.contender_view(slot));
        }
    }
    assert_eq!(ghost.status(), &GhostStatus::Finished);
    assert_eq!(ghost.game().map(MiniGame::ranking), Some(end.ranking()));
}

#[test]
fn replay_check_shows_a_last_stand_of_8_with_its_ranking() {
    let (replay, game, _) = drawn_replay(8, STEPS);
    let bytes = replay.to_bytes();
    let expected = |name: &str| {
        format!(
            "Fichier : {name}\n\
             Jeu : Last Stand\n\
             Arène : cadre du Last Stand\n\
             Joueurs : 8\n\
             Pas : 900\n\
             Points de contrôle : 15, tous les 60 pas\n\
             Résultat : identique\n\
             Classement : {}\n",
            places(&game.ranking())
        )
    };
    let report = check_replay_bytes("last-stand.sbr", &bytes);
    assert_eq!(report.status, CheckStatus::Identical, "{}", report.text);
    assert_eq!(report.text, expected("last-stand.sbr"));

    // The binary prints the same text.
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("replay-check-last-stand.sbr");
    std::fs::write(&path, &bytes).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_replay-check"))
        .arg(&path)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        expected(&path.display().to_string())
    );

    // A round in progress has no ranking yet.
    let report = check_replay_bytes("court.sbr", &drawn_replay(8, 30).0.to_bytes());
    assert_eq!(report.status, CheckStatus::Identical, "{}", report.text);
    assert!(
        report
            .text
            .ends_with("Résultat : identique\nClassement : aucun\n"),
        "{}",
        report.text
    );
}

#[test]
fn record_verify_shows_a_last_stand_of_8_with_its_ranking() {
    let (replay, game, _) = drawn_replay(8, STEPS);
    let bytes = replay.to_bytes();
    let run = verify_replay(&bytes, Limits::UNLIMITED).unwrap();
    assert_eq!(run.ranking, game.ranking());
    assert_eq!(run.final_state, game.checksum());
    let report = verify_record_bytes("last-stand.sbr", &bytes);
    assert_eq!(report.status, VerifyStatus::Verified, "{}", report.text);
    assert_eq!(
        report.text,
        format!(
            "Fichier : last-stand.sbr\n\
             Version de la simulation : {SIM_VERSION}\n\
             Jeu : Last Stand\n\
             Arène : cadre du Last Stand\n\
             Joueurs : 8\n\
             Pas : 900\n\
             Résultat : vérifié\n\
             Classement : {}\n\
             Somme finale : {:016x}\n",
            places(&game.ranking()),
            game.checksum()
        )
    );
}

// ADR 0015, conséquences : un bac à sable dans le cadre de Last Stand est valide et inutile (rien
// de solide). Il se relit et se rejoue sans panique, et ne se confond pas avec le jeu 2.
#[test]
fn a_sandbox_in_the_frame_of_last_stand_reads_back_as_a_sandbox() {
    let sandbox = Header {
        game: GameSetup::Sandbox {
            arena: sb_sim::ArenaId::LastStand,
        },
        ..header(8)
    };
    let mut game = Game::from_header(&sandbox).unwrap();
    let mut recorder = Recorder::new(sandbox).unwrap();
    for inputs in drawn_inputs(5, 8, 300) {
        game.advance(&inputs);
        recorder
            .record(game.step(), &inputs, game.checksum())
            .unwrap();
    }
    let back = Replay::from_bytes(&recorder.finish().to_bytes()).unwrap();
    assert_eq!(back.header(), &sandbox);
    assert_eq!(play_back(&back), Ok(Verdict::Identical));
    assert!(game.as_last_stand().is_none());
}

// ---------------------------------------------------------------------------------------------
// The contract through the envelope (spec 013, task 2).

// `Game` rend le `is_active` et le `bot_input` du Last Stand enveloppé, à chaque pas et pour
// chaque joueur, d'une manche en cours avec des éliminés jusqu'après sa fin. Le bot n'y rend pas
// que l'entrée vide, la valeur par défaut du contrat.
#[test]
fn the_envelope_gives_the_activity_and_the_bot_of_its_last_stand() {
    for players in COUNTS {
        let mut bare = LastStand::new(usize::from(players), SEED);
        let mut game = Game::from_header(&header(players)).unwrap();
        let mut out_in_play = 0;
        let mut bot_acts = 0;
        for inputs in drawn_inputs(100 + u64::from(players), players, STEPS) {
            bare.advance(&inputs);
            game.advance(&inputs);
            for slot in 0..usize::from(players) {
                let active = bare.is_active(slot);
                assert_eq!(
                    game.is_active(slot),
                    active,
                    "{players} players, slot {slot}, step {}",
                    bare.step()
                );
                out_in_play += u32::from(!active && bare.ranking().is_empty());
                let bot = bare.bot_input(slot);
                assert_eq!(
                    game.bot_input(slot),
                    bot,
                    "{players} players, slot {slot}, step {}",
                    bare.step()
                );
                bot_acts += u32::from(bot != StepInput::default());
            }
        }
        // Eliminated players were seen during the round (with 2, the first one ends it), then
        // everyone out after it.
        assert_eq!(out_in_play > 0, players > 2, "{players} players");
        assert!(bot_acts > 0, "{players} players: only the default input");
        assert!(!bare.ranking().is_empty(), "{players} players");
        assert!((0..usize::from(players)).all(|slot| !game.is_active(slot)));
    }
}
