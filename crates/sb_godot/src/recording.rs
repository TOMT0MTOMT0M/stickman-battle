//! Enregistrement de la partie en jeu (spec 002, critère 22, tâche 8a). Sans Godot, donc testable
//! avec `cargo test`. Rien ici ne décide d'une règle de jeu : on note les entrées que la
//! simulation a reçues à chaque pas et la somme de l'état après ce pas (`sb_replay::Recorder`),
//! puis on écrit le fichier (ADR 0008).
//!
//! L'enregistrement démarre avec la partie, à son pas 0 (`SimDisplay.start`, ou `duel.rs` pour un
//! duel en ligne, où la boucle en ligne le nourrit des seuls pas confirmés), et tourne tant que
//! la partie tourne : F5 écrit ce qui a été enregistré depuis le début. Une nouvelle partie (F2)
//! repart d'un enregistrement vide. L'enregistrement continue après F5.
//!
//! Coût : une somme de l'état par pas, et une mémoire qui grandit avec la partie, sans borne
//! (une plage par changement d'entrée, un point de contrôle par seconde : quelques dizaines de Mo
//! par jour de jeu). F5 copie et écrit tout sur le fil principal : après une très longue partie,
//! l'image peut sauter. Acceptable pour un outil de mise au point ; à revoir avant les joueurs.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use sb_replay::{Header, MAX_PLAYBACK_STEPS, RecordError, Recorder, Replay};
use sb_sim::StepInput;

/// Combien de noms de fichier on essaie (même seconde) avant de renoncer.
const MAX_NAME_ATTEMPTS: u32 = 1000;

/// Enregistrement en cours d'une partie. La première erreur de l'enregistreur l'arrête : il ne
/// faut jamais écrire un replay qui aurait un trou.
#[derive(Clone, Debug)]
pub struct Recording {
    recorder: Recorder,
    error: Option<RecordError>,
    /// Pas après lequel plus rien n'est noté, s'il y en a un (`stop_after`).
    limit: Option<u32>,
}

impl Recording {
    /// Enregistrement vide de la partie de `header`, à son pas 0.
    pub fn new(header: Header) -> Result<Self, RecordError> {
        Ok(Self {
            recorder: Recorder::new(header)?,
            error: None,
            limit: None,
        })
    }

    /// Pas enregistrés jusqu'ici.
    pub fn step_count(&self) -> u32 {
        self.recorder.step_count()
    }

    /// Note le pas `step` (à partir de 1) : les entrées reçues par la simulation et la somme de
    /// l'état après lui. Après une erreur, plus rien n'est noté.
    pub fn record(&mut self, step: u32, inputs: &[StepInput], state: u64) {
        if self.error.is_some() || self.limit.is_some_and(|limit| step > limit) {
            return;
        }
        if let Err(error) = self.recorder.record(step, inputs, state) {
            self.error = Some(error);
        }
    }

    /// Arrête l'enregistrement après le pas `step` : les pas suivants sont ignorés. Sert à deux
    /// hôtes qui doivent s'arrêter au même pas pour que leurs fichiers soient comparables (tests).
    /// Sans effet sur les pas déjà notés. De deux arrêts demandés, le plus proche gagne.
    pub fn stop_after(&mut self, step: u32) {
        let step = self.limit.map_or(step, |limit| limit.min(step));
        self.limit = Some(step.max(self.recorder.step_count()));
    }

    /// Le replay de ce qui est enregistré ; l'enregistrement continue.
    pub fn replay(&self) -> Result<Replay, RecordError> {
        match self.error {
            Some(error) => Err(error),
            None => Ok(self.recorder.to_replay()),
        }
    }
}

/// Fichier écrit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub path: PathBuf,
    pub steps: u32,
}

impl Saved {
    /// Plus long que ce que la relecture accepte (`MAX_PLAYBACK_STEPS`, 24 h) : le fichier est
    /// écrit quand même, mais F6 et `replay-check` le refuseront.
    pub fn too_long_to_play_back(&self) -> bool {
        self.steps > MAX_PLAYBACK_STEPS
    }

    /// Texte pour le joueur : le chemin, et l'avertissement si la relecture le refusera.
    pub fn message(&self) -> String {
        let mut text = format!("Replay enregistré : {}", self.path.display());
        if self.too_long_to_play_back() {
            text.push_str(&format!(
                "\nAttention : {} pas, la relecture refuse les parties de plus de \
                 {MAX_PLAYBACK_STEPS} pas (24 h) : ce fichier ne pourra pas être rejoué.",
                self.steps
            ));
        }
        text
    }
}

/// Pourquoi rien n'a été écrit. Jamais une panique.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveError {
    /// L'enregistrement s'est arrêté sur une erreur : il aurait un trou.
    Recording(RecordError),
    /// Dossier, fichier ou écriture refusés ; le texte vient du système.
    Io(String),
}

impl SaveError {
    pub fn message(&self) -> String {
        match self {
            SaveError::Recording(error) => {
                format!("Rien n'est écrit : l'enregistrement s'est arrêté ({error}).")
            }
            SaveError::Io(text) => format!("Rien n'est écrit : {text}"),
        }
    }
}

