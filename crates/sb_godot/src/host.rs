//! La partie affichée et la relecture, côté Rust et sans Godot (spec 002, critère 23, tâche 8b).
//! `SimDisplay` ne fait que passer les appels : tout ce qui décide qui est affiché (la partie du
//! joueur ou une relecture) est ici, donc testable avec `cargo test`.
//!
//! Pendant une relecture la partie du joueur est mise de côté, intacte, et rien n'est enregistré.
//! La relecture se termine par une partie neuve, dans l'arène de la partie mise de côté.

use std::path::Path;

use sb_replay::{GameSetup, Header};
use sb_sim::{ArenaId, Sandbox, StepInput};

use crate::game_loop::{FrameLoop, StepError};
use crate::recording::Recording;
use crate::replaying::{self, PlayState, PlaybackSession};

/// Ce qu'il faut pour recréer la partie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Start {
    pub players: usize,
    pub seed: u64,
    pub arena: ArenaId,
}

#[derive(Debug, Default)]
pub struct Host {
    /// La partie du joueur. Sans partie dedans après une panique de la simulation.
    lp: Option<FrameLoop<Sandbox>>,
    /// La relecture en cours, s'il y en a une : c'est elle qu'on affiche.
    replay: Option<PlaybackSession>,
    /// Dernière partie démarrée : celle que la fin d'une relecture recrée.
    last_start: Option<Start>,
    /// Dernier numéro de pas dont le son de refus a été joué, par joueur (ADR 0006, section 3).
    pub sound_marks: Vec<u32>,
    /// Change chaque fois que la partie affichée change (nouvelle partie, début ou fin d'une
    /// relecture) : Godot relit alors le cadre et les solides (ADR 0006, section 4).
    epoch: u32,
    /// Message d'un événement que Godot n'a pas encore lu (fin d'une relecture).
    event: String,
    /// Message de la panique qui a arrêté une relecture, et tout le reste avec elle.
    failure: Option<String>,
}

impl Host {
    /// Nouvelle partie, enregistrée depuis son pas 0 (critère 22). Met fin à une relecture.
    pub fn start(&mut self, start: Start) -> bool {
        if !(1..=sb_sim::MAX_PLAYERS).contains(&start.players) {
            return false;
        }
        let mut lp = FrameLoop::new(
            Sandbox::new(start.players, start.seed, start.arena),
            start.players,
        );
        let header = Header {
            game: GameSetup::Sandbox { arena: start.arena },
            players: start.players as u8,
            seed: start.seed,
            checkpoint_interval: sb_replay::DEFAULT_CHECKPOINT_INTERVAL,
        };
        let recording = Recording::new(header).is_ok_and(|r| lp.start_recording(r));
        debug_assert!(recording, "a new game is at step 0 and 1 to 8 players");
        self.lp = Some(lp);
        self.replay = None;
        self.last_start = Some(start);
        self.failure = None;
        self.sound_marks = vec![0; start.players];
        self.epoch = self.epoch.wrapping_add(1);
        true
    }

    pub fn epoch(&self) -> u32 {
        self.epoch
    }

    /// Message de la panique qui a tout arrêté, en partie ou en relecture.
    pub fn failure(&self) -> Option<&str> {
        self.failure
            .as_deref()
            .or_else(|| self.lp.as_ref()?.session.failure())
    }

    pub fn is_replaying(&self) -> bool {
        self.replay.is_some()
    }

    /// La boucle de la partie du joueur (mise de côté pendant une relecture).
    pub fn lp(&self) -> Option<&FrameLoop<Sandbox>> {
        self.lp.as_ref()
    }

    pub fn lp_mut(&mut self) -> Option<&mut FrameLoop<Sandbox>> {
        self.lp.as_mut()
    }

    /// Le jeu affiché : la relecture si elle est en cours, sinon la partie du joueur.
    pub fn game(&self) -> Option<&Sandbox> {
        match &self.replay {
            Some(replay) => replay.sandbox(),
            None => self.lp.as_ref()?.session.game(),
        }
    }

    /// Avancement dans le pas affiché, 0 sans partie.
    pub fn alpha(&self) -> f64 {
        match &self.replay {
            Some(replay) => replay.alpha(),
            None => self.lp.as_ref().map_or(0.0, |lp| lp.clock.alpha()),
        }
    }

