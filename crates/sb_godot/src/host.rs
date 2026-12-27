//! La partie affichée et la relecture, côté Rust et sans Godot (spec 002, critère 23, tâche 8b).
//! `SimDisplay` ne fait que passer les appels : tout ce qui décide qui est affiché (la partie du
//! joueur ou une relecture) est ici, donc testable avec `cargo test`.
//!
//! Pendant une relecture la partie du joueur est mise de côté, intacte, et rien n'est enregistré.
//! La relecture se termine par une partie neuve, du même jeu que la dernière partie démarrée.
//!
//! L'hôte fait tourner un `sb_replay::Game` : le bac à sable ou le Sabre (spec 003, critère 42).
//! Ce qui change d'un jeu à l'autre pour l'affichage (joueurs, arène, vue d'un joueur) passe par
//! [`Shown`] ; le reste (boucle, enregistrement, relecture) ne connaît que `MiniGame`.

use std::path::Path;

use sb_replay::{Game, GameSetup, Header};
use sb_sim::{Arena, ArenaId, LastStand, Parkour, PlayerView, Sabre, StepInput};

use crate::game_loop::{FrameLoop, StepError};
use crate::last_stand_display::{self, SettledMark};
use crate::online_loop::{OnlineLoop, OnlineStatus};
use crate::recording::Recording;
use crate::replaying::{self, PlayState, PlaybackSession};
use crate::smoothing::HitFlash;

/// Refus de tout départ après une panique (ou sans partie) : il faut relancer le jeu.
/// Détails techniques en attente du journal de Godot (`display.rs` les y écrit) : dans le `.exe`,
/// la sortie d'erreur seule est perdue.
static DETAILS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Garde un détail pour le journal, sans identifiant Steam.
pub(crate) fn note_detail(detail: impl std::fmt::Display) {
    if let Ok(mut details) = DETAILS.lock() {
        details.push(without_ids(&detail.to_string()));
    }
}

pub(crate) fn take_details() -> Vec<String> {
    DETAILS
        .lock()
        .map(|mut d| std::mem::take(&mut *d))
        .unwrap_or_default()
}

/// `text` où chaque suite d'au moins 15 chiffres (un identifiant Steam) est masquée.
fn without_ids(text: &str) -> String {
    let mut out = String::new();
    let mut digits = String::new();
    for c in text.chars().map(Some).chain([None]) {
        match c {
            Some(c) if c.is_ascii_digit() => digits.push(c),
            _ => {
                if digits.len() >= 15 {
                    out.push_str("<id>");
                } else {
                    out.push_str(&digits);
                }
                digits.clear();
                out.extend(c);
            }
        }
    }
    out
}

/// Refus d'un lancement pour une raison interne : une phrase pour le joueur, le détail dans la
/// console.
pub(crate) fn internal_refusal(detail: impl std::fmt::Display) -> String {
    note_detail(format!("online launch refused: {detail}"));
    "le jeu n'a pas pu préparer la partie. Ferme-le, puis relance-le.".to_owned()
}

const STOPPED: &str = "Rien ne repart : la simulation est arrêtée, relance le jeu.";

/// Refus d'une touche pendant un duel en ligne.
const ONLINE_REFUSAL: &str = "{key} est indisponible pendant une partie en ligne.";

/// Graine du Sabre local (F4) : fixe, écrite ici (H). Le Sabre n'a pas de hasard de jeu à ce
/// stade, la graine ne sert qu'à nommer le replay.
pub const LOCAL_SABRE_SEED: u64 = 1;

/// Graine du Last Stand local (F8) : fixe, écrite ici (H). Elle tire les places et le regard du
/// joueur du centre ; deux lancements locaux donnent donc la même manche à entrées égales.
pub const LOCAL_LAST_STAND_SEED: u64 = 1;

/// Nombre de joueurs du Last Stand local quand rien ne le précise : 8, le cas le plus chargé (H).
pub const LOCAL_LAST_STAND_PLAYERS: usize = 8;

/// Ce qu'il faut pour recréer la partie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Start {
    pub players: usize,
    pub seed: u64,
    pub game: GameSetup,
}

impl Start {
    /// Bac à sable de `players` joueurs dans `arena`.
    pub fn sandbox(players: usize, seed: u64, arena: ArenaId) -> Self {
        Self {
            players,
            seed,
            game: GameSetup::Sandbox { arena },
        }
    }

    /// Duel au sabre local : 2 joueurs, graine fixe.
    pub fn sabre() -> Self {
        Self {
            players: Sabre::PLAYERS,
            seed: LOCAL_SABRE_SEED,
            game: GameSetup::Sabre {
                arena: sb_sim::SabreArenaId::Flat,
            },
        }
    }

    /// Last Stand local de `players` joueurs (2 à 8, sinon `Host::start` refuse), graine fixe.
    pub fn last_stand(players: usize) -> Self {
        Self {
            players,
            seed: LOCAL_LAST_STAND_SEED,
            game: GameSetup::LastStand {
                arena: sb_sim::LastStandArenaId::Flat,
            },
        }
    }
}

/// Ce que l'affichage lit dans n'importe quel jeu de l'hôte : le nombre de joueurs, l'arène et la
/// vue d'un joueur. Rien n'est décidé ici, les valeurs viennent du jeu.
pub trait Shown {
    fn player_count(&self) -> usize;
    fn arena(&self) -> &'static Arena;
    /// Panique si `slot` n'est pas un joueur de la partie (l'appelant vérifie `player_count`).
    fn view(&self, slot: usize) -> PlayerView;
}

impl Shown for Game {
    fn player_count(&self) -> usize {
        match self {
            Game::Sandbox(sandbox) => sandbox.player_count(),
            Game::Sabre(_) => Sabre::PLAYERS,
            Game::LastStand(last_stand) => last_stand.player_count(),
            Game::Parkour(_) => Parkour::PLAYERS,
        }
    }

    fn arena(&self) -> &'static Arena {
        match self {
            Game::Sandbox(sandbox) => sandbox.arena(),
            Game::Sabre(sabre) => sabre.arena(),
            Game::LastStand(last_stand) => last_stand.arena(),
            Game::Parkour(parkour) => &parkour.course().arena,
        }
    }

    fn view(&self, slot: usize) -> PlayerView {
        match self {
            Game::Sandbox(sandbox) => sandbox.view(slot),
            Game::Sabre(sabre) => sabre.player_view(slot),
            Game::LastStand(last_stand) => last_stand.player_view(slot),
            Game::Parkour(parkour) => {
                assert!(slot < Parkour::PLAYERS, "no player {slot} in the Parkour");
                parkour.player_view()
            }
        }
    }
}

/// Dernier numéro de pas joué, par signal (0 : rien encore joué dans cette partie).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoundMarks {
    pub refusal: u32,
    pub hit: u32,
    pub parry: u32,
    pub jump: u32,
    pub landing: u32,
    pub dash: u32,
    pub elimination: u32,
    pub double_jump: u32,
    pub wall_jump: u32,
    pub slide: u32,
    pub footstep: u32,
    pub attack: u32,
    pub parry_missed: u32,
    pub clash: u32,
    pub stunned: u32,
    /// Last Stand : charge entendue, charge pleine, accroche au rebord.
    pub charge: u32,
    pub full_charge: u32,
    pub ledge: u32,
}

/// Les sons propres à un joueur de Last Stand (`Host::take_contender_sound`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContenderSound {
    Strike,
    Hit,
    Parry,
    Elimination,
    /// La charge s'entend (`last_stand_display::charge_signal`).
    Charge,
    /// La charge est pleine.
    FullCharge,
    ParryMissed,
    /// Accroche au rebord.
    Ledge,
}

/// Les sons du match à jouer à cette image (`Host::take_match_sounds`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MatchSounds {
    pub round_end: bool,
    pub round_start: bool,
    pub ready: bool,
    pub sudden_death: bool,
    pub over: bool,
    /// Last Stand : l'annonce d'un rétrécissement de la plateforme.
    pub shrink: bool,
    /// Last Stand : la manche est finie, son pas de fin confirmé.
    pub victory: bool,
}

/// Sons de la manche de Last Stand qui attendent un pas confirmé.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct RoundMarks {
    shrink: SettledMark,
    sudden_death: SettledMark,
    /// Pas de fin de la manche dont la victoire a été jouée.
    victory: u32,
}

mod arena_launch;