/// Écrit l'enregistrement dans `dir` (créé au besoin), sous un nom daté de `unix_seconds`
/// (UTC). Ne remplace jamais un fichier existant. Une écriture qui échoue ne laisse pas de
/// fichier à moitié écrit.
pub fn save(recording: &Recording, dir: &Path, unix_seconds: u64) -> Result<Saved, SaveError> {
    let replay = recording.replay().map_err(SaveError::Recording)?;
    let bytes = replay.to_bytes();
    std::fs::create_dir_all(dir)
        .map_err(|e| SaveError::Io(format!("dossier {} impossible ({e})", dir.display())))?;
    for attempt in 0..MAX_NAME_ATTEMPTS {
        let path = dir.join(file_name(unix_seconds, attempt));
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path);
        let mut file = match file {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(SaveError::Io(format!(
                    "écriture de {} impossible ({e})",
                    path.display()
                )));
            }
        };
        let written = file.write_all(&bytes).and_then(|()| file.sync_all());
        drop(file);
        if let Err(e) = written {
            let _ = std::fs::remove_file(&path);
            return Err(SaveError::Io(format!(
                "écriture de {} impossible ({e})",
                path.display()
            )));
        }
        return Ok(Saved {
            path,
            steps: replay.step_count(),
        });
    }
    Err(SaveError::Io(format!(
        "aucun nom de fichier libre dans {}",
        dir.display()
    )))
}

