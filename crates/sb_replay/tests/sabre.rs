//! Replays du Duel au sabre (spec 003, critère 10) : un replay du Sabre s'écrit, se relit et se
//! rejoue à l'identique ; un nombre de joueurs autre que 2 est refusé partout, sans panique ;
//! `replay-check` affiche le jeu. Les refus à la lecture sont dans `format.rs`.

use std::num::NonZeroU16;

use sb_replay::{
    BuildError, CheckStatus, Checkpoint, DEFAULT_CHECKPOINT_INTERVAL, Fnv1a64, Game, GameSetup,
    Header, Playback, PlaybackError, RecordError, Recorder, Replay, SABRE_GAME_ID, Verdict,
    check_replay_bytes, play_back,
};
use sb_sim::SabreArenaId;
use sb_sim::{Button, Horizontal, MiniGame, Pose, Sabre, StepInput, Vertical};

const SEED: u64 = 0x5eed_5ab4_e000_0001;
const STEPS: usize = 400;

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

/// Inputs of `steps` steps for the two fighters: directions kept for a while, buttons tapped
/// now and then (dashes and the presses of the sabre to come).
fn drawn_inputs(seed: u64, steps: usize) -> Vec<Vec<StepInput>> {
    let mut draw = Draw(seed);
    let mut last = [StepInput::default(); 2];
    (0..steps)
        .map(|_| {
            for input in &mut last {
                if draw.below(15) == 0 {
                    input.direction.horizontal =
                        [Horizontal::None, Horizontal::Left, Horizontal::Right]
                            [draw.below(3) as usize];
                }
                if draw.below(30) == 0 {
                    input.direction.vertical =
                        [Vertical::None, Vertical::Up, Vertical::Down][draw.below(3) as usize];
                }
                let jump = draw.below(10) == 0;
                input.jump = Button {
                    pressed: jump,
                    held: jump || (input.jump.held && draw.below(4) != 0),
                };
                input.action.pressed = draw.below(20) == 0;
                input.defense.pressed = draw.below(15) == 0;
            }
            last.to_vec()
        })
        .collect()
}

fn header(players: u8) -> Header {
    Header {
        game: GameSetup::Sabre {
            arena: SabreArenaId::Flat,
        },
        players,
        seed: SEED,
        checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
    }
}

