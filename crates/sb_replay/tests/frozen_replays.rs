//! Replays figés de `sb_replay`, dans `tests/data/`.
//!
//! **Bac à sable** (spec 002, tâche 6, critère 17) : un par arène (`arena.sbr`, `track.sbr`),
//! à 8 joueurs, avec les entrées de référence décalées (le joueur `k` joue le replay de
//! référence de la spec 001 avec `k` pas de retard), la graine du replay de référence et
//! l'intervalle par défaut (60 pas). Leur longueur est celle de la référence plus 7 pas, pour
//! que le dernier joueur finisse la sienne. Le test vérifie que les 8 joueurs passent par les
//! onze poses dans l'arène.
//!
//! **Duel au sabre** (spec 003, tâche 5, critère 28) : `sabre.sbr`, un match entier à 2 joueurs,
//! intervalle par défaut. Ses entrées viennent du script écrit plus bas (`SABRE_SCRIPT`), une
//! suite de scènes qui lisent la partie (s'approcher, puis appuyer à des pas fixés) ; aucune
//! n'est tirée au hasard. Le test vérifie dans les vues, pas après pas, qu'il contient
//! exactement ce que le script met en scène : des touches, une parade réussie suivie d'un contre,
//! une parade ratée, un choc, des manches gagnées aux touches et une au chrono, puis la fin du
//! match. Depuis la spec 005 (tâche 4), plus de bloc ni de feinte : une seule garde. Depuis la
//! tâche 5, plus de replacement après une touche : le joueur touché est invincible 30 pas, et le
//! script le traverse (une attaque sans effet sur l'invincible, puis l'attente de la fin de
//! l'invincibilité avant chaque nouvelle touche). Depuis la tâche 8, il traverse aussi une parade
//! de dos, qui ne pare pas (spec 005, critère 6), et le test vérifie que le combat reprend sur
//! place après chaque touche qui ne finit pas la manche (critère 14).
//!
//! **Last Stand** (spec 006, critère 21, tâche 21) : `last_stand.sbr`, une manche entière à 8
//! joueurs jusqu'à la mort subite et à la fin, puis 60 pas, intervalle par défaut. C'est la manche
//! à 8 joueurs de `FROZEN_LAST_STAND_RUN` (`sb_sim`) : ses entrées viennent du même pilote
//! (`crates/sb_sim/tests/last_stand/round.rs`), qui les tire en lisant la partie. Le test vérifie
//! dans les vues, pas après pas, qu'elle traverse toutes les règles.
//!
//! **Parkour** (spec 007, critère 28, tâche 12 ; ADR 0023, point 9) : `parkour-test.sbr`, un essai
//! entier sur le parcours de test, jusqu'à l'arrivée, puis 60 pas, intervalle par défaut. C'est le
//! deuxième essai de `FROZEN_PARKOUR_RUN` (`sb_sim`), du même pilote
//! (`crates/sb_sim/tests/parkour/pilot.rs`) : il se promène, passe par les onze poses, puis arrive.
//! Son temps vérifié et ses temps de passage sont figés ici (`FROZEN_PARKOUR_TIMES`).
//!
//! **Hop** (spec 017, critère 11, tâche 4) : `hop.sbr`, une manche entière à 4 joueurs, et
//! `hop-solo.sbr`, un solo sur la graine des records, jusqu'à la fin puis 60 pas, intervalle par
//! défaut. Les entrées viennent d'un pilote par joueur (`common/hop.rs`), qui lâche tout à un pas
//! écrit ici. Le test vérifie dans les vues que chaque replay dépasse le plafond et voit passer les
//! deux lasers, des feintes, des demi-tours et des croisements serrés ; la manche va jusqu'à la
//! mort subite et finit après sa clôture. Le temps vérifié du solo est figé ici (`FROZEN_HOP_TIME`).
//!
//! Pour chaque fichier, le test le lit, le rejoue à l'identique (la CI le lance sous Windows et
//! Linux, en debug et en release ; `replay_check.rs` le passe aussi à `replay-check`), puis
//! vérifie qu'il est octet pour octet ce que redonnerait un enregistrement des mêmes entrées avec
//! la simulation actuelle : un fichier périmé ne passe pas en silence.
//!
//! **Régénérer** après un changement voulu d'une règle ou d'une valeur, dans cet ordre
//! (procédure de `SIM_VERSION`, ADR 0002) : monter `sb_sim::SIM_VERSION`, réenregistrer le
//! replay de référence de `sb_sim` (`SB_SIM_RECORD_REPLAY=1 cargo test -p sb_sim --test
//! reference_replay`), recopier les valeurs figées des parties longues (`FROZEN_LONG_RUN`,
//! `FROZEN_SABRE_RUN`, `FROZEN_LAST_STAND_RUN`, `FROZEN_PARKOUR_RUN` et `FROZEN_HOP_RUN`, que leurs
//! messages d'échec affichent), et les sommes des routes de Flow si elles ont changé
//! (`FROZEN_ROUTE_SUMS`, `crates/sb_sim/tests/parkour_routes.rs`, affichées aussi), puis :
//!
//! ```text
//! SB_REPLAY_RECORD=1 cargo test -p sb_replay --test frozen_replays
//! ```
//!
//! et enfin recopier les temps vérifiés (`FROZEN_PARKOUR_TIMES` et `FROZEN_HOP_TIME`), que les
//! messages d'échec affichent.
//!
//! Ce n'est pas un test désactivé : avec la variable, les mêmes tests réécrivent les fichiers
//! `tests/data/*.sbr` (ceux du bac à sable à partir du replay de référence de `sb_sim`, celui du
//! Sabre à partir du script, ceux de Last Stand, du Parkour et de Hop à partir de leur pilote),
//! puis font toutes les vérifications habituelles. Seule la valeur
//! `1` enregistre, et jamais quand la variable `CI` est définie. Pour ne réécrire qu'une partie,
//! filtrer par nom de test (`… --test frozen_replays sabre`). Les fichiers sont binaires
//! (`*.sbr binary` dans `.gitattributes`) : relire leur taille et la sortie de `replay-check`
//! plutôt qu'un diff. Si une règle du Sabre change, le script peut ne plus mettre en scène ce
//! qu'il annonce : le test le dit, et c'est le script qu'il faut ajuster, jamais le fichier.
//!
//! **Ancien Sabre** (spec 005, critère 19) : `sabre-sim2.sbr` est le replay figé du Sabre de la
//! version 2 de la simulation, gardé tel quel pour montrer qu'un ancien replay est refusé avec un
//! message lisible. Aucun test ne le réécrit.
//!
//! Si les règles changent sans régénérer ces fichiers, ce test échoue : la relecture diverge, ou
//! le fichier n'est plus celui d'un nouvel enregistrement. Le message rappelle la procédure.
//! Limite, la même que pour le replay de référence de `sb_sim` (ADR 0002) : régénérer sans
//! monter `SIM_VERSION` repasse le test. C'est la relecture de la PR qui doit le voir.