/// `replay-AAAAMMJJ-HHMMSS.sbr` (UTC), puis `replay-AAAAMMJJ-HHMMSS_0002.sbr`, `_0003`... si la
/// seconde est déjà prise. Le tri des noms par octets est l'ordre d'écriture, y compris dans la
/// même seconde (`.` est avant `_`, et le numéro a une largeur fixe) : le dernier replay de la
/// tâche 8b est le dernier nom.
pub fn file_name(unix_seconds: u64, attempt: u32) -> String {
    let days = unix_seconds / 86_400;
    let secs = unix_seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    let stem = format!(
        "replay-{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    );
    if attempt == 0 {
        format!("{stem}.sbr")
    } else {
        format!("{stem}_{:04}.sbr", attempt + 1)
    }
}

/// Date civile (UTC) d'un nombre de jours depuis le 1er janvier 1970 (algorithme de H. Hinnant).
fn civil_from_days(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_replay::{
        CheckStatus, DEFAULT_CHECKPOINT_INTERVAL, Game, GameSetup, check_replay_bytes,
    };
    use sb_sim::{ArenaId, Button, MiniGame};

    fn header(players: u8, arena: ArenaId) -> Header {
        Header {
            game: GameSetup::Sandbox { arena },
            players,
            seed: 7,
            checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
        }
    }

    fn jump_every_20(step: u32) -> StepInput {
        let held = step % 40 < 25;
        StepInput {
            jump: Button {
                held,
                pressed: step.is_multiple_of(40),
            },
            ..StepInput::default()
        }
    }

    /// Joue `steps` pas du jeu de `header` et les enregistre comme le fait la boucle.
    fn record_game(header: Header, steps: u32) -> Recording {
        let mut game = Game::from_header(&header).unwrap();
        let mut rec = Recording::new(header).unwrap();
        for s in 0..steps {
            let inputs = vec![jump_every_20(s); usize::from(header.players)];
            game.advance(&inputs);
            rec.record(game.step(), &inputs, game.checksum());
        }
        rec
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sb_godot-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn file_names_are_utc_dates_that_sort_in_time_order() {
        assert_eq!(file_name(0, 0), "replay-19700101-000000.sbr");
        assert_eq!(file_name(1_000_000_000, 0), "replay-20010909-014640.sbr");
        // 29 février d'une année bissextile, et le 1er mars qui suit.
        assert_eq!(file_name(1_709_164_800, 0), "replay-20240229-000000.sbr");
        assert_eq!(file_name(1_709_251_199, 0), "replay-20240229-235959.sbr");
        assert_eq!(file_name(1_709_251_200, 0), "replay-20240301-000000.sbr");
        assert_eq!(file_name(5, 1), "replay-19700101-000005_0002.sbr");
        assert!(file_name(100, 0) < file_name(101, 0));
        // Within one second too, up to the last attempt, and before the next second.
        let names: Vec<String> = (0..MAX_NAME_ATTEMPTS).map(|n| file_name(100, n)).collect();
        assert!(names.is_sorted() && names.last().unwrap() < &file_name(101, 0));
    }

    #[test]
    fn the_saved_file_reads_back_to_the_same_replay_and_plays_back_identically() {
        let rec = record_game(header(2, ArenaId::TestTrack), 200);
        let dir = temp_dir("roundtrip").join("replays");
        let saved = save(&rec, &dir, 1_000_000_000).unwrap();
        assert_eq!(saved.steps, 200);
        assert_eq!(saved.path, dir.join("replay-20010909-014640.sbr"));
        let bytes = std::fs::read(&saved.path).unwrap();
        assert_eq!(Replay::from_bytes(&bytes).unwrap(), rec.replay().unwrap());
        let report = check_replay_bytes("x", &bytes);
        assert_eq!(report.status, CheckStatus::Identical, "{}", report.text);
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn the_recorded_inputs_are_those_given_step_by_step() {
        let rec = record_game(header(3, ArenaId::TestArena), 100);
        let replay = rec.replay().unwrap();
        assert_eq!(replay.step_count(), 100);
        for (s, inputs) in replay.steps().enumerate() {
            assert_eq!(inputs, &[jump_every_20(s as u32); 3][..]);
        }
    }

    #[test]
    fn an_empty_recording_is_a_valid_replay_of_zero_steps() {
        let rec = Recording::new(header(1, ArenaId::TestArena)).unwrap();
        let dir = temp_dir("empty");
        let saved = save(&rec, &dir, 0).unwrap();
        assert_eq!(saved.steps, 0);
        let bytes = std::fs::read(&saved.path).unwrap();
        let report = check_replay_bytes("x", &bytes);
        assert_eq!(report.status, CheckStatus::Identical, "{}", report.text);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saving_keeps_recording_and_a_second_save_in_the_same_second_gets_its_own_name() {
        let mut rec = record_game(header(1, ArenaId::TestArena), 30);
        let dir = temp_dir("twice");
        let first = save(&rec, &dir, 42).unwrap();
        let more = StepInput::default();
        rec.record(31, &[more], 5);
        let second = save(&rec, &dir, 42).unwrap();
        assert_ne!(first.path, second.path);
        assert_eq!(
            second.path.file_name().unwrap(),
            "replay-19700101-000042_0002.sbr"
        );
        assert_eq!((first.steps, second.steps), (30, 31));
        // Le premier fichier n'a pas été touché.
        let bytes = std::fs::read(&first.path).unwrap();
        assert_eq!(Replay::from_bytes(&bytes).unwrap().step_count(), 30);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_recorder_error_stops_the_recording_and_nothing_is_written() {
        let mut rec = record_game(header(2, ArenaId::TestArena), 10);
        // Un pas sauté, puis un pas correct : l'enregistrement reste arrêté.
        rec.record(12, &[StepInput::default(); 2], 1);
        assert!(matches!(rec.replay(), Err(RecordError::StepSkipped { .. })));
        rec.record(11, &[StepInput::default(); 2], 1);
        assert_eq!(rec.step_count(), 10);
        let dir = temp_dir("stopped");
        let error = save(&rec, &dir, 0).unwrap_err();
        assert!(matches!(error, SaveError::Recording(_)));
        assert!(error.message().starts_with("Rien n'est écrit"));
        assert!(!dir.exists(), "no folder, no file");
    }

    #[test]
    fn a_wrong_input_count_is_an_error_not_a_panic() {
        let mut rec = Recording::new(header(2, ArenaId::TestArena)).unwrap();
        rec.record(1, &[StepInput::default()], 0);
        assert!(matches!(rec.replay(), Err(RecordError::InputCount { .. })));
    }

    #[test]
    fn a_refused_folder_is_a_message_and_leaves_nothing_behind() {
        let rec = record_game(header(1, ArenaId::TestArena), 5);
        // Le « dossier » est un fichier : la création échoue.
        let base = temp_dir("refused");
        std::fs::create_dir_all(&base).unwrap();
        let blocker = base.join("replays");
        std::fs::write(&blocker, b"not a folder").unwrap();
        let error = save(&rec, &blocker, 0).unwrap_err();
        assert!(matches!(error, SaveError::Io(_)), "{error:?}");
        assert!(error.message().starts_with("Rien n'est écrit"));
        assert_eq!(std::fs::read(&blocker).unwrap(), b"not a folder");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_game_longer_than_the_playback_limit_is_saved_and_says_so() {
        let ok = Saved {
            path: PathBuf::from("a.sbr"),
            steps: MAX_PLAYBACK_STEPS,
        };
        assert!(!ok.too_long_to_play_back());
        assert!(!ok.message().contains("Attention"));
        let long = Saved {
            steps: MAX_PLAYBACK_STEPS + 1,
            ..ok
        };
        assert!(long.too_long_to_play_back());
        let text = long.message();
        assert!(
            text.contains("Attention") && text.contains("24 h"),
            "{text}"
        );
        assert!(text.contains(&(MAX_PLAYBACK_STEPS + 1).to_string()));
    }

    #[test]
    fn the_recorder_really_accepts_more_steps_than_the_playback() {
        // Un jeu à une plage : 24 h + 1 pas d'entrées vides, sans simuler (somme factice).
        let mut rec = Recording::new(header(1, ArenaId::TestArena)).unwrap();
        for step in 1..=MAX_PLAYBACK_STEPS + 1 {
            rec.record(step, &[StepInput::default()], 0);
        }
        let replay = rec.replay().unwrap();
        assert_eq!(replay.step_count(), MAX_PLAYBACK_STEPS + 1);
        assert!(
            replay.to_bytes().len() < 2_000_000,
            "runs group, checkpoints stay small"
        );
    }
}