/// Plays `inputs` on a sabre duel and records each step, as a game would; also returns the
/// game at the end and the checksum after each step.
fn record(inputs: &[Vec<StepInput>]) -> (Replay, Sabre, Vec<u64>) {
    let mut game = Sabre::new(2, SEED);
    let mut recorder = Recorder::new(header(2)).unwrap();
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

// Critère 10 : écrire, relire et rejouer un replay du Sabre à l'identique.
#[test]
fn a_sabre_replay_writes_reads_back_and_plays_back_identically() {
    let inputs = drawn_inputs(7, STEPS);
    let (replay, game, sums) = record(&inputs);
    assert_eq!(replay.step_count(), u32::try_from(STEPS).unwrap());
    assert_eq!(
        replay.header().game,
        GameSetup::Sabre {
            arena: SabreArenaId::Flat,
        }
    );
    assert_eq!(replay.header().game.game_id(), SABRE_GAME_ID);
    assert_eq!(SABRE_GAME_ID, 1);

    // The inputs really moved the fighters: some dashes happened.
    let mut probe = Sabre::new(2, SEED);
    let mut dashes = 0;
    for step_inputs in &inputs {
        probe.advance(step_inputs);
        for slot in 0..2 {
            let p = probe.player_view(slot);
            dashes += u32::from(p.pose == Pose::Dash && p.pose_since == probe.step());
        }
    }
    assert!(dashes >= 5, "only {dashes} dashes");

    // Written then read back: the same replay, the same bytes.
    let bytes = replay.to_bytes();
    let back = Replay::from_bytes(&bytes).unwrap();
    assert_eq!(back, replay);
    assert_eq!(back.to_bytes(), bytes);
    assert!(back.steps().map(<[StepInput]>::to_vec).eq(inputs.clone()));

    // Built from the same data by `Replay::new`: the same file.
    let mut checkpoints = Vec::new();
    let mut digest = Fnv1a64::new();
    for (index, sum) in sums.iter().enumerate() {
        digest.write_u64(*sum);
        let step = u32::try_from(index + 1).unwrap();
        if step % 60 == 0 || index + 1 == sums.len() {
            checkpoints.push(Checkpoint {
                step,
                state: *sum,
                digest: digest.finish(),
            });
            digest = Fnv1a64::new();
        }
    }
    let built = Replay::new(header(2), &inputs, checkpoints).unwrap();
    assert_eq!(built.to_bytes(), bytes);

    // Played back: identical, and the game at the end is the recorded one.
    assert_eq!(play_back(&back), Ok(Verdict::Identical));
    let mut playback = Playback::from_replay(back).unwrap();
    assert_eq!(playback.run_to_end(), Verdict::Identical);
    let end = playback.into_game();
    assert_eq!(end.as_sabre(), Some(&game));
    assert_eq!(end.as_sandbox(), None);
    assert_eq!(end, Game::Sabre(game));
}

// Un écart dans les entrées du Sabre est vu par la relecture : la vérification porte bien sur
// le Sabre.
#[test]
fn a_changed_sabre_input_diverges() {
    let inputs = drawn_inputs(8, STEPS);
    let (replay, _, _) = record(&inputs);
    let mut changed = inputs.clone();
    for step in &mut changed[100..110] {
        step[1] = StepInput {
            defense: Button {
                pressed: true,
                held: true,
            },
            ..StepInput::default()
        };
        step[1].direction.horizontal = Horizontal::Left;
    }
    let forged = Replay::new(*replay.header(), &changed, replay.checkpoints().to_vec()).unwrap();
    assert!(matches!(play_back(&forged), Ok(Verdict::Diverged(_))));
}

// Le jeu se crée d'après l'en-tête ; un nombre de joueurs autre que 2 est refusé par une erreur,
// jamais une panique, à la création du jeu, à l'enregistrement et à la construction.
#[test]
fn other_player_counts_are_refused_without_panic() {
    let game = Game::from_header(&header(2)).unwrap();
    assert_eq!(game, Game::Sabre(Sabre::new(2, SEED)));
    assert_eq!(game.as_sabre(), Some(&Sabre::new(2, SEED)));
    assert_eq!(game.step(), 0);
    assert!(game.ranking().is_empty());

    for players in [1_u8, 3, 8] {
        assert_eq!(
            Game::from_header(&header(players)),
            Err(PlaybackError::GamePlayerCount {
                game: SABRE_GAME_ID,
                expected: 2,
                got: players,
            })
        );
        assert_eq!(
            Recorder::new(header(players)),
            Err(RecordError::GamePlayerCount {
                game: 1,
                expected: 2,
                got: players,
            })
        );
        let steps = vec![vec![StepInput::default(); usize::from(players)]; 3];
        let checkpoints = vec![Checkpoint {
            step: 3,
            state: 0,
            digest: 0,
        }];
        assert_eq!(
            Replay::new(header(players), &steps, checkpoints),
            Err(BuildError::GamePlayerCount {
                game: 1,
                expected: 2,
                got: players,
            })
        );
    }
    // Outside 1 to 8, the older error comes first.
    for players in [0_u8, 9] {
        assert_eq!(
            Game::from_header(&header(players)),
            Err(PlaybackError::PlayerCount(players))
        );
        assert_eq!(
            Recorder::new(header(players)),
            Err(RecordError::PlayerCount(players))
        );
    }
    // Every message names the game and both counts.
    for message in [
        PlaybackError::GamePlayerCount {
            game: 1,
            expected: 2,
            got: 3,
        }
        .to_string(),
        RecordError::GamePlayerCount {
            game: 1,
            expected: 2,
            got: 3,
        }
        .to_string(),
        BuildError::GamePlayerCount {
            game: 1,
            expected: 2,
            got: 3,
        }
        .to_string(),
        sb_replay::ReplayError::GamePlayerCount {
            game: 1,
            expected: 2,
            got: 3,
        }
        .to_string(),
    ] {
        assert!(
            message.contains('1') && message.contains('2') && message.contains('3'),
            "{message}"
        );
    }
}

// `replay-check` affiche le jeu, et son refus d'un nombre de joueurs faux.
#[test]
fn replay_check_shows_the_sabre() {
    let (replay, _, _) = record(&drawn_inputs(9, STEPS));
    let report = check_replay_bytes("sabre.sbr", &replay.to_bytes());
    assert_eq!(report.status, CheckStatus::Identical, "{}", report.text);
    for line in [
        "Jeu : duel au sabre\n",
        "Arène : arène du sabre\n",
        "Joueurs : 2\n",
        "Pas : 400\n",
        "Résultat : identique\n",
    ] {
        assert!(report.text.contains(line), "{line:?} in {}", report.text);
    }

    // A file of the sabre with 3 players, file hash computed again: refused, with the game.
    // Written as a sandbox of 3 players, then turned into game 1 by hand.
    let three = vec![vec![StepInput::default(); 3]; 2];
    let mut sandbox_three = Replay::new(
        Header {
            game: GameSetup::Sandbox {
                arena: sb_sim::ArenaId::Sabre,
            },
            players: 3,
            seed: SEED,
            checkpoint_interval: NonZeroU16::new(60).unwrap(),
        },
        &three,
        vec![Checkpoint {
            step: 2,
            state: 0,
            digest: 0,
        }],
    )
    .unwrap()
    .to_bytes();
    // Game 0 with one option byte (the arena) becomes game 1 without options: remove the
    // option, set the game and the options length, compute the file hash again.
    sandbox_three.remove(22);
    sandbox_three[10] = 1;
    sandbox_three[20] = 0;
    let body_len = sandbox_three.len() - 8;
    sandbox_three.truncate(body_len);
    let hash = Fnv1a64::hash(&sandbox_three);
    sandbox_three.extend_from_slice(&hash.to_le_bytes());
    let report = check_replay_bytes("sabre-3.sbr", &sandbox_three);
    assert_eq!(report.status, CheckStatus::Refused, "{}", report.text);
    assert!(
        report
            .text
            .contains("Refusé : 3 joueurs pour le jeu 1, qui en demande 2"),
        "{}",
        report.text
    );
}
