//! Relecture d'un replay dans le jeu (spec 002, critère 23, tâche 8b). Sans Godot, donc testable
//! avec `cargo test`. Rien ici ne décide d'une règle de jeu : la relecture est celle de
//! `sb_replay::Playback`, avancée au rythme du jeu (même accumulateur que la partie normale,
//! `StepClock`) et jamais d'une traite. Elle ne reçoit aucune entrée du joueur : ses entrées sont
//! celles du fichier.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use sb_replay::{Advance, Divergence, Game, GameSetup, Playback, Replay, Verdict};

use crate::view::StepClock;

/// Où en est la relecture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlayState {
    /// Elle avance avec les images.
    Running,
    /// Tous les pas sont joués et tous les points de contrôle sont justes.
    Finished,
    /// Un point de contrôle diffère : elle s'est arrêtée à son pas.
    Diverged(Divergence),
    /// Un pas a paniqué : la relecture est perdue (la partie du joueur, elle, est intacte).
    Panicked(String),
}

/// Relecture en cours d'un fichier.
#[derive(Clone, Debug)]
pub struct PlaybackSession {
    file: String,
    playback: Playback<Game>,
    clock: StepClock,
    state: PlayState,
}

impl PlaybackSession {
    /// Relecture du fichier `path`. Un fichier illisible ou refusé est un cas normal : le texte
    /// de l'erreur est prêt à être affiché, jamais une panique.
    pub fn open(path: &Path) -> Result<Self, String> {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into(),
        );
        let bytes = std::fs::read(path)
            .map_err(|e| format!("Relecture impossible : {name} ne se lit pas ({e})."))?;
        Self::from_bytes(&name, &bytes)
    }

    /// Relecture des octets d'un fichier nommé `name` (affiché seulement).
    pub fn from_bytes(name: &str, bytes: &[u8]) -> Result<Self, String> {
        let refused = || {
            format!(
                "Relecture impossible : {name} est refusé.\n{}",
                refusal_reason(name, bytes)
            )
        };
        let replay = Replay::from_bytes(bytes).map_err(|_| refused())?;
        // Last Stand n'a pas encore d'affichage (spec 006, tâche 17) : sa relecture est refusée.
        if replay.header().game == GameSetup::LastStand {
            return Err(format!(
                "Relecture impossible : {name} est refusé.\n\
                 Refusé : Last Stand ne s'affiche pas encore dans le jeu"
            ));
        }
        let playback = Playback::from_replay(replay).map_err(|_| refused())?;
        // Un replay de 0 pas est déjà fini : rien à jouer.
        let state = if playback.is_over() {
            PlayState::Finished
        } else {
            PlayState::Running
        };
        Ok(Self {
            file: name.to_owned(),
            playback,
            clock: StepClock::default(),
            state,
        })
    }

    pub fn file(&self) -> &str {
        &self.file
    }

    pub fn state(&self) -> &PlayState {
        &self.state
    }

    pub fn step(&self) -> u32 {
        self.playback.step()
    }

    /// Tests seulement : comme si le dernier pas avait paniqué.
    #[cfg(test)]
    pub(crate) fn fail_for_test(&mut self, text: &str) {
        self.state = PlayState::Panicked(text.to_owned());
    }

    pub fn total_steps(&self) -> u32 {
        self.playback.replay().step_count()
    }

    pub fn players(&self) -> usize {
        usize::from(self.playback.replay().header().players)
    }

    /// Le jeu rejoué, tel qu'il est après les pas joués.
    pub fn game(&self) -> &Game {
        self.playback.game()
    }

    pub fn alpha(&self) -> f64 {
        self.clock.alpha()
    }

    /// Traite une image affichée de `dt` secondes : joue les pas dus (au plus
    /// `StepClock::MAX_STEPS_PER_FRAME`), s'arrête au premier écart, et rend le nombre de pas
    /// joués. Arrêtée ou finie, elle ne joue plus rien.
    pub fn run_frame(&mut self, dt: f64) -> u32 {
        if self.state != PlayState::Running {
            return 0;
        }
        let due = self.clock.push(dt);
        let mut played = 0;
        for _ in 0..due {
            // Le pas est gardé comme ceux de la partie : après une panique, l'hôte arrête tout.
            let result = catch_unwind(AssertUnwindSafe(|| self.playback.advance()));
            match result {
                Ok(Advance::Played { .. } | Advance::Checked { .. }) => played += 1,
                Ok(Advance::Diverged(divergence)) => {
                    self.state = PlayState::Diverged(divergence);
                    return played + 1;
                }
                Ok(Advance::Over) => break,
                Err(payload) => {
                    self.state = PlayState::Panicked(panic_text(payload.as_ref()));
                    return played;
                }
            }
            if self.playback.is_over() {
                break;
            }
        }
        if self.playback.verdict() == Some(Verdict::Identical) {
            self.state = PlayState::Finished;
        }
        played
    }

    /// Texte affiché en permanence pendant la relecture (vide quand elle est finie).
    pub fn banner(&self) -> String {
        match &self.state {
            PlayState::Running => format!(
                "RELECTURE {} : pas {} sur {}. Les contrôles sont ignorés. F6 : arrêter.",
                self.file,
                self.step(),
                self.total_steps()
            ),
            PlayState::Diverged(d) => format!(
                "RELECTURE ARRÊTÉE : écart au point de contrôle {} (pas {}).\n\
                 Somme de l'état : {:016x} (attendue {:016x}) ; empreinte des pas : {:016x} \
                 (attendue {:016x}).\nF6 : nouvelle partie.",
                d.index + 1,
                d.step(),
                d.actual.state,
                d.expected.state,
                d.actual.digest,
                d.expected.digest
            ),
            PlayState::Panicked(_) | PlayState::Finished => String::new(),
        }
    }

    /// Message d'une relecture qui se termine d'elle-même, vide sinon.
    pub fn end_message(&self) -> String {
        match &self.state {
            PlayState::Finished => format!(
                "Relecture de {} terminée : tous les points de contrôle sont justes. \
                 Nouvelle partie.",
                self.file
            ),
            // Après une panique, l'hôte arrête tout et affiche l'erreur de la simulation.
            PlayState::Running | PlayState::Diverged(_) | PlayState::Panicked(_) => String::new(),
        }
    }
}