    /// Une image de `dt` secondes. En partie, `next_input` est appelée une fois par pas. En
    /// relecture, les contrôles sont ignorés : la simulation ne reçoit que les entrées du
    /// fichier ; `next_input` n'est appelée qu'une fois par image, pour vider les appuis
    /// accumulés (ils ne doivent pas partir sur la partie neuve), et son résultat est jeté.
    /// Quand la relecture se termine, une partie neuve repart (`take_event` en donne le texte).
    /// Si la simulation panique pendant la relecture, tout s'arrête et l'appel rend `Panicked`.
    pub fn update(
        &mut self,
        dt: f64,
        mut next_input: impl FnMut() -> StepInput,
    ) -> Result<(), StepError> {
        if let Some(replay) = self.replay.as_mut() {
            let _ = next_input();
            replay.run_frame(dt);
            match replay.state() {
                PlayState::Finished => {
                    self.event = replay.end_message();
                    self.restart();
                }
                // Une panique de la simulation arrête tout, comme en partie (ADR 0002) : ni
                // relecture ni partie, rien ne repart, il faut relancer le jeu.
                PlayState::Panicked(text) => {
                    let text = text.clone();
                    self.replay = None;
                    self.lp = None;
                    self.failure = Some(text.clone());
                    self.epoch = self.epoch.wrapping_add(1);
                    return Err(StepError::Panicked(text));
                }
                PlayState::Running | PlayState::Diverged(_) => {}
            }
            return Ok(());
        }
        let Some(lp) = self.lp.as_mut() else {
            return Err(StepError::Stopped);
        };
        lp.run_frame(dt, next_input).map(|_| ())
    }

    /// F6 hors relecture : rejoue le dernier replay de `dir`. `Err` : le texte à afficher, la
    /// partie en cours n'est pas touchée. `Ok` : le texte à afficher, la relecture a démarré.
    pub fn begin_playback(&mut self, dir: &Path) -> Result<String, String> {
        if self.replay.is_some() {
            return Err("Une relecture est déjà en cours.".to_owned());
        }
        if self
            .lp
            .as_ref()
            .is_none_or(|lp| lp.session.game().is_none())
        {
            return Err("Rien ne repart : la simulation est arrêtée, relancez le jeu.".to_owned());
        }
        let path = replaying::latest_replay(dir)?
            .ok_or_else(|| "Aucun replay à rejouer : enregistrez une partie avec F5.".to_owned())?;
        let session = PlaybackSession::open(&path)?;
        let message = format!("Relecture de {}.", session.file());
        self.sound_marks = vec![0; session.players()];
        self.replay = Some(session);
        self.epoch = self.epoch.wrapping_add(1);
        Ok(message)
    }

    /// F6 pendant une relecture : elle s'arrête et une partie neuve repart.
    pub fn end_playback(&mut self) -> bool {
        if self.replay.is_none() {
            return false;
        }
        self.event = "Relecture arrêtée. Nouvelle partie.".to_owned();
        self.restart();
        true
    }

    /// Texte permanent de la relecture, vide hors relecture.
    pub fn banner(&self) -> String {
        self.replay
            .as_ref()
            .map_or_else(String::new, PlaybackSession::banner)
    }

    /// Le message d'événement non lu (fin d'une relecture), puis plus rien.
    pub fn take_event(&mut self) -> String {
        std::mem::take(&mut self.event)
    }