#[derive(Debug, Default)]
pub struct Host {
    /// La partie du joueur. Sans partie dedans après une panique de la simulation.
    lp: Option<FrameLoop<Game>>,
    /// La partie en ligne, s'il y en a une (tâche 12a) : elle remplace la partie du joueur, qui
    /// est alors absente. C'est son jeu qu'on affiche, pas à pas rejoués compris.
    online: Option<OnlineLoop<Game>>,
    /// La relecture en cours, s'il y en a une : c'est elle qu'on affiche.
    replay: Option<PlaybackSession>,
    /// Dernière partie démarrée : celle que la fin d'une relecture recrée.
    last_start: Option<Start>,
    /// Dernière partie de bac à sable démarrée : F4 y revient, F2 en change l'arène.
    last_sandbox: Option<Start>,
    /// Derniers numéros de pas dont le son a été joué, par joueur (ADR 0006 section 3, ADR 0011
    /// section 3).
    pub sound_marks: Vec<SoundMarks>,
    /// Repères des sons du match (fin de manche, départ), pour la partie affichée.
    pub match_marks: crate::view::MatchMarks,
    round_marks: RoundMarks,
    /// Flash de touche de chaque joueur, en ligne seulement ; son repère est à part de ceux du
    /// son.
    hit_flashes: Vec<HitFlash>,
    /// Change chaque fois que la partie affichée change (nouvelle partie, début ou fin d'une
    /// relecture) : Godot relit alors le cadre et les solides (ADR 0006, section 4).
    epoch: u32,
    /// Message d'un événement que Godot n'a pas encore lu (fin d'une relecture).
    event: String,
    /// Message de la panique qui a arrêté une relecture, et tout le reste avec elle.
    failure: Option<String>,
    /// Un écran de menu est ouvert par-dessus la partie (dit par Godot, `set_menu_open`).
    menu_open: bool,
    /// Où en est la revanche en ligne.
    rematch: rematch::Rematch,
}

impl Host {
    /// Nouvelle partie, enregistrée depuis son pas 0 (critère 22). Met fin à une relecture.
    pub fn start(&mut self, start: Start) -> bool {
        // Un duel en ligne qui n'est pas fini ne se remplace pas (F2, F4 et `start` de Godot).
        if self.online_active() {
            return false;
        }
        if !(1..=sb_sim::MAX_PLAYERS).contains(&start.players) {
            return false;
        }
        let header = Header {
            game: start.game,
            players: start.players as u8,
            seed: start.seed,
            checkpoint_interval: sb_replay::DEFAULT_CHECKPOINT_INTERVAL,
        };
        // Refuse (sans paniquer) un nombre de joueurs que le jeu n'accepte pas : 2 pour le Sabre.
        let Ok(game) = Game::from_header(&header) else {
            return false;
        };
        let mut lp = FrameLoop::new(game, start.players);
        let recording = Recording::new(header).is_ok_and(|r| lp.start_recording(r));
        debug_assert!(recording, "a new game is at step 0 and 1 to 8 players");
        self.lp = Some(lp);
        self.online = None;
        self.rematch = rematch::Rematch::default();
        self.replay = None;
        self.last_start = Some(start);
        if matches!(start.game, GameSetup::Sandbox { .. }) {
            self.last_sandbox = Some(start);
        }
        self.failure = None;
        self.sound_marks = vec![SoundMarks::default(); start.players];
        self.hit_flashes = vec![HitFlash::default(); start.players];
        self.match_marks = crate::view::MatchMarks::default();
        self.round_marks = RoundMarks::default();
        self.epoch = self.epoch.wrapping_add(1);
        true
    }

    pub fn epoch(&self) -> u32 {
        self.epoch
    }

    /// Message de la panique qui a tout arrêté, en partie, en ligne ou en relecture.
    pub fn failure(&self) -> Option<&str> {
        self.failure
            .as_deref()
            .or_else(|| self.lp.as_ref()?.session.failure())
            .or_else(|| self.online.as_ref()?.failure())
    }

    /// Pourquoi un duel ne peut pas démarrer maintenant, `None` s'il le peut. Lu avant de lier
    /// un socket : un refus ne doit rien laisser derrière lui.
    pub fn online_refusal(&self) -> Option<String> {
        if self.is_stopped() {
            return Some(STOPPED.to_owned());
        }
        if self.replay.is_some() {
            return Some("Pas de partie en ligne pendant une relecture : F6 d'abord.".to_owned());
        }
        if self.online_active() {
            return Some("Une partie en ligne est déjà en cours.".to_owned());
        }
        None
    }

    /// Met une partie en ligne à la place de la partie du joueur (la boucle locale est
    /// supprimée). Refusé, avec un message (`online_refusal`), pendant une relecture, un autre
    /// duel ou après une panique. La session est déjà créée : l'hôte ne choisit ni le transport
    /// ni les joueurs (`duel.rs`).
    pub fn start_online(&mut self, online: OnlineLoop<Game>) -> Result<(), String> {
        if let Some(refusal) = self.online_refusal() {
            return Err(refusal);
        }
        self.rematch = rematch::Rematch::default();
        self.install_online(online);
        Ok(())
    }

    /// `online` devient la partie affichée, sons et flashs remis à zéro.
    fn install_online(&mut self, online: OnlineLoop<Game>) {
        let players = online.game().map_or(0, Shown::player_count);
        self.sound_marks = vec![SoundMarks::default(); players];
        self.hit_flashes = vec![HitFlash::default(); players];
        self.match_marks = crate::view::MatchMarks::default();
        self.round_marks = RoundMarks::default();
        self.online = Some(online);
        self.lp = None;
        self.epoch = self.epoch.wrapping_add(1);
    }

    /// La partie en ligne, s'il y en a une.
    pub fn online(&self) -> Option<&OnlineLoop<Game>> {
        self.online.as_ref()
    }

    /// Godot dit qu'un menu est ouvert ou fermé ; ce que cela fait est décidé ici (spec 008,
    /// critère 29) : hors ligne la partie s'arrête, en ligne elle continue.
    pub fn set_menu_open(&mut self, open: bool) {
        self.menu_open = open;
    }

    /// Le menu met-il cette partie en pause quand on l'ouvre ? Jamais en ligne.
    pub fn can_pause(&self) -> bool {
        self.online.is_none()
    }

    /// Les pas n'avancent pas : menu ouvert sur une partie locale ou une relecture. La pause est
    /// seulement l'absence de pas : rien n'entre dans la simulation ni dans le replay.
    pub fn is_paused(&self) -> bool {
        self.menu_open && self.can_pause()
    }

    pub fn is_online(&self) -> bool {
        self.online.is_some()
    }

    /// Un duel en ligne est en cours : pas dans un état final.
    pub fn online_active(&self) -> bool {
        self.online
            .as_ref()
            .is_some_and(|online| !online.status().is_final())
    }

    /// La boucle en ligne attend-elle (synchronisation, fenêtre pleine, conseil d'attente) ?
    pub fn online_waiting(&self) -> bool {
        self.online.as_ref().is_some_and(OnlineLoop::waiting)
    }

    /// RÉSERVÉ AUX TESTS : les pas confirmés de la partie en ligne gardés en copie
    /// (`OnlineLoop::keep_confirmed`), pris depuis le dernier appel.
    #[allow(dead_code)] // lu par les tests
    pub fn take_confirmed(&mut self) -> Vec<sb_net::ConfirmedStep> {
        self.online
            .as_mut()
            .map(OnlineLoop::take_confirmed)
            .unwrap_or_default()
    }

    /// Les pas confirmés en attente, sans les prendre (lecture des tests).
    pub fn peek_confirmed(&self) -> &[sb_net::ConfirmedStep] {
        self.online.as_ref().map_or(&[], OnlineLoop::peek_confirmed)
    }

    /// L'enregistrement de la partie affichée : celui du duel s'il y en a un (pas confirmés
    /// seulement), sinon celui de la partie locale. Pendant qu'une revanche s'ouvre, celui du match
    /// qui vient de finir.
    pub fn recording(&self) -> Option<&Recording> {
        if let Some(kept) = self.kept_recording() {
            return Some(kept);
        }
        match &self.online {
            Some(online) => online.recording(),
            None => self.lp.as_ref()?.recording(),
        }
    }

