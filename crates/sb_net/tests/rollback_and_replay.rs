//! Entrées de référence dans le test de synchronisation, puis rollback et replay ensemble
//! (spec 002, tâche 7, critères 9 et 20).
//!
//! Les « entrées de référence décalées » viennent du replay de référence de la spec 001, lu à sa
//! place dans `sb_sim` (`crates/sb_sim/tests/reference_replay/{arena,track}.txt`, sans copie) :
//! le joueur d'emplacement `k` reçoit l'entrée vide pendant `k` pas, puis les entrées de
//! référence, puis l'entrée vide. Avec `longueur + 7` pas, le dernier joueur finit sa
//! référence au dernier pas. Elles utilisent tout le kit, fenêtres en images comprises : un test
//! vérifie que chaque joueur vit la partie de référence de la spec 001, seulement plus tard.
//!
//! Réglages des deux critères : 8 joueurs, `check_distance` de 7, délai d'entrée de 2 images.
//! `run_sync_test` ne joue qu'un pas par entrée donnée ; avec le délai, les 2 dernières entrées
//! données ne seraient jamais reçues. On ajoute donc 2 pas d'entrée vide à la fin, et le test
//! vérifie que le jeu reçoit bien toutes les entrées de référence décalées.
//!
//! - Critère 9 : la session passe sans erreur, revient vraiment en arrière à chaque image, et
//!   ses sommes au premier passage sont celles d'une partie jouée d'une traite avec les entrées
//!   reçues. Chaque joueur passe par les poses du kit.
//! - Critère 20 : les entrées reçues par `AdvanceFrame` au premier passage de chaque image
//!   (toutes confirmées dans un test de synchronisation), avec la somme de l'état après ce pas,
//!   sont données à `sb_replay::Recorder`, après la session (aucun enregistreur n'est branché
//!   dans la boucle de requêtes : en P2P, au jalon 3, il faudra enregistrer les images
//!   confirmées, pas le premier passage, qui y sera prédit). Le replay obtenu, écrit en octets puis relu, se
//!   rejoue à l'identique ; la somme de son dernier pas est celle du jeu de la session ; et dans
//!   l'autre sens, la relecture redonne pas par pas les sommes du premier passage.
//!   Contre-épreuves : le même replay avec les entrées données (sans le délai) ou avec un saut
//!   retiré diverge, au premier point de contrôle à ce pas ou après.

mod common;

use std::collections::BTreeSet;
use std::path::PathBuf;

use common::sync::{SyncRun, SyncSettings, assert_not_idle, delayed, run_sync_test, straight_sums};
use sb_replay::{
    DEFAULT_CHECKPOINT_INTERVAL, Game, Header, Playback, Recorder, Replay, TextReplay, Verdict,
    play_back, shifted_reference_inputs,
};
use sb_sim::{ArenaId, Button, MAX_PLAYERS, MiniGame, PlayerView, Sandbox, StepInput};

/// Settings of criteria 9 and 20.
const SETTINGS: SyncSettings = SyncSettings {
    players: MAX_PLAYERS,
    check_distance: 7,
    input_delay: 2,
};

/// The reference replay of spec 001 for each arena.
const REFERENCES: [(ArenaId, &str); 2] = [
    (ArenaId::TestArena, "arena.txt"),
    (ArenaId::TestTrack, "track.txt"),
];

/// The reference replay of one arena and the inputs of its sessions.
struct Reference {
    arena: ArenaId,
    text: TextReplay,
    /// Shifted reference inputs, 8 players: `shifted[step - 1][slot]`.
    shifted: Vec<Vec<StepInput>>,
    /// Inputs given to the session: `shifted`, then `input_delay` empty steps.
    given: Vec<Vec<StepInput>>,
}