    /// Partie neuve avec les paramètres de la dernière partie démarrée.
    fn restart(&mut self) {
        match self.last_start {
            Some(start) => {
                self.start(start);
            }
            None => {
                self.replay = None;
                self.epoch = self.epoch.wrapping_add(1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recording::save;
    use crate::replaying::tests::{input_at, make_replay};
    use sb_replay::{Checkpoint, Replay};
    use sb_sim::MiniGame;

    const STEP: f64 = 1.0 / 60.0;

    fn start(arena: ArenaId) -> Start {
        Start {
            players: 1,
            seed: 3,
            arena,
        }
    }

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("sb_godot-host-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// Joue `steps` pas avec les entrées de `input_at` (décalées de `from`), un pas par image.
    fn play(host: &mut Host, from: u32, steps: u32) -> Vec<(i32, i32)> {
        let mut next = from;
        let mut out = Vec::new();
        for _ in 0..steps {
            host.update(STEP, || {
                let input = input_at(next);
                next += 1;
                input
            })
            .unwrap();
            let pos = host.game().unwrap().view(0).pos;
            out.push((pos.x, pos.y));
        }
        out
    }

    /// Joue une partie, l'écrit dans `dir` et rend les positions de chaque pas.
    fn play_and_save(host: &mut Host, dir: &Path, steps: u32, stamp: u64) -> Vec<(i32, i32)> {
        let course = play(host, 0, steps);
        save(host.lp().unwrap().recording().unwrap(), dir, stamp).unwrap();
        course
    }

    #[test]
    fn f6_replays_the_course_ignores_the_controls_and_starts_a_new_game_at_the_end() {
        let dir = temp_dir("e2e");
        let mut host = Host::default();
        assert!(host.start(start(ArenaId::TestTrack)));
        let course = play_and_save(&mut host, &dir, 200, 1000);
        let epoch = host.epoch();

        // F6 : la relecture démarre, la partie est mise de côté, l'arène est celle du replay.
        let message = host.begin_playback(&dir).unwrap();
        assert!(message.contains("replay-"), "{message}");
        assert!(host.is_replaying() && host.epoch() != epoch);
        assert!(host.banner().contains("Les contrôles sont ignorés"));
        assert_eq!(host.game().unwrap().step(), 0);

        // Les contrôles du joueur (ici : rester immobile ou sauter sans cesse) ne changent rien.
        let mut redone = Vec::new();
        for i in 0..200 {
            let held = if i % 2 == 0 {
                input_at(1)
            } else {
                StepInput::default()
            };
            host.update(STEP, || held).unwrap();
            let pos = host.game().unwrap().view(0).pos;
            redone.push((pos.x, pos.y));
            if i < 199 {
                assert!(host.is_replaying());
            }
        }
        // (au dernier pas la relecture finit et la partie neuve prend l'affichage)
        assert_eq!(
            redone[..199],
            course[..199],
            "the same course, step by step"
        );

        // La fin : partie neuve (pas 0, enregistrement neuf, même arène), et un message.
        assert!(!host.is_replaying());
        assert_eq!(host.game().unwrap().step(), 0);
        assert_eq!(host.lp().unwrap().recording().unwrap().step_count(), 0);
        assert_eq!(
            host.game().unwrap().arena().frame,
            Sandbox::new(1, 3, ArenaId::TestTrack).arena().frame
        );
        let event = host.take_event();
        assert!(
            event.contains("terminée") && event.contains("Nouvelle partie"),
            "{event}"
        );
        assert_eq!(host.take_event(), "");
        assert!(host.banner().is_empty());
        // La partie neuve est jouable et s'enregistre.
        play(&mut host, 0, 10);
        assert_eq!(host.lp().unwrap().recording().unwrap().step_count(), 10);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_replay_of_the_track_shows_the_track_even_from_the_arena() {
        let dir = temp_dir("arena");
        let mut host = Host::default();
        host.start(start(ArenaId::TestTrack));
        play_and_save(&mut host, &dir, 30, 1);
        let track_frame = host.game().unwrap().arena().frame;
        host.start(start(ArenaId::TestArena));
        let arena_frame = host.game().unwrap().arena().frame;
        assert_ne!(track_frame, arena_frame);
        host.begin_playback(&dir).unwrap();
        assert_eq!(host.game().unwrap().arena().frame, track_frame);
        // F6 : retour à une partie neuve dans l'arène d'avant la relecture.
        assert!(host.end_playback());
        assert_eq!(host.game().unwrap().arena().frame, arena_frame);
        assert_eq!(host.game().unwrap().step(), 0);
        assert!(!host.end_playback(), "nothing to stop");
        assert!(host.take_event().contains("arrêtée"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_playback_goes_at_the_pace_of_the_frames() {
        let dir = temp_dir("pace");
        let mut host = Host::default();
        host.start(start(ArenaId::TestArena));
        play_and_save(&mut host, &dir, 300, 1);
        host.begin_playback(&dir).unwrap();
        for _ in 0..144 {
            host.update(1.0 / 144.0, StepInput::default).unwrap();
        }
        let step = host.game().unwrap().step();
        assert!((59..=60).contains(&step), "{step}");
        assert!(host.is_replaying());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_player_game_is_untouched_when_the_playback_does_not_start() {
        let dir = temp_dir("untouched");
        let mut host = Host::default();
        host.start(start(ArenaId::TestArena));
        play(&mut host, 0, 50);
        let epoch = host.epoch();
        // Dossier absent, puis dossier vide.
        let error = host.begin_playback(&dir).unwrap_err();
        assert!(error.contains("Aucun replay"), "{error}");
        std::fs::create_dir_all(&dir).unwrap();
        assert!(
            host.begin_playback(&dir)
                .unwrap_err()
                .contains("Aucun replay")
        );
        // Fichier abîmé : un message, la partie continue là où elle en était.
        std::fs::write(dir.join("replay-20300101-000000.sbr"), b"not a replay").unwrap();
        let error = host.begin_playback(&dir).unwrap_err();
        assert!(error.starts_with("Relecture impossible"), "{error}");
        assert!(!host.is_replaying());
        assert_eq!(host.epoch(), epoch);
        assert_eq!(host.game().unwrap().step(), 50);
        assert_eq!(host.lp().unwrap().recording().unwrap().step_count(), 50);
        play(&mut host, 50, 10);
        assert_eq!(host.game().unwrap().step(), 60);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_wrong_checkpoint_stops_on_a_message_until_f6() {
        let dir = temp_dir("diverged");
        std::fs::create_dir_all(&dir).unwrap();
        let good = make_replay(ArenaId::TestArena, 200);
        let mut checkpoints: Vec<Checkpoint> = good.checkpoints().to_vec();
        checkpoints[2].state ^= 7;
        let bad = Replay::new(*good.header(), good.steps(), checkpoints.clone()).unwrap();
        std::fs::write(dir.join("replay-20300101-000000.sbr"), bad.to_bytes()).unwrap();
        let mut host = Host::default();
        host.start(start(ArenaId::TestArena));
        host.begin_playback(&dir).unwrap();
        for _ in 0..400 {
            host.update(STEP, StepInput::default).unwrap();
        }
        // Arrêtée au pas du point faux, avec le message, sans repartir d'elle-même.
        assert!(host.is_replaying());
        assert_eq!(host.game().unwrap().step(), checkpoints[2].step);
        let banner = host.banner();
        assert!(
            banner.contains("point de contrôle 3")
                && banner.contains(&format!("pas {}", checkpoints[2].step))
                && banner.contains("F6"),
            "{banner}"
        );
        assert_eq!(host.take_event(), "");
        assert!(host.end_playback());
        assert!(!host.is_replaying() && host.game().unwrap().step() == 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_panic_during_a_playback_stops_everything() {
        let dir = temp_dir("replay-panic");
        let mut host = Host::default();
        host.start(start(ArenaId::TestArena));
        play_and_save(&mut host, &dir, 50, 1);
        host.begin_playback(&dir).unwrap();
        host.update(STEP, StepInput::default).unwrap();
        host.replay.as_mut().unwrap().fail_for_test("boom");
        assert_eq!(
            host.update(STEP, StepInput::default),
            Err(StepError::Panicked("boom".to_owned()))
        );
        // Ni relecture ni partie neuve : comme après une panique en partie.
        assert!(!host.is_replaying() && host.game().is_none());
        assert_eq!(host.failure(), Some("boom"));
        assert_eq!(host.take_event(), "");
        assert_eq!(
            host.update(STEP, StepInput::default),
            Err(StepError::Stopped)
        );
        let error = host.begin_playback(&dir).unwrap_err();
        assert!(error.contains("relancez le jeu"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_controls_are_read_and_dropped_once_per_frame_of_a_playback() {
        // Les appuis faits pendant la relecture sont vidés à chaque image, même quand elle est
        // figée sur un écart : aucun ne peut partir sur la partie neuve.
        let dir = temp_dir("drained");
        std::fs::create_dir_all(&dir).unwrap();
        let good = make_replay(ArenaId::TestArena, 200);
        let mut checkpoints: Vec<Checkpoint> = good.checkpoints().to_vec();
        checkpoints[1].state ^= 7;
        let bad = Replay::new(*good.header(), good.steps(), checkpoints).unwrap();
        std::fs::write(dir.join("replay-20300101-000000.sbr"), bad.to_bytes()).unwrap();
        let mut host = Host::default();
        host.start(start(ArenaId::TestArena));
        host.begin_playback(&dir).unwrap();
        let mut reads = 0;
        for frame in 1..=300 {
            // Images de durées variées : une lecture par image, pas par pas.
            let dt = if frame % 3 == 0 {
                STEP * 2.5
            } else {
                STEP / 2.0
            };
            host.update(dt, || {
                reads += 1;
                input_at(1)
            })
            .unwrap();
            assert_eq!(reads, frame);
        }
        assert!(host.is_replaying() && host.banner().contains("ARRÊTÉE"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nothing_restarts_after_a_panic_of_the_simulation() {
        let dir = temp_dir("panic");
        let mut host = Host::default();
        host.start(start(ArenaId::TestArena));
        play_and_save(&mut host, &dir, 10, 1);
        // Panique : un nombre d'entrées faux, par le chemin gardé.
        let _ = host.lp_mut().unwrap().session.advance(&[]);
        assert!(host.game().is_none());
        let error = host.begin_playback(&dir).unwrap_err();
        assert!(error.contains("relancez le jeu"), "{error}");
        assert!(!host.is_replaying());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn f2_during_a_playback_starts_a_game_and_ends_it() {
        let dir = temp_dir("f2");
        let mut host = Host::default();
        host.start(start(ArenaId::TestArena));
        play_and_save(&mut host, &dir, 30, 1);
        host.begin_playback(&dir).unwrap();
        host.start(start(ArenaId::TestTrack));
        assert!(!host.is_replaying());
        assert_eq!(host.game().unwrap().step(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