mod common;

#[path = "../../sb_sim/tests/last_stand/round.rs"]
mod round;

#[path = "../../sb_sim/tests/parkour/pilot.rs"]
mod pilot;

use common::{
    FROZEN_PLAYERS, SESSIONS, frozen_inputs, frozen_path, frozen_recording,
    hop::{self, Watcher},
    record_with_simulation, reference,
};
use round::{Event, Events, count, events, named, round_inputs};
use sb_replay::{
    Advance, CheckStatus, DEFAULT_CHECKPOINT_INTERVAL, GameSetup, Header, Limits, Playback,
    Recorder, Replay, ReplayError, Verdict, check_replay_bytes, verify_record, verify_survival,
};
use sb_sim::{
    ArenaId, Button, CourseId, FighterAction, FighterView, HOP_SOLO_SEED, Horizontal, MAX_GATES,
    MatchPhase, MiniGame, PARKOUR_SOLO_SEED, Pose, RunStatus, SIM_VERSION, Sabre, StepInput,
    UNITS_PER_PIXEL,
};
use sb_sim::{LastStandArenaId, SabreArenaId};

/// Environment variable that records the frozen replays again before checking them.
const RECORD_VAR: &str = "SB_REPLAY_RECORD";

const PROCEDURE: &str = "If the simulation changed on purpose: bump sb_sim::SIM_VERSION \
     (ADR 0002), record the reference replay of sb_sim again (SB_SIM_RECORD_REPLAY=1 cargo test \
     -p sb_sim --test reference_replay), copy the frozen values of the long runs \
     (FROZEN_LONG_RUN, FROZEN_SABRE_RUN, FROZEN_LAST_STAND_RUN, FROZEN_PARKOUR_RUN, \
     FROZEN_HOP_RUN), and FROZEN_ROUTE_SUMS if it changed, then the \
     frozen replays of sb_replay \
     (SB_REPLAY_RECORD=1 cargo test -p sb_replay --test frozen_replays), then their verified \
     times (FROZEN_PARKOUR_TIMES, FROZEN_HOP_TIME). If not, the \
     simulation changed by mistake: it is no longer deterministic or a rule moved.";

/// True when the frozen replays must be recorded again: only for the exact value 1, and never
/// in CI, where the frozen files would be rewritten, then compared with themselves.
fn record_requested() -> bool {
    let record = std::env::var(RECORD_VAR).is_ok_and(|value| value == "1");
    assert!(
        !(record && std::env::var_os("CI").is_some()),
        "{RECORD_VAR}=1 rewrites the frozen replays: it is refused when CI is set"
    );
    record
}

/// Reads the frozen file `file`, after writing `fresh` there if a recording is requested.
fn read_frozen(file: &str, fresh: &[u8]) -> (Vec<u8>, Replay) {
    let path = frozen_path(file);
    if record_requested() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, fresh).unwrap();
        println!("recorded {} ({} bytes)", path.display(), fresh.len());
    }
    let bytes =
        std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}. {PROCEDURE}", path.display()));
    let replay = match Replay::from_bytes(&bytes) {
        Ok(replay) => replay,
        Err(error @ ReplayError::SimVersion { .. }) => {
            panic!("{file}: {error}. {PROCEDURE}")
        }
        Err(error) => panic!("{file}: refused ({error}); was it changed by hand?"),
    };
    (bytes, replay)
}

const POSES: [Pose; 11] = [
    Pose::Idle,
    Pose::Run,
    Pose::Jump,
    Pose::DoubleJump,
    Pose::Fall,
    Pose::Land,
    Pose::Dash,
    Pose::Slide,
    Pose::WallSlide,
    Pose::WallJump,
    Pose::Ceiling,
];

fn pose_index(pose: Pose) -> usize {
    POSES.iter().position(|&p| p == pose).unwrap()
}

/// Plays `replay` back step by step; returns, for each slot, the poses seen at the end of a
/// step. Panics with the procedure on a divergence.
fn play_back_and_cover(file: &str, replay: &Replay) -> Vec<[bool; 11]> {
    let players = usize::from(replay.header().players);
    let mut seen = vec![[false; 11]; players];
    let mut playback = Playback::from_replay(replay.clone()).unwrap();
    loop {
        match playback.advance() {
            Advance::Played { .. } | Advance::Checked { .. } => {}
            Advance::Diverged(divergence) => panic!(
                "{file}: the frozen replay diverges with the current simulation: {divergence}.\n\
                 {PROCEDURE}"
            ),
            Advance::Over => break,
        }
        let sandbox = playback.game().as_sandbox().unwrap();
        for (slot, poses) in seen.iter_mut().enumerate() {
            poses[pose_index(sandbox.view(slot).pose)] = true;
        }
    }
    assert_eq!(playback.verdict(), Some(Verdict::Identical), "{file}");
    seen
}