impl Reference {
    fn read(arena: ArenaId, file: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../sb_sim/tests/reference_replay")
            .join(file);
        let source =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let text = TextReplay::parse(&source).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert_eq!(text.arena(), arena, "{file}");
        assert_eq!(text.players(), 1, "{file}: the reference has one player");
        let single: Vec<StepInput> = text.player_inputs(0).unwrap().collect();
        let shifted =
            shifted_reference_inputs(&single, MAX_PLAYERS, single.len() + MAX_PLAYERS - 1);
        let empty = vec![StepInput::default(); MAX_PLAYERS];
        let given = shifted
            .iter()
            .cloned()
            .chain(std::iter::repeat_n(empty, SETTINGS.input_delay))
            .collect();
        Reference {
            arena,
            text,
            shifted,
            given,
        }
    }

    fn all() -> Vec<Reference> {
        REFERENCES
            .iter()
            .map(|&(arena, file)| Reference::read(arena, file))
            .collect()
    }

    /// The game of the reference replay (its seed, its arena) with 8 players, at step 0.
    fn new_game(&self) -> Sandbox {
        Sandbox::new(MAX_PLAYERS, self.text.seed(), self.arena)
    }

    /// The session of criteria 9 and 20 on `given`, checked not to run idle and to give the
    /// game every shifted reference input. Returns the game after the session and the run.
    fn run_session(&self) -> (Sandbox, SyncRun) {
        let context = format!("{:?}", self.arena);
        let mut game = self.new_game();
        let run = run_sync_test(&mut game, SETTINGS, &self.given)
            .unwrap_or_else(|failure| panic!("{context}: {failure:?}"));
        let steps = self.given.len();
        assert_eq!(game.step() as usize, steps, "{context}");
        assert_eq!(run.inputs.len(), steps, "{context}");
        assert_eq!(run.sums.len(), steps, "{context}");
        assert_not_idle(&run, SETTINGS, steps, &context);

        // The delay: the first 2 steps get the empty input, then the game receives every
        // shifted reference input, the last one at the last step.
        let delay = SETTINGS.input_delay;
        let empty = vec![StepInput::default(); MAX_PLAYERS];
        assert!(
            run.inputs[..delay].iter().all(|inputs| *inputs == empty),
            "{context}: first steps"
        );
        assert!(
            run.inputs[delay..] == self.shifted[..],
            "{context}: every shifted reference input is received"
        );
        assert!(run.inputs == delayed(&self.given, delay), "{context}");
        (game, run)
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 9.

#[test]
fn sync_test_passes_with_the_shifted_reference_inputs() {
    for reference in Reference::all() {
        let context = format!("{:?}", reference.arena);
        let (game, run) = reference.run_session();
        // Same checksums, step by step, as a game played straight through with the inputs
        // received.
        let mut straight = reference.new_game();
        let straight = straight_sums(&mut straight, &run.inputs);
        let first_wrong = run.sums.iter().zip(&straight).position(|(a, b)| a != b);
        assert_eq!(first_wrong, None, "{context}: first step with another sum");
        let mut whole = reference.new_game();
        for inputs in &run.inputs {
            whole.advance(inputs);
        }
        assert_eq!(game, whole, "{context}");
    }
}

// Les entrées de référence décalées font-elles passer chaque joueur par le kit ? Même idée que
// `the_drawn_inputs_reach_the_poses_of_the_kit` dans `sync_test.rs`, mais pour chaque joueur,
// puisque tous jouent toute la référence : les onze poses dans l'arène ; sur la piste, sans mur
// ni plafond et sans glissade dans sa référence, les sept premières.
#[test]
fn every_player_reaches_the_poses_of_the_kit() {
    for reference in Reference::all() {
        let expected: BTreeSet<u8> = match reference.arena {
            ArenaId::TestArena => (0..=10).collect(),
            ArenaId::TestTrack => (0..=6).collect(),
            ArenaId::Sabre | ArenaId::LastStand => {
                unreachable!("no reference replay in the arena of a game")
            }
        };
        let mut game = reference.new_game();
        let mut poses = vec![BTreeSet::new(); MAX_PLAYERS];
        for inputs in &delayed(&reference.given, SETTINGS.input_delay) {
            game.advance(inputs);
            for (slot, seen) in poses.iter_mut().enumerate() {
                seen.insert(game.view(slot).pose as u8);
            }
        }
        for (slot, seen) in poses.iter().enumerate() {
            assert_eq!(*seen, expected, "{:?}, slot {slot}", reference.arena);
        }
    }
}

// Les fenêtres en images (coyote time, buffer de saut, bunnyhop) passent-elles par le rollback
// pour chaque joueur ? La couverture de la spec 001 est prouvée pour un joueur seul qui joue la
// référence dès le pas 1. Ici, le joueur d'emplacement `k` la joue `k + 2` pas plus tard
// (décalage, puis délai). Ce test vérifie qu'il vit exactement la même partie : à chaque pas,
// sa vue est celle du joueur seul `k + 2` pas plus tôt, aux numéros de pas près. La couverture
// de la spec 001, fenêtres comprises, vaut donc pour chacun des 8 joueurs de la session.
#[test]
fn every_player_lives_the_reference_game_of_spec_001() {
    for reference in Reference::all() {
        let single: Vec<StepInput> = reference.text.player_inputs(0).unwrap().collect();
        let mut solo = Sandbox::new(1, reference.text.seed(), reference.arena);
        let mut solo_views = vec![solo.view(0)];
        for &input in &single {
            solo.advance(&[input]);
            solo_views.push(solo.view(0));
        }

        let mut game = reference.new_game();
        let mut compared = 0;
        for (index, inputs) in delayed(&reference.given, SETTINGS.input_delay)
            .iter()
            .enumerate()
        {
            game.advance(inputs);
            let step = index + 1;
            for slot in 0..MAX_PLAYERS {
                let late = slot + SETTINGS.input_delay;
                let Some(view) = step.checked_sub(late).and_then(|at| solo_views.get(at)) else {
                    continue;
                };
                // Steps recorded in the view are `late` steps later; 0 means "never".
                let later = |at: u32| match at {
                    0 => 0,
                    at => at + u32::try_from(late).unwrap(),
                };
                let expected = PlayerView {
                    pose_since: later(view.pose_since),
                    landed_at: later(view.landed_at),
                    dash_refused_at: later(view.dash_refused_at),
                    dash_early_at: later(view.dash_early_at),
                    ..*view
                };
                assert_eq!(
                    game.view(slot),
                    expected,
                    "{:?}, slot {slot}, step {step}",
                    reference.arena
                );
                compared += 1;
            }
        }
        // Every player was compared over the whole reference, step 0 included.
        assert_eq!(
            compared,
            MAX_PLAYERS * (single.len() + 1),
            "{:?}",
            reference.arena
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 20.

/// The header of the replay of a session: the reference game, 8 players, default interval.
fn header(reference: &Reference) -> Header {
    Header {
        players: u8::try_from(MAX_PLAYERS).unwrap(),
        ..reference.text.header(DEFAULT_CHECKPOINT_INTERVAL)
    }
}

/// Records the first pass of `run`: inputs received by `AdvanceFrame` and checksum after the
/// step, step after step.
fn record(reference: &Reference, run: &SyncRun) -> Replay {
    let mut recorder = Recorder::new(header(reference)).unwrap();
    for (index, (inputs, &sum)) in run.inputs.iter().zip(&run.sums).enumerate() {
        let step = u32::try_from(index + 1).unwrap();
        recorder.record(step, inputs, sum).unwrap();
    }
    recorder.finish()
}

#[test]
fn a_replay_recorded_under_rollback_plays_back_identically() {
    for reference in Reference::all() {
        let context = format!("{:?}", reference.arena);
        let (game, run) = reference.run_session();
        let recorded = record(&reference, &run);
        let steps = u32::try_from(run.inputs.len()).unwrap();
        assert_eq!(recorded.step_count(), steps, "{context}");
        assert!(
            recorded.steps().eq(run.inputs.iter().map(Vec::as_slice)),
            "{context}: the replay holds the inputs received"
        );

        // Written then read: the file of ADR 0008.
        let replay =
            Replay::from_bytes(&recorded.to_bytes()).unwrap_or_else(|e| panic!("{context}: {e:?}"));
        assert_eq!(replay, recorded, "{context}");
        assert_eq!(play_back(&replay), Ok(Verdict::Identical), "{context}");

        // The checksum of its last step is the one of the game of the session.
        let last = *replay.checkpoints().last().unwrap();
        assert_eq!(last.step, steps, "{context}");
        assert_eq!(last.state, game.checksum(), "{context}: last checksum");

        // The other way: the playback gives back the checksums of the first pass, step by
        // step, and ends on the game of the session.
        let mut playback = Playback::from_replay(replay).unwrap();
        let mut sums = Vec::new();
        while !playback.is_over() {
            playback.advance();
            sums.push(playback.game().checksum());
        }
        assert_eq!(playback.verdict(), Some(Verdict::Identical), "{context}");
        let first_wrong = sums.iter().zip(&run.sums).position(|(a, b)| a != b);
        assert_eq!(first_wrong, None, "{context}: first step with another sum");
        assert_eq!(sums.len(), run.sums.len(), "{context}");
        assert_eq!(playback.into_game(), Game::Sandbox(game), "{context}");
    }
}

/// `replay` with the inputs `inputs` in place of its own, same header and checkpoints.
fn with_inputs(replay: &Replay, inputs: &[Vec<StepInput>]) -> Replay {
    Replay::new(*replay.header(), inputs, replay.checkpoints().to_vec()).unwrap()
}

/// Step of the first checkpoint of `replay` at `step` or after.
fn checkpoint_at_or_after(replay: &Replay, step: u32) -> u32 {
    replay
        .checkpoints()
        .iter()
        .map(|checkpoint| checkpoint.step)
        .find(|&at| at >= step)
        .unwrap()
}

/// `replay` played back with `inputs` diverges at the first checkpoint at the first step where
/// `inputs` differ from the inputs of `replay`, or after.
fn assert_diverges(replay: &Replay, inputs: &[Vec<StepInput>], context: &str) {
    let first_change = replay
        .steps()
        .zip(inputs)
        .position(|(recorded, changed)| recorded != changed.as_slice())
        .expect("the inputs differ");
    let step = u32::try_from(first_change + 1).unwrap();
    match play_back(&with_inputs(replay, inputs)) {
        Ok(Verdict::Diverged(divergence)) => assert_eq!(
            divergence.step(),
            checkpoint_at_or_after(replay, step),
            "{context}: first change at step {step}"
        ),
        other => panic!("{context}: {other:?}, the change at step {step} went unseen"),
    }
}

// Contre-épreuve : l'enregistrement mord. Les entrées données à la session, sans le délai, ne
// sont pas celles que le jeu a reçues : un replay qui les porterait diverge. Et un seul saut
// retiré, au premier saut du joueur 0, fait aussi diverger la relecture.
#[test]
fn a_replay_with_other_inputs_diverges() {
    for reference in Reference::all() {
        let context = format!("{:?}", reference.arena);
        let (_, run) = reference.run_session();
        let replay = record(&reference, &run);

        assert_ne!(reference.given, run.inputs, "{context}");
        assert_diverges(
            &replay,
            &reference.given,
            &format!("{context}, inputs given"),
        );

        let mut changed = run.inputs.clone();
        let jump = changed
            .iter()
            .position(|inputs| inputs[0].jump.pressed)
            .expect("player 0 jumps");
        changed[jump][0].jump = Button::default();
        assert_diverges(&replay, &changed, &format!("{context}, jump removed"));
    }
}
