//! Relevé des compteurs d'une partie en ligne à N joueurs (spec 006, critères 27 et 38) : un
//! fichier texte par instance, un compteur par ligne (`nom valeur`), emplacements seulement,
//! jamais d'identifiant Steam ni d'adresse. Sans Godot, donc testé avec `cargo test`.
//!
//! Format : quelques lignes du pont (`game`, `state`, `confirmed_steps`, `skipped_steps`,
//! `dropped_steps`, et selon l'état `disconnected_slots`, `desync_step`, `failure`), puis le texte de `SessionCounters` tel quel
//! (`players`, `local_slot`, `new_steps`, ...). Si la session n'existe plus (panique), les lignes
//! `players` et `local_slot` sont écrites par le pont à la place du bloc de compteurs, absent.
//! La durée de la synchronisation n'est pas écrite : la session ne la mesure pas et le pont n'a
//! pas d'horloge à lui (jamais inventée).
//!
//! L'écriture ne fait jamais échouer la partie : l'appelant affiche l'erreur et continue.

use std::path::{Path, PathBuf};

use sb_net::SessionCounters;

use crate::online_loop::{OnlineStatus, UnplayedSteps};

/// Ce que le pont sait de la partie au moment du relevé.
#[derive(Clone, Debug)]
pub struct ReportInfo<'a> {
    /// Nom court du jeu (`sandbox`, `sabre`).
    pub game: &'a str,
    /// Nom de l'arène (spec 016), `None` sur l'arène plate : sa ligne est alors absente.
    pub arena: Option<&'a str>,
    pub players: usize,
    pub local_slot: Option<usize>,
    pub status: &'a OnlineStatus,
    /// Emplacements déclarés déconnectés (dans l'ordre croissant, sans doublon).
    pub disconnected: &'a [usize],
    /// Pas confirmés, ceux de l'enregistrement (ADR 0011).
    pub confirmed_steps: u32,
    /// Pas dus et non joués, comptés par la boucle (absents des relevés d'avant le 21/12/2026).
    pub unplayed: UnplayedSteps,
}

/// Mot de l'état, sans emplacement ni message.
fn state_word(status: &OnlineStatus) -> &'static str {
    match status {
        OnlineStatus::Synchronizing => "synchronizing",
        OnlineStatus::Running => "running",
        OnlineStatus::Interrupted { .. } => "interrupted",
        OnlineStatus::Disconnected { .. } => "disconnected",
        OnlineStatus::Desynchronized { .. } => "desynchronized",
        OnlineStatus::Failed(_) => "failed",
    }
}