#[test]
fn the_frozen_replays_play_back_identical_and_match_a_new_recording() {
    for (arena, text_file, file) in SESSIONS {
        let reference = reference(text_file);
        assert_eq!(
            reference.sim_version(),
            SIM_VERSION,
            "{text_file}: the reference replay of sb_sim is not recorded with this SIM_VERSION. \
             {PROCEDURE}"
        );
        let fresh = frozen_recording(&reference).to_bytes();
        let (bytes, replay) = read_frozen(file, &fresh);
        let header = replay.header();
        assert_eq!(header.game, GameSetup::Sandbox { arena }, "{file}");
        assert_eq!(header.players, FROZEN_PLAYERS, "{file}");
        assert_eq!(header.seed, reference.seed(), "{file}");
        assert_eq!(
            header.checkpoint_interval, DEFAULT_CHECKPOINT_INTERVAL,
            "{file}"
        );
        assert_eq!(
            replay.step_count(),
            reference.step_count() + u32::from(FROZEN_PLAYERS) - 1,
            "{file}"
        );
        let expected_inputs = frozen_inputs(&reference);
        assert!(
            replay.steps().eq(expected_inputs.iter().map(Vec::as_slice)),
            "{file}: not the shifted reference inputs of {text_file}. {PROCEDURE}"
        );

        let seen = play_back_and_cover(file, &replay);
        // Each player plays the whole reference: none is left out by the shift.
        assert!(
            seen.iter().all(|poses| *poses == seen[0]),
            "{file}: the players do not all take the same poses: {seen:?}"
        );
        for (slot, poses) in seen.iter().enumerate() {
            let missing: Vec<Pose> = POSES
                .iter()
                .zip(poses)
                .filter(|&(_, &seen)| !seen)
                .map(|(&pose, _)| pose)
                .collect();
            println!(
                "{file}: slot {slot}, poses missing: {missing:?}; {} bytes, {} checkpoints",
                bytes.len(),
                replay.checkpoints().len()
            );
            if arena == ArenaId::TestArena {
                assert!(
                    missing.is_empty(),
                    "{file}: slot {slot} never takes the poses {missing:?}"
                );
            }
        }

        assert!(
            bytes == fresh,
            "{file}: the frozen replay plays back identical, but is not the one a new recording \
             of the shifted reference inputs gives ({} bytes, new recording {} bytes): the \
             reference replay or the recording changed. {PROCEDURE}",
            bytes.len(),
            fresh.len()
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Duel au sabre (spec 003, critère 28) : un match entier, joué par un script. Chaque scène part
// de deux combattants immobiles et neutres, à portée l'un de l'autre (`Scene::Close`), puis
// appuie à des pas fixés, comptés depuis le début de la scène. Les pas des actions sont ceux de
// la convention de la spec 003 : préparation de 9 pas, coup actif de 3, récupération de 15 ;
// fenêtre de parade de 14, parade ratée de 18 ; étourdi 30 (spec 005, critère 8). La parade se
// fait sur son propre bouton (spec 005, critère 11). Une seule garde, ni bloc ni feinte (spec
// 005, critères 4 et 4 bis). Après une touche qui ne finit pas la manche, les combattants restent
// où ils sont et le touché est invincible 30 pas (spec 005, critères 14 à 16) : `Vulnerable`
// attend la fin de l'invincibilité avant la touche suivante.

/// The frozen replay of the sabre duel.
const SABRE_FILE: &str = "sabre.sbr";

/// Seed of the frozen sabre match.
const SABRE_SEED: u64 = 0x5eed_5ab4_e000_0028;

/// Gap between the two fighters (their `pos.x`, middles of the feet) under which they stop
/// walking towards each other. Once stopped, a hit reaches the other one: its zone goes 110 px
/// ahead of the middle of the body, and the other body is 28 px wide.
const CLOSE_GAP_PX: i32 = 100;

/// Steps played in the `Over` phase, where `advance` only counts the steps (criterion 25).
const AFTER_OVER: u32 = 60;

/// The script ends well before: beyond, a scene is stuck (a rule changed under it).
const SABRE_MAX_STEPS: u32 = 6000;

#[derive(Clone, Copy, Debug)]
enum Key {
    /// Action pressed (an attack), at one step.
    Action,
    /// The parry button pressed (spec 005), at one step.
    Parry,
    /// Right held, at one step: the fighter turns to the right (and moves a little).
    Right,
}

/// A key of `slot`, `at` steps after the start of its scene.
#[derive(Clone, Copy, Debug)]
struct Press {
    slot: usize,
    at: u32,
    key: Key,
}

#[derive(Clone, Copy, Debug)]
enum Scene {
    /// No input until the fight, then both walk towards each other until the gap is at most
    /// `CLOSE_GAP_PX`, and stand until both are still, neutral and out of a rest.
    Close,
    /// `steps` steps with only these presses.
    Timed {
        steps: u32,
        presses: &'static [Press],
    },
    /// No input until this round starts: the clock of the round runs out.
    UntilRound(u8),
    /// No input until nobody is invincible (spec 005 criterion 16).
    Vulnerable,
    /// No input until the match is over, then `AFTER_OVER` steps.
    Over,
}

const fn press(slot: usize, at: u32, key: Key) -> Press {
    Press { slot, at, key }
}

/// Both attack at the same step: their hits are active together from 9, a clash
/// (criterion 23).
const CLASH: Scene = Scene::Timed {
    steps: 30,
    presses: &[press(0, 0, Key::Action), press(1, 0, Key::Action)],
};

/// Slot 1 parries with nothing to parry: window from 0 to 13, missed parry from 14 to
/// 31 (criterion 22). Slot 0 attacks at 12: its hit, from 21, touches slot 1 in its missed parry.
const MISSED_PARRY: Scene = Scene::Timed {
    steps: 27,
    presses: &[press(1, 0, Key::Parry), press(0, 12, Key::Action)],
};

/// Slot 1 attacks (hit from 9); slot 0 parries at 3 (window from 3 to 16): parried at 9, slot 1
/// stunned from 10 to 39, and standing still. Slot 0 counters at 10: its hit, from 19, touches
/// (criterion 21).
const PARRY_COUNTER: Scene = Scene::Timed {
    steps: 25,
    presses: &[
        press(1, 0, Key::Action),
        press(0, 3, Key::Parry),
        press(0, 10, Key::Action),
    ],
};

/// Slot 1 stands there, neutral, facing slot 0; slot 0 attacks: a touch at 9 (no block since
/// spec 005, criterion 4 bis). Hit stop from 10 to 13, fight from 14 (spec 005 criterion 15).
const TOUCH: Scene = Scene::Timed {
    steps: 15,
    presses: &[press(0, 0, Key::Action)],
};

/// Slot 1 turns its back to slot 0 at 0 (Right for one step), then parries at 3 (window from 3
/// to 16); slot 0 attacks at 0: its hit, from 9, touches slot 1 in its parry window, from behind
/// (spec 005 criterion 6 and edge case "back to back").
const BACK_PARRY: Scene = Scene::Timed {
    steps: 15,
    presses: &[
        press(1, 0, Key::Right),
        press(1, 3, Key::Parry),
        press(0, 0, Key::Action),
    ],
};

/// Right after `TOUCH`, slot 1 is invincible for 30 steps (spec 005 criterion 16): slot 0
/// attacks again at once, its hit (from 9 to 11) touches nothing, and its recovery ends at 26.
const ON_INVINCIBLE: Scene = Scene::Timed {
    steps: 30,
    presses: &[press(0, 0, Key::Action)],
};

/// The match of the frozen replay, won 3 rounds to 0 by slot 0.
const SABRE_SCRIPT: [Scene; 23] = [
    // Round 1, won on touches: a clash, then 3 touches on slot 1 (after a missed parry, the
    // counter of a parry, and through a parry from behind), each one once slot 1 is no longer
    // invincible.
    Scene::Close,
    CLASH,
    Scene::Close,
    MISSED_PARRY,
    Scene::Vulnerable,
    Scene::Close,
    PARRY_COUNTER,
    Scene::Vulnerable,
    Scene::Close,
    BACK_PARRY,
    // Round 2, won on the clock: one touch, an attack with no effect on the invincible slot 1,
    // then nobody attacks until the clock runs out.
    Scene::Close,
    TOUCH,
    ON_INVINCIBLE,
    Scene::UntilRound(3),
    // Round 3 and the end of the match: 3 touches.
    Scene::Close,
    TOUCH,
    Scene::Vulnerable,
    Scene::Close,
    TOUCH,
    Scene::Vulnerable,
    Scene::Close,
    TOUCH,
    Scene::Over,
];

const PRESSED: Button = Button {
    pressed: true,
    held: true,
};

/// The inputs of a scene, `offset` steps after its start, before the next step of `game`;
/// `None` when the scene is over.
fn scene_inputs(scene: Scene, offset: u32, game: &Sabre) -> Option<[StepInput; 2]> {
    let idle = [StepInput::default(); 2];
    let m = game.match_view();
    match scene {
        Scene::Close => {
            if m.phase != MatchPhase::Fighting {
                return Some(idle);
            }
            let gap = game.player_view(1).pos.x - game.player_view(0).pos.x;
            assert!(
                gap > 0,
                "the fighters crossed while closing in: a rule of the sabre changed. {PROCEDURE}"
            );
            if gap > CLOSE_GAP_PX * UNITS_PER_PIXEL {
                let mut inputs = idle;
                inputs[0].direction.horizontal = Horizontal::Right;
                inputs[1].direction.horizontal = Horizontal::Left;
                return Some(inputs);
            }
            let settled = (0..2).all(|slot| {
                let fighter = game.fighter_view(slot);
                game.player_view(slot).vel.x == 0
                    && fighter.action == FighterAction::Neutral
                    && fighter.dash_rest_left == 0
            });
            (!settled).then_some(idle)
        }
        Scene::Timed { steps, presses } => (offset < steps).then(|| {
            let mut inputs = idle;
            for press in presses {
                let input = &mut inputs[press.slot];
                match press.key {
                    Key::Action if offset == press.at => input.action = PRESSED,
                    Key::Parry if offset == press.at => input.parry = PRESSED,
                    Key::Right if offset == press.at => {
                        input.direction.horizontal = Horizontal::Right;
                    }
                    _ => {}
                }
            }
            inputs
        }),
        Scene::UntilRound(round) => (m.round < round).then_some(idle),
        Scene::Vulnerable => (0..2)
            .any(|slot| game.fighter_view(slot).invincible_left > 0)
            .then_some(idle),
        Scene::Over => (m.phase != MatchPhase::Over || game.step() < m.phase_since + AFTER_OVER)
            .then_some(idle),
    }
}

/// The inputs of the frozen sabre match, step by step: the script reads the game.
struct Script {
    scene: usize,
    /// Step of `game` when the current scene started.
    start: u32,
}

impl Script {
    /// The inputs of the next step of `game`; `None` once the script is over.
    fn inputs(&mut self, game: &Sabre) -> Option<[StepInput; 2]> {
        loop {
            let scene = *SABRE_SCRIPT.get(self.scene)?;
            if let Some(inputs) = scene_inputs(scene, game.step() - self.start, game) {
                return Some(inputs);
            }
            self.scene += 1;
            self.start = game.step();
        }
    }
}

fn sabre_header() -> Header {
    Header {
        game: GameSetup::Sabre {
            arena: SabreArenaId::Flat,
        },
        players: 2,
        seed: SABRE_SEED,
        checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
    }
}

/// What the frozen sabre replay must be with the current simulation: the script played and
/// recorded step by step, as a game would.
fn sabre_recording() -> Replay {
    let mut game = Sabre::new(2, SABRE_SEED);
    let mut recorder = Recorder::new(sabre_header()).unwrap();
    let mut script = Script { scene: 0, start: 0 };
    while let Some(inputs) = script.inputs(&game) {
        assert!(
            game.step() < SABRE_MAX_STEPS,
            "the script of {SABRE_FILE} is stuck in scene {} ({:?}): a rule of the sabre \
             changed. If it changed on purpose, adjust the script. {PROCEDURE}",
            script.scene,
            SABRE_SCRIPT[script.scene]
        );
        game.advance(&inputs);
        recorder
            .record(game.step(), &inputs, game.checksum())
            .unwrap();
    }
    recorder.finish()
}

/// What the frozen sabre match goes through, counted in the views step by step. The counts of
/// the fighters are per fighter (a clash counts twice).
#[derive(Debug, Default, PartialEq, Eq)]
struct SabreSeen {
    touches: u32,
    parries: u32,
    /// Touches on a stunned fighter.
    counters: u32,
    /// Touches on a fighter in its parry window: a parry from behind (spec 005 criterion 6).
    touches_in_parry: u32,
    missed_parries: u32,
    clashes: u32,
    rounds_on_touches: u32,
    rounds_on_clock: u32,
    matches_over: u32,
    /// Steps played in the `Over` phase, after the one where it starts.
    steps_after_over: u32,
    /// Invincibilities given after a touch, per fighter (spec 005 criterion 16).
    invincibilities: u32,
    /// Fighting steps where a fighter is invincible, per fighter: no attack launched at this step
    /// (`launches_attack`, spec 009 criterion 3).
    invincible_steps: u32,
    /// Active hits that reach the box of an invincible fighter, steps counted per hit: they do
    /// nothing.
    hits_on_invincible: u32,
    /// Ends of a hit stop where the fight resumes with both fighters where they were (spec 005
    /// criterion 14: no replacement), facings kept.
    resumes_in_place: u32,
}

impl SabreSeen {
    /// Counts the step from `before` to `after`, played with `inputs`.
    fn count(&mut self, before: &Sabre, after: &Sabre, inputs: &[StepInput]) {
        let t = after.step();
        let (m_before, m_after) = (before.match_view(), after.match_view());
        let fighters =
            |game: &Sabre| -> [FighterView; 2] { [game.fighter_view(0), game.fighter_view(1)] };
        let (f_before, f_after) = (fighters(before), fighters(after));
        for (slot, (was, now)) in f_before.iter().zip(&f_after).enumerate() {
            self.invincibilities += u32::from(was.invincible_left == 0 && now.invincible_left > 0);
            // Invincible at this fighting step, unless it launches an attack at this step, which
            // ends the invincibility (spec 009 criterion 3).
            if m_after.phase == MatchPhase::Fighting
                && was.invincible_left > 0
                && !launches_attack(was, now, &inputs[slot], t)
            {
                self.invincible_steps += 1;
                // The hit of the other one, live at this step, reaches this body: nothing
                // happens (the touch is checked below).
                let other = &f_after[1 - slot];
                let reach = (after.player_view(1 - slot).pos.x - after.player_view(slot).pos.x)
                    .abs()
                    <= CLOSE_GAP_PX * UNITS_PER_PIXEL;
                if other.action == FighterAction::Active && reach {
                    self.hits_on_invincible += 1;
                    assert_ne!(now.hit_at, t, "step {t}: an invincible fighter was touched");
                }
            }
            let touched = now.hit_at == t && was.hit_at != t;
            self.touches += u32::from(touched);
            self.counters += u32::from(touched && was.action == FighterAction::Stunned);
            if touched && was.action == FighterAction::Parry {
                self.touches_in_parry += 1;
                let (me, other) = (after.player_view(slot), after.player_view(1 - slot));
                assert_eq!(
                    me.facing, other.facing,
                    "step {t}: a touch in a parry window facing the attacker"
                );
            }
            self.parries += u32::from(now.parried_at == t && was.parried_at != t);
            self.clashes += u32::from(now.clashed_at == t && was.clashed_at != t);
            self.missed_parries += u32::from(
                now.action == FighterAction::ParryMissed
                    && was.action != FighterAction::ParryMissed,
            );
        }
        let won = |views: &[FighterView; 2]| -> u32 {
            views.iter().map(|v| u32::from(v.rounds_won)).sum()
        };
        if won(&f_after) > won(&f_before) {
            match m_before.phase {
                MatchPhase::HitStop => self.rounds_on_touches += 1,
                MatchPhase::Fighting => self.rounds_on_clock += 1,
                phase => panic!("step {t}: a round won in the {phase:?} phase"),
            }
        }
        if m_before.phase == MatchPhase::HitStop && m_after.phase == MatchPhase::Fighting {
            let in_place = (0..2).all(|slot| {
                let (was, now) = (before.player_view(slot), after.player_view(slot));
                was.pos == now.pos && was.facing == now.facing
            });
            self.resumes_in_place += u32::from(in_place);
        }
        if m_after.phase == MatchPhase::Over {
            if m_before.phase == MatchPhase::Over {
                self.steps_after_over += 1;
            } else {
                self.matches_over += 1;
            }
        }
    }
}

/// The fighter launches an attack at step `t` (spec 009 criterion 3, answer 90): it enters
/// `Preparation` at `t`, or it presses Action at `t`, from a state an attack may start from, and
/// is touched at `t` (the touch cancels the attack that just started, so the views only show the
/// touch). Its invincibility ends at `t`: a hit may touch it at this very step.
fn launches_attack(before: &FighterView, after: &FighterView, input: &StepInput, t: u32) -> bool {
    (after.action == FighterAction::Preparation && after.action_since == t)
        || (input.action.pressed
            && after.hit_at == t
            && matches!(
                before.action,
                FighterAction::Neutral
                    | FighterAction::Recovery
                    | FighterAction::ParryMissed
                    | FighterAction::Stunned
            ))
}

/// What the script stages, and what the frozen sabre replay must show (criterion 28).
const SABRE_EXPECTED: SabreSeen = SabreSeen {
    touches: 7,
    parries: 1,
    counters: 1,
    touches_in_parry: 1,
    missed_parries: 1,
    clashes: 2,
    rounds_on_touches: 2,
    rounds_on_clock: 1,
    matches_over: 1,
    steps_after_over: AFTER_OVER,
    // Round 1: after the touches of the missed parry and of the counter; round 2: after its
    // touch; round 3: after its first two touches. The last touch of a round gives none.
    invincibilities: 5,
    invincible_steps: 5 * 30,
    hits_on_invincible: 3,
    resumes_in_place: 5,
};

// Critère 28 : le replay figé du Sabre se rejoue à l'identique ; il contient, lu dans les vues,
// exactement ce que le script met en scène, jusqu'à la fin du match ; il est octet pour octet
// l'enregistrement du script avec la simulation actuelle.
#[test]
fn the_frozen_sabre_replay_plays_back_identical_and_goes_through_the_rules() {
    let fresh = sabre_recording().to_bytes();
    let (bytes, replay) = read_frozen(SABRE_FILE, &fresh);
    assert_eq!(*replay.header(), sabre_header(), "{SABRE_FILE}");

    let mut playback = Playback::from_replay(replay.clone()).unwrap();
    let steps: Vec<&[StepInput]> = replay.steps().collect();
    let mut seen = SabreSeen::default();
    loop {
        let before = playback.game().as_sabre().unwrap().clone();
        match playback.advance() {
            Advance::Played { .. } | Advance::Checked { .. } => {}
            Advance::Diverged(divergence) => panic!(
                "{SABRE_FILE}: the frozen replay diverges with the current simulation: \
                 {divergence}.\n{PROCEDURE}"
            ),
            Advance::Over => break,
        }
        let game = playback.game().as_sabre().unwrap();
        seen.count(&before, game, steps[game.step() as usize - 1]);
        if game.match_view().phase == MatchPhase::Over {
            assert_eq!(game.ranking(), [1, 2], "step {}", game.step());
        } else {
            assert!(game.ranking().is_empty(), "step {}", game.step());
        }
    }
    assert_eq!(playback.verdict(), Some(Verdict::Identical), "{SABRE_FILE}");
    println!(
        "{SABRE_FILE}: {seen:?}; {} steps, {} bytes, {} checkpoints",
        replay.step_count(),
        bytes.len(),
        replay.checkpoints().len()
    );

    let end = playback.game().as_sabre().unwrap();
    let m = end.match_view();
    assert_eq!(m.phase, MatchPhase::Over);
    assert_eq!(m.last_round_winner, 0);
    assert_eq!(end.fighter_view(0).rounds_won, 3);
    assert_eq!(end.fighter_view(1).rounds_won, 0);
    assert_eq!(
        seen, SABRE_EXPECTED,
        "{SABRE_FILE}: the match no longer stages what its script announces: if a rule of the \
         sabre changed on purpose, adjust the script (never the file). {PROCEDURE}"
    );

    assert!(
        bytes == fresh,
        "{SABRE_FILE}: the frozen replay plays back identical, but is not the one a new \
         recording of the script gives ({} bytes, new recording {} bytes): the script or the \
         recording changed. {PROCEDURE}",
        bytes.len(),
        fresh.len()
    );
}

// ---------------------------------------------------------------------------------------------
// Spec 005, critère 19 : `SIM_VERSION` passe à 3 avec la parade sur son bouton (tâche 3). Le
// replay figé du Sabre de la version 2, gardé tel quel, est refusé avec un message lisible, par la
// bibliothèque comme par `replay-check`. Ce fichier n'est jamais réenregistré.

/// The frozen sabre replay as recorded with `SIM_VERSION` 2, before spec 005 task 3.
const SABRE_SIM2_FILE: &str = "sabre-sim2.sbr";

#[test]
fn the_sabre_replay_of_version_2_is_refused_with_a_readable_message() {
    let bytes = std::fs::read(frozen_path(SABRE_SIM2_FILE)).unwrap();
    assert_eq!(
        SIM_VERSION, 14,
        "the old replay of this test is the one of version 2"
    );
    let error = Replay::from_bytes(&bytes).unwrap_err();
    assert_eq!(
        error,
        ReplayError::SimVersion {
            recorded: 2,
            expected: 14
        }
    );
    assert_eq!(
        error.to_string(),
        "replay recorded with simulation version 2, this build has version 14"
    );
    let report = check_replay_bytes(SABRE_SIM2_FILE, &bytes);
    assert_eq!(report.status, CheckStatus::Refused, "{}", report.text);
    assert_eq!(
        report.text,
        "Fichier : sabre-sim2.sbr\n\
         Refusé : enregistré avec la version 2 de la simulation, ce build a la version 14\n"
    );
}

// ---------------------------------------------------------------------------------------------
// Last Stand (spec 006, criterion 21).

const LAST_STAND_FILE: &str = "last_stand.sbr";

/// The 8-player round of `FROZEN_LAST_STAND_RUN` (`crates/sb_sim/tests/last_stand.rs`): seed of
/// the game, seed of the pilot.
const LAST_STAND_SEED: u64 = 0x5eed_0021;
const LAST_STAND_PILOT_SEED: u64 = 20;

/// A round longer than this is stuck.
const LAST_STAND_MAX_STEPS: usize = 12_000;

fn last_stand_header() -> Header {
    Header {
        game: GameSetup::LastStand {
            arena: LastStandArenaId::Flat,
        },
        players: FROZEN_PLAYERS,
        seed: LAST_STAND_SEED,
        checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
    }
}

/// What the frozen replay of Last Stand must be with the current simulation: the round of the
/// pilot, recorded.
fn last_stand_recording() -> Replay {
    let (inputs, over_at) = round_inputs(
        usize::from(FROZEN_PLAYERS),
        LAST_STAND_SEED,
        LAST_STAND_PILOT_SEED,
        0,
        AFTER_OVER,
        LAST_STAND_MAX_STEPS,
    );
    assert_ne!(over_at, 0, "the round of the pilot is not over");
    record_with_simulation(last_stand_header(), &inputs)
}

// Critère 21 : le replay figé de Last Stand se rejoue à l'identique ; il traverse toutes les
// règles, lues dans les vues ; il n'a de classement qu'à partir de la fin de la manche ; il est
// octet pour octet un nouvel enregistrement du pilote.
#[test]
fn the_frozen_last_stand_replay_plays_back_identical_and_goes_through_the_rules() {
    let fresh = last_stand_recording().to_bytes();
    let (bytes, replay) = read_frozen(LAST_STAND_FILE, &fresh);
    assert_eq!(*replay.header(), last_stand_header(), "{LAST_STAND_FILE}");

    let mut playback = Playback::from_replay(replay.clone()).unwrap();
    let mut seen: Vec<Events> = Vec::new();
    loop {
        match playback.advance() {
            Advance::Played { .. } | Advance::Checked { .. } => {}
            Advance::Diverged(divergence) => panic!(
                "{LAST_STAND_FILE}: the frozen replay diverges with the current simulation: \
                 {divergence}.\n{PROCEDURE}"
            ),
            Advance::Over => break,
        }
        let game = playback.game().as_last_stand().unwrap();
        seen.push(events(game));
        assert_eq!(
            game.ranking().is_empty(),
            game.round_view().over_at == 0,
            "step {}",
            game.step()
        );
    }
    assert_eq!(playback.verdict(), Some(Verdict::Identical));
    let counts = count(&seen);
    println!(
        "{LAST_STAND_FILE}: {}; {} steps, {} bytes, {} checkpoints",
        named(&counts),
        replay.step_count(),
        bytes.len(),
        replay.checkpoints().len()
    );

    let end = playback.game().as_last_stand().unwrap();
    assert_eq!(end.step(), end.round_view().over_at + AFTER_OVER);
    let mut places = end.ranking();
    places.sort_unstable();
    assert!(places.iter().copied().eq(1..=FROZEN_PLAYERS), "{places:?}");
    for (event, count) in Event::ALL.iter().zip(counts) {
        assert!(
            count > 0,
            "{LAST_STAND_FILE}: no {event:?} any more: if a rule of Last Stand changed on \
             purpose, choose another seed of the pilot. {PROCEDURE}"
        );
    }

    assert!(
        bytes == fresh,
        "{LAST_STAND_FILE}: the frozen replay plays back identical, but is not the one a new \
         recording of the pilot gives ({} bytes, new recording {} bytes): the pilot or the \
         recording changed. {PROCEDURE}",
        bytes.len(),
        fresh.len()
    );
}

// ---------------------------------------------------------------------------------------------
// Parkour (spec 007, criterion 28, ADR 0023 point 9).

const PARKOUR_FILE: &str = "parkour-test.sbr";

/// The second run of `FROZEN_PARKOUR_RUN` (`crates/sb_sim/tests/parkour.rs`): seed of the pilot,
/// steps of its walk before it goes to the finish.
const PARKOUR_PILOT_SEED: u64 = 25;
const PARKOUR_WANDER: u32 = 1200;

/// Verified time and split times of each frozen replay of the Parkour, for `SIM_VERSION` 14 (the
/// same as for 11: neither the arenas nor Hop change it). The same on Windows and Linux, in debug and in release.
const FROZEN_PARKOUR_TIMES: [(&str, i32, [i32; MAX_GATES]); 1] =
    [(PARKOUR_FILE, 22899, [1056, 11988, 13315, 0, 0])];

fn parkour_header() -> Header {
    Header {
        game: GameSetup::Parkour {
            course: CourseId::Test,
        },
        players: 1,
        seed: PARKOUR_SOLO_SEED,
        checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
    }
}

/// What the frozen replay of the Parkour must be with the current simulation: the run of the
/// pilot, recorded.
fn parkour_recording() -> Replay {
    let (inputs, _, status) = pilot::run_inputs(PARKOUR_PILOT_SEED, PARKOUR_WANDER, 0, AFTER_OVER);
    assert_eq!(
        status,
        RunStatus::Finished,
        "the run of the pilot does not reach the finish: choose another seed"
    );
    let inputs: Vec<Vec<StepInput>> = inputs.into_iter().map(|input| vec![input]).collect();
    record_with_simulation(parkour_header(), &inputs)
}

// Critère 28 : le replay figé du Parkour se rejoue à l'identique ; il passe par les onze poses et
// tous les points de passage ; il n'a de classement qu'à partir de l'arrivée ; il est octet pour
// octet un nouvel enregistrement du pilote ; son temps vérifié est figé.
#[test]
fn the_frozen_parkour_replay_plays_back_identical_and_reaches_the_finish() {
    let fresh = parkour_recording().to_bytes();
    let (bytes, replay) = read_frozen(PARKOUR_FILE, &fresh);
    assert_eq!(*replay.header(), parkour_header(), "{PARKOUR_FILE}");

    let mut playback = Playback::from_replay(replay.clone()).unwrap();
    let mut seen = [false; POSES.len()];
    let mut over_at = None;
    loop {
        match playback.advance() {
            Advance::Played { .. } | Advance::Checked { .. } => {}
            Advance::Diverged(divergence) => panic!(
                "{PARKOUR_FILE}: the frozen replay diverges with the current simulation: \
                 {divergence}.\n{PROCEDURE}"
            ),
            Advance::Over => break,
        }
        let game = playback.game().as_parkour().unwrap();
        seen[pose_index(game.player_view().pose)] = true;
        let finished = game.run_view().status == RunStatus::Finished;
        if finished {
            over_at.get_or_insert(game.step());
        }
        assert_eq!(!game.ranking().is_empty(), finished, "step {}", game.step());
    }
    assert_eq!(playback.verdict(), Some(Verdict::Identical));
    println!(
        "{PARKOUR_FILE}: finish at {over_at:?}; {} steps, {} bytes, {} checkpoints",
        replay.step_count(),
        bytes.len(),
        replay.checkpoints().len()
    );
    let end = playback.game().as_parkour().unwrap();
    assert_eq!(over_at, Some(end.step() - AFTER_OVER));
    assert_eq!(
        usize::from(end.run_view().gates_passed),
        end.course().gates.len()
    );
    assert!(
        seen.iter().all(|&seen| seen),
        "{PARKOUR_FILE}: a pose is missing: {seen:?}. {PROCEDURE}"
    );

    assert!(
        bytes == fresh,
        "{PARKOUR_FILE}: the frozen replay plays back identical, but is not the one a new \
         recording of the pilot gives ({} bytes, new recording {} bytes): the pilot or the \
         recording changed. {PROCEDURE}",
        bytes.len(),
        fresh.len()
    );

    let record = verify_record(&bytes, Limits::UNLIMITED)
        .unwrap_or_else(|refusal| panic!("{PARKOUR_FILE}: {refusal}. {PROCEDURE}"));
    assert_eq!(record.course, CourseId::Test);
    let actual = [(PARKOUR_FILE, record.time_ms, record.gate_ms)];
    assert_eq!(
        actual, FROZEN_PARKOUR_TIMES,
        "the verified times changed. {PROCEDURE}\nNew value of FROZEN_PARKOUR_TIMES: {actual:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// Hop (spec 017, criterion 11).

/// A frozen replay of Hop: file, seed of the game, seed of the first pilot, step from which each
/// player lets go (`u32::MAX`: never), ranking.
struct FrozenHop {
    file: &'static str,
    seed: u64,
    pilot_seed: u64,
    stops_at: &'static [u32],
    ranking: &'static [u8],
}

const HOP_ROUNDS: [FrozenHop; 2] = [
    FrozenHop {
        file: "hop.sbr",
        seed: 0x5eed_0017,
        pilot_seed: 100,
        stops_at: &[7600, 1300, u32::MAX, 600],
        ranking: &[2, 3, 1, 4],
    },
    FrozenHop {
        file: "hop-solo.sbr",
        seed: HOP_SOLO_SEED,
        pilot_seed: 200,
        stops_at: &[5600],
        ranking: &[1],
    },
];

/// Verified time of `hop-solo.sbr`: step of the elimination, then milliseconds, for `SIM_VERSION`
/// 14. The same on Windows and Linux, in debug and in release.
const FROZEN_HOP_TIME: (u32, i32) = (5684, 94_733);

/// A round longer than this is stuck.
const HOP_MAX_STEPS: u32 = 9000;

/// Step from which the passes come at their fastest, sudden death apart, and length of the closing
/// of a round of several players (spec 017, « Réglages »).
const HOP_PLATEAU: u32 = 5400;
const HOP_CLOSING: u32 = 30;

fn hop_header(round: &FrozenHop) -> Header {
    Header {
        game: GameSetup::Hop,
        players: u8::try_from(round.stops_at.len()).unwrap(),
        seed: round.seed,
        checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
    }
}

// Critère 11 : les replays figés de Hop se rejouent à l'identique ; les deux lasers y passent, avec
// des feintes et des demi-tours ; ils n'ont de classement qu'à partir de la fin ; ils sont octet
// pour octet un nouvel enregistrement des pilotes ; le temps vérifié du solo est figé.
#[test]
fn the_frozen_hop_replays_play_back_identical_and_see_both_beams() {
    for round in &HOP_ROUNDS {
        let file = round.file;
        let (inputs, _) = hop::round(
            round.seed,
            round.pilot_seed,
            round.stops_at,
            AFTER_OVER,
            HOP_MAX_STEPS,
        );
        let fresh = record_with_simulation(hop_header(round), &inputs).to_bytes();
        let (bytes, replay) = read_frozen(file, &fresh);
        assert_eq!(*replay.header(), hop_header(round), "{file}");

        let mut playback = Playback::from_replay(replay.clone()).unwrap();
        let mut watcher = Watcher::default();
        loop {
            match playback.advance() {
                Advance::Played { .. } | Advance::Checked { .. } => {}
                Advance::Diverged(divergence) => panic!(
                    "{file}: the frozen replay diverges with the current simulation: \
                     {divergence}.\n{PROCEDURE}"
                ),
                Advance::Over => break,
            }
            let game = playback.game().as_hop().unwrap();
            watcher.watch(game);
            assert_eq!(
                game.ranking().is_empty(),
                game.round_view().over_at == 0,
                "{file}: step {}",
                game.step()
            );
        }
        assert_eq!(playback.verdict(), Some(Verdict::Identical), "{file}");
        let end = playback.game().as_hop().unwrap();
        let falls: Vec<u32> = (0..round.stops_at.len())
            .map(|slot| end.hopper_view(slot).eliminated_at)
            .collect();
        let seen = watcher.seen;
        println!(
            "{file}: {seen:?}; falls at {falls:?}; {} steps, {} bytes, {} checkpoints",
            replay.step_count(),
            bytes.len(),
            replay.checkpoints().len()
        );
        assert!(
            seen.low_passes > 0
                && seen.high_passes > 0
                && seen.feints > 0
                && seen.returns > 0
                && seen.tight_crossings > 0,
            "{file}: {seen:?}: choose another seed of the game. {PROCEDURE}"
        );
        for (fall, stops_at) in falls.iter().zip(round.stops_at) {
            assert!(
                *fall == 0 || fall >= stops_at,
                "{file}: a pilot fell before letting go: {falls:?}. {PROCEDURE}"
            );
        }
        let view = end.round_view();
        assert_eq!(end.step(), view.over_at + AFTER_OVER, "{file}");
        assert!(view.over_at > HOP_PLATEAU, "{file}: {view:?}");
        // The sudden death and the closing: several players only.
        let versus = round.stops_at.len() > 1;
        assert_eq!(view.sudden_death, versus, "{file}: {view:?}");
        let closing = if versus { HOP_CLOSING } else { 0 };
        assert_eq!(view.over_at, view.decided_at + closing, "{file}");
        assert_eq!(end.ranking(), round.ranking, "{file}");

        assert!(
            bytes == fresh,
            "{file}: the frozen replay plays back identical, but is not the one a new recording \
             of the pilots gives ({} bytes, new recording {} bytes): the pilots or the recording \
             changed. {PROCEDURE}",
            bytes.len(),
            fresh.len()
        );
    }

    let solo = std::fs::read(frozen_path("hop-solo.sbr")).unwrap();
    let solo = verify_survival(&solo, Limits::UNLIMITED)
        .unwrap_or_else(|refusal| panic!("hop-solo.sbr: {refusal}. {PROCEDURE}"));
    let actual = (solo.eliminated_at, solo.time_ms);
    assert_eq!(
        actual, FROZEN_HOP_TIME,
        "the verified time changed. {PROCEDURE}\nNew value of FROZEN_HOP_TIME: {actual:?}"
    );
}