/// Pourquoi un fichier est refusé, dans les mots de `replay-check` (le texte de l'outil est la
/// référence ; on ne le recopie pas). Appelée seulement après un refus : le fichier n'est pas rejoué.
fn refusal_reason(name: &str, bytes: &[u8]) -> String {
    sb_replay::check_replay_bytes(name, bytes)
        .text
        .lines()
        .find(|line| line.starts_with("Refusé"))
        .unwrap_or("Refusé : fichier inutilisable")
        .to_owned()
}

fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    let text = if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        String::new()
    };
    if text.trim().is_empty() {
        "panic without a message".to_owned()
    } else {
        text
    }
}

/// Le dernier replay de `dir` : le dernier nom en `.sbr` dans l'ordre des octets (les noms de
/// `recording::file_name` sont faits pour ce tri). `Ok(None)` si le dossier est vide ou absent.
/// Une erreur du système (dossier illisible) est un texte à afficher.
pub fn latest_replay(dir: &Path) -> Result<Option<PathBuf>, String> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(format!(
                "Relecture impossible : le dossier {} ne se lit pas ({e}).",
                dir.display()
            ));
        }
    };
    let mut best: Option<String> = None;
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let is_file = entry.file_type().is_ok_and(|t| t.is_file());
        if is_file
            && name.ends_with(".sbr")
            && best.as_ref().is_none_or(|b| name.as_bytes() > b.as_bytes())
        {
            best = Some(name);
        }
    }
    Ok(best.map(|name| dir.join(name)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::recording::{Recording, file_name};
    use sb_replay::{Checkpoint, DEFAULT_CHECKPOINT_INTERVAL, Header};
    use sb_sim::{ArenaId, Button, MiniGame, StepInput};

    const STEP: f64 = 1.0 / 60.0;

    fn header(arena: ArenaId) -> Header {
        Header {
            game: GameSetup::Sandbox { arena },
            players: 1,
            seed: 3,
            checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
        }
    }

    pub(crate) fn input_at(step: u32) -> StepInput {
        StepInput {
            jump: Button {
                held: step % 50 < 20,
                pressed: step.is_multiple_of(50),
            },
            direction: sb_sim::Direction {
                horizontal: sb_sim::Horizontal::Right,
                vertical: sb_sim::Vertical::None,
            },
            ..StepInput::default()
        }
    }

    /// Un replay de `steps` pas, joué pour de vrai.
    pub(crate) fn make_replay(arena: ArenaId, steps: u32) -> Replay {
        let h = header(arena);
        let mut game = Game::from_header(&h).unwrap();
        let mut rec = Recording::new(h).unwrap();
        for s in 0..steps {
            let inputs = [input_at(s)];
            game.advance(&inputs);
            rec.record(game.step(), &inputs, game.checksum());
        }
        rec.replay().unwrap()
    }

    fn open(replay: &Replay) -> PlaybackSession {
        PlaybackSession::from_bytes("t.sbr", &replay.to_bytes()).unwrap()
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sb_godot-play-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn the_latest_replay_is_the_last_name_in_byte_order() {
        let dir = temp_dir("latest");
        std::fs::create_dir_all(&dir).unwrap();
        let names = [
            file_name(100, 0),
            file_name(100, 1),
            file_name(100, 2),
            file_name(99, 0),
            file_name(101, 0),
        ];
        for name in &names {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        // Ni un autre type de fichier, ni un dossier, même s'ils trient après.
        std::fs::write(dir.join("zzz.txt"), b"x").unwrap();
        std::fs::create_dir(dir.join("zzz.sbr")).unwrap();
        assert_eq!(
            latest_replay(&dir).unwrap(),
            Some(dir.join(file_name(101, 0)))
        );
        std::fs::remove_file(dir.join(file_name(101, 0))).unwrap();
        // Dans la même seconde : le suffixe le plus grand est le plus récent.
        assert_eq!(
            latest_replay(&dir).unwrap(),
            Some(dir.join(file_name(100, 2)))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Spec 006, tâche 16 : sans affichage du jeu (tâche 17), un Last Stand valide est refusé avec
    // un texte, jamais une panique ; un Last Stand abîmé garde son propre refus.
    #[test]
    fn a_last_stand_replay_is_refused_with_a_text() {
        let h = Header {
            game: GameSetup::LastStand,
            players: 8,
            ..header(ArenaId::TestArena)
        };
        let mut game = Game::from_header(&h).unwrap();
        let mut rec = Recording::new(h).unwrap();
        for s in 0..90 {
            let inputs = [input_at(s); 8];
            game.advance(&inputs);
            rec.record(game.step(), &inputs, game.checksum());
        }
        let mut bytes = rec.replay().unwrap().to_bytes();
        assert_eq!(
            PlaybackSession::from_bytes("t.sbr", &bytes).unwrap_err(),
            "Relecture impossible : t.sbr est refusé.\n\
             Refusé : Last Stand ne s'affiche pas encore dans le jeu"
        );
        bytes.pop();
        assert_eq!(
            PlaybackSession::from_bytes("t.sbr", &bytes).unwrap_err(),
            "Relecture impossible : t.sbr est refusé.\nRefusé : fichier tronqué"
        );
    }

    #[test]
    fn an_empty_or_missing_folder_has_no_latest_replay() {
        let dir = temp_dir("none");
        assert_eq!(latest_replay(&dir), Ok(None));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(latest_replay(&dir), Ok(None));
        std::fs::write(dir.join("notes.txt"), b"x").unwrap();
        assert_eq!(latest_replay(&dir), Ok(None));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unreadable_folder_is_a_message() {
        let dir = temp_dir("notdir");
        std::fs::write(&dir, b"a file").unwrap();
        let error = latest_replay(&dir).unwrap_err();
        assert!(error.starts_with("Relecture impossible"), "{error}");
        let _ = std::fs::remove_file(&dir);
    }

    #[test]
    fn the_playback_goes_at_the_pace_of_the_frames_not_all_at_once() {
        let replay = make_replay(ArenaId::TestTrack, 300);
        let mut play = open(&replay);
        assert_eq!(play.step(), 0);
        // 144 images par seconde : 60 pas pour 144 images, jamais plus d'un pas par image.
        let mut total = 0;
        for _ in 0..144 {
            let played = play.run_frame(1.0 / 144.0);
            assert!(played <= 1, "{played}");
            total += played;
        }
        assert!((59..=60).contains(&total), "{total}");
        assert_eq!(play.step(), total);
        assert_eq!(play.state(), &PlayState::Running);
        // Une image sans pas ne joue rien ; une image très longue rattrape 5 pas au plus.
        assert_eq!(play.run_frame(0.0), 0);
        assert_eq!(play.run_frame(1.0), 5);
        // Jusqu'au bout : le jeu rejoué est celui de la piste.
        while play.state() == &PlayState::Running {
            play.run_frame(STEP);
        }
        assert_eq!(play.state(), &PlayState::Finished);
        assert_eq!(play.step(), 300);
        assert_eq!(play.run_frame(1.0), 0, "nothing plays after the end");
        assert_eq!(play.step(), 300);
    }

    #[test]
    fn the_stickman_redoes_the_same_course() {
        let replay = make_replay(ArenaId::TestTrack, 240);
        let mut original = Game::from_header(replay.header()).unwrap();
        let mut play = open(&replay);
        for inputs in replay.steps() {
            original.advance(inputs);
            play.run_frame(STEP);
            assert_eq!(play.step(), original.step());
            let a = original.as_sandbox().unwrap();
            let b = play.game().as_sandbox().unwrap();
            assert_eq!(a.view(0).pos, b.view(0).pos, "step {}", original.step());
            assert_eq!(a.checksum(), b.checksum());
        }
        assert_eq!(play.state(), &PlayState::Finished);
    }

    #[test]
    fn a_wrong_checkpoint_stops_the_playback_with_its_step() {
        let good = make_replay(ArenaId::TestArena, 200);
        let mut checkpoints = good.checkpoints().to_vec();
        // Le deuxième point de contrôle a une somme fausse (l'empreinte du fichier est refaite).
        checkpoints[1] = Checkpoint {
            state: checkpoints[1].state ^ 1,
            ..checkpoints[1]
        };
        let bad = Replay::new(*good.header(), good.steps(), checkpoints.clone()).unwrap();
        let mut play = open(&bad);
        while play.state() == &PlayState::Running {
            assert!(play.step() < 200, "it stopped");
            play.run_frame(STEP);
        }
        let PlayState::Diverged(d) = play.state().clone() else {
            panic!("{:?}", play.state());
        };
        assert_eq!(d.index, 1);
        assert_eq!(d.step(), checkpoints[1].step);
        assert_eq!(play.step(), checkpoints[1].step, "stopped at that step");
        let banner = play.banner();
        assert!(
            banner.contains("point de contrôle 2")
                && banner.contains(&format!("pas {}", checkpoints[1].step)),
            "{banner}"
        );
        // Arrêtée : elle ne bouge plus, et le texte reste.
        assert_eq!(play.run_frame(1.0), 0);
        assert_eq!(play.step(), checkpoints[1].step);
        assert!(play.end_message().is_empty());
    }

    #[test]
    fn refused_files_are_messages_never_panics() {
        let good = make_replay(ArenaId::TestArena, 100).to_bytes();
        let mut damaged = good.clone();
        damaged[10] ^= 0xff;
        let mut wrong_version = good.clone();
        wrong_version[4] = 9; // version du format
        let mut cases: Vec<(&str, Vec<u8>)> = vec![
            ("truncated", good[..good.len() / 2].to_vec()),
            ("damaged", damaged),
            ("format version", wrong_version),
            ("empty", Vec::new()),
            ("not a replay", b"hello, I am not a replay".to_vec()),
        ];
        // Plus de 24 h : un fichier court qui annonce 5 184 001 pas d'entrées vides.
        let h = header(ArenaId::TestArena);
        let mut rec = Recording::new(h).unwrap();
        for s in 1..=sb_replay::MAX_PLAYBACK_STEPS + 1 {
            rec.record(s, &[StepInput::default()], 0);
        }
        cases.push(("too long", rec.replay().unwrap().to_bytes()));
        for (what, bytes) in cases {
            let error = PlaybackSession::from_bytes("x.sbr", &bytes).unwrap_err();
            assert!(
                error.starts_with("Relecture impossible : x.sbr est refusé.\nRefusé"),
                "{what}: {error}"
            );
        }
        // Autre SIM_VERSION, empreinte du fichier refaite : les deux versions sont dans le message.
        let mut other = good.clone();
        other[6..10].copy_from_slice(&(sb_sim::SIM_VERSION + 1).to_le_bytes());
        let end = other.len() - 8;
        let hash = sb_replay::Fnv1a64::hash(&other[..end]);
        other[end..].copy_from_slice(&hash.to_le_bytes());
        let error = PlaybackSession::from_bytes("x.sbr", &other).unwrap_err();
        assert!(
            error.contains(&format!("version {}", sb_sim::SIM_VERSION + 1))
                && error.contains(&format!("version {}", sb_sim::SIM_VERSION)),
            "{error}"
        );
        // Un fichier absent se lit mal : message aussi.
        let error = PlaybackSession::open(Path::new("no-such-dir/none.sbr")).unwrap_err();
        assert!(
            error.starts_with("Relecture impossible : none.sbr"),
            "{error}"
        );
    }

    #[test]
    fn a_replay_of_zero_steps_is_finished_at_once() {
        let replay = make_replay(ArenaId::TestArena, 0);
        let play = open(&replay);
        assert_eq!(play.state(), &PlayState::Finished);
    }
}