/// Message court sur une ligne, sans rien qui ressemble à une adresse ou à un identifiant Steam :
/// chaque mot qui contient une adresse IPv4 ou 15 chiffres de suite ou plus devient `[masqué]`.
pub fn scrub(text: &str) -> String {
    text.split_whitespace()
        .map(|word| {
            if looks_private(word) {
                "[masqué]"
            } else {
                word
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn looks_private(word: &str) -> bool {
    let mut run = 0;
    let mut dots_between_digits = 0;
    let mut previous = ' ';
    for c in word.chars() {
        if c.is_ascii_digit() {
            run += 1;
            if run >= 15 {
                return true;
            }
        } else {
            run = 0;
        }
        if previous.is_ascii_digit() && c == '.' {
            dots_between_digits += 1;
        }
        previous = c;
    }
    // Une adresse IPv4 a trois points entre des chiffres ; IPv6, au moins deux `::` ou sept `:`.
    dots_between_digits >= 3 || word.matches(':').count() >= 2
}

/// Le relevé en texte. `counters` est `None` quand la session n'existe plus.
pub fn render(info: &ReportInfo<'_>, counters: Option<&SessionCounters>) -> String {
    let mut out = String::new();
    out.push_str(&format!("game {}\n", info.game));
    // Une ligne à part : ceux qui lisent `game` (playtest-reports.sh, tests) ne changent pas.
    if let Some(arena) = info.arena {
        out.push_str(&format!("arena {arena}\n"));
    }
    out.push_str(&format!("state {}\n", state_word(info.status)));
    match info.status {
        OnlineStatus::Disconnected { .. } => {
            let slots: Vec<String> = info.disconnected.iter().map(usize::to_string).collect();
            out.push_str(&format!("disconnected_slots {}\n", slots.join(",")));
        }
        OnlineStatus::Desynchronized { step } => {
            out.push_str(&format!("desync_step {step}\n"));
        }
        OnlineStatus::Failed(message) => {
            out.push_str(&format!("failure {}\n", scrub(message)));
        }
        OnlineStatus::Interrupted { slot, .. } => {
            out.push_str(&format!("interrupted_slot {slot}\n"));
        }
        OnlineStatus::Synchronizing | OnlineStatus::Running => {}
    }
    out.push_str(&format!("confirmed_steps {}\n", info.confirmed_steps));
    out.push_str(&format!("skipped_steps {}\n", info.unplayed.skipped));
    out.push_str(&format!("dropped_steps {}\n", info.unplayed.dropped));
    match counters {
        Some(counters) => out.push_str(&counters.to_string()),
        None => {
            out.push_str(&format!("players {}\n", info.players));
            if let Some(slot) = info.local_slot {
                out.push_str(&format!("local_slot {slot}\n"));
            }
        }
    }
    out
}

/// Où et quand écrire le relevé. L'état « écrit à la fin » fait que la fin n'écrit qu'une fois.
#[derive(Clone, Debug, Default)]
pub struct ReportPlan {
    enabled: bool,
    dir: PathBuf,
    file: Option<PathBuf>,
    final_written: bool,
    /// Revanches jouées depuis le lancement : 0 au premier match.
    rematch: u32,
}

impl ReportPlan {
    /// Un groupe est lancé : les relevés sont dus.
    pub fn enable(&mut self) {
        self.enabled = true;
        self.final_written = false;
        self.rematch = 0;
    }

    /// Une revanche remplace le match fini : un autre relevé est dû, dans un autre fichier.
    pub fn next_match(&mut self) {
        self.final_written = false;
        self.rematch += 1;
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Dossier par défaut (celui des replays) et fichier choisi (`--report-file`, vide si aucun).
    pub fn configure(&mut self, dir: &str, file: &str) {
        self.dir = PathBuf::from(dir);
        self.file = (!file.is_empty()).then(|| PathBuf::from(file));
    }

    /// Vrai une seule fois, à la première image où la session est dans un état final.
    pub fn final_due(&mut self, is_final: bool) -> bool {
        if self.enabled && is_final && !self.final_written {
            self.final_written = true;
            return true;
        }
        false
    }

    pub fn final_written(&self) -> bool {
        self.final_written
    }

    /// Le fichier à écrire : celui de `--report-file` s'il y en a un (`relevé.txt`, puis
    /// `relevé-1.txt` à la première revanche) ; sinon, à côté du replay `replay` (même dossier, nom
    /// dérivé) ; sinon dans le dossier par défaut sous un nom daté.
    pub fn path(&self, replay: Option<&Path>, slot: Option<usize>, unix_seconds: u64) -> PathBuf {
        self.path_of(self.rematch, replay, slot, unix_seconds)
    }

    /// Comme `path`, pour le match que la revanche en cours a remplacé.
    pub fn finished_path(
        &self,
        replay: Option<&Path>,
        slot: Option<usize>,
        unix_seconds: u64,
    ) -> PathBuf {
        self.path_of(self.rematch.saturating_sub(1), replay, slot, unix_seconds)
    }

    fn path_of(
        &self,
        rematch: u32,
        replay: Option<&Path>,
        slot: Option<usize>,
        unix_seconds: u64,
    ) -> PathBuf {
        if let Some(file) = &self.file {
            if rematch == 0 {
                return file.clone();
            }
            let stem = file.file_stem().unwrap_or_default().to_string_lossy();
            let extension = file
                .extension()
                .map_or_else(String::new, |e| format!(".{}", e.to_string_lossy()));
            return file.with_file_name(format!("{stem}-{rematch}{extension}"));
        }
        if let Some(replay) = replay
            && let (Some(parent), Some(name)) = (replay.parent(), replay.file_stem())
        {
            return parent.join(format!("{}.counters.txt", name.to_string_lossy()));
        }
        let slot = slot.map_or_else(|| "x".to_owned(), |s| s.to_string());
        self.dir
            .join(format!("counters-slot{slot}-{unix_seconds}.txt"))
    }
}

/// Écrit `text` dans `path` (dossier parent créé au besoin). L'erreur est un texte à afficher.
pub fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| {
            format!(
                "Relevé non écrit : dossier {} impossible ({e}).",
                parent.display()
            )
        })?;
    }
    std::fs::write(path, text)
        .map_err(|e| format!("Relevé non écrit : {} impossible ({e}).", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_net::PeerCounters;

    fn counters() -> SessionCounters {
        SessionCounters {
            players: 3,
            local_slot: 1,
            new_steps: 300,
            peers: vec![
                PeerCounters {
                    slot: 0,
                    last_ping_ms: Some(4),
                    ..PeerCounters::default()
                },
                PeerCounters {
                    slot: 2,
                    ..PeerCounters::default()
                },
            ],
            ..SessionCounters::default()
        }
    }

    fn info<'a>(status: &'a OnlineStatus, disconnected: &'a [usize]) -> ReportInfo<'a> {
        ReportInfo {
            game: "sandbox",
            arena: None,
            players: 3,
            local_slot: Some(1),
            status,
            disconnected,
            confirmed_steps: 300,
            unplayed: UnplayedSteps {
                skipped: 7,
                dropped: 4,
            },
        }
    }

    #[test]
    fn running_report_has_header_then_counters_verbatim() {
        let c = counters();
        let text = render(&info(&OnlineStatus::Running, &[]), Some(&c));
        assert!(text.starts_with(
            "game sandbox\nstate running\nconfirmed_steps 300\nskipped_steps 7\ndropped_steps 4\nplayers 3\n"
        ));
        assert!(text.ends_with(&c.to_string()));
        for line in text.lines() {
            let (name, value) = line.split_once(' ').expect("name value");
            assert!(
                !name.is_empty() && !value.is_empty() && !value.contains(' '),
                "{line}"
            );
        }
    }

    #[test]
    fn final_states_name_the_slots() {
        let c = counters();
        let disc = OnlineStatus::Disconnected { slot: 2 };
        let text = render(&info(&disc, &[0, 2]), Some(&c));
        assert!(text.contains("state disconnected\ndisconnected_slots 0,2\n"));
        let desync = OnlineStatus::Desynchronized { step: 120 };
        assert!(
            render(&info(&desync, &[]), Some(&c))
                .contains("state desynchronized\ndesync_step 120\n")
        );
        let failed = OnlineStatus::Failed("la synchronisation n'a pas abouti".to_owned());
        assert!(
            render(&info(&failed, &[]), Some(&c))
                .contains("state failed\nfailure la synchronisation n'a pas abouti\n")
        );
    }

    #[test]
    fn without_a_session_the_bridge_writes_players_and_slot() {
        let failed = OnlineStatus::Failed("panique".to_owned());
        let text = render(&info(&failed, &[]), None);
        assert!(text.ends_with(
            "confirmed_steps 300\nskipped_steps 7\ndropped_steps 4\nplayers 3\nlocal_slot 1\n"
        ));
    }

    #[test]
    fn no_address_nor_steam_id_in_the_text() {
        let message = "bind 127.0.0.1:7000 refusé pour 76561198000000001 et [::1]:9 ou fe80::1 ok";
        let failed = OnlineStatus::Failed(message.to_owned());
        let text = render(&info(&failed, &[]), Some(&counters()));
        assert!(!text.contains("127.0.0.1"), "{text}");
        assert!(!text.contains("76561198000000001"), "{text}");
        assert!(!text.contains("::"), "{text}");
        assert!(
            text.contains("failure bind [masqué] refusé pour [masqué] et [masqué] ou [masqué] ok")
        );
        assert_eq!(text.lines().filter(|l| l.starts_with("failure")).count(), 1);
    }

    #[test]
    fn message_with_newlines_stays_on_one_line() {
        assert_eq!(scrub("a\nb\r\n c"), "a b c");
    }

    #[test]
    fn path_choice() {
        let mut plan = ReportPlan::default();
        plan.configure("out", "");
        assert_eq!(
            plan.path(Some(Path::new("d/replay-1.sbr")), Some(2), 9),
            Path::new("d").join("replay-1.counters.txt")
        );
        assert_eq!(
            plan.path(None, Some(2), 9),
            Path::new("out").join("counters-slot2-9.txt")
        );
        plan.configure("out", "mine.txt");
        assert_eq!(
            plan.path(Some(Path::new("d/replay-1.sbr")), None, 9),
            Path::new("mine.txt")
        );
    }

    // Spec 008, critère 31 bis : le relevé d'une revanche n'écrase pas celui du match fini.
    #[test]
    fn each_rematch_has_its_own_report_file() {
        let mut plan = ReportPlan::default();
        plan.configure("out", "logs/mine.txt");
        plan.enable();
        let path = |plan: &ReportPlan| plan.path(None, Some(0), 9);
        assert_eq!(path(&plan), Path::new("logs/mine.txt"));
        assert!(plan.final_due(true));
        plan.next_match();
        assert!(!plan.final_written(), "another report is due");
        assert_eq!(path(&plan), Path::new("logs").join("mine-1.txt"));
        assert_eq!(
            plan.finished_path(None, Some(0), 9),
            Path::new("logs/mine.txt")
        );
        plan.next_match();
        assert_eq!(path(&plan), Path::new("logs").join("mine-2.txt"));
        plan.configure("out", "mine");
        assert_eq!(path(&plan), Path::new("mine-2"));
        plan.enable();
        assert_eq!(path(&plan), Path::new("mine"), "a new launch");
    }

    #[test]
    fn final_report_is_due_once_and_only_for_a_room() {
        let mut plan = ReportPlan::default();
        assert!(!plan.final_due(true), "not enabled: nothing is due");
        plan.enable();
        assert!(!plan.final_due(false));
        assert!(plan.final_due(true));
        assert!(!plan.final_due(true));
        assert!(plan.final_written());
    }

    #[test]
    fn write_creates_the_folder_and_reports_errors() {
        let dir = std::env::temp_dir().join(format!("sb-report-{}", std::process::id()));
        let path = dir.join("sub").join("r.txt");
        write(&path, "game sandbox\n").expect("written");
        assert_eq!(
            std::fs::read_to_string(&path).expect("read"),
            "game sandbox\n"
        );
        // Un fichier à la place du dossier parent : l'écriture échoue avec un texte, sans panique.
        let blocked = path.join("below.txt");
        let error = write(&blocked, "x").expect_err("parent is a file");
        assert!(error.starts_with("Relevé non écrit"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