    /// Le relevé des compteurs de la partie en ligne (spec 006, critères 27 et 38), `None` hors
    /// ligne. Lecture seule : valable dans tous les états, finals compris.
    pub fn online_report(&self) -> Option<String> {
        let online = self.online.as_ref()?;
        let status = online.status();
        let mut disconnected = online
            .group_view()
            .map_or_else(Vec::new, |group| group.disconnected.clone());
        if let OnlineStatus::Disconnected { slot } = status {
            disconnected.push(slot);
        }
        disconnected.sort_unstable();
        disconnected.dedup();
        let game = if self.sabre().is_some() {
            "sabre"
        } else if self.last_stand().is_some() {
            "last_stand"
        } else {
            "sandbox"
        };
        let info = crate::report::ReportInfo {
            game,
            arena: self.arena_name(),
            players: online.players(),
            local_slot: online.local_slot(),
            status: &status,
            disconnected: &disconnected,
            confirmed_steps: online.recording().map_or(0, Recording::step_count),
            unplayed: online.unplayed(),
        };
        Some(crate::report::render(&info, online.counters().as_ref()))
    }

    /// Pas confirmés de la partie en ligne, 0 hors ligne. L'enregistrement s'arrête à la fin du
    /// match, pas ce compte.
    pub fn online_confirmed_steps(&self) -> u32 {
        self.online.as_ref().map_or(0, OnlineLoop::confirmed_step)
    }

    /// Pourquoi F5 n'écrit rien en ligne, `None` hors ligne et quand il y a de quoi écrire :
    /// pendant la synchronisation, ou avant le premier pas confirmé, il n'y a rien.
    pub fn recording_refusal(&self) -> Option<&'static str> {
        if self.kept_recording().is_some() {
            return None;
        }
        let online = self.online.as_ref()?;
        if online.status() == OnlineStatus::Synchronizing {
            return Some(
                "Rien n'est écrit : la partie se synchronise, aucun pas n'est encore confirmé.",
            );
        }
        match online.recording() {
            Some(recording) if recording.step_count() > 0 => None,
            Some(_) => Some("Rien n'est écrit : aucun pas de la partie n'est encore confirmé."),
            None => Some("Rien n'est écrit : cette partie n'est pas enregistrée."),
        }
    }

    /// RÉSERVÉ AUX TESTS : la boucle en ligne garde une copie des pas confirmés.
    pub fn keep_confirmed(&mut self, keep: bool) {
        if let Some(online) = self.online.as_mut() {
            online.keep_confirmed(keep);
        }
    }

    /// RÉSERVÉ AUX TESTS : arrête l'enregistrement du duel après le pas `step`.
    pub fn stop_recording_after(&mut self, step: u32) {
        if let Some(online) = self.online.as_mut() {
            online.stop_recording_after(step);
        }
    }

    /// RÉSERVÉ AUX TESTS : fait paniquer la partie en ligne par le chemin gardé normal.
    pub fn provoke_online_panic(&mut self) -> Result<(), StepError> {
        let Some(online) = self.online.as_mut() else {
            return Err(StepError::Stopped);
        };
        Err(online.provoke_panic())
    }

    /// État de la partie en ligne, `None` hors ligne.
    pub fn online_status(&self) -> Option<OnlineStatus> {
        self.online.as_ref().map(OnlineLoop::status)
    }

    /// La partie en ligne s'est-elle arrêtée sur une erreur avant le premier pas ? Faux hors ligne.
    pub fn online_refused(&self) -> bool {
        self.online.as_ref().is_some_and(OnlineLoop::refused)
    }

    pub fn is_replaying(&self) -> bool {
        self.replay.is_some()
    }

    /// La boucle de la partie du joueur (mise de côté pendant une relecture).
    pub fn lp(&self) -> Option<&FrameLoop<Game>> {
        self.lp.as_ref()
    }

    pub fn lp_mut(&mut self) -> Option<&mut FrameLoop<Game>> {
        self.lp.as_mut()
    }

    /// Le jeu affiché : la relecture si elle est en cours, sinon la partie du joueur.
    pub fn game(&self) -> Option<&Game> {
        match &self.replay {
            Some(replay) => Some(replay.game()),
            None => match &self.online {
                Some(online) => online.game(),
                None => self.lp.as_ref()?.session.game(),
            },
        }
    }

    /// Le Sabre affiché, si le jeu affiché en est un (ses vues : ADR 0009).
    pub fn sabre(&self) -> Option<&Sabre> {
        self.game()?.as_sabre()
    }

    /// Le Last Stand affiché, si le jeu affiché en est un (ses vues : ADR 0015).
    pub fn last_stand(&self) -> Option<&LastStand> {
        self.game()?.as_last_stand()
    }

    /// Le jeu affiché a-t-il des coups ? Alors son dessin reste dans la boîte stricte du corps
    /// (ADR 0019, point 4) : au Sabre et au Last Stand (Hugo, 21/12). Au bac à sable, le dessin
    /// du mouvement peut sortir dans la boîte élargie.
    pub fn has_strikes(&self) -> bool {
        self.sabre().is_some() || self.last_stand().is_some()
    }

    /// Le jeu affiché : numéro du jeu de l'en-tête (0 bac à sable, 1 Sabre, 2 Last Stand,
    /// 3 Parkour), `None` sans partie.
    pub fn game_id(&self) -> Option<u8> {
        Some(match self.game()? {
            Game::Sandbox(_) => sb_replay::SANDBOX_GAME_ID,
            Game::Sabre(_) => sb_replay::SABRE_GAME_ID,
            Game::LastStand(_) => sb_replay::LAST_STAND_GAME_ID,
            Game::Parkour(_) => sb_replay::PARKOUR_GAME_ID,
        })
    }

    /// Numéro de l'arène de la partie affichée, relecture comprise (spec 016, pour le décor) :
    /// celui de `SabreArenaId` ou de `LastStandArenaId`. 0 : l'arène plate, le bac à sable et sans
    /// partie.
    pub fn arena_number(&self) -> u8 {
        match self.game() {
            Some(Game::Sabre(sabre)) => sabre.arena_id() as u8,
            Some(Game::LastStand(last_stand)) => last_stand.arena_id() as u8,
            _ => 0,
        }
    }

    /// Numéro de l'arène du bac à sable de la dernière partie de bac à sable (0 sans partie).
    pub fn sandbox_arena(&self) -> u8 {
        match self.last_sandbox.map(|s| s.game) {
            Some(GameSetup::Sandbox { arena }) => sb_replay::arena_number(arena),
            _ => 0,
        }
    }

    /// Pas de recharge du dash qui remplissent le trait : `dash_cooldown_max` de la vue du
    /// combattant au Sabre, la recharge du kit au bac à sable.
    pub fn dash_cooldown_max(&self, slot: usize) -> u8 {
        match self.sabre() {
            Some(sabre) if slot < Sabre::PLAYERS => sabre.fighter_view(slot).dash_cooldown_max,
            _ => sb_sim::DASH_COOLDOWN_STEPS,
        }
    }

    /// La simulation a-t-elle paniqué ? Alors rien ne repart : ni F2, ni F4, ni F6 (ADR 0002).
    /// Un hôte neuf, sans partie, n'est pas arrêté : F2 et F4 peuvent le démarrer.
    fn is_stopped(&self) -> bool {
        self.failure().is_some()
    }

    /// F2 : l'autre arène du bac à sable, partie neuve. Refusé (message) pendant une relecture et
    /// au Sabre, qui n'a qu'une arène ; la partie n'est pas touchée.
    pub fn switch_arena(&mut self) -> Result<(), String> {
        if self.online_active() {
            return Err(ONLINE_REFUSAL.replace("{key}", "F2"));
        }
        if self.is_stopped() {
            return Err(STOPPED.to_owned());
        }
        if self.replay.is_some() {
            return Err("F2 est ignoré pendant une relecture : F6 d'abord.".to_owned());
        }
        if self.sabre().is_some() {
            return Err("F2 est refusé au Sabre : F4 revient au bac à sable.".to_owned());
        }
        if self.last_stand().is_some() {
            return Err("F2 est refusé au Last Stand : F8 revient au bac à sable.".to_owned());
        }
        let current = self
            .last_sandbox
            .unwrap_or_else(|| Start::sandbox(1, 1, ArenaId::TestArena));
        let next = match current.game {
            GameSetup::Sandbox {
                arena: ArenaId::TestArena,
            } => ArenaId::TestTrack,
            _ => ArenaId::TestArena,
        };
        let start = Start::sandbox(current.players, current.seed, next);
        if self.start(start) {
            Ok(())
        } else {
            Err("F2 : la partie n'a pas pu démarrer.".to_owned())
        }
    }

    /// F4 : au bac à sable, lance un Sabre local (joueur 1 aux commandes, joueur 2 sans entrée) ;
    /// au Sabre, revient au dernier bac à sable. Partie neuve dans les deux cas. Refusé pendant
    /// une relecture. `Ok` : le texte à afficher.
    pub fn toggle_sabre(&mut self) -> Result<String, String> {
        if self.online_active() {
            return Err(ONLINE_REFUSAL.replace("{key}", "F4"));
        }
        if self.is_stopped() {
            return Err(STOPPED.to_owned());
        }
        if self.replay.is_some() {
            return Err("F4 est ignoré pendant une relecture : F6 d'abord.".to_owned());
        }
        let (start, message) = if self.sabre().is_some() {
            let back = self
                .last_sandbox
                .unwrap_or_else(|| Start::sandbox(1, 1, ArenaId::TestArena));
            (back, "Retour au bac à sable.")
        } else {
            (
                Start::sabre(),
                "Sabre local : le joueur 1 est aux commandes, le joueur 2 reste immobile.",
            )
        };
        if self.start(start) {
            Ok(message.to_owned())
        } else {
            Err("F4 : la partie n'a pas pu démarrer.".to_owned())
        }
    }

    /// F8 : au bac à sable (ou au Sabre), lance un Last Stand local de `players` joueurs (2 à 8,
    /// le joueur 1 aux commandes, les autres sans entrée) ; au Last Stand, revient au dernier
    /// bac à sable. Partie neuve dans les deux cas, enregistrée pour F5. Refusé pendant une
    /// relecture, un duel en ligne ou après une panique, et hors de 2 à 8 joueurs (rien n'est
    /// touché). `Ok` : le texte à afficher.
    pub fn toggle_last_stand(&mut self, players: usize) -> Result<String, String> {
        if self.online_active() {
            return Err(ONLINE_REFUSAL.replace("{key}", "F8"));
        }
        if self.is_stopped() {
            return Err(STOPPED.to_owned());
        }
        if self.replay.is_some() {
            return Err("F8 est ignoré pendant une relecture : F6 d'abord.".to_owned());
        }
        let (start, message) = if self.last_stand().is_some() {
            let back = self
                .last_sandbox
                .unwrap_or_else(|| Start::sandbox(1, 1, ArenaId::TestArena));
            (back, "Retour au bac à sable.".to_owned())
        } else {
            let range = LastStand::MIN_PLAYERS..=LastStand::MAX_PLAYERS;
            if !range.contains(&players) {
                return Err(format!(
                    "F8 : le Last Stand se joue de {} à {} joueurs, pas {players}.",
                    range.start(),
                    range.end()
                ));
            }
            (
                Start::last_stand(players),
                format!(
                    "Last Stand local à {players} joueurs : le joueur 1 est aux commandes, \
                     les autres restent immobiles."
                ),
            )
        };
        if self.start(start) {
            Ok(message)
        } else {
            Err("F8 : la partie n'a pas pu démarrer.".to_owned())
        }
    }

    /// Décalage de lissage du joueur `slot` à ajouter à sa position interpolée, en px : zéro hors
    /// duel en ligne (partie locale, relecture) et sans correction récente.
    pub fn display_offset(&self, slot: usize) -> crate::view::Px {
        match (&self.replay, &self.online) {
            (None, Some(online)) => online.display_offset(slot),
            _ => crate::view::Px { x: 0.0, y: 0.0 },
        }
    }

    /// Faut-il jouer ce signal maintenant ? En duel en ligne : la règle de l'ADR 0011 ; sinon
    /// celle de l'ADR 0006, inchangée.
    pub fn signal_due(&self, mark: &mut u32, number: u32) -> bool {
        if self.replay.is_none() && self.online.is_some() {
            crate::smoothing::online_signal_due(mark, number)
        } else {
            crate::view::refusal_sound_due(mark, number)
        }
    }

    /// Dernier pas du jeu affiché qui ne changera plus : le dernier confirmé en ligne, tous hors
    /// ligne et en relecture.
    fn settled_step(&self) -> u32 {
        match (&self.replay, &self.online) {
            (None, Some(online)) => online.confirmed_step(),
            _ => u32::MAX,
        }
    }

    /// Le pas de fin de la manche de Last Stand affichée s'il ne changera plus, 0 sinon : manche en
    /// cours, fin encore prédite, autre jeu.
    fn settled_round_end(&self) -> u32 {
        self.last_stand()
            .map(|last_stand| last_stand.round_view().over_at)
            .filter(|&over_at| over_at <= self.settled_step())
            .unwrap_or(0)
    }

    /// La manche de Last Stand affichée est-elle finie pour de bon (pas confirmé en ligne ; tout
    /// de suite hors ligne et en relecture) ? La musique la lit. Faux hors de Last Stand.
    pub fn last_stand_over_settled(&self) -> bool {
        self.settled_round_end() != 0
    }

    /// Le joueur `slot` de Last Stand, `None` hors de ce jeu ou de la partie.
    fn contender(&self, slot: usize) -> Option<sb_sim::ContenderView> {
        self.last_stand()
            .filter(|last_stand| slot < last_stand.player_count())
            .map(|last_stand| last_stand.contender_view(slot))
    }

    /// Le joueur `slot` de Last Stand charge-t-il en ce moment ? Dès que c'est faux, son bruit de
    /// charge n'a plus de raison d'être : coup relâché, joueur touché ou éliminé, manche finie,
    /// charge annulée par une correction. Ne consomme rien.
    pub fn contender_charging(&self, slot: usize) -> bool {
        self.contender(slot)
            .zip(self.last_stand())
            .is_some_and(|(c, game)| last_stand_display::is_charging(&c, &game.round_view()))
    }

    /// Le coup du joueur `slot` de Last Stand, celui de `ContenderSound::Strike` à cette image,
    /// est-il chargé à moitié ou plus ? Ne consomme rien.
    pub fn strong_strike(&self, slot: usize) -> bool {
        self.contender(slot)
            .is_some_and(|c| last_stand_display::strong_strike(&c))
    }

    /// L'élimination du joueur `slot` est-elle due à un coup ? Au Sabre, toujours : seule une touche
    /// gagne la manche. À lire quand son élimination sonne ; ne consomme rien.
    pub fn elimination_by_hit(&self, slot: usize) -> bool {
        match self.contender(slot) {
            Some(c) => last_stand_display::eliminated_by_hit(&c),
            None => self.sabre().is_some() && slot < Sabre::PLAYERS,
        }
    }

    /// La partie en ligne est-elle finie pour de bon, résultat confirmé (manche au Last Stand, match
    /// au Sabre) ? Un départ ne change alors plus rien.
    pub fn online_round_settled(&self) -> bool {
        self.online.as_ref().is_some_and(|o| o.ballot().is_some())
    }

    /// Le joueur `slot` est-il blanc à ce pas affiché (flash de touche) ? Hors ligne et en
    /// relecture, au seul pas de la touche ; en ligne, quelques pas à partir de sa découverte
    /// (`HitFlash`). Faux hors des jeux à coups. Ne consomme rien.
    pub fn player_hit_flash(&self, slot: usize) -> bool {
        let step = self.game().map_or(0, sb_sim::MiniGame::step);
        if self.replay.is_none() && self.online.is_some() {
            return self.hit_flashes.get(slot).is_some_and(|f| f.on(step));
        }
        if let Some(last_stand) = self.last_stand() {
            let contenders: Vec<_> = (0..last_stand.player_count())
                .map(|i| last_stand.contender_view(i))
                .collect();
            return last_stand_display::hit_flash(&contenders, slot, step);
        }
        self.sabre().is_some_and(|sabre| {
            slot < Sabre::PLAYERS
                && crate::sabre_display::hit_flash(&sabre.fighter_view(slot), step)
        })
    }

    /// Après une image en ligne : repère les touches de l'état affiché, y compris celles qu'une
    /// correction vient de faire découvrir. Une partie finie est figée, et une partie interrompue
    /// peut l'être jusqu'au forfait : plus de flash, sinon un joueur resterait blanc.
    fn watch_hit_flashes(&mut self) {
        let Some(online) = &self.online else {
            return;
        };
        let status = online.status();
        let frozen = status.is_final() || matches!(status, OnlineStatus::Interrupted { .. });
        let mut flashes = std::mem::take(&mut self.hit_flashes);
        let step = self.game().map_or(0, sb_sim::MiniGame::step);
        if let Some(last_stand) = self.last_stand() {
            let contenders: Vec<_> = (0..last_stand.player_count())
                .map(|i| last_stand.contender_view(i))
                .collect();
            for (slot, (flash, c)) in flashes.iter_mut().zip(&contenders).enumerate() {
                let shows = !frozen
                    && last_stand_display::is_drawn(c)
                    && !last_stand_display::knocked_by_parry_since(&contenders, slot);
                flash.observe(c.hit_at, shows, step);
            }
        } else if let Some(sabre) = self.sabre() {
            for (slot, flash) in flashes.iter_mut().enumerate().take(Sabre::PLAYERS) {
                flash.observe(sabre.fighter_view(slot).hit_at, !frozen, step);
            }
        }
        self.hit_flashes = flashes;
    }

    /// Ce que le joueur `slot` de Last Stand fait entendre à cette image, chaque son une seule
    /// fois par événement. Tous partent à la prédiction, avec la règle de `signal_due` (ADR 0011),
    /// sauf l'élimination, qui attend que son pas soit confirmé (8 pas au plus) : elle ne sonne
    /// jamais pour une chute que la correction annule. Rien hors de Last Stand.
    pub fn take_contender_sound(&mut self, slot: usize, sound: ContenderSound) -> bool {
        let (Some(last_stand), Some(mut marks)) =
            (self.last_stand(), self.sound_marks.get(slot).copied())
        else {
            return false;
        };
        let contenders: Vec<_> = (0..last_stand.player_count())
            .map(|slot| last_stand.contender_view(slot))
            .collect();
        let round = last_stand.round_view();
        let Some(c) = contenders.get(slot) else {
            return false;
        };
        let due = match sound {
            ContenderSound::Strike => {
                let online = self.replay.is_none() && self.online.is_some();
                self.signal_due(
                    &mut marks.attack,
                    last_stand_display::strike_signal(c, online),
                )
            }
            ContenderSound::Hit => {
                // Le repère avance aussi pour un recul de parade : il ne sonnera pas plus tard.
                self.signal_due(&mut marks.hit, c.hit_at)
                    && !last_stand_display::knocked_by_parry(&contenders, slot)
            }
            ContenderSound::Parry => self.signal_due(&mut marks.parry, c.parried_at),
            ContenderSound::Elimination => {
                c.eliminated_at <= self.settled_step()
                    && crate::view::refusal_sound_due(&mut marks.elimination, c.eliminated_at)
            }
            ContenderSound::Charge => self.signal_due(
                &mut marks.charge,
                last_stand_display::charge_signal(c, &round),
            ),
            ContenderSound::FullCharge => self.signal_due(
                &mut marks.full_charge,
                last_stand_display::full_charge_signal(c, &round),
            ),
            ContenderSound::ParryMissed => self.signal_due(
                &mut marks.parry_missed,
                last_stand_display::parry_missed_signal(c),
            ),
            ContenderSound::Ledge => self.signal_due(&mut marks.ledge, c.ledge_since),
        };
        self.sound_marks[slot] = marks;
        due
    }

    /// Sons du match à jouer maintenant, chacun vrai une seule fois par événement réel, avec la
    /// règle de `signal_due` (ADR 0006 hors ligne, ADR 0011 en ligne). Au Last Stand, seuls
    /// `shrink`, `sudden_death` et `victory` existent, sur des pas confirmés. Tout est faux au bac
    /// à sable.
    pub fn take_match_sounds(&mut self) -> MatchSounds {
        if let Some(last_stand) = self.last_stand() {
            let round = last_stand.round_view();
            let change_at = last_stand.platform_view().change_at;
            let step = sb_sim::MiniGame::step(last_stand);
            let settled = self.settled_step();
            let end = self.settled_round_end();
            return MatchSounds {
                // Le pas de fin confirmé, comme l'élimination qui finit la manche : ils partent à la
                // même image.
                victory: crate::view::refusal_sound_due(&mut self.round_marks.victory, end),
                shrink: self.round_marks.shrink.due(change_at, step, settled),
                sudden_death: self.round_marks.sudden_death.due(
                    u32::from(round.sudden_death && round.in_play > 1),
                    step,
                    settled,
                ),
                ..MatchSounds::default()
            };
        }
        let Some(m) = self.sabre().map(sb_sim::Sabre::match_view) else {
            return MatchSounds::default();
        };
        let mut marks = self.match_marks;
        let s = crate::view::match_signals(&m, &mut marks);
        let due = MatchSounds {
            round_end: self.signal_due(&mut marks.round_end, s.end),
            round_start: self.signal_due(&mut marks.round_start, s.start),
            ready: self.signal_due(&mut marks.ready, s.ready),
            sudden_death: self.signal_due(&mut marks.sudden, s.sudden),
            over: self.signal_due(&mut marks.over, s.over),
            shrink: false,
            victory: false,
        };
        self.match_marks = marks;
        due
    }

    /// Avancement dans le pas affiché, 0 sans partie.
    pub fn alpha(&self) -> f64 {
        match &self.replay {
            Some(replay) => replay.alpha(),
            None => match &self.online {
                Some(online) => online.alpha(),
                None => self.lp.as_ref().map_or(0.0, |lp| lp.clock.alpha()),
            },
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
        if self.is_paused() && (self.replay.is_some() || self.lp.is_some()) {
            // Les appuis accumulés sont lus et jetés : ils ne partiront pas à la reprise. Le
            // temps écoulé n'est pas compté, donc pas de rattrapage à la reprise.
            let _ = next_input();
            return Ok(());
        }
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
        if self.rematch.is_parked() {
            let _ = next_input();
            return Ok(());
        }
        if let Some(online) = self.online.as_mut() {
            online.run_frame(dt, next_input)?;
            self.watch_hit_flashes();
            return self.follow_rematch(dt);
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
        // Une partie en ligne finie sans erreur (un joueur est parti) laisse la place à la
        // relecture, dès qu'il y a un fichier à lire (H).
        let ended = matches!(
            self.online_status(),
            Some(OnlineStatus::Disconnected { .. })
        );
        if self.online.is_some() && !ended {
            return Err(ONLINE_REFUSAL.replace("{key}", "F6"));
        }
        if !ended
            && self
                .lp
                .as_ref()
                .is_none_or(|lp| lp.session.game().is_none())
        {
            return Err(STOPPED.to_owned());
        }
        let path = replaying::latest_replay(dir)?
            .ok_or_else(|| "Aucun replay à rejouer : enregistre une partie avec F5.".to_owned())?;
        let session = PlaybackSession::open(&path)?;
        let message = format!("Relecture de {}.", session.file());
        self.sound_marks = vec![SoundMarks::default(); session.players()];
        self.hit_flashes = vec![HitFlash::default(); session.players()];
        self.match_marks = crate::view::MatchMarks::default();
        self.round_marks = RoundMarks::default();
        self.replay = Some(session);
        self.rematch = rematch::Rematch::default();
        if ended {
            // La fin de la relecture relance une partie locale : du même jeu, sur la même arène
            // (spec 016), si l'hôte n'en a jamais eu.
            let players = self.online.take().map_or(0, |online| online.players());
            let start = match self.game() {
                Some(Game::LastStand(last_stand)) => Start {
                    game: GameSetup::LastStand {
                        arena: last_stand.arena_id(),
                    },
                    ..Start::last_stand(players)
                },
                Some(Game::Sabre(sabre)) => Start {
                    game: GameSetup::Sabre {
                        arena: sabre.arena_id(),
                    },
                    ..Start::sabre()
                },
                _ => Start::sandbox(1, 1, ArenaId::TestArena),
            };
            self.last_start.get_or_insert(start);
        }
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

mod online_hud;
mod rematch;
pub use rematch::RematchState;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_detail_never_holds_a_steam_id() {
        assert_eq!(
            without_ids("peer 76561197960265729: 127.0.0.1:47000"),
            "peer <id>: 127.0.0.1:47000"
        );
    }
    use crate::recording::save;
    use crate::replaying::tests::{input_at, make_replay};
    use sb_replay::{Checkpoint, Replay};
    use sb_sim::{MiniGame, Sandbox};

    const STEP: f64 = 1.0 / 60.0;

    fn start(arena: ArenaId) -> Start {
        Start::sandbox(1, 3, arena)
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
    fn playback_uses_the_old_signal_rule_and_no_display_offset() {
        let dir = temp_dir("signals");
        let mut host = Host::default();
        assert!(host.start(start(ArenaId::TestTrack)));
        play_and_save(&mut host, &dir, 60, 2000);
        assert_eq!(host.display_offset(0), crate::view::Px { x: 0.0, y: 0.0 });
        host.begin_playback(&dir).unwrap();
        assert!(host.is_replaying());
        let mut mark = 100;
        assert!(host.signal_due(&mut mark, 101), "ADR 0006 rule in playback");
        for _ in 0..30 {
            host.update(STEP, StepInput::default).unwrap();
            for slot in 0..host.game().unwrap().player_count() {
                assert_eq!(
                    host.display_offset(slot),
                    crate::view::Px { x: 0.0, y: 0.0 }
                );
            }
        }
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

    /// Spec 008, critère 29 : hors ligne le menu arrête les pas, sans rattrapage ensuite.
    #[test]
    fn an_open_menu_stops_a_local_game_without_catching_up() {
        let mut host = Host::default();
        assert!(host.start(start(ArenaId::TestArena)));
        play(&mut host, 0, 30);
        let step = host.game().unwrap().step();
        let pos = host.game().unwrap().view(0).pos;
        let alpha = host.alpha();
        host.set_menu_open(true);
        assert!(host.can_pause() && host.is_paused());
        let mut reads = 0;
        for _ in 0..90 {
            host.update(STEP, || {
                reads += 1;
                input_at(3)
            })
            .unwrap();
        }
        assert_eq!(
            reads, 90,
            "the presses are read and dropped, one call a frame"
        );
        assert_eq!(host.game().unwrap().step(), step);
        assert_eq!(host.game().unwrap().view(0).pos, pos);
        assert_eq!(host.alpha(), alpha, "the picture does not move");
        host.set_menu_open(false);
        host.update(STEP, StepInput::default).unwrap();
        assert_eq!(host.game().unwrap().step(), step + 1, "no catch up");
    }

    /// La pause n'est que l'absence de pas : le replay d'une partie coupée par une pause se rejoue
    /// à l'identique, et une relecture elle-même se met en pause.
    #[test]
    fn a_game_paused_in_the_middle_plays_back_identically() {
        let dir = temp_dir("pause");
        let mut host = Host::default();
        assert!(host.start(start(ArenaId::TestArena)));
        let mut course = play(&mut host, 0, 90);
        host.set_menu_open(true);
        play(&mut host, 90, 100);
        host.set_menu_open(false);
        course.extend(play(&mut host, 90, 90));
        assert_eq!(host.recording().unwrap().step_count(), 180);
        save(host.recording().unwrap(), &dir, 1).unwrap();

        host.begin_playback(&dir).unwrap();
        let mut replayed = Vec::new();
        for frame in 0..180 {
            if frame == 60 {
                host.set_menu_open(true);
                for _ in 0..20 {
                    host.update(STEP, StepInput::default).unwrap();
                }
                assert_eq!(
                    host.game().unwrap().step(),
                    60,
                    "the playback is paused too"
                );
                host.set_menu_open(false);
            }
            if !host.is_replaying() {
                break;
            }
            host.update(STEP, StepInput::default).unwrap();
            if host.is_replaying() {
                let pos = host.game().unwrap().view(0).pos;
                replayed.push((pos.x, pos.y));
            }
        }
        assert!(replayed.len() >= 179);
        assert_eq!(replayed[..], course[..replayed.len()]);
        assert!(host.failure().is_none());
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

    /// Spec 008, tâche 18 : la limite de FPS des options ne change pas la vitesse de la
    /// simulation. Une seconde d'images, à 30, 60, 144, 240 Hz, donne 60 pas (à un pas près).
    #[test]
    fn the_simulation_runs_at_60_steps_a_second_whatever_the_frame_rate() {
        for rate in [30u32, 60, 144, 240] {
            let mut host = Host::default();
            host.start(start(ArenaId::TestArena));
            for _ in 0..rate {
                host.update(1.0 / f64::from(rate), StepInput::default)
                    .unwrap();
            }
            let step = host.game().unwrap().step();
            assert!((59..=60).contains(&step), "{rate} Hz: {step} steps");
        }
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
        assert!(error.contains("relance le jeu"), "{error}");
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
        assert!(error.contains("relance le jeu"), "{error}");
        assert!(!host.is_replaying());
        // F2 et F4 refusent eux-mêmes : aucune partie neuve ne repart.
        let epoch = host.epoch();
        for error in [
            host.switch_arena().unwrap_err(),
            host.toggle_sabre().unwrap_err(),
        ] {
            assert!(error.contains("relance le jeu"), "{error}");
        }
        assert!(host.game().is_none() && host.lp().is_some_and(|lp| lp.session.game().is_none()));
        assert_eq!(host.epoch(), epoch);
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

    // ---------------------------------------------------------------- Sabre local (critère 42)

    #[test]
    fn the_host_runs_both_games_and_records_each_with_its_header() {
        let mut host = Host::default();
        assert!(host.start(start(ArenaId::TestArena)));
        assert_eq!(host.game_id(), Some(sb_replay::SANDBOX_GAME_ID));
        assert!(host.sabre().is_none());
        play(&mut host, 0, 30);
        let header = *host
            .lp()
            .unwrap()
            .recording()
            .unwrap()
            .replay()
            .unwrap()
            .header();
        assert_eq!(
            header.game,
            GameSetup::Sandbox {
                arena: ArenaId::TestArena
            }
        );

        assert!(host.start(Start::sabre()));
        assert_eq!(host.game_id(), Some(sb_replay::SABRE_GAME_ID));
        assert!(host.sabre().is_some());
        assert_eq!(host.game().unwrap().player_count(), 2);
        play(&mut host, 0, 30);
        let header = *host
            .lp()
            .unwrap()
            .recording()
            .unwrap()
            .replay()
            .unwrap()
            .header();
        assert_eq!(
            header.game,
            GameSetup::Sabre {
                arena: sb_sim::SabreArenaId::Flat
            }
        );
        assert_eq!(header.players, 2);
        // Les deux combattants sont dans l'arène du Sabre, lue dans le jeu.
        let arena = host.game().unwrap().arena();
        assert_eq!(arena.frame, ArenaId::Sabre.data().frame);
        assert_ne!(
            host.game().unwrap().view(0).pos,
            host.game().unwrap().view(1).pos
        );
    }

    #[test]
    fn the_bridge_refuses_a_sabre_that_is_not_for_two() {
        let mut host = Host::default();
        assert!(host.start(start(ArenaId::TestArena)));
        let bad = Start {
            players: 3,
            ..Start::sabre()
        };
        assert!(!host.start(bad));
        // La partie d'avant est intacte.
        assert_eq!(host.game_id(), Some(sb_replay::SANDBOX_GAME_ID));
    }

    #[test]
    fn f4_goes_to_a_local_sabre_and_back_to_the_same_sandbox() {
        let mut host = Host::default();
        host.start(Start::sandbox(1, 1, ArenaId::TestTrack));
        play(&mut host, 0, 10);
        let epoch = host.epoch();
        let message = host.toggle_sabre().unwrap();
        assert!(message.contains("Sabre"), "{message}");
        assert!(host.sabre().is_some() && host.epoch() != epoch);
        assert_eq!(host.game().unwrap().step(), 0);
        assert_eq!(host.lp().unwrap().recording().unwrap().step_count(), 0);
        assert_eq!(host.sound_marks.len(), 2);
        let epoch = host.epoch();
        let message = host.toggle_sabre().unwrap();
        assert!(message.contains("bac à sable"), "{message}");
        assert!(host.sabre().is_none() && host.epoch() != epoch);
        // Le bac à sable est celui d'avant (la piste), à son pas 0.
        assert_eq!(host.sandbox_arena(), 1);
        assert_eq!(
            host.game().unwrap().arena().frame,
            ArenaId::TestTrack.data().frame
        );
        assert_eq!(host.game().unwrap().step(), 0);
    }

    #[test]
    fn f4_works_from_nothing_and_not_during_a_playback() {
        let dir = temp_dir("f4-playback");
        let mut host = Host::default();
        host.start(start(ArenaId::TestArena));
        play_and_save(&mut host, &dir, 30, 1);
        host.begin_playback(&dir).unwrap();
        let error = host.toggle_sabre().unwrap_err();
        assert!(error.contains("relecture"), "{error}");
        assert!(host.is_replaying());
        assert!(host.end_playback());
        // Sans partie jamais démarrée : F4 lance le Sabre, F4 revient à l'arène de test.
        let mut empty = Host::default();
        empty.toggle_sabre().unwrap();
        assert!(empty.sabre().is_some());
        empty.toggle_sabre().unwrap();
        assert_eq!(empty.game_id(), Some(sb_replay::SANDBOX_GAME_ID));
        assert_eq!(empty.sandbox_arena(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn f2_switches_the_sandbox_arena_and_is_refused_at_the_sabre() {
        let mut host = Host::default();
        host.start(start(ArenaId::TestArena));
        host.switch_arena().unwrap();
        assert_eq!(host.sandbox_arena(), 1);
        host.switch_arena().unwrap();
        assert_eq!(host.sandbox_arena(), 0);
        host.toggle_sabre().unwrap();
        play(&mut host, 0, 5);
        let epoch = host.epoch();
        let error = host.switch_arena().unwrap_err();
        assert!(error.contains("F2") && error.contains("F4"), "{error}");
        // Rien n'a bougé : même partie, même pas, même époque.
        assert!(host.sabre().is_some() && host.epoch() == epoch);
        assert_eq!(host.game().unwrap().step(), 5);
    }

    #[test]
    fn only_player_one_gets_the_controls_at_the_sabre() {
        let mut host = Host::default();
        host.toggle_sabre().unwrap();
        let held = StepInput {
            direction: sb_sim::Direction {
                horizontal: sb_sim::Horizontal::Right,
                vertical: sb_sim::Vertical::None,
            },
            ..StepInput::default()
        };
        let start_x = host.game().unwrap().view(0).pos.x;
        let other_x = host.game().unwrap().view(1).pos.x;
        // Les 24 premiers pas sont neutres (entrées ignorées) : on joue plus long.
        for _ in 0..120 {
            host.update(STEP, || held).unwrap();
        }
        let game = host.game().unwrap();
        let (a, b) = (game.view(0), game.view(1));
        assert!(a.pos.x > start_x, "player 1 moves: {a:?}");
        assert_eq!(b.pos.x, other_x, "player 2 gets the empty input");
        let recorded = host.lp().unwrap().recording().unwrap().replay().unwrap();
        assert!(
            recorded
                .steps()
                .all(|inputs| inputs.len() == 2 && inputs[1] == StepInput::default())
        );
    }

    #[test]
    fn a_local_sabre_is_recorded_then_played_back_identically() {
        let dir = temp_dir("sabre-e2e");
        let mut host = Host::default();
        host.start(start(ArenaId::TestArena));
        host.toggle_sabre().unwrap();
        let course = play_and_save(&mut host, &dir, 300, 1000);
        let file = replaying::latest_replay(&dir).unwrap().unwrap();
        let report = sb_replay::check_replay_bytes("sabre", &std::fs::read(file).unwrap());
        assert_eq!(
            report.status,
            sb_replay::CheckStatus::Identical,
            "{}",
            report.text
        );

        let message = host.begin_playback(&dir).unwrap();
        assert!(message.contains("replay-"), "{message}");
        assert!(host.is_replaying() && host.sabre().is_some());
        assert_eq!(host.sound_marks.len(), 2);
        let mut redone = Vec::new();
        for _ in 0..300 {
            host.update(STEP, StepInput::default).unwrap();
            let pos = host.game().unwrap().view(0).pos;
            redone.push((pos.x, pos.y));
        }
        assert_eq!(redone[..299], course[..299]);
        // La fin : partie neuve, du même jeu (le Sabre), pas 0.
        assert!(!host.is_replaying());
        assert!(host.sabre().is_some() && host.game().unwrap().step() == 0);
        assert!(host.take_event().contains("terminée"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_dash_bar_of_the_sabre_fills_from_its_own_maximum() {
        let mut host = Host::default();
        host.start(start(ArenaId::TestArena));
        assert_eq!(host.dash_cooldown_max(0), sb_sim::DASH_COOLDOWN_STEPS);
        host.toggle_sabre().unwrap();
        for slot in 0..2 {
            let max = host.sabre().unwrap().fighter_view(slot).dash_cooldown_max;
            assert_eq!(host.dash_cooldown_max(slot), max);
            assert_ne!(max, sb_sim::DASH_COOLDOWN_STEPS);
        }
        let max = host.dash_cooldown_max(0);
        assert_eq!(crate::skeleton::recharge_fill_of(max, max), 0.0);
        assert_eq!(crate::skeleton::recharge_fill_of(max / 2, max), 0.5);
        assert_eq!(crate::skeleton::recharge_fill_of(0, max), 1.0);
    }
    // ------------------------------------------------------- Last Stand local (spec 006, tâche 17)

    /// Joue `steps` pas sans aucune entrée : personne ne bouge.
    fn idle(host: &mut Host, steps: u32) {
        for _ in 0..steps {
            host.update(STEP, StepInput::default).unwrap();
        }
    }

    #[test]
    fn the_host_runs_a_last_stand_of_2_3_5_and_8_players() {
        for players in [2, 3, 5, 8] {
            let mut host = Host::default();
            assert!(host.start(start(ArenaId::TestArena)));
            assert!(host.last_stand().is_none());
            assert!(host.start(Start::last_stand(players)), "{players} players");
            assert_eq!(host.game_id(), Some(sb_replay::LAST_STAND_GAME_ID));
            assert!(host.last_stand().is_some() && host.sabre().is_none());
            assert_eq!(host.game().unwrap().player_count(), players);
            assert_eq!(host.sound_marks.len(), players);
            // L'arène est celle du Last Stand, lue dans le jeu : cadre de 1 676 x 943 px.
            let frame = crate::view::rect_to_px(host.game().unwrap().arena().frame);
            assert_eq!((frame.size.x, frame.size.y), (1676.0, 943.0));
            idle(&mut host, 30);
            let header = *host
                .lp()
                .unwrap()
                .recording()
                .unwrap()
                .replay()
                .unwrap()
                .header();
            assert_eq!(
                header.game,
                GameSetup::LastStand {
                    arena: sb_sim::LastStandArenaId::Flat
                }
            );
            assert_eq!(usize::from(header.players), players);
            // Les stickmen sont tous distincts, sur la plateforme (aucun présupposé de 2).
            let feet: Vec<_> = (0..players)
                .map(|slot| host.game().unwrap().view(slot).pos.x)
                .collect();
            let mut sorted = feet.clone();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), players, "{feet:?}");
        }
    }

    #[test]
    fn the_bridge_refuses_a_last_stand_outside_2_to_8_players() {
        for players in [0, 1, 9] {
            let mut host = Host::default();
            host.start(start(ArenaId::TestArena));
            let epoch = host.epoch();
            assert!(!host.start(Start::last_stand(players)), "{players}");
            let error = host.toggle_last_stand(players).unwrap_err();
            assert!(error.contains("de 2 à 8 joueurs"), "{error}");
            assert!(host.last_stand().is_none() && host.epoch() == epoch);
            assert_eq!(host.game().unwrap().step(), 0);
        }
    }

    #[test]
    fn f8_goes_to_a_local_last_stand_and_back_to_the_same_sandbox() {
        let mut host = Host::default();
        host.start(Start::sandbox(1, 3, ArenaId::TestTrack));
        let epoch = host.epoch();
        let message = host.toggle_last_stand(5).unwrap();
        assert!(
            message.contains("Last Stand") && message.contains('5'),
            "{message}"
        );
        assert!(host.last_stand().is_some() && host.epoch() != epoch);
        assert_eq!(host.game().unwrap().player_count(), 5);
        // F2 y est refusé, la partie n'est pas touchée.
        let epoch = host.epoch();
        assert!(host.switch_arena().unwrap_err().contains("Last Stand"));
        assert!(host.last_stand().is_some() && host.epoch() == epoch);
        // F8 revient au dernier bac à sable, sans tenir compte du nombre demandé.
        let message = host.toggle_last_stand(2).unwrap();
        assert!(message.contains("bac à sable"), "{message}");
        assert!(host.last_stand().is_none());
        assert_eq!(
            host.sandbox_arena(),
            sb_replay::arena_number(ArenaId::TestTrack)
        );
        assert_eq!(host.game().unwrap().player_count(), 1);
        // Sans partie jamais démarrée : F8 lance, F8 revient à l'arène de test.
        let mut empty = Host::default();
        empty.toggle_last_stand(8).unwrap();
        assert!(empty.last_stand().is_some());
        empty.toggle_last_stand(8).unwrap();
        assert!(empty.last_stand().is_none() && empty.sandbox_arena() == 0);
    }

    #[test]
    fn f8_is_ignored_during_a_playback_and_after_a_panic() {
        let dir = temp_dir("f8-playback");
        let mut host = Host::default();
        host.start(start(ArenaId::TestArena));
        play_and_save(&mut host, &dir, 30, 1);
        host.begin_playback(&dir).unwrap();
        let error = host.toggle_last_stand(8).unwrap_err();
        assert!(error.contains("relecture"), "{error}");
        assert!(host.is_replaying() && host.last_stand().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn f4_from_the_last_stand_starts_a_sabre_and_f8_from_the_sabre_a_last_stand() {
        let mut host = Host::default();
        host.toggle_last_stand(4).unwrap();
        host.toggle_sabre().unwrap();
        assert!(host.sabre().is_some() && host.last_stand().is_none());
        host.toggle_last_stand(4).unwrap();
        assert!(host.last_stand().is_some() && host.sabre().is_none());
    }

    #[test]
    fn only_player_one_gets_the_controls_at_the_last_stand() {
        let mut host = Host::default();
        host.toggle_last_stand(8).unwrap();
        let before: Vec<_> = (0..8).map(|s| host.game().unwrap().view(s).pos).collect();
        play(&mut host, 0, 60);
        let after: Vec<_> = (0..8).map(|s| host.game().unwrap().view(s).pos).collect();
        assert_ne!(before[0], after[0]);
        for slot in 1..8 {
            assert_eq!(before[slot], after[slot], "slot {slot}");
        }
    }

    #[test]
    fn the_display_of_a_game_with_strikes_keeps_the_strict_box() {
        let mut host = Host::default();
        assert!(!host.has_strikes());
        host.toggle_sabre().unwrap();
        assert!(host.has_strikes());
        host.start(start(ArenaId::TestArena));
        assert!(!host.has_strikes());
        host.toggle_last_stand(8).unwrap();
        assert!(host.has_strikes());
    }

    #[test]
    fn the_platform_and_the_band_are_read_from_the_view_during_a_step_of_the_platform() {
        use crate::last_stand_display::shown_platform;
        let mut host = Host::default();
        host.toggle_last_stand(8).unwrap();
        let platform = |host: &Host| {
            let view = host.last_stand().unwrap().platform_view();
            (shown_platform(&view, host.alpha()), view)
        };
        let (start_shown, _) = platform(&host);
        assert!(start_shown.bands.is_empty());
        // Avant l'annonce du premier palier : rien d'annoncé.
        idle(&mut host, 400);
        assert!(platform(&host).0.bands.is_empty());
        // Pendant l'annonce : la plateforme est entière, deux bandes disent ce qui disparaît.
        idle(&mut host, 150);
        let (announced, view) = platform(&host);
        assert_ne!(view.change_at, 0);
        assert_eq!(announced.body, start_shown.body);
        assert_eq!(announced.bands.len(), 2);
        // Après le palier : la plateforme est plus étroite, lue dans la vue (pas dans l'arène).
        idle(&mut host, 60);
        let (after, _) = platform(&host);
        assert!(after.body.size.x < start_shown.body.size.x);
        assert!(after.body.pos.x > start_shown.body.pos.x);
        assert!(host.game().unwrap().arena().solids.is_empty());
    }

    #[test]
    fn the_platform_around_the_first_shrink_follows_the_view_at_each_alpha() {
        use crate::last_stand_display::shown_platform;
        let mut host = Host::default();
        host.toggle_last_stand(8).unwrap();
        idle(&mut host, 599);
        let at = |host: &Host, alpha: f64| {
            shown_platform(&host.last_stand().unwrap().platform_view(), alpha)
        };
        // Pas 599 (alpha 0) : encore entière, les deux bandes annoncées.
        assert_eq!(host.game().unwrap().step(), 599);
        let full = at(&host, 0.0);
        assert_eq!((full.body.size.x, full.bands.len()), (1400.0, 2));
        // Pas 600 (alpha 0,5) : le palier a eu lieu, plus de bande ; rien à interpoler, la
        // plateforme n'est pas à mi-chemin.
        idle(&mut host, 1);
        assert_eq!(host.game().unwrap().step(), 600);
        let half = at(&host, 0.5);
        assert!(half.bands.is_empty() && half.body.size.x < full.body.size.x);
        assert_eq!(half.body, at(&host, 0.0).body);
        assert_eq!(half.body, at(&host, 1.0).body);
        // Pas 601 (alpha 1) : la même plateforme étroite.
        idle(&mut host, 1);
        assert_eq!(host.game().unwrap().step(), 601);
        let after = at(&host, 1.0);
        assert!(after.bands.is_empty());
        assert_eq!(after.body, half.body);
    }

    #[test]
    fn the_hud_shows_the_time_before_70_seconds_then_the_sudden_death() {
        use crate::last_stand_display::hud;
        let mut host = Host::default();
        host.toggle_last_stand(8).unwrap();
        let read = |host: &Host| {
            let game = host.last_stand().unwrap();
            let contenders: Vec<_> = (0..8).map(|s| game.contender_view(s)).collect();
            hud(&game.round_view(), &contenders)
        };
        assert_eq!(read(&host).clock, "1:10");
        assert_eq!(read(&host).in_play, "8 joueurs en jeu");
        idle(&mut host, 4199);
        let before = read(&host);
        assert_eq!(before.clock, "0:01");
        assert!(!before.sudden_death);
        idle(&mut host, 1);
        let after = read(&host);
        assert_eq!(after.clock, "MORT SUBITE");
        assert!(after.sudden_death && after.banner.is_empty());
    }

    #[test]
    fn the_slot_colours_are_the_eight_of_the_palette() {
        let hex: Vec<String> = crate::skeleton::PLAYER_COLORS
            .iter()
            .map(|c| format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2]))
            .collect();
        assert_eq!(
            hex,
            [
                "22D3EE", "3B82F6", "8B5CF6", "EC4899", "22C55E", "0EA5A4", "F98BC2", "C4B5FD"
            ]
        );
        // Aucune n'est dans les teintes du danger (rouge-orangé) ni de l'objectif (jaune).
        for [r, g, b] in crate::skeleton::PLAYER_COLORS {
            let warm = r > 200 && g < 200 && b < 100;
            let yellow = r > 200 && g > 180 && b < 120;
            assert!(!warm && !yellow, "{r} {g} {b}");
        }
    }

    #[test]
    fn a_local_last_stand_is_recorded_then_played_back_identically() {
        let dir = temp_dir("last-stand-e2e");
        let mut host = Host::default();
        host.toggle_last_stand(8).unwrap();
        let course = play_and_save(&mut host, &dir, 300, 1000);
        let file = replaying::latest_replay(&dir).unwrap().unwrap();
        let report = sb_replay::check_replay_bytes("last-stand", &std::fs::read(file).unwrap());
        assert_eq!(
            report.status,
            sb_replay::CheckStatus::Identical,
            "{}",
            report.text
        );

        let message = host.begin_playback(&dir).unwrap();
        assert!(message.contains("replay-"), "{message}");
        assert!(host.is_replaying() && host.last_stand().is_some());
        assert_eq!(host.sound_marks.len(), 8);
        assert_eq!(host.game().unwrap().player_count(), 8);
        let mut redone = Vec::new();
        for _ in 0..300 {
            host.update(STEP, StepInput::default).unwrap();
            let pos = host.game().unwrap().view(0).pos;
            redone.push((pos.x, pos.y));
        }
        assert_eq!(redone[..299], course[..299]);
        // La fin : partie neuve, du même jeu et du même nombre de joueurs, pas 0.
        assert!(!host.is_replaying());
        assert!(host.last_stand().is_some() && host.game().unwrap().step() == 0);
        assert_eq!(host.game().unwrap().player_count(), 8);
        assert!(host.take_event().contains("terminée"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod last_stand_online_tests;

#[cfg(test)]
mod last_stand_sound_tests;

#[cfg(test)]
mod rematch_tests;
#[cfg(test)]
pub use rematch_tests::{frame as play_rematch_frame, play_a_sabre_rematch};

/// Le tour des tests lourds, pour les autres modules (`last_stand_online_tests::alone`).
#[cfg(test)]
pub fn alone_for_tests() -> std::sync::MutexGuard<'static, ()> {
    last_stand_online_tests::alone()
}

#[cfg(test)]
mod hit_flash_tests;
