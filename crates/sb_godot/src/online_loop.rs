//! Boucle en ligne du pont (tâche 12a, ADR 0010 et 0011) : une `DuelSession` conduite à 60 pas par
//! seconde, à côté de la boucle locale de `game_loop.rs`, qu'elle ne remplace pas.
//!
//! Sans Godot, donc testable avec `cargo test` et le transport en mémoire. Rien ici ne décide
//! d'une règle de jeu, et aucun type de GGRS n'apparaît : tout passe par l'API de `sb_net`.
//!
//! Règles de l'appelant (ADR 0010), toutes tenues par `run_frame` :
//!
//! - à chaque image : `poll`, puis au plus le nombre de pas dus par l'horloge (5 au plus) ;
//! - tant que la session se synchronise, aucun pas et aucune lecture de l'entrée locale : les
//!   appuis restent en attente chez l'appelant ;
//! - l'entrée locale lue pour un `advance` que GGRS n'a pas pris (`input_taken` faux : fenêtre
//!   de prédiction pleine) est gardée et fusionnée avec la lecture suivante : un appui n'est ni
//!   perdu ni joué deux fois ;
//! - le conseil d'attente (`skip_frames`) retire autant de pas dus, sans `advance`, en gardant
//!   `poll` à chaque image ; ce qui reste du conseil est conservé d'une image à l'autre, même
//!   quand l'image s'arrête (fenêtre pleine) ;
//! - `take_confirmed` de la session est appelé après chaque `advance`, et ses pas vont tout de
//!   suite à l'enregistrement de la boucle (tâche 13, ADR 0011) : dès le pas 1, une fois chacun,
//!   dans l'ordre, y compris quand l'image s'arrête ensuite sur une erreur. Sans enregistrement
//!   (jamais attaché, ou arrêté sur une erreur), ils sont jetés : rien ne grossit sans borne.
//!   Seuls les tests demandent aussi une copie (`keep_confirmed`) ;
//! - un état final (`Disconnected`, `Desynchronized`, `Failed`) arrête la boucle sans panique : la
//!   session n'est plus appelée, l'état reste lisible, l'entrée locale continue d'être lue et
//!   jetée à chaque image (un appui fait après la fin ne doit pas partir dans la partie locale
//!   suivante). Toute panique d'un appel à la session (`poll`, `advance`, `status`...) ou de la
//!   lecture de l'entrée supprime la session (ADR 0002), comme en boucle locale.
//!
//! `waiting` : vrai si la dernière image n'a pas pu avancer alors qu'un pas était dû ou qu'elle
//! laissait passer des pas (synchronisation, fenêtre pleine, conseil d'attente non épuisé) ; faux
//! dès qu'un pas nouveau est simulé, et dans un état final.
//!
//! Interpolation : tant que la dernière image qui devait un pas n'en a simulé aucun de nouveau,
//! `alpha` reste à 1 : le jeu n'a pas bougé, l'affichage ne doit pas aller et venir d'un pas.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use sb_net::{ConfirmedStep, DuelSession, NetError, SessionStatus};
use sb_sim::{Button, MiniGame, StepInput};

use crate::game_loop::{StepError, panic_message};
use crate::online_texts::{self, GroupView};
use crate::recording::Recording;
use crate::rematch::{Ballot, KNOWN_AFTER, Vote};
use crate::smoothing::{Smoothing, Track, display_time};
use crate::view::{Px, StepClock};

/// Pas que l'horloge demandait et que la boucle n'a pas joués. La session ne les voit pas : ses
/// compteurs ne connaissent que les appels à `advance`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnplayedSteps {
    /// Passés sur conseil d'attente de GGRS.
    pub skipped: u64,
    /// Abandonnés dans l'image après un appel bloqué (fenêtre pleine), sans cet appel, que la
    /// session compte dans `blocked_calls`.
    pub dropped: u64,
}

/// Où en est la partie en ligne, sans type de GGRS.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnlineStatus {
    /// Poignée de main : rien n'avance, l'entrée locale n'est pas lue.
    Synchronizing,
    /// La partie avance.
    Running,
    /// L'emplacement `slot` ne répond plus ; forfait dans `remaining` s'il ne revient pas.
    Interrupted { slot: usize, remaining: Duration },
    /// L'emplacement `slot` est déclaré déconnecté : la partie est finie, sans erreur. Final.
    Disconnected { slot: usize },
    /// Les machines ont calculé des états différents : `step` est le premier pas contrôlé qui
    /// diffère (les pas depuis le contrôle précédent peuvent différer aussi). Final.
    Desynchronized { step: u32 },
    /// Erreur de la session ou du rollback, avec son message. Final.
    Failed(String),
}

impl OnlineStatus {
    /// La boucle ne reprendra pas.
    #[allow(dead_code)] // lu par le duel de la tâche 12b ; testé
    pub fn is_final(&self) -> bool {
        matches!(
            self,
            OnlineStatus::Disconnected { .. }
                | OnlineStatus::Desynchronized { .. }
                | OnlineStatus::Failed(_)
        )
    }
}

/// Ce que le traitement d'une image a fait.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OnlineFrame {
    /// Appels à `advance` qui ont simulé un pas nouveau.
    pub new_steps: u32,
    /// Pas rejoués après un chargement (rollback) pendant cette image.
    pub replayed: usize,
    /// Pas dus retirés par le conseil d'attente de GGRS.
    pub skipped: u32,
    /// Voir « waiting » dans la documentation du module.
    pub waiting: bool,
}

/// Positions (et pas de l'état) avant et après un appel.
type TrackPair = ((u32, Vec<Track>), (u32, Vec<Track>));

/// De quoi rejouer la partie : les mêmes joueurs, aux mêmes places, avec une autre graine. Passe
/// d'un match à sa revanche ; ce que `launch` garde (le client Steam) vit donc d'un match à l'autre.
pub struct Relaunch<G: MiniGame + 'static> {
    /// Graine du match en cours.
    pub seed: u64,
    /// Revanches déjà jouées : 0 au premier match.
    pub number: u32,
    /// Pas où ce jeu s'est terminé, `None` tant qu'il se joue.
    end_step: fn(&G) -> Option<u32>,
    /// Ouvre la session d'une revanche avec cette graine. L'ancienne est déjà fermée. Retient tout
    /// le reste du premier lancement : jeu et options, places, adresses ou client Steam.
    pub launch: Box<Launch<G>>,
}

type Launch<G> = dyn Fn(u64) -> Result<OnlineLoop<G>, String>;

impl<G: MiniGame + 'static> Relaunch<G> {
    pub fn new(
        seed: u64,
        end_step: fn(&G) -> Option<u32>,
        launch: impl Fn(u64) -> Result<OnlineLoop<G>, String> + 'static,
    ) -> Self {
        Self {
            seed,
            number: 0,
            end_step,
            launch: Box::new(launch),
        }
    }
}

/// Une session de duel, son horloge et ce qu'il faut pour la conduire correctement.
pub struct OnlineLoop<G: MiniGame + 'static> {
    /// Sans session après une panique.
    session: Option<DuelSession<G>>,
    pub clock: StepClock,
    /// Pas dus à laisser passer sans `advance` (conseil d'attente non encore épuisé).
    skip_left: u32,
    /// Entrée lue pour un `advance` que GGRS n'a pas pris, à redonner avec la suivante.
    held_back: Option<StepInput>,
    /// État lu à la dernière image (final : jamais relu).
    status: OnlineStatus,
    /// Ping lu à la dernière image.
    ping: Option<u32>,
    /// Joueurs de la partie, le joueur local compris : les textes de groupe commencent à
    /// `GROUP_MIN_PLAYERS`.
    players: usize,
    /// Lancée par `--duel` (`with_duel_texts`) : une autre partie en face se dit avec les mots du duel.
    duel: bool,
    /// Un pas a été demandé au jeu : la partie a commencé, même si ce pas a échoué.
    started: bool,
    /// Ce que la session dit de ses pairs, relu à chaque image d'un groupe (jamais au duel).
    group: Option<GroupView>,
    /// Message de la panique qui a supprimé la session.
    failure: Option<String>,
    /// Le dernier `advance` n'a pas fait de pas nouveau : fenêtre de prédiction pleine.
    blocked: bool,
    waiting: bool,
    /// L'interpolation est figée à 1 (voir le module).
    frozen: bool,
    /// L'enregistrement du duel : il ne reçoit que les pas confirmés (ADR 0008), jamais ceux du
    /// premier passage.
    recording: Option<Recording>,
    /// RÉSERVÉ AUX TESTS : garde aussi une copie des pas confirmés (sans borne) pour
    /// `take_confirmed` et `peek_confirmed`.
    keep: bool,
    /// Copie des pas confirmés, seulement si `keep`.
    confirmed: Vec<ConfirmedStep>,
    /// Dernier pas confirmé, 0 avant le premier : ce qui s'est passé jusque-là ne changera plus.
    confirmed_step: u32,
    replayed_total: u64,
    /// Pas dus et non joués depuis le début de la partie (relevé, ADR 0016).
    unplayed: UnplayedSteps,
    last_frame: OnlineFrame,
    /// Lit où sont les joueurs (affichage seulement) ; sans lui, aucun lissage.
    probe: Option<fn(&G) -> Vec<Track>>,
    /// Décalage d'affichage après les corrections (ADR 0011, section 2).
    smoothing: Smoothing,
    /// De quoi proposer une revanche ; sans lui, la boucle ne regarde jamais la fin du match.
    relaunch: Option<Relaunch<G>>,
    /// Le vote de la revanche, dès que la fin du match est confirmée. Le joueur n'envoie alors plus
    /// ses touches (`crate::rematch`).
    ballot: Option<Ballot>,
    /// Ce que le joueur local vote.
    vote: Option<Vote>,
    /// Entrées données à `advance` et dites prises ou non (tests de fidélité des entrées).
    #[cfg(test)]
    pub offered: Vec<(StepInput, bool)>,
}

impl<G: MiniGame + 'static> std::fmt::Debug for OnlineLoop<G> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OnlineLoop")
            .field("status", &self.status)
            .field("step", &self.game().map(MiniGame::step))
            .finish_non_exhaustive()
    }
}

impl<G: MiniGame + 'static> OnlineLoop<G> {
    pub fn new(session: DuelSession<G>) -> Self {
        let players = session.peers().len() + 1;
        // Lue dès la création : le premier affichage dit déjà « 0 sur N − 1 prêts ».
        let group =
            (players >= online_texts::GROUP_MIN_PLAYERS).then(|| group_view_of(&session, players));
        Self {
            session: Some(session),
            clock: StepClock::default(),
            skip_left: 0,
            held_back: None,
            status: OnlineStatus::Synchronizing,
            ping: None,
            players,
            duel: false,
            started: false,
            group,
            failure: None,
            blocked: false,
            waiting: false,
            frozen: false,
            recording: None,
            keep: false,
            confirmed: Vec::new(),
            confirmed_step: 0,
            replayed_total: 0,
            unplayed: UnplayedSteps::default(),
            last_frame: OnlineFrame::default(),
            probe: None,
            smoothing: Smoothing::default(),
            relaunch: None,
            ballot: None,
            vote: None,
            #[cfg(test)]
            offered: Vec::new(),
        }
    }

    /// Attache l'enregistrement du duel (à son pas 0) : tous les pas confirmés, dès le pas 1.
    pub fn with_recording(mut self, recording: Recording) -> Self {
        self.recording = Some(recording);
        self
    }

    /// La partie peut se rejouer : à la fin du match, un vote s'ouvre (`crate::rematch`).
    pub fn with_relaunch(mut self, relaunch: Relaunch<G>) -> Self {
        self.relaunch = Some(relaunch);
        self
    }

    /// Prend de quoi ouvrir la revanche, avant de fermer cette boucle.
    pub fn take_relaunch(&mut self) -> Option<Relaunch<G>> {
        self.relaunch.take()
    }

    /// Graine du match, `None` si la partie ne peut pas se rejouer.
    pub fn seed(&self) -> Option<u64> {
        self.relaunch.as_ref().map(|relaunch| relaunch.seed)
    }

    /// Le vote de la revanche, une fois la fin du match confirmée.
    pub fn ballot(&self) -> Option<&Ballot> {
        self.ballot.as_ref()
    }

    /// Ce que le joueur local vote.
    pub fn vote(&self) -> Option<Vote> {
        self.vote
    }

    /// Le vote à envoyer à partir du prochain pas. Sans effet avant la fin confirmée.
    pub fn set_vote(&mut self, vote: Vote) {
        self.vote = Some(vote);
    }

    /// Les joueurs qui manquent : partis, muets, pas encore synchronisés, ou attendus.
    pub fn absent_slots(&self) -> Vec<usize> {
        let Some(session) = &self.session else {
            return Vec::new();
        };
        [
            session.disconnected().to_vec(),
            session.sync_progress().missing,
            session.interrupted(),
            session.waiting_for(),
        ]
        .into_iter()
        .find(|slots| !slots.is_empty())
        .unwrap_or_default()
    }

    /// La partie est un duel (`--duel`), pas un groupe de 2 (`--room`) : le refus d'une autre partie
    /// parle de « votre adversaire » (`online_texts::duel_other_match_text`).
    pub fn with_duel_texts(mut self) -> Self {
        self.duel = true;
        self
    }

    /// Active le lissage des corrections : `probe` lit la position de chaque joueur dans le jeu.
    /// Sans lui l'affichage ne reçoit jamais de décalage.
    pub fn with_smoothing(mut self, probe: fn(&G) -> Vec<Track>) -> Self {
        self.probe = Some(probe);
        self
    }

    /// Décalage d'affichage du joueur `slot`, en px, à ajouter à sa position interpolée (zéro
    /// sans correction, sans sonde, ou sans jeu). Lecture seule : ne touche ni le jeu ni la
    /// session.
    pub fn display_offset(&self, slot: usize) -> Px {
        match self.game() {
            Some(game) => self
                .smoothing
                .offset(slot, display_time(game.step(), self.alpha())),
            None => Px { x: 0.0, y: 0.0 },
        }
    }

    /// L'enregistrement du duel, s'il y en a un.
    pub fn recording(&self) -> Option<&Recording> {
        self.recording.as_ref()
    }

    /// RÉSERVÉ AUX TESTS : arrête l'enregistrement après le pas `step`.
    pub fn stop_recording_after(&mut self, step: u32) {
        if let Some(recording) = self.recording.as_mut() {
            recording.stop_after(step);
        }
    }

    /// RÉSERVÉ AUX TESTS : garde une copie sans borne des pas confirmés, lue par
    /// `take_confirmed` et `peek_confirmed`.
    pub fn keep_confirmed(&mut self, keep: bool) {
        self.keep = keep;
    }

    pub fn keeps_confirmed(&self) -> bool {
        self.keep
    }

    /// Le jeu de la session, après le dernier pas simulé (prédictions et pas rejoués compris) :
    /// c'est ce que l'affichage lit. `None` après une panique.
    pub fn game(&self) -> Option<&G> {
        self.session.as_ref().map(DuelSession::game)
    }

    /// Compteurs de la session (spec 006, critère 27), `None` après une panique. Lecture seule.
    pub fn counters(&self) -> Option<sb_net::SessionCounters> {
        self.session.as_ref().map(DuelSession::counters)
    }

    /// Emplacement du joueur local.
    pub fn local_slot(&self) -> Option<usize> {
        self.session.as_ref().map(DuelSession::local_slot)
    }

    /// Aller-retour mesuré par GGRS, lu à la dernière image. Peut valoir 0 avant la première
    /// mesure (ADR 0010) : voir `online_texts::ping_text`.
    pub fn ping_ms(&self) -> Option<u32> {
        self.ping
    }

    /// Joueurs de la partie, le joueur local compris.
    #[allow(dead_code)] // lu par les tests du lancement (`room.rs`)
    pub fn players(&self) -> usize {
        self.players
    }

    /// Ce que la session dit de ses pairs à la dernière image : seulement à partir de
    /// `GROUP_MIN_PLAYERS` joueurs, `None` au duel et avant la première image.
    pub fn group_view(&self) -> Option<&GroupView> {
        self.group.as_ref()
    }

    /// Message de la panique qui a supprimé la session.
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// Voir « waiting » dans la documentation du module.
    pub fn waiting(&self) -> bool {
        self.waiting
    }

    /// L'état de la partie à la dernière image. Sans session (panique) : `Failed`.
    pub fn status(&self) -> OnlineStatus {
        self.status.clone()
    }

    /// La partie s'est arrêtée sur une erreur sans qu'aucun pas ait été demandé au jeu (spec 003,
    /// critère 58) : autre version, autre partie, échéance de la poignée de main, ou panique pendant
    /// celle-ci. Le texte est celui de `failure`.
    pub fn refused(&self) -> bool {
        !self.started && matches!(self.status, OnlineStatus::Failed(_))
    }

    /// Avancement dans le pas affiché : 1 tant que l'interpolation est figée.
    pub fn alpha(&self) -> f64 {
        if self.frozen { 1.0 } else { self.clock.alpha() }
    }

    /// RÉSERVÉ AUX TESTS (`keep_confirmed`) : la copie des pas confirmés depuis le dernier appel,
    /// dans l'ordre et sans trou. Vide sans `keep_confirmed`.
    #[allow(dead_code)] // lu par les tests ; la boucle elle-même enregistre
    pub fn take_confirmed(&mut self) -> Vec<ConfirmedStep> {
        std::mem::take(&mut self.confirmed)
    }

    /// RÉSERVÉ AUX TESTS : la copie des pas confirmés non prise, sans la consommer.
    pub fn peek_confirmed(&self) -> &[ConfirmedStep] {
        &self.confirmed
    }

    /// Dernier pas confirmé, 0 avant le premier.
    pub fn confirmed_step(&self) -> u32 {
        self.confirmed_step
    }

    /// Pas dus et non joués depuis le début de la partie.
    pub fn unplayed(&self) -> UnplayedSteps {
        self.unplayed
    }

    /// Pas rejoués depuis le début de la partie, toutes images confondues.
    pub fn replayed_total(&self) -> u64 {
        self.replayed_total
    }

    /// Ce que la dernière image a fait.
    #[allow(dead_code)] // lu par les tests
    pub fn last_frame(&self) -> &OnlineFrame {
        &self.last_frame
    }

    /// Traite une image affichée de `dt` secondes. `next_input` lit l'entrée locale (appuis
    /// vidés à la lecture) ; elle n'est appelée que pour un `advance`, jamais pendant la
    /// synchronisation ni pour une image sans pas dû, et une fois par image dans un état final
    /// (lecture jetée).
    ///
    /// `Err(Panicked)` : le jeu, `poll` ou la lecture de l'entrée a paniqué, la session est
    /// supprimée. `Err(Stopped)` : il n'y a plus de session. Un état final n'est pas une erreur :
    /// l'appel rend une image vide et `status` le dit.
    pub fn run_frame(
        &mut self,
        dt: f64,
        mut next_input: impl FnMut() -> StepInput,
    ) -> Result<OnlineFrame, StepError> {
        if self.session.is_none() {
            return Err(StepError::Stopped);
        }
        let mut frame = OnlineFrame::default();
        if self.status.is_final() {
            // Fin du duel : la lecture continue, son résultat est jeté.
            self.read(&mut next_input)?;
            self.last_frame = frame.clone();
            return Ok(frame);
        }
        let skip = self.guarded(|session| {
            session.poll();
            session.skip_frames()
        })?;
        self.skip_left = self.skip_left.max(skip);
        self.refresh(None)?;
        let due = if self.status.is_final() {
            0
        } else {
            self.clock.push(dt)
        };
        for done in 0..due {
            if self.status.is_final() || self.status == OnlineStatus::Synchronizing {
                break;
            }
            if self.skip_left > 0 {
                self.skip_left -= 1;
                frame.skipped += 1;
                self.unplayed.skipped += 1;
                continue;
            }
            // Avant l'entrée et l'appel : un premier pas qui échoue est une erreur en cours de jeu.
            // `Interrupted` ne suffit pas : dans un groupe, un joueur déjà synchronisé peut se taire
            // alors qu'un autre manque encore, et aucun pas n'est possible.
            if !self.started {
                self.started =
                    self.guarded(|session| session.sync_progress().missing.is_empty())?;
            }
            let fresh = self.read(&mut next_input)?;
            let input = match (self.held_back.take(), &self.ballot) {
                // Match fini : le vote, ou rien. Les touches du joueur ne partent plus.
                (_, Some(_)) => self.vote.map_or_else(StepInput::default, Vote::input),
                (Some(old), None) => merge(old, fresh),
                (None, None) => fresh,
            };
            let probe = self.probe;
            // La sonde des positions est dans la zone gardée : une panique la supprime aussi.
            let (advance, confirmed, skip, tracks) = self.guarded(|session| {
                let look = |s: &DuelSession<G>| probe.map(|p| (s.game().step(), p(s.game())));
                let before = look(session);
                let advance = session.advance(input);
                let skip = session.skip_frames();
                let after = match &advance {
                    Ok(a) if a.replayed > 0 => look(session),
                    _ => None,
                };
                // Après chaque `advance`, même sans enregistrement : sinon le journal grossit.
                // En dernier : une panique de ce qui précède ne perd pas des pas déjà pris.
                let confirmed = session.take_confirmed();
                (advance, confirmed, skip, before.zip(after))
            })?;
            self.count_votes(&confirmed);
            self.record(confirmed);
            self.skip_left = self.skip_left.max(skip);
            match advance {
                Ok(advance) => {
                    #[cfg(test)]
                    self.offered.push((input, advance.input_taken));
                    if !advance.input_taken {
                        self.held_back = Some(input);
                    }
                    frame.new_steps += u32::from(advance.new_step);
                    frame.replayed += advance.replayed;
                    self.replayed_total += advance.replayed as u64;
                    self.blocked = !advance.new_step;
                    if advance.replayed > 0 {
                        self.smooth(tracks, advance.new_step);
                    }
                    self.refresh(None)?;
                    // Sans pas nouveau (fenêtre pleine, ou fin), un autre appel serait la même
                    // image : le retard est abandonné, comme en boucle locale.
                    if !advance.new_step {
                        // Fin de la partie : ces pas ne sont dus à personne.
                        if !self.status.is_final() {
                            self.unplayed.dropped += u64::from(due - done - 1);
                        }
                        break;
                    }
                }
                Err(error) => {
                    self.refresh(Some(error))?;
                    break;
                }
            }
        }
        if due > 0 {
            self.frozen = frame.new_steps == 0;
        }
        if self.status.is_final() {
            self.frozen = true;
            // Figée pour toujours, l'interpolation laisserait un décalage en cours à l'écran.
            self.smoothing = Smoothing::default();
        }
        self.waiting = !self.status.is_final()
            && (self.status == OnlineStatus::Synchronizing || self.skip_left > 0 || self.blocked);
        frame.waiting = self.waiting;
        self.last_frame = frame.clone();
        Ok(frame)
    }

    /// Un appel a rejoué des pas : l'écart avec ce qu'on montrait devient un décalage (ADR 0011).
    /// `tracks` : positions (et pas) avant et après l'appel. Rien n'est changé dans le jeu : le
    /// décalage ne sert qu'au dessin.
    fn smooth(&mut self, tracks: Option<TrackPair>, new_step: bool) {
        let Some(((step, before), (now, after))) = tracks else {
            return;
        };
        // Un pas nouveau par appel : sans cela l'état ne se compare pas au pas montré.
        if now != step + u32::from(new_step) {
            return;
        }
        self.smoothing.correct(step, new_step, &before, &after);
    }

    /// Ouvre le vote quand la fin du match est confirmée, puis le dépouille. L'enregistrement
    /// s'arrête juste avant le premier pas où un vote compte : le même sur chaque machine.
    fn count_votes(&mut self, steps: &[ConfirmedStep]) {
        let Some(relaunch) = &self.relaunch else {
            return;
        };
        if self.ballot.is_none() {
            let confirmed = steps.last().map_or(self.confirmed_step, |last| last.step);
            let end = self.game().and_then(relaunch.end_step);
            let Some(end) = end.filter(|&end| end <= confirmed) else {
                return;
            };
            self.ballot = Some(Ballot::new(end, self.players));
            if let Some(recording) = self.recording.as_mut() {
                recording.stop_after(end + KNOWN_AFTER - 1);
            }
        }
        if let Some(ballot) = self.ballot.as_mut() {
            for step in steps {
                ballot.read(step);
            }
        }
    }

    /// Donne les pas confirmés pris à l'enregistrement (ils sont jetés s'il n'y en a pas), et
    /// à la copie des tests. Appelé avant tout ce qui peut arrêter l'image : pas de trou.
    fn record(&mut self, steps: Vec<ConfirmedStep>) {
        if let Some(last) = steps.last() {
            self.confirmed_step = last.step;
        }
        if let Some(recording) = self.recording.as_mut() {
            for step in &steps {
                recording.record(step.step, &step.inputs, step.checksum);
            }
        }
        if self.keep {
            self.confirmed.extend(steps);
        }
    }

    /// Lit l'entrée locale, gardée comme le pas : une panique supprime la session.
    fn read(&mut self, next_input: &mut impl FnMut() -> StepInput) -> Result<StepInput, StepError> {
        match catch_unwind(AssertUnwindSafe(next_input)) {
            Ok(input) => Ok(input),
            Err(payload) => Err(self.abort(panic_message(payload.as_ref()))),
        }
    }

    /// Un appel à la session, gardé : une panique la supprime (elle serait à moitié modifiée).
    fn guarded<R>(&mut self, call: impl FnOnce(&mut DuelSession<G>) -> R) -> Result<R, StepError> {
        let Some(session) = self.session.as_mut() else {
            return Err(StepError::Stopped);
        };
        match catch_unwind(AssertUnwindSafe(|| call(session))) {
            Ok(result) => Ok(result),
            Err(payload) => Err(self.abort(panic_message(payload.as_ref()))),
        }
    }

    /// Relit l'état de la session. `error` : ce que `advance` vient de rendre, pour le message
    /// (et le pas) d'un état final.
    fn refresh(&mut self, error: Option<NetError>) -> Result<(), StepError> {
        let players = self.players;
        let (status, ping, group, stopped) = self.guarded(|session| {
            let group = (players >= online_texts::GROUP_MIN_PLAYERS)
                .then(|| group_view_of(session, players));
            (
                session.status(),
                session.ping_ms(),
                group,
                session.failure().cloned(),
            )
        })?;
        // `poll` arrête la session (échéance de synchronisation, autre partie) sans rendre
        // d'erreur : la session la garde.
        let error = error.or(stopped);
        self.ping = ping;
        self.group = group;
        self.status = match status {
            SessionStatus::Disconnected { slot } => OnlineStatus::Disconnected { slot },
            SessionStatus::Desynchronized => OnlineStatus::Desynchronized {
                step: match error {
                    Some(NetError::Desync { step }) => step,
                    _ => 0,
                },
            },
            SessionStatus::Failed => OnlineStatus::Failed(match error {
                Some(NetError::OtherMatch { others }) if self.duel => {
                    online_texts::duel_other_match_text(&others)
                }
                Some(e) => online_texts::net_error_text_for(&e, players),
                None => "la session est arrêtée".to_owned(),
            }),
            other => convert(other),
        };
        if self.status.is_final() {
            self.held_back = None;
            self.ping = None;
            // Désynchronisation ou erreur de session : l'écran d'erreur, comme pour une panique.
            if self.failure.is_none() {
                self.failure =
                    online_texts::error_text_for(&self.status, players, self.duel, self.started);
            }
        }
        Ok(())
    }

    /// Supprime la session après une panique : plus de jeu, un message jamais vide.
    fn abort(&mut self, message: String) -> StepError {
        let message = if message.trim().is_empty() {
            "panic without a message".to_owned()
        } else {
            message
        };
        self.session = None;
        self.held_back = None;
        self.ping = None;
        self.waiting = false;
        self.frozen = true;
        // Avant le premier pas, c'est un refus : le joueur lit une phrase, la console le détail.
        self.failure = Some(if self.started {
            message.clone()
        } else {
            online_texts::sync_panic_text(self.duel)
        });
        self.status = OnlineStatus::Failed(message.clone());
        StepError::Panicked(message)
    }

    /// RÉSERVÉ AUX TESTS DE GODOT (`debug_provoke_panic`) : fait paniquer la session par le chemin
    /// gardé normal.
    pub fn provoke_panic(&mut self) -> StepError {
        match self.guarded(|_| panic!("debug_provoke_panic")) {
            Err(error) => error,
            Ok(()) => StepError::Stopped,
        }
    }

    /// Conseil d'attente donné à la main, pour les tests.
    #[cfg(test)]
    pub fn give_skip_advice(&mut self, frames: u32) {
        self.skip_left = self.skip_left.max(frames);
    }

    #[cfg(test)]
    pub fn session_mut(&mut self) -> Option<&mut DuelSession<G>> {
        self.session.as_mut()
    }
}

/// Ce que la session d'un groupe dit de ses pairs (lecture seule).
fn group_view_of<G: MiniGame + 'static>(session: &DuelSession<G>, players: usize) -> GroupView {
    GroupView {
        players,
        sync: session.sync_progress(),
        peers: session.peers(),
        waiting_for: session.waiting_for(),
        interrupted: session.interrupted(),
        disconnected: session.disconnected().to_vec(),
    }
}

fn convert(status: SessionStatus) -> OnlineStatus {
    match status {
        SessionStatus::Synchronizing => OnlineStatus::Synchronizing,
        SessionStatus::Running => OnlineStatus::Running,
        SessionStatus::Interrupted { slot, remaining } => {
            OnlineStatus::Interrupted { slot, remaining }
        }
        SessionStatus::Disconnected { slot } => OnlineStatus::Disconnected { slot },
        SessionStatus::Desynchronized => OnlineStatus::Desynchronized { step: 0 },
        SessionStatus::Failed => OnlineStatus::Failed("session failed".to_owned()),
    }
}

/// Entrée gardée (`old`) et entrée lue ensuite (`new`) en une seule : un appui de l'une reste un
/// appui, le reste (tenu, directions) est celui de la lecture la plus récente.
fn merge(old: StepInput, new: StepInput) -> StepInput {
    let button = |old: Button, new: Button| Button {
        pressed: old.pressed || new.pressed,
        held: new.held,
    };
    StepInput {
        direction: new.direction,
        jump: button(old.jump, new.jump),
        action: button(old.action, new.action),
        defense: button(old.defense, new.defense),
        parry: button(old.parry, new.parry),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::Host;
    use crate::input::{Control, InputAccumulator, binding};
    use crate::smoothing::{SMOOTHING_MAX_PX, Track};
    use sb_net::transport::memory::{Cut, LinkSettings, MemoryLink};
    use sb_net::{DuelSettings, INPUT_DELAY, PeerId};
    use sb_replay::{
        CheckStatus, DEFAULT_CHECKPOINT_INTERVAL, Game, GameSetup, Header, check_replay_bytes,
    };
    use sb_sim::Sabre;
    use std::time::Instant;

    const STEP: f64 = 1.0 / 60.0;
    const DEADLINE: Duration = Duration::from_secs(30);

    /// Jeu de test à défauts voulus, pour les fautes que le Sabre ne fait pas.
    #[derive(Clone)]
    struct Odd {
        step: u32,
        kind: Fault,
    }

    #[derive(Clone, Copy)]
    enum Fault {
        /// Panique au pas demandé.
        Panic(u32),
        /// Somme décalée : deux machines qui ne s'accordent pas.
        Skew(u64),
        /// Le pas demandé ne compte pas : le rollback le refuse.
        Stuck(u32),
    }

    impl MiniGame for Odd {
        fn advance(&mut self, _inputs: &[StepInput]) {
            let next = self.step + 1;
            match self.kind {
                Fault::Panic(at) => assert!(next != at, "boom at step {next}"),
                Fault::Stuck(at) if next == at => return,
                Fault::Skew(_) | Fault::Stuck(_) => {}
            }
            self.step = next;
        }
        fn step(&self) -> u32 {
            self.step
        }
        fn checksum(&self) -> u64 {
            let bias = match self.kind {
                Fault::Skew(bias) => bias,
                _ => 0,
            };
            u64::from(self.step) + bias
        }
        fn ranking(&self) -> Vec<u8> {
            Vec::new()
        }
    }

    fn odd(kind: Fault) -> Odd {
        Odd { step: 0, kind }
    }

    /// Deux hôtes du même jeu dans le même processus, reliés par le transport en mémoire. Un
    /// tour : une image pour chaque hôte choisi.
    struct Pair<G: MiniGame + Clone + 'static> {
        link: MemoryLink,
        loops: [OnlineLoop<G>; 2],
        acc: [InputAccumulator; 2],
        confirmed: [Vec<ConfirmedStep>; 2],
        replayed: [usize; 2],
        skipped: [u32; 2],
        waited: [u32; 2],
        /// Chaque entrée lue par chaque hôte, dans l'ordre.
        reads: [Vec<StepInput>; 2],
    }

    fn pair_of<G: MiniGame + Clone + 'static>(
        games: [G; 2],
        link: LinkSettings,
        duel: DuelSettings,
    ) -> Pair<G> {
        let ids = [PeerId(0), PeerId(1)];
        let (link, a, b) = MemoryLink::new(ids, link, 7);
        let mut sockets = [Some(a), Some(b)];
        let mut games = games.map(Some);
        let loops = [0, 1].map(|slot| {
            let session = DuelSession::new(
                games[slot].take().unwrap(),
                2,
                slot,
                &[(1 - slot, ids[1 - slot])],
                sockets[slot].take().unwrap(),
                duel,
            )
            .unwrap();
            let mut online = OnlineLoop::new(session).with_recording(sabre_recording());
            online.keep_confirmed(true);
            online
        });
        Pair {
            link,
            loops,
            acc: Default::default(),
            confirmed: Default::default(),
            replayed: [0; 2],
            skipped: [0; 2],
            waited: [0; 2],
            reads: Default::default(),
        }
    }

    fn sabre_recording() -> Recording {
        Recording::new(Header {
            game: GameSetup::Sabre {
                arena: sb_sim::SabreArenaId::Flat,
            },
            players: 2,
            seed: 1,
            checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
        })
        .unwrap()
    }

    fn sabre_pair(link: LinkSettings, duel: DuelSettings) -> Pair<Game> {
        pair_of([0, 1].map(|_| Game::Sabre(Sabre::new(2, 1))), link, duel)
    }

    impl<G: MiniGame + Clone + 'static> Pair<G> {
        /// Une image de `dt[slot]` secondes pour chaque hôte de `who`, puis la fin du tour.
        fn tour_dt(
            &mut self,
            who: [bool; 2],
            dt: [f64; 2],
        ) -> [Option<Result<OnlineFrame, StepError>>; 2] {
            let mut out = [None, None];
            for slot in 0..2 {
                if !who[slot] {
                    continue;
                }
                let acc = &mut self.acc[slot];
                let reads = &mut self.reads[slot];
                let result = self.loops[slot].run_frame(dt[slot], || {
                    let input = acc.take_step();
                    reads.push(input);
                    input
                });
                self.confirmed[slot].extend(self.loops[slot].take_confirmed());
                if let Ok(frame) = &result {
                    self.replayed[slot] += frame.replayed;
                    self.skipped[slot] += frame.skipped;
                    self.waited[slot] += u32::from(frame.waiting);
                }
                out[slot] = Some(result);
            }
            self.link.next_tour();
            out
        }

        fn tour(&mut self, who: [bool; 2]) -> [Option<OnlineFrame>; 2] {
            self.tour_dt(who, [STEP; 2])
                .map(|result| result.map(|frame| frame.expect("no panic")))
        }

        fn run(&mut self, tours: usize) {
            for _ in 0..tours {
                self.tour([true; 2]);
            }
        }

        /// Tours jusqu'à ce que `done` soit vrai, avec un peu de temps réel entre deux.
        fn run_until(&mut self, what: &str, mut done: impl FnMut(&Self) -> bool) {
            let start = Instant::now();
            while !done(self) {
                self.tour_dt([true; 2], [STEP; 2]);
                std::thread::sleep(Duration::from_millis(1));
                assert!(start.elapsed() < DEADLINE, "{what}");
            }
        }

        /// Les entrées de l'emplacement `slot`, pas confirmés après le délai d'entrée, sont
        /// exactement les entrées prises par GGRS, dans l'ordre ; et chaque appui lu est dans
        /// une entrée prise, une seule fois (critère 33).
        fn assert_inputs_faithful(&self, slot: usize) {
            let looped = &self.loops[slot];
            assert_eq!(looped.offered.len(), self.reads[slot].len());
            let mut carries = [Button::default(); 4];
            let mut taken = Vec::new();
            for (read, (offered, was_taken)) in self.reads[slot].iter().zip(&looped.offered) {
                let buttons = |i: &StepInput| [i.jump, i.action, i.defense, i.parry];
                for (c, b) in carries.iter_mut().zip(buttons(read)) {
                    c.pressed |= b.pressed;
                }
                let want = buttons(offered);
                for i in 0..4 {
                    assert_eq!(want[i].pressed, carries[i].pressed, "pressed kept once");
                    assert_eq!(want[i].held, buttons(read)[i].held);
                }
                assert_eq!(offered.direction, read.direction);
                if *was_taken {
                    taken.push(*offered);
                    carries = [Button::default(); 4];
                }
            }
            let confirmed = &self.confirmed[slot];
            assert!(confirmed.len() > INPUT_DELAY);
            for step in confirmed.iter().take(INPUT_DELAY) {
                assert_eq!(
                    step.inputs[slot],
                    StepInput::default(),
                    "empty first inputs"
                );
            }
            for (i, step) in confirmed.iter().skip(INPUT_DELAY).enumerate() {
                assert_eq!(step.inputs[slot], taken[i], "step {}", step.step);
            }
        }
    }

    /// La partie jouée d'une traite avec les entrées confirmées d'un hôte : mêmes sommes.
    fn assert_straight_game(confirmed: &[ConfirmedStep]) {
        let mut game = Game::Sabre(Sabre::new(2, 1));
        for step in confirmed {
            game.advance(&step.inputs);
            assert_eq!(game.step(), step.step);
            assert_eq!(game.checksum(), step.checksum, "step {}", step.step);
        }
    }

    fn presses(confirmed: &[ConfirmedStep], slot: usize) -> usize {
        confirmed
            .iter()
            .filter(|s| s.inputs[slot].jump.pressed)
            .count()
    }

    fn script(pair: &mut Pair<Game>, t: usize) {
        for (slot, acc) in pair.acc.iter_mut().enumerate() {
            let right = (t / 17 + slot).is_multiple_of(2);
            acc.set(Control::Right, binding::DIRECTION_KEYS, right);
            acc.set(Control::Left, binding::DIRECTION_KEYS, !right);
            acc.set(Control::Jump, binding::SPACE, (t + 7 * slot) % 23 < 2);
            acc.set(
                Control::Action,
                binding::MOUSE_LEFT,
                (t + 5 * slot) % 31 < 3,
            );
            acc.set(Control::Parry, binding::MOUSE_RIGHT, (t + slot) % 41 < 4);
            acc.set(Control::Defense, binding::SHIFT, (t + 3 * slot) % 53 < 2);
        }
    }

    #[test]
    fn two_hosts_with_delay_play_the_same_game_as_a_straight_one() {
        let mut pair = sabre_pair(
            LinkSettings {
                delay_tours: 2,
                jitter_tours: 2,
                loss_percent: 5,
            },
            DuelSettings::default(),
        );
        for t in 0..400 {
            script(&mut pair, t);
            pair.tour([true; 2]);
        }
        assert!(
            pair.replayed.iter().sum::<usize>() > 0,
            "rollbacks happened"
        );
        assert_eq!(
            pair.loops
                .iter()
                .map(OnlineLoop::replayed_total)
                .sum::<u64>() as usize,
            pair.replayed.iter().sum::<usize>()
        );
        let (a, b) = (&pair.confirmed[0], &pair.confirmed[1]);
        assert!(a.len() > 250 && b.len() > 250, "{} {}", a.len(), b.len());
        let common = a.len().min(b.len());
        assert_eq!(a[..common], b[..common], "both machines confirmed the same");
        assert!(a.iter().enumerate().all(|(i, s)| s.step as usize == i + 1));
        assert_straight_game(a);
        assert_straight_game(b);
        // Les entrées lues, une par une, sont celles que le jeu a reçues (trois boutons).
        pair.assert_inputs_faithful(0);
        pair.assert_inputs_faithful(1);
        let presses_read: usize = pair.reads[0].iter().filter(|r| r.action.pressed).count();
        assert!(presses_read > 0);
        // L'affichage lit le jeu de la session, qui a avancé pendant les pas rejoués.
        for slot in 0..2 {
            let game = pair.loops[slot].game().unwrap();
            assert!(game.step() as usize >= pair.confirmed[slot].len());
        }
        assert_eq!(pair.loops[0].local_slot(), Some(0));
        assert_eq!(pair.loops[1].local_slot(), Some(1));
        assert_eq!(pair.loops[0].status(), OnlineStatus::Running);
        assert!(!pair.loops[0].waiting());
    }

    #[test]
    fn nothing_is_read_or_simulated_while_synchronizing_and_the_press_waits() {
        let mut pair = sabre_pair(LinkSettings::default(), DuelSettings::default());
        pair.acc[0].set(Control::Jump, binding::SPACE, true);
        // Seul l'hôte 0 tourne : la poignée de main ne peut pas finir.
        for _ in 0..20 {
            let [frame, _] = pair.tour([true, false]);
            assert!(frame.unwrap().waiting);
        }
        assert!(pair.reads[0].is_empty(), "the local input was never read");
        assert_eq!(pair.loops[0].status(), OnlineStatus::Synchronizing);
        assert!(pair.loops[0].waiting());
        // Une image sans pas dû garde l'attente : la synchronisation dure.
        let frame = pair.loops[0].run_frame(0.001, StepInput::default).unwrap();
        assert!(frame.waiting && pair.loops[0].waiting());
        assert_eq!(pair.loops[0].game().unwrap().step(), 0);
        pair.acc[0].set(Control::Jump, binding::SPACE, false);
        pair.run(80);
        assert_eq!(pair.loops[0].status(), OnlineStatus::Running);
        assert!(!pair.loops[0].waiting(), "a new step ends the wait");
        assert_eq!(presses(&pair.confirmed[0], 0), 1, "the press played once");
        assert_eq!(presses(&pair.confirmed[1], 0), 1);
    }

    #[test]
    fn a_press_made_while_the_window_is_full_is_taken_once() {
        let mut pair = sabre_pair(LinkSettings::default(), DuelSettings::default());
        pair.run(30);
        pair.link.set_cut(Cut::Both);
        pair.run(25);
        assert!(pair.waited.iter().all(|&w| w > 0), "windows are full");
        assert!(pair.loops[0].waiting());
        let frozen = pair.loops[0].game().unwrap().step();
        pair.run(3);
        assert_eq!(pair.loops[0].game().unwrap().step(), frozen, "no step");
        // L'appui arrive, et la touche est relâchée, pendant que la fenêtre est pleine.
        pair.acc[0].set(Control::Jump, binding::SPACE, true);
        pair.acc[1].set(Control::Action, binding::MOUSE_LEFT, true);
        pair.run(2);
        pair.acc[0].set(Control::Jump, binding::SPACE, false);
        pair.acc[1].set(Control::Action, binding::MOUSE_LEFT, false);
        pair.run(3);
        pair.link.set_cut(Cut::None);
        // GGRS ne renvoie, fenêtre pleine, que toutes les 200 ms : il faut du temps réel.
        pair.run_until("the game never resumed", |p| {
            p.confirmed[0].len() >= 100 && p.confirmed[1].len() >= 100
        });
        assert_eq!(
            presses(&pair.confirmed[0], 0),
            1,
            "neither lost nor doubled"
        );
        assert_eq!(presses(&pair.confirmed[1], 0), 1);
        let acted = pair.confirmed[0]
            .iter()
            .filter(|s| s.inputs[1].action.pressed)
            .count();
        assert_eq!(acted, 1);
        let (a, b) = (&pair.confirmed[0], &pair.confirmed[1]);
        assert_eq!(a[..100], b[..100]);
        assert_straight_game(a);
        pair.assert_inputs_faithful(0);
        pair.assert_inputs_faithful(1);
    }

    #[test]
    fn the_wait_advice_lets_steps_pass_without_advancing() {
        let mut pair = sabre_pair(LinkSettings::default(), DuelSettings::default());
        pair.run(120);
        pair.skipped = [0; 2];
        // L'hôte 1 se fige, l'hôte 0 remplit sa fenêtre seul.
        for _ in 0..30 {
            pair.tour([true, false]);
        }
        let start = Instant::now();
        let mut checked = false;
        while pair.skipped[0] == 0 {
            let before = pair.loops[0].game().unwrap().step();
            let reads = pair.reads[0].len();
            let [frame, _] = pair.tour([true; 2]);
            let frame = frame.unwrap();
            if frame.skipped > 0 {
                // Un pas dû, laissé passer : aucun `advance` ni lecture d'entrée.
                assert_eq!(frame.new_steps, 0);
                assert_eq!(pair.loops[0].game().unwrap().step(), before);
                assert_eq!(pair.reads[0].len(), reads);
                checked = true;
            }
            std::thread::sleep(Duration::from_millis(1));
            assert!(start.elapsed() < DEADLINE, "no wait advice");
        }
        assert!(checked);
        pair.run(60);
        assert!(!pair.loops[0].status().is_final());
    }

    #[test]
    fn the_wait_advice_counts_due_steps_and_survives_a_stopped_frame() {
        let mut pair = sabre_pair(LinkSettings::default(), DuelSettings::default());
        pair.run(30);
        // À 144 Hz : 3 pas dus laissés passer demandent 3 pas dus, pas 3 images.
        pair.loops[0].give_skip_advice(3);
        let (mut frames, mut skipped, mut simulated) = (0, 0, 0);
        let reads = pair.reads[0].len();
        while skipped < 3 {
            let r = pair.tour_dt([true, false], [1.0 / 144.0, 0.0])[0]
                .take()
                .unwrap()
                .unwrap();
            frames += 1;
            skipped += r.skipped;
            simulated += r.new_steps;
            assert!(frames < 20);
        }
        assert_eq!((skipped, simulated), (3, 0), "no advance while skipping");
        assert!(
            frames >= 6,
            "3 due steps take about 7 frames at 144 Hz: {frames}"
        );
        assert_eq!(pair.reads[0].len(), reads, "the reader was not called");
        // Le conseil restant survit à une image qui s'arrête (fenêtre pleine).
        pair.link.set_cut(Cut::Both);
        pair.run(30);
        assert!(pair.loops[0].last_frame().waiting);
        pair.loops[0].give_skip_advice(4);
        pair.tour_dt([true, false], [STEP, 0.0]);
        let frame = pair.loops[0].last_frame().clone();
        assert_eq!((frame.skipped, frame.new_steps), (1, 0));
        assert!(pair.loops[0].waiting());
    }

    // ADR 0016 : tout pas dû est joué, bloqué, passé ou abandonné, et le relevé les compte tous.
    #[test]
    fn every_due_step_is_played_blocked_skipped_or_dropped() {
        let mut pair = sabre_pair(LinkSettings::default(), DuelSettings::default());
        pair.run(30);
        let played = |pair: &Pair<Game>| {
            let c = pair.loops[0].counters().unwrap();
            (c.new_steps, c.blocked_calls)
        };
        let alone = |pair: &mut Pair<Game>, steps: f64| {
            pair.tour_dt([true, false], [steps * STEP, 0.0])[0]
                .take()
                .unwrap()
                .unwrap()
        };
        // Un conseil de 3 pas dans une image de 4 : 3 passés, 1 joué, aucun abandonné.
        let (start, before) = (pair.loops[0].unplayed(), played(&pair));
        pair.loops[0].give_skip_advice(3);
        let frame = alone(&mut pair, 4.0);
        assert_eq!((frame.skipped, frame.new_steps), (3, 1));
        let after = pair.loops[0].unplayed();
        assert_eq!(
            (after.skipped, after.dropped),
            (start.skipped + 3, start.dropped)
        );
        assert_eq!(played(&pair), (before.0 + 1, before.1));

        // Le lien coupé, la fenêtre se remplit.
        pair.link.set_cut(Cut::Both);
        for _ in 0..40 {
            alone(&mut pair, 1.0);
        }
        assert!(pair.loops[0].waiting());
        assert_eq!(
            pair.loops[0].unplayed().dropped,
            start.dropped,
            "one due step a frame"
        );
        // Image de 4 pas, fenêtre pleine : 1 appel bloqué, 3 pas abandonnés.
        let (full, before) = (pair.loops[0].unplayed(), played(&pair));
        assert_eq!(alone(&mut pair, 4.0).new_steps, 0);
        let after = pair.loops[0].unplayed();
        assert_eq!(
            (after.skipped, after.dropped),
            (full.skipped, full.dropped + 3)
        );
        assert_eq!(played(&pair), (before.0, before.1 + 1));
        // Conseil et fenêtre pleine dans la même image : 2 passés, 1 bloqué, 1 abandonné.
        pair.loops[0].give_skip_advice(2);
        alone(&mut pair, 4.0);
        let after = pair.loops[0].unplayed();
        assert_eq!(
            (after.skipped, after.dropped),
            (full.skipped + 2, full.dropped + 4)
        );
        assert_eq!(played(&pair), (before.0, before.1 + 2));
    }

    #[test]
    fn the_clock_gives_fixed_steps_and_catches_up_five_at_most() {
        let mut pair = sabre_pair(LinkSettings::default(), DuelSettings::default());
        pair.run(30);
        // Les deux hôtes jouent : l'hôte 0 reçoit `dt`, l'hôte 1 un pas par image.
        let frames = |pair: &mut Pair<Game>, dt: f64| {
            pair.tour_dt([true; 2], [dt, STEP])[0]
                .take()
                .unwrap()
                .unwrap()
                .new_steps
        };
        assert_eq!(frames(&mut pair, STEP), 1);
        assert_eq!(
            frames(&mut pair, STEP / 2.0) + frames(&mut pair, STEP / 2.0),
            1
        );
        assert_eq!(frames(&mut pair, STEP * 2.0), 2);
        // Un gel : 5 pas exactement, et le reste du retard est abandonné.
        let before = pair.loops[0].game().unwrap().step();
        assert_eq!(frames(&mut pair, 2.0), 5);
        assert_eq!(pair.loops[0].game().unwrap().step() - before, 5);
        assert_eq!(frames(&mut pair, STEP * 1.01), 1);
    }

    #[test]
    fn the_interpolation_is_frozen_while_nothing_new_is_simulated() {
        let mut pair = sabre_pair(LinkSettings::default(), DuelSettings::default());
        pair.run(30);
        assert!(pair.loops[0].alpha() < 1.0);
        pair.link.set_cut(Cut::Both);
        pair.run(25);
        for _ in 0..10 {
            let [frame, _] = pair.tour([true; 2]);
            assert_eq!(frame.unwrap().new_steps, 0);
            assert_eq!(pair.loops[0].alpha(), 1.0, "no back and forth in a wait");
        }
        // À 144 Hz, une image sans pas dû garde l'état figé.
        pair.tour_dt([true, false], [1.0 / 144.0, 0.0]);
        assert_eq!(pair.loops[0].alpha(), 1.0);
        // Dès qu'un pas nouveau est simulé, l'interpolation repart de l'horloge.
        pair.link.set_cut(Cut::None);
        pair.run_until("no step after the cut", |p| !p.loops[0].waiting());
        let r = pair.loops[0]
            .run_frame(STEP * 1.5, StepInput::default)
            .unwrap();
        assert!(r.new_steps >= 1);
        assert!(pair.loops[0].alpha() < 1.0, "the clock drives it again");
    }

    #[test]
    fn a_cut_link_interrupts_then_stops_the_loop_without_a_panic() {
        let duel = DuelSettings {
            disconnect_notify_delay: Duration::from_millis(400),
            disconnect_timeout: Duration::from_millis(900),
            ..DuelSettings::default()
        };
        let mut pair = sabre_pair(LinkSettings::default(), duel);
        pair.run(40);
        pair.link.set_cut(Cut::Both);
        let mut interrupted = false;
        pair.run_until("no disconnection", |p| {
            interrupted |= matches!(p.loops[0].status(), OnlineStatus::Interrupted { .. });
            p.loops[0].status().is_final()
        });
        assert!(interrupted, "the pause came first");
        assert!(matches!(
            pair.loops[0].status(),
            OnlineStatus::Disconnected { slot: 1 }
        ));
        assert!(!pair.loops[0].refused(), "a disconnection is not a refusal");
        // La boucle est arrêtée : plus de pas, aucune erreur, mais l'entrée est lue et jetée.
        let (step, reads) = (pair.loops[0].game().unwrap().step(), pair.reads[0].len());
        pair.acc[0].set(Control::Jump, binding::SPACE, true);
        for _ in 0..10 {
            let [frame, _] = pair.tour([true, false]);
            assert_eq!(frame.unwrap(), OnlineFrame::default());
        }
        assert_eq!(pair.loops[0].game().unwrap().step(), step);
        assert_eq!(pair.reads[0].len(), reads + 10, "the reader is drained");
        assert!(
            !pair.acc[0].take_step().jump.pressed,
            "the press was drained"
        );
        assert!(!pair.loops[0].waiting());
        assert!(pair.loops[0].failure().is_none());
        assert_straight_game(&pair.confirmed[0]);
        // Rien n'est resté dans le journal de la session.
        assert!(
            pair.loops[0]
                .session_mut()
                .unwrap()
                .take_confirmed()
                .is_empty()
        );
        assert!(pair.loops[0].take_confirmed().is_empty());
    }

    // Spec 003, critère 58 : `refused` ne vaut que pour une erreur d'avant le premier pas.
    #[test]
    fn only_an_error_before_the_first_step_is_a_refusal() {
        // Panique pendant la poignée de main : aucun pas joué, rien à montrer.
        let mut pair = sabre_pair(LinkSettings::default(), DuelSettings::default());
        pair.tour([true; 2]);
        assert_eq!(pair.loops[0].status(), OnlineStatus::Synchronizing);
        assert!(!pair.loops[0].refused(), "synchronizing");
        pair.loops[0].provoke_panic();
        assert!(pair.loops[0].refused());

        // Partie normale : faux à chaque image, puis après une panique en jeu.
        let mut pair = sabre_pair(LinkSettings::default(), DuelSettings::default());
        for _ in 0..200 {
            pair.tour([true; 2]);
            assert!(!pair.loops.iter().any(OnlineLoop::refused));
        }
        assert!(pair.loops[0].game().unwrap().step() > 100);
        pair.loops[0].provoke_panic();
        assert!(matches!(pair.loops[0].status(), OnlineStatus::Failed(_)));
        assert!(!pair.loops[0].refused(), "the game had started");

        // Erreurs en cours de jeu, dont une dès le premier pas : le jeu avait commencé.
        for games in [
            [0, 1].map(|_| odd(Fault::Stuck(40))),
            [0, 1].map(|_| odd(Fault::Stuck(1))),
            [0, 1].map(|_| odd(Fault::Panic(1))),
            [odd(Fault::Skew(0)), odd(Fault::Skew(1))],
        ] {
            let mut pair = pair_of(games, LinkSettings::default(), DuelSettings::default());
            pair.run_until("no error", |p| p.loops[0].status().is_final());
            assert!(pair.loops[0].failure().is_some());
            assert!(!pair.loops[0].refused(), "{:?}", pair.loops[0].status());
        }
    }

    #[test]
    fn a_panic_reading_the_input_removes_the_session() {
        let mut pair = sabre_pair(LinkSettings::default(), DuelSettings::default());
        pair.run(30);
        let err = pair.loops[0]
            .run_frame(STEP, || panic!("input reader broke"))
            .unwrap_err();
        assert_eq!(err, StepError::Panicked("input reader broke".into()));
        assert!(pair.loops[0].game().is_none());
        assert_eq!(pair.loops[0].failure(), Some("input reader broke"));
        assert_eq!(
            pair.loops[0]
                .run_frame(STEP, StepInput::default)
                .unwrap_err(),
            StepError::Stopped
        );
        assert!(
            matches!(pair.loops[0].status(), OnlineStatus::Failed(m) if m == "input reader broke")
        );
    }

    #[test]
    fn a_panic_of_the_game_removes_the_session_and_keeps_the_confirmed_steps() {
        let mut pair = pair_of(
            [0, 1].map(|_| odd(Fault::Panic(40))),
            LinkSettings::default(),
            DuelSettings::default(),
        );
        let mut error = None;
        for _ in 0..80 {
            let [first, _] = pair.tour_dt([true, false], [STEP; 2]);
            pair.tour_dt([false, true], [STEP; 2]);
            if let Some(Err(e)) = first {
                error = Some(e);
                break;
            }
        }
        let Some(StepError::Panicked(message)) = error else {
            panic!("no panic");
        };
        assert!(message.contains("boom at step"), "{message}");
        assert!(pair.loops[0].game().is_none());
        assert!(!pair.confirmed[0].is_empty(), "steps before the panic kept");
        assert!(pair.confirmed[0].iter().all(|s| s.step < 40));
        assert!(matches!(pair.loops[0].status(), OnlineStatus::Failed(_)));
        assert_eq!(
            pair.loops[0]
                .run_frame(STEP, StepInput::default)
                .unwrap_err(),
            StepError::Stopped
        );
    }

    #[test]
    fn a_desynchronization_stops_the_loop_and_keeps_the_steps_before() {
        let mut pair = pair_of(
            [odd(Fault::Skew(0)), odd(Fault::Skew(1))],
            LinkSettings::default(),
            DuelSettings::default(),
        );
        pair.run_until("no desync", |p| {
            p.loops.iter().any(|l| l.status().is_final())
        });
        let side = (0..2).find(|&s| pair.loops[s].status().is_final()).unwrap();
        let OnlineStatus::Desynchronized { step } = pair.loops[side].status() else {
            panic!("{:?}", pair.loops[side].status());
        };
        assert!(step > 0, "the step of the desync is given");
        assert!(!pair.confirmed[side].is_empty());
        let reads = pair.reads[side].len();
        let r = pair.loops[side]
            .run_frame(STEP, StepInput::default)
            .unwrap();
        assert_eq!(r, OnlineFrame::default());
        assert!(pair.loops[side].game().is_some());
        assert!(
            pair.loops[side]
                .session_mut()
                .unwrap()
                .take_confirmed()
                .is_empty()
        );
        assert_eq!(pair.reads[side].len(), reads);
    }

    #[test]
    fn a_session_error_stops_the_loop_as_failed() {
        let mut pair = pair_of(
            [0, 1].map(|_| odd(Fault::Stuck(40))),
            LinkSettings::default(),
            DuelSettings::default(),
        );
        pair.run_until("no error", |p| {
            p.loops.iter().any(|l| l.status().is_final())
        });
        let side = (0..2).find(|&s| pair.loops[s].status().is_final()).unwrap();
        assert!(
            matches!(pair.loops[side].status(), OnlineStatus::Failed(m) if !m.is_empty()),
            "{:?}",
            pair.loops[side].status()
        );
        assert!(!pair.confirmed[side].is_empty(), "steps before kept");
        let r = pair.loops[side]
            .run_frame(STEP, StepInput::default)
            .unwrap();
        assert_eq!(r, OnlineFrame::default());
        assert!(!pair.loops[side].waiting());
    }

    #[test]
    fn the_ping_is_none_at_first_then_a_real_measure_then_none_again_at_the_end() {
        let duel = DuelSettings {
            disconnect_notify_delay: Duration::from_millis(400),
            disconnect_timeout: Duration::from_millis(900),
            ..DuelSettings::default()
        };
        let mut pair = sabre_pair(LinkSettings::default(), duel);
        assert_eq!(pair.loops[0].ping_ms(), None);
        assert_eq!(online_texts::ping_text(None), "Ping : —");
        // GGRS ne rend rien pendant la première seconde : on attend le temps réel nécessaire.
        // Une image retardée par une machine chargée gonfle une mesure, pas les suivantes : on
        // attend une mesure sous 50 ms, ce qu'un lien sans retard finit toujours par donner.
        pair.run_until("a ping measure without delay on the memory link", |p| {
            p.loops
                .iter()
                .all(|l| l.ping_ms().is_some_and(|ping| ping < 50))
        });
        for (slot, looped) in pair.loops.iter_mut().enumerate() {
            let from_session = looped.session_mut().unwrap().ping_ms();
            let ping = looped.ping_ms();
            assert_eq!(ping, from_session, "the loop reads the session's ping");
            let hud = online_texts::hud(&looped.status(), Some(slot), ping);
            let text = &hud.ping;
            assert!(text.starts_with("Ping : ") && text.contains("ms"), "{text}");
            assert!(hud.warning.is_none(), "memory transport: far under 150 ms");
        }
        // Fin du duel : le ping redevient `None`, et le texte « — ».
        pair.link.set_cut(Cut::Both);
        pair.run_until("final state", |p| p.loops[0].status().is_final());
        assert_eq!(pair.loops[0].ping_ms(), None);
        let hud = online_texts::hud(&pair.loops[0].status(), Some(0), pair.loops[0].ping_ms());
        assert_eq!(hud.ping, "Ping : —");
    }

    #[test]
    fn a_ping_above_150_ms_puts_the_warning_in_the_hud() {
        let calm = online_texts::hud(&OnlineStatus::Running, Some(0), Some(150));
        assert!(calm.warning.is_none() && calm.ping == "Ping : 150 ms");
        let slow = online_texts::hud(&OnlineStatus::Running, Some(0), Some(200));
        assert!(slow.warning.as_deref().is_some_and(|w| w.contains("150")));
        assert_eq!(slow.ping, "Ping : 200 ms");
        // Sans mesure : « — » et pas d'avertissement, même en synchronisation.
        let sync = online_texts::hud(&OnlineStatus::Synchronizing, Some(0), None);
        assert!(sync.warning.is_none() && sync.ping == "Ping : —");
    }

    #[test]
    fn merging_a_held_back_input_keeps_every_press_and_the_latest_hold() {
        use sb_sim::{Direction, Horizontal};
        let old = StepInput {
            jump: Button {
                pressed: true,
                held: false,
            },
            ..StepInput::default()
        };
        let new = StepInput {
            direction: Direction {
                horizontal: Horizontal::Left,
                ..Direction::default()
            },
            action: Button {
                pressed: true,
                held: true,
            },
            ..StepInput::default()
        };
        // Un appui de parade gardé puis relâché reste un appui (ADR 0013) ; seulement tenu
        // ensuite, il ne devient pas un appui.
        let parried = StepInput {
            parry: Button {
                pressed: true,
                held: true,
            },
            ..StepInput::default()
        };
        let kept = merge(parried, StepInput::default());
        assert!(kept.parry.pressed && !kept.parry.held);
        let held_only = StepInput {
            parry: Button {
                pressed: false,
                held: true,
            },
            ..StepInput::default()
        };
        let held = merge(StepInput::default(), held_only);
        assert!(!held.parry.pressed && held.parry.held);
        let merged = merge(old, new);
        assert!(merged.jump.pressed && !merged.jump.held);
        assert!(merged.action.pressed && merged.action.held);
        assert_eq!(merged.direction.horizontal, Horizontal::Left);
    }

    #[test]
    fn the_host_applies_the_online_rule_online_and_the_old_one_offline() {
        let pair = sabre_pair(LinkSettings::default(), DuelSettings::default());
        let [a, _b] = pair.loops;
        // Un signal avancé d'un pas : rejoué hors ligne (ADR 0006), pas en ligne (ADR 0011).
        let mut local = Host::default();
        assert!(local.start(crate::host::Start::sabre()));
        let mut mark = 100;
        assert!(
            local.signal_due(&mut mark, 101),
            "offline: any later number"
        );
        let mut host = Host::default();
        host.start_online(a).unwrap();
        let mut mark = 100;
        assert!(!host.signal_due(&mut mark, 101), "online: within 8 steps");
        assert_eq!(mark, 101);
        assert!(host.signal_due(&mut mark, 110), "online: 9 steps later");
        let mut fresh = 0;
        assert!(host.signal_due(&mut fresh, 3), "online: never played");
        assert_eq!(host.display_offset(0), Px { x: 0.0, y: 0.0 });
    }

    #[test]
    fn the_host_runs_the_online_loop_and_refuses_the_local_keys() {
        let pair = sabre_pair(LinkSettings::default(), DuelSettings::default());
        let Pair {
            link,
            loops: [a, mut b],
            ..
        } = pair;
        let mut host = Host::default();
        assert!(host.recording_refusal().is_none());
        let epoch = host.epoch();
        host.start_online(a).unwrap();
        assert_ne!(host.epoch(), epoch);
        assert!(host.is_online() && host.online_active());
        // Pendant la synchronisation, F5 n'écrit rien et le dit.
        let refusal = host.recording_refusal().unwrap();
        assert!(refusal.contains("synchronise"), "{refusal}");
        for _ in 0..60 {
            host.update(STEP, StepInput::default).unwrap();
            b.run_frame(STEP, StepInput::default).unwrap();
            link.next_tour();
        }
        assert_eq!(host.online_status(), Some(OnlineStatus::Running));
        let step = host.game().unwrap().step();
        assert!(step > 30, "update goes through the online loop: {step}");
        assert!((0.0..=1.0).contains(&host.alpha()));
        assert!(host.sabre().is_some());
        assert!(!host.online_waiting());
        assert!(!host.take_confirmed().is_empty());
        assert!(host.take_confirmed().is_empty(), "taken once");
        // F2, F4, `start`, F5 et F6 : refusés, avec un message juste.
        assert!(host.switch_arena().unwrap_err().contains("F2"));
        assert!(host.toggle_sabre().unwrap_err().contains("F4"));
        assert!(
            host.begin_playback(std::path::Path::new("."))
                .unwrap_err()
                .contains("F6")
        );
        assert!(!host.start(crate::host::Start::sabre()));
        // Il y a des pas confirmés : F5 écrit, depuis le pas 1.
        assert!(host.recording_refusal().is_none());
        assert!(host.recording().unwrap().step_count() > 0);
        assert_eq!(
            host.game().unwrap().step(),
            step,
            "the game was not touched"
        );
        // Une panique de test passe par le chemin gardé.
        assert!(matches!(
            host.provoke_online_panic(),
            Err(StepError::Panicked(_))
        ));
        assert!(host.failure().is_some());
        assert!(host.game().is_none());
    }

    /// Spec 008, critère 29 : en ligne le menu n'arrête jamais la partie.
    #[test]
    fn an_open_menu_never_pauses_an_online_game() {
        let pair = sabre_pair(LinkSettings::default(), DuelSettings::default());
        let Pair {
            link,
            loops: [a, mut b],
            ..
        } = pair;
        let mut host = Host::default();
        host.start_online(a).unwrap();
        host.set_menu_open(true);
        assert!(!host.can_pause() && !host.is_paused());
        for _ in 0..60 {
            host.update(STEP, StepInput::default).unwrap();
            b.run_frame(STEP, StepInput::default).unwrap();
            link.next_tour();
        }
        assert!(
            host.game().unwrap().step() > 30,
            "the duel goes on behind the menu"
        );
    }

    #[test]
    fn the_host_accepts_a_new_game_once_the_duel_is_over() {
        let duel = DuelSettings {
            disconnect_notify_delay: Duration::from_millis(400),
            disconnect_timeout: Duration::from_millis(900),
            ..DuelSettings::default()
        };
        let mut pair = sabre_pair(LinkSettings::default(), duel);
        pair.run(40);
        pair.link.set_cut(Cut::Both);
        pair.run_until("no disconnection", |p| p.loops[0].status().is_final());
        let Pair { loops: [a, _b], .. } = pair;
        let mut host = Host::default();
        host.start_online(a).unwrap();
        assert!(!host.online_active());
        assert!(host.start(crate::host::Start::sabre()));
        assert!(!host.is_online());
        // La partie neuve a son propre enregistrement, vide, à son en-tête ; F5 n'y est pas refusé.
        let fresh = host.recording().unwrap();
        assert_eq!(fresh.step_count(), 0);
        assert_eq!(
            fresh.replay().unwrap().header().game,
            GameSetup::Sabre {
                arena: sb_sim::SabreArenaId::Flat
            }
        );
        assert!(host.recording_refusal().is_none());
        // Pareil pour un bac à sable.
        let sandbox = crate::host::Start::sandbox(1, 3, sb_sim::ArenaId::TestArena);
        assert!(host.start(sandbox));
        let fresh = host.recording().unwrap();
        assert_eq!(fresh.step_count(), 0);
        assert!(matches!(
            fresh.replay().unwrap().header().game,
            GameSetup::Sandbox { .. }
        ));
        assert!(host.recording_refusal().is_none());
    }

    /// Le nombre de pas de l'enregistrement et le dernier pas confirmé vu par les tests.
    fn recorded(pair: &Pair<Game>, slot: usize) -> u32 {
        pair.loops[slot].recording().unwrap().step_count()
    }

    #[test]
    fn the_recording_takes_every_confirmed_step_from_step_1_once_under_rollback() {
        let mut pair = sabre_pair(
            LinkSettings {
                delay_tours: 2,
                jitter_tours: 2,
                loss_percent: 5,
            },
            DuelSettings::default(),
        );
        assert_eq!(recorded(&pair, 0), 0, "nothing while synchronizing");
        for t in 0..500 {
            script(&mut pair, t);
            pair.tour([true; 2]);
        }
        assert!(
            pair.replayed.iter().sum::<usize>() > 0,
            "rollbacks happened"
        );
        for slot in 0..2 {
            let last = pair.confirmed[slot].last().unwrap().step;
            assert!(last > 300, "enough steps: {last}");
            assert_eq!(recorded(&pair, slot), last, "no gap, no double");
            assert_eq!(pair.confirmed[slot][0].step, 1, "from step 1");
        }
        // Les deux hôtes, arrêtés au même pas, écrivent le même fichier, qui se rejoue.
        let common = recorded(&pair, 0).min(recorded(&pair, 1));
        let bytes: Vec<Vec<u8>> = (0..2)
            .map(|slot| {
                // Le même pas pour les deux : le journal des pas confirmés, jusqu'à `common`.
                let mut again = sabre_recording();
                for step in pair.confirmed[slot].iter().take_while(|s| s.step <= common) {
                    again.record(step.step, &step.inputs, step.checksum);
                }
                assert_eq!(again.step_count(), common);
                again.replay().unwrap().to_bytes()
            })
            .collect();
        assert_eq!(bytes[0], bytes[1], "same bytes up to step {common}");
        let report = check_replay_bytes("duel", &bytes[0]);
        assert_eq!(report.status, CheckStatus::Identical, "{}", report.text);
        // Et le fichier de la boucle elle-même, tel que F5 l'écrit, passe aussi.
        for looped in &pair.loops {
            let own = looped.recording().unwrap().replay().unwrap();
            let report = check_replay_bytes("duel", &own.to_bytes());
            assert_eq!(report.status, CheckStatus::Identical, "{}", report.text);
        }
    }

    #[test]
    fn two_hosts_stopped_at_the_same_step_write_equal_files() {
        let mut pair = sabre_pair(
            LinkSettings {
                delay_tours: 2,
                jitter_tours: 3,
                loss_percent: 5,
            },
            DuelSettings::default(),
        );
        pair.loops[0].stop_recording_after(250);
        pair.loops[1].stop_recording_after(250);
        // Des entrées différentes avant le pas d'arrêt : des prédictions fausses, donc des
        // rollbacks, et le fichier vient pourtant des seuls pas confirmés.
        let mut t = 0;
        while recorded(&pair, 0) < 250 || recorded(&pair, 1) < 250 {
            script(&mut pair, t);
            pair.tour([true; 2]);
            t += 1;
            assert!(t < 5000, "250 steps confirmed");
        }
        for t in t..t + 40 {
            script(&mut pair, t);
            pair.tour([true; 2]);
        }
        assert!(
            pair.replayed.iter().sum::<usize>() > 0,
            "rollbacks happened"
        );
        assert!(recorded(&pair, 0) == 250 && recorded(&pair, 1) == 250);
        let files: Vec<Vec<u8>> = (0..2)
            .map(|s| {
                pair.loops[s]
                    .recording()
                    .unwrap()
                    .replay()
                    .unwrap()
                    .to_bytes()
            })
            .collect();
        assert_eq!(files[0], files[1]);
        let report = check_replay_bytes("duel", &files[0]);
        assert_eq!(report.status, CheckStatus::Identical, "{}", report.text);
    }

    #[test]
    fn without_a_copy_request_the_loop_keeps_no_confirmed_step_but_the_recording() {
        let mut pair = sabre_pair(LinkSettings::default(), DuelSettings::default());
        for looped in &mut pair.loops {
            looped.keep_confirmed(false);
        }
        pair.run(200);
        for slot in 0..2 {
            assert!(pair.loops[slot].peek_confirmed().is_empty());
            assert!(recorded(&pair, slot) > 100);
        }
        // Sans enregistrement non plus : les pas sont jetés, pas gardés.
        let ids = [PeerId(0), PeerId(1)];
        let (link, a, b) = MemoryLink::new(ids, LinkSettings::default(), 7);
        let mut loops = [(0, a), (1, b)].map(|(slot, socket)| {
            let session = DuelSession::new(
                Game::Sabre(Sabre::new(2, 1)),
                2,
                slot,
                &[(1 - slot, ids[1 - slot])],
                socket,
                DuelSettings::default(),
            )
            .unwrap();
            OnlineLoop::new(session)
        });
        for _ in 0..200 {
            for l in &mut loops {
                l.run_frame(STEP, StepInput::default).unwrap();
            }
            link.next_tour();
        }
        assert!(loops[0].game().is_some_and(|g| g.step() > 100));
        assert!(loops.iter().all(|l| l.peek_confirmed().is_empty()));
        assert!(loops.iter().all(|l| l.recording().is_none()));
    }

    #[test]
    fn a_stopped_frame_keeps_the_recording_without_a_gap() {
        // Erreur de session (pas bloqué) : les pas d'avant l'erreur sont tous enregistrés.
        let mut pair = pair_of(
            [0, 1].map(|_| odd(Fault::Stuck(40))),
            LinkSettings::default(),
            DuelSettings::default(),
        );
        pair.run_until("no error", |p| {
            p.loops.iter().any(|l| l.status().is_final())
        });
        let side = (0..2).find(|&s| pair.loops[s].status().is_final()).unwrap();
        let last = pair.confirmed[side].last().unwrap().step;
        assert_eq!(pair.loops[side].recording().unwrap().step_count(), last);
        assert!(
            pair.loops[side]
                .failure()
                .is_some_and(|m| m.contains("Erreur")),
            "the error screen has its text"
        );
        // Désynchronisation : pareil, et l'écran d'erreur dit le pas.
        let mut pair = pair_of(
            [odd(Fault::Skew(0)), odd(Fault::Skew(1))],
            LinkSettings::default(),
            DuelSettings::default(),
        );
        pair.run_until("no desync", |p| {
            p.loops.iter().any(|l| l.status().is_final())
        });
        let side = (0..2).find(|&s| pair.loops[s].status().is_final()).unwrap();
        let last = pair.confirmed[side].last().unwrap().step;
        assert_eq!(pair.loops[side].recording().unwrap().step_count(), last);
        assert!(
            pair.loops[side]
                .failure()
                .is_some_and(|m| m.contains("Désynchronisation"))
        );
        // Panique du jeu : la session est supprimée, l'enregistrement garde ce qui précède.
        let mut pair = pair_of(
            [0, 1].map(|_| odd(Fault::Panic(40))),
            LinkSettings::default(),
            DuelSettings::default(),
        );
        for _ in 0..80 {
            let [first, _] = pair.tour_dt([true, false], [STEP; 2]);
            pair.tour_dt([false, true], [STEP; 2]);
            if matches!(first, Some(Err(_))) {
                break;
            }
        }
        let last = pair.confirmed[0].last().unwrap().step;
        assert_eq!(pair.loops[0].recording().unwrap().step_count(), last);
        assert!(last < 40);
    }

    #[test]
    fn a_disconnection_leaves_a_recording_of_the_steps_before() {
        let duel = DuelSettings {
            disconnect_notify_delay: Duration::from_millis(400),
            disconnect_timeout: Duration::from_millis(900),
            ..DuelSettings::default()
        };
        let mut pair = sabre_pair(LinkSettings::default(), duel);
        pair.run(120);
        assert!(recorded(&pair, 0) > 50);
        pair.link.set_cut(Cut::Both);
        pair.run_until("disconnected", |p| p.loops[0].status().is_final());
        let last = pair.confirmed[0].last().unwrap().step;
        assert_eq!(recorded(&pair, 0), last);
        let own = pair.loops[0].recording().unwrap().replay().unwrap();
        let report = check_replay_bytes("duel", &own.to_bytes());
        assert_eq!(report.status, CheckStatus::Identical, "{}", report.text);
    }

    // --- Tâche 14 : lissage des corrections et signaux sous rollback (ADR 0011) ---

    fn smoothed_pair(link: LinkSettings) -> Pair<Game> {
        let mut pair = sabre_pair(link, DuelSettings::default());
        let [a, b] = pair.loops;
        pair.loops = [a, b].map(|l| l.with_smoothing(crate::duel::game_tracks));
        pair
    }

    fn lagging() -> LinkSettings {
        LinkSettings {
            delay_tours: 3,
            jitter_tours: 2,
            loss_percent: 5,
        }
    }

    fn shown(online: &OnlineLoop<Game>, slot: usize) -> (Px, Px) {
        use crate::host::Shown;
        let game = online.game().unwrap();
        let v = game.view(slot);
        let sim = crate::view::interpolated_pos(&v, online.alpha());
        let off = online.display_offset(slot);
        (sim, off)
    }

    /// Les deux joueurs restent en place et parent à intervalles réguliers : la prédiction est
    /// fausse (l'appui n'est pas répété), donc il y a un rollback à chaque appui, mais aucune
    /// position ne bouge.
    fn parry_only_script(pair: &mut Pair<Game>, t: usize) {
        for (slot, acc) in pair.acc.iter_mut().enumerate() {
            for control in [Control::Left, Control::Right, Control::Up, Control::Down] {
                acc.set(control, binding::DIRECTION_KEYS, false);
            }
            acc.set(Control::Jump, binding::SPACE, false);
            acc.set(Control::Action, binding::MOUSE_LEFT, false);
            acc.set(Control::Parry, binding::MOUSE_RIGHT, (t + 4 * slot) % 9 < 1);
        }
    }

    #[test]
    fn smoothing_follows_real_rollbacks_and_converges_without_touching_the_game() {
        let mut pair = smoothed_pair(lagging());
        let mut corrected = 0;
        for t in 0..400 {
            script(&mut pair, t);
            pair.tour([true; 2]);
            for online in &pair.loops {
                for slot in 0..2 {
                    let off = shown(online, slot).1;
                    let len = off.x.hypot(off.y);
                    assert!(len <= SMOOTHING_MAX_PX, "bounded: {len}");
                    corrected += usize::from(len > 0.0);
                }
            }
        }
        assert!(corrected > 0, "real rollbacks moved something");
        // Les rollbacks continuent (une parade mal prédite à chaque appui), mais plus rien ne
        // bouge : une fois les derniers mouvements finis, le décalage est exactement nul, et il le
        // reste. Un rollback sans nouvel écart ne remet pas le retour à zéro.
        let replayed_before = pair.replayed;
        for t in 400..700 {
            parry_only_script(&mut pair, t);
            pair.tour([true; 2]);
            if t < 500 {
                continue;
            }
            for online in &pair.loops {
                for slot in 0..2 {
                    assert_eq!(shown(online, slot).1, Px { x: 0.0, y: 0.0 }, "tour {t}");
                }
            }
        }
        assert!(
            pair.replayed[0] > replayed_before[0] && pair.replayed[1] > replayed_before[1],
            "rollbacks went on during the quiet phase"
        );
        // Le jeu n'a pas été touché : mêmes pas confirmés que la partie d'une traite.
        assert_straight_game(&pair.confirmed[0]);
        assert_straight_game(&pair.confirmed[1]);
        assert_eq!(
            pair.confirmed[0][..200],
            pair.confirmed[1][..200],
            "both machines confirmed the same"
        );
    }

    #[test]
    fn a_final_state_clears_the_offset_but_an_interruption_keeps_it() {
        let duel = DuelSettings {
            disconnect_notify_delay: Duration::from_millis(300),
            disconnect_timeout: Duration::from_millis(900),
            ..DuelSettings::default()
        };
        let mut pair = sabre_pair(lagging(), duel);
        let [a, b] = pair.loops;
        pair.loops = [a, b].map(|l| l.with_smoothing(crate::duel::game_tracks));
        let zero = Px { x: 0.0, y: 0.0 };
        pair.run(60);
        pair.link.set_cut(Cut::Both);
        pair.run_until("interrupted", |p| {
            matches!(p.loops[0].status(), OnlineStatus::Interrupted { .. })
        });
        // Un décalage en cours au moment du gel (injecté : après la coupure plus rien ne bouge).
        let step = pair.loops[0].game().unwrap().step();
        let at = |x: f64| Track {
            prev: Px { x, y: 0.0 },
            pos: Px { x, y: 0.0 },
        };
        pair.loops[0]
            .smoothing
            .correct(step, false, &[at(10.0), at(0.0)], &[at(0.0), at(0.0)]);
        assert_ne!(shown(&pair.loops[0], 0).1, zero);
        // Interruption : le gel est voulu, le décalage reste tel quel.
        pair.run(5);
        assert_ne!(shown(&pair.loops[0], 0).1, zero, "kept while interrupted");
        pair.run_until("disconnected", |p| p.loops[0].status().is_final());
        pair.run(2);
        for slot in 0..2 {
            assert_eq!(shown(&pair.loops[0], slot).1, zero, "cleared at the end");
        }
    }

    #[test]
    fn an_online_loop_without_smoothing_never_offsets_even_under_rollback() {
        let mut pair = sabre_pair(lagging(), DuelSettings::default());
        for t in 0..300 {
            script(&mut pair, t);
            pair.tour([true; 2]);
            for online in &pair.loops {
                for slot in 0..2 {
                    assert_eq!(shown(online, slot).1, Px { x: 0.0, y: 0.0 });
                }
            }
        }
        assert!(pair.replayed.iter().sum::<usize>() > 0);
    }

    #[test]
    fn a_perfect_link_needs_no_smoothing() {
        let mut pair = smoothed_pair(LinkSettings::default());
        for t in 0..300 {
            script(&mut pair, t);
            pair.tour([true; 2]);
            for online in &pair.loops {
                for slot in 0..2 {
                    assert_eq!(shown(online, slot).1, Px { x: 0.0, y: 0.0 });
                }
            }
        }
    }

    #[test]
    fn local_play_and_playback_have_no_display_offset() {
        let mut host = Host::default();
        assert!(host.start(crate::host::Start::sabre()));
        for _ in 0..30 {
            host.update(STEP, StepInput::default).unwrap();
            for slot in 0..2 {
                assert_eq!(host.display_offset(slot), Px { x: 0.0, y: 0.0 });
            }
        }
    }

    /// Les numéros de pas d'un signal vus à chaque image par un hôte, et ce que valent la règle
    /// de l'ADR 0006 (hors ligne) et celle de l'ADR 0011 (en ligne) sur cette suite.
    /// Deux combattants qui s'approchent, frappent et parent à des rythmes différents.
    fn fight_script(pair: &mut Pair<Game>, t: usize) {
        use crate::host::Shown;
        let game = pair.loops[0].game().unwrap();
        let x = [game.view(0).pos.x / 256, game.view(1).pos.x / 256];
        for (slot, acc) in pair.acc.iter_mut().enumerate() {
            let (me, other) = (x[slot], x[1 - slot]);
            let gap = (other - me).abs();
            let toward = if other > me {
                Control::Right
            } else {
                Control::Left
            };
            let away = if other > me {
                Control::Left
            } else {
                Control::Right
            };
            let approach = gap > 100 + 20 * slot as i32;
            acc.set(toward, binding::DIRECTION_KEYS, approach);
            acc.set(away, binding::DIRECTION_KEYS, false);
            acc.set(
                Control::Action,
                binding::MOUSE_LEFT,
                !approach && (slot == 0 || (t / 150) % 2 == 1) && (t + 5 * slot) % 17 < 2,
            );
            // Un appui tous les 36 tours : la fenêtre (14 pas) et la parade ratée (18 pas) sont
            // finies avant le suivant.
            acc.set(
                Control::Parry,
                binding::MOUSE_RIGHT,
                !approach && slot == 1 && (t / 150).is_multiple_of(2) && t % 36 < 1,
            );
        }
    }

    /// Deux combattants qui s'approchent puis frappent exactement au même pas : des chocs de lames.
    fn clash_script(pair: &mut Pair<Game>, _t: usize) {
        use crate::host::Shown;
        let game = pair.loops[0].game().unwrap();
        let x = [game.view(0).pos.x / 256, game.view(1).pos.x / 256];
        // L'appui suit le pas de chaque hôte, et non le tour : sous le retard du lien, les deux
        // hôtes n'en sont pas au même pas au même tour, et des coups décalés d'un pas donnent une
        // touche (le premier actif touche, règles de la spec 009), jamais un choc.
        let next = [0, 1].map(|s| pair.loops[s].game().unwrap().step() + 1);
        for (slot, acc) in pair.acc.iter_mut().enumerate() {
            let (me, other) = (x[slot], x[1 - slot]);
            let toward = if other > me {
                Control::Right
            } else {
                Control::Left
            };
            let approach = (other - me).abs() > 100;

            acc.set(toward, binding::DIRECTION_KEYS, approach);
            acc.set(
                Control::Action,
                binding::MOUSE_LEFT,
                !approach && next[slot] % 17 == 0,
            );
        }
    }

    /// Ce qu'une suite de numéros vus image par image donne avec la règle hors ligne (ADR 0006)
    /// et en ligne (ADR 0011), et les événements réels : numéros distincts du jeu confirmé d'une
    /// traite, pour l'hôte 0 et le joueur 0.
    fn signal_plays(slot: usize, number: fn(&sb_sim::FighterView) -> u32) -> [usize; 3] {
        fighter_plays(fight_script, slot, number)
    }

    fn fighter_plays(
        script: fn(&mut Pair<Game>, usize),
        slot: usize,
        number: fn(&sb_sim::FighterView) -> u32,
    ) -> [usize; 3] {
        let mut pair = smoothed_pair(lagging());
        let (mut offline_mark, mut online_mark) = (0u32, 0u32);
        let (mut offline, mut online) = (0, 0);
        for t in 0..1500 {
            script(&mut pair, t);
            pair.tour([true; 2]);
            let game = pair.loops[0].game().unwrap();
            let n = number(&game.as_sabre().unwrap().fighter_view(slot));
            offline += usize::from(crate::view::refusal_sound_due(&mut offline_mark, n));
            online += usize::from(crate::smoothing::online_signal_due(&mut online_mark, n));
        }
        assert!(pair.replayed[0] > 0, "real rollbacks");
        let mut real = std::collections::BTreeSet::new();
        let mut game = Game::Sabre(Sabre::new(2, 1));
        for step in &pair.confirmed[0] {
            game.advance(&step.inputs);
            let n = number(&game.as_sabre().unwrap().fighter_view(slot));
            if n != 0 {
                real.insert(n);
            }
        }
        [offline, online, real.len()]
    }

    #[test]
    fn hit_signal_plays_once_per_real_event_under_rollback() {
        let [offline, online, real] = signal_plays(0, |f| f.hit_at);
        assert!(real >= 3, "the script gets the fighter hit: {real}");
        assert_eq!(
            online, real,
            "one sound per real hit, none twice, none lost"
        );
        assert!(online <= offline, "never more sounds than the old rule");
    }

    #[test]
    fn parry_signal_plays_once_per_real_event_under_rollback() {
        let [offline, online, real] = signal_plays(1, |f| f.parried_at);
        assert!(real >= 1, "the script gets a parry: {real}");
        assert_eq!(online, real, "one sound per real parry");
        assert!(online <= offline, "never more sounds than the old rule");
    }

    /// Pour les signaux de mouvement, denses et à prédire (une entrée qui change fait un saut ou un
    /// atterrissage à un autre pas) : un son par événement réel, à peu près. Les deux risques
    /// acceptés par l'ADR 0011 (section 3, limites connues) sont bornés séparément : un événement
    /// prédit à tort a déjà fait son bruit (au plus un son en trop pour 6 réels), et deux vrais
    /// événements à moins de 9 pas n'en font qu'un (au plus un son perdu pour 12 réels). Mesuré
    /// le 19 décembre 2026 : sauts 36 pour 37, atterrissages 16 pour 14, dashs 12 pour 12.
    fn assert_close(online: usize, real: usize, what: &str) {
        assert!(
            online.saturating_sub(real) * 6 <= real,
            "{what}: {online} sounds for {real} real events (too many ghosts)"
        );
        assert!(
            real.saturating_sub(online) * 12 <= real,
            "{what}: {online} sounds for {real} real events (too many lost)"
        );
    }

    /// Un coureur qui court d'un bord à l'autre de l'arène de test, saute (et double-saute) et
    /// dashe à des rythmes différents : sauts, atterrissages et dashs réels.
    fn mover_script(pair: &mut Pair<Game>, t: usize) {
        let acc = &mut pair.acc[0];
        let going_right = (t / 90).is_multiple_of(2);
        acc.set(Control::Right, binding::DIRECTION_KEYS, going_right);
        acc.set(Control::Left, binding::DIRECTION_KEYS, !going_right);
        acc.set(Control::Jump, binding::SPACE, t % 70 < 3 || t % 70 == 25);
        acc.set(Control::Defense, binding::SHIFT, t % 110 < 2);
    }

    /// Un coureur qui saute et double-saute en tenant la touche (pose de saut longue). Avec un
    /// simple appui d'un pas, la pose `DoubleJump` ne dure qu'un ou deux pas (saut coupé : la
    /// simulation arrête la montée au relâchement) : un rollback qui arrive plus tard la
    /// efface avant qu'elle soit lue, et le son est perdu. Mesuré le 21 décembre 2026 : 13 sons
    /// pour 15 doubles sauts réels avec `mover_script` (appuis d'un pas), dont deux de 1 et 2 pas.
    /// C'est la limite de la lecture de la pose, pas un défaut du signal ; un joueur qui tient la
    /// touche n'a pas ce cas.
    fn hopper_script(pair: &mut Pair<Game>, t: usize) {
        let acc = &mut pair.acc[0];
        let going_right = (t / 90).is_multiple_of(2);
        acc.set(Control::Right, binding::DIRECTION_KEYS, going_right);
        acc.set(Control::Left, binding::DIRECTION_KEYS, !going_right);
        let phase = t % 90;
        acc.set(
            Control::Jump,
            binding::SPACE,
            phase < 14 || (32..52).contains(&phase),
        );
    }

    /// Un coureur qui court sans sauter, d'un bord à l'autre : des contacts de pied à la chaîne.
    fn runner_script(pair: &mut Pair<Game>, t: usize) {
        let acc = &mut pair.acc[0];
        let going_right = (t / 150).is_multiple_of(2);
        acc.set(Control::Right, binding::DIRECTION_KEYS, going_right);
        acc.set(Control::Left, binding::DIRECTION_KEYS, !going_right);
    }

    /// Joue `mover_script` sous rollback et compte, pour l'hôte 1 qui voit le coureur à travers
    /// des prédictions : [règle hors ligne, règle en ligne, événements réels distincts].
    fn mover_plays(number: fn(&sb_sim::PlayerView) -> u32) -> [usize; 3] {
        script_plays(mover_script, 1, move |v, _| number(v))
    }

    /// Comme `mover_plays`, avec le script au choix et un signal qui lit aussi le pas affiché.
    /// `min_steps` : durée minimale, en pas, d'un événement réel pour compter (1 : tous). Un signal
    /// lu sur une pose qui ne dure qu'un ou deux pas peut être effacé par un rollback avant
    /// d'être vu : ces événements-là sont hors de la garantie de l'ADR 0011.
    fn script_plays(
        script: fn(&mut Pair<Game>, usize),
        min_steps: u32,
        number: impl Fn(&sb_sim::PlayerView, u32) -> u32,
    ) -> [usize; 3] {
        use crate::host::Shown;
        use sb_sim::{ArenaId, Sandbox};
        let mut pair = pair_of(
            [0, 1].map(|_| Game::Sandbox(Sandbox::new(2, 1, ArenaId::TestArena))),
            lagging(),
            DuelSettings::default(),
        );
        let (mut offline_mark, mut online_mark) = (0u32, 0u32);
        let (mut offline, mut online) = (0, 0);
        for t in 0..1500 {
            script(&mut pair, t);
            pair.tour([true; 2]);
            let watched = pair.loops[1].game().unwrap();
            let n = number(&watched.view(0), watched.step());
            offline += usize::from(crate::view::refusal_sound_due(&mut offline_mark, n));
            online += usize::from(crate::smoothing::online_signal_due(&mut online_mark, n));
        }
        assert!(pair.replayed[1] > 0, "real rollbacks on the watching host");
        let mut game = Game::Sandbox(Sandbox::new(2, 1, ArenaId::TestArena));
        let mut lasted = std::collections::BTreeMap::<u32, u32>::new();
        for step in &pair.confirmed[1] {
            game.advance(&step.inputs);
            let n = number(&game.view(0), game.step());
            if n != 0 {
                *lasted.entry(n).or_default() += 1;
            }
        }
        let real = lasted.values().filter(|&&steps| steps >= min_steps).count();
        [offline, online, real]
    }

    #[test]
    fn jump_signal_plays_once_per_real_event_under_rollback() {
        let [offline, online, real] = mover_plays(crate::view::jump_signal);
        assert!(real >= 10, "the runner jumps: {real}");
        assert_close(online, real, "jump");
        assert!(online <= offline, "never more sounds than the old rule");
    }

    #[test]
    fn landing_signal_plays_once_per_real_event_under_rollback() {
        let [offline, online, real] = mover_plays(crate::view::landing_signal);
        assert!(real >= 10, "the runner lands: {real}");
        assert_close(online, real, "landing");
        assert!(online <= offline, "never more sounds than the old rule");
    }

    #[test]
    fn dash_signal_plays_once_per_real_event_under_rollback() {
        let [offline, online, real] = mover_plays(crate::view::dash_signal);
        assert!(real >= 5, "the runner dashes: {real}");
        assert_close(online, real, "dash");
        assert!(online <= offline, "never more sounds than the old rule");
    }

    #[test]
    fn double_jump_signal_plays_once_per_real_event_under_rollback() {
        // Les doubles sauts dont la pose dure au moins 6 pas (plus que le retard du lien) : les
        // coupés à 1 ou 2 pas sont hors garantie, voir `hopper_script`.
        let [offline, online, real] =
            script_plays(hopper_script, 6, |v, _| crate::view::double_jump_signal(v));
        assert!(real >= 5, "the runner double jumps: {real}");
        assert_close(online, real, "double jump");
        assert!(online <= offline, "never more sounds than the old rule");
    }

    #[test]
    fn footstep_signal_plays_once_per_real_contact_under_rollback() {
        let [offline, online, real] = script_plays(runner_script, 1, crate::view::footstep_signal);
        assert!(real >= 20, "the runner runs: {real}");
        assert_close(online, real, "footstep");
        assert!(online <= offline, "never more sounds than the old rule");
    }

    #[test]
    fn slide_signal_plays_once_per_real_event_under_rollback() {
        let [offline, online, real] =
            script_plays(slab_script, 1, |v, _| crate::view::slide_signal(v));
        assert!(real >= 3, "the runner slides under the slab: {real}");
        assert_close(online, real, "slide");
        assert!(online <= offline, "never more sounds than the old rule");
    }

    #[test]
    fn sabre_action_signals_play_once_per_real_event_under_rollback() {
        let [_, online, real] = signal_plays(0, crate::view::attack_signal);
        assert!(real >= 3, "the script attacks: {real}");
        assert_eq!(online, real, "one sound per real attack");
        let [_, online, real] = signal_plays(1, crate::view::parry_missed_signal);
        assert!(real >= 1, "the script misses a parry: {real}");
        assert_eq!(online, real, "one sound per real missed parry");
        let [_, online, real] = signal_plays(0, crate::view::stunned_signal);
        assert!(real >= 1, "the script gets a fighter stunned: {real}");
        assert_eq!(online, real, "one sound per real stun");
        let [_, online, real] = fighter_plays(clash_script, 0, crate::view::clash_signal);
        assert_eq!(online, real, "one sound per real clash ({real})");
        assert!(real >= 1, "the script clashes: {real}");
    }

    /// Le Sabre joué sous rollback par l'hôte 0, longtemps : ce que donnent les sons de fin de
    /// manche, de départ et d'élimination (règle en ligne) contre les événements réels.
    /// Renvoie [élimination en ligne, réelles, fins de manche en ligne, réelles, départs en
    /// ligne, réels].
    fn match_plays() -> [usize; 10] {
        let mut pair = smoothed_pair(lagging());
        let mut marks = crate::view::MatchMarks::default();
        let (mut end_mark, mut start_mark) = (0u32, 0u32);
        let (mut ready_mark, mut over_mark) = (0u32, 0u32);
        let mut elim_marks = [0u32; 2];
        let (mut elim, mut end, mut start, mut ready, mut over) = (0, 0, 0, 0, 0);
        for t in 0..6000 {
            fight_script(&mut pair, t);
            pair.tour([true; 2]);
            let sabre = pair.loops[0].game().unwrap().as_sabre().unwrap();
            let m = sabre.match_view();
            let sig = crate::view::match_signals(&m, &mut marks);
            end += usize::from(crate::smoothing::online_signal_due(&mut end_mark, sig.end));
            start += usize::from(crate::smoothing::online_signal_due(
                &mut start_mark,
                sig.start,
            ));
            ready += usize::from(crate::smoothing::online_signal_due(
                &mut ready_mark,
                sig.ready,
            ));
            over += usize::from(crate::smoothing::online_signal_due(
                &mut over_mark,
                sig.over,
            ));
            for (slot, mark) in elim_marks.iter_mut().enumerate() {
                let n = crate::view::elimination_signal(&sabre.fighter_view(slot), &m);
                elim += usize::from(crate::smoothing::online_signal_due(mark, n));
            }
        }
        assert!(pair.replayed[0] > 0, "real rollbacks");
        // Les événements réels, d'après la partie jouée d'une traite : les transitions de phase
        // elles-mêmes, et les touches qui gagnent la manche.
        use sb_sim::MatchPhase::{Fighting, HitStop, Neutral, Over};
        let mut game = Game::Sabre(Sabre::new(2, 1));
        let mut before = Neutral;
        let (mut real_end, mut real_start) = (0, 0);
        // Le match commence en `Neutral` : un « Prêts ? » dès le premier pas.
        let (mut real_ready, mut real_over) = (1, 0);
        let mut real_elim = std::collections::BTreeSet::new();
        for step in &pair.confirmed[0] {
            game.advance(&step.inputs);
            let sabre = game.as_sabre().unwrap();
            let m = sabre.match_view();
            real_end += usize::from(
                matches!(before, Fighting | HitStop) && matches!(m.phase, Neutral | Over),
            );
            real_start += usize::from(before == Neutral && m.phase == Fighting);
            real_ready += usize::from(before != Neutral && m.phase == Neutral);
            real_over += usize::from(before != Over && m.phase == Over);
            before = m.phase;
            for slot in 0..2 {
                let f = sabre.fighter_view(slot);
                // Une touche qui met le combattant à 0 touche, vue au pas de la touche.
                if m.phase == HitStop && f.touches_left == 0 && f.hit_at + 1 == m.phase_since {
                    real_elim.insert((slot, f.hit_at));
                }
            }
        }
        [
            elim,
            real_elim.len(),
            end,
            real_end,
            start,
            real_start,
            ready,
            real_ready,
            over,
            real_over,
        ]
    }

    #[test]
    fn round_sounds_play_once_per_real_event_under_rollback() {
        let [
            elim,
            real_elim,
            end,
            real_end,
            start,
            real_start,
            ready,
            real_ready,
            over,
            real_over,
        ] = match_plays();
        assert!(real_end >= 2, "the script ends rounds: {real_end}");
        assert_eq!(end, real_end, "one end-of-round sound per real end");
        assert_eq!(
            start, real_start,
            "one start sound per round, the first round included"
        );
        assert!(real_elim >= 2, "winning touches: {real_elim}");
        assert_eq!(elim, real_elim, "one elimination sound per winning touch");
        assert!(real_ready >= 3, "rounds begin: {real_ready}");
        assert_eq!(
            ready, real_ready,
            "one ready announcement per neutral phase"
        );
        assert!(real_over >= 1, "the script ends a match: {real_over}");
        assert_eq!(over, real_over, "one victory per match end ({real_over})");
    }

    /// Un coureur qui glisse sous la dalle basse de l'arène de test, aller et retour, et appuie
    /// sur le dash là-dessous : chaque appui y est un dash refusé faute de place.
    fn slab_script(pair: &mut Pair<Game>, t: usize) {
        use crate::host::Shown;
        let x = pair.loops[0].game().unwrap().view(0).pos.x / 256;
        let going_right = (t / 160).is_multiple_of(2);
        let acc = &mut pair.acc[0];
        acc.set(Control::Right, binding::DIRECTION_KEYS, going_right);
        acc.set(Control::Left, binding::DIRECTION_KEYS, !going_right);
        let before_slab = (300..430).contains(&x) || (570..700).contains(&x);
        acc.set(Control::Down, binding::DIRECTION_KEYS, before_slab);
        acc.set(
            Control::Defense,
            binding::SHIFT,
            (420..580).contains(&x) && t % 12 < 1,
        );
    }

    #[test]
    fn dash_refusal_signal_plays_once_per_real_refusal_under_rollback() {
        use crate::host::Shown;
        use sb_sim::{ArenaId, Sandbox};
        let mut pair = pair_of(
            [0, 1].map(|_| Game::Sandbox(Sandbox::new(2, 1, ArenaId::TestArena))),
            lagging(),
            DuelSettings::default(),
        );
        // L'hôte 1 voit le coureur (emplacement 0) à travers des prédictions de ses entrées.
        let (mut offline_mark, mut online_mark) = (0u32, 0u32);
        let (mut offline, mut online) = (0, 0);
        for t in 0..1500 {
            slab_script(&mut pair, t);
            pair.tour([true; 2]);
            let n = pair.loops[1].game().unwrap().view(0).dash_refused_at;
            offline += usize::from(crate::view::refusal_sound_due(&mut offline_mark, n));
            online += usize::from(crate::smoothing::online_signal_due(&mut online_mark, n));
        }
        assert!(pair.replayed[1] > 0, "real rollbacks on the watching host");
        // Les refus réels, d'après la partie jouée d'une traite avec les pas confirmés.
        let mut game = Game::Sandbox(Sandbox::new(2, 1, ArenaId::TestArena));
        let (mut real, mut real_mark) = (0, 0u32);
        for step in &pair.confirmed[1] {
            game.advance(&step.inputs);
            real += usize::from(crate::smoothing::online_signal_due(
                &mut real_mark,
                game.view(0).dash_refused_at,
            ));
        }
        assert!(real >= 3, "the runner is refused under the slab: {real}");
        assert_eq!(online, real, "one sound per real refusal");
        assert!(online <= offline);
    }

    /// Spec 006, tâche 20 : trois machines d'un groupe, en mémoire. Pendant la synchronisation, la
    /// boucle lit « n sur 2 prêts » et qui manque ; en jeu, un ping (ou « — ») par pair et aucune
    /// attente. Borné par un nombre d'images, pas par une durée.
    #[test]
    fn a_group_loop_reads_its_peers_from_the_handshake_to_the_game() {
        use sb_net::transport::mesh::MemoryMesh;
        use sb_net::{Session, SessionSettings};
        use sb_sim::{ArenaId, Sandbox};

        let ids = [PeerId(1), PeerId(2), PeerId(3)];
        let (mesh, sockets) = MemoryMesh::new(&ids, LinkSettings::default(), 9).unwrap();
        let mut loops: Vec<OnlineLoop<Sandbox>> = sockets
            .into_iter()
            .enumerate()
            .map(|(slot, socket)| {
                let peers: Vec<(usize, PeerId)> = (0..3)
                    .filter(|&other| other != slot)
                    .map(|other| (other, ids[other]))
                    .collect();
                let session = Session::new(
                    Sandbox::new(3, 7, ArenaId::TestArena),
                    3,
                    slot,
                    &peers,
                    socket,
                    // Sans échéance : une machine lente ne peut pas échouer sur `SyncTimeout`.
                    SessionSettings::default(),
                )
                .unwrap();
                OnlineLoop::new(session)
            })
            .collect();
        assert!(loops.iter().all(|l| l.players() == 3));
        let first = online_texts::group_banner(
            &loops[0].status(),
            loops[0].group_view().expect("read at creation"),
        );
        assert_eq!(
            first.text,
            "Synchronisation : 0 sur 2 prêts.\nManquent : J2 et J3."
        );
        let mut saw_progress = false;
        for _ in 0..20_000 {
            for online in loops.iter_mut() {
                online.run_frame(STEP, StepInput::default).unwrap();
            }
            mesh.next_tour();
            if let Some(view) = loops[0].group_view() {
                let text = online_texts::group_banner(&loops[0].status(), view).text;
                saw_progress |=
                    text.starts_with("Synchronisation : ") && text.contains(" sur 2 prêts");
            }
            if loops.iter().all(|l| l.status() == OnlineStatus::Running) {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(saw_progress, "the synchronization text was read");
        assert!(loops.iter().all(|l| l.status() == OnlineStatus::Running));
        for (slot, online) in loops.iter().enumerate() {
            let view = online.group_view().unwrap();
            assert_eq!(view.peers.len(), 2);
            assert!(view.peers.iter().all(|p| p.slot != slot));
            assert!(view.sync.missing.is_empty());
            let hud = online_texts::hud_for(&online.status(), Some(slot), None, Some(view));
            assert!(hud.ping.starts_with("Ping max : "), "{}", hud.ping);
            assert_eq!(hud.peers.len(), 2);
        }
    }

    /// Spec 006, critère 26 : l'échéance de la poignée de main d'un groupe arrive à l'écran avec
    /// les joueurs manquants. Horloge manuelle : ni pause ni temps réel. Seule la machine 0 joue,
    /// les deux autres ne répondent jamais.
    #[test]
    fn a_group_loop_that_times_out_names_who_did_not_answer() {
        use sb_net::transport::mesh::MemoryMesh;
        use sb_net::{GROUP_SYNC_TIMEOUT, Session, SessionClock, SessionSettings};
        use sb_sim::{ArenaId, Sandbox};

        let ids = [PeerId(1), PeerId(2), PeerId(3)];
        let (_mesh, mut sockets) = MemoryMesh::new(&ids, LinkSettings::default(), 9).unwrap();
        let clock = SessionClock::manual();
        let mut session = Session::new(
            Sandbox::new(3, 7, ArenaId::TestArena),
            3,
            0,
            &[(1, ids[1]), (2, ids[2])],
            sockets.remove(0),
            SessionSettings::group(),
        )
        .unwrap();
        session.set_clock(clock.clone());
        let mut online = OnlineLoop::new(session);
        online.run_frame(STEP, StepInput::default).unwrap();
        assert_eq!(online.status(), OnlineStatus::Synchronizing);
        clock.advance(GROUP_SYNC_TIMEOUT + Duration::from_secs(1));
        online.run_frame(STEP, StepInput::default).unwrap();
        let expected = "J2 et J3 n'ont pas répondu en 30 s. Vérifie que chaque joueur a lancé \
                        la partie, puis relance-la.";
        assert_eq!(online.status(), OnlineStatus::Failed(expected.to_owned()));
        assert_eq!(
            online.failure(),
            Some(format!("Partie en ligne refusée : {expected}").as_str())
        );
        assert!(online.refused(), "no step was ever played");
    }

    #[test]
    fn a_panic_while_a_group_synchronizes_is_a_group_refusal() {
        use sb_net::transport::mesh::MemoryMesh;
        use sb_net::{Session, SessionSettings};
        use sb_sim::{ArenaId, Sandbox};

        let ids = [PeerId(1), PeerId(2), PeerId(3)];
        let (_mesh, mut sockets) = MemoryMesh::new(&ids, LinkSettings::default(), 9).unwrap();
        let session = Session::new(
            Sandbox::new(3, 7, ArenaId::TestArena),
            3,
            0,
            &[(1, ids[1]), (2, ids[2])],
            sockets.remove(0),
            SessionSettings::group(),
        )
        .unwrap();
        let mut online = OnlineLoop::new(session);
        let _ = online.abort("boom".to_owned());
        assert_eq!(
            online.failure(),
            Some(
                "Partie en ligne refusée : le jeu a rencontré une erreur. Ferme-le, puis \
                 relance-le."
            )
        );
        assert!(online.refused());
    }

    /// J1 et J2 se synchronisent, J3 n'est pas lancé, J2 ferme : la session dit `Interrupted`
    /// pendant la poignée de main, sans qu'aucun pas soit possible. L'échéance reste un refus.
    #[test]
    fn a_peer_leaving_during_the_handshake_does_not_start_the_game() {
        use sb_net::transport::mesh::MemoryMesh;
        use sb_net::{GROUP_SYNC_TIMEOUT, Session, SessionClock, SessionSettings};
        use sb_sim::{ArenaId, Sandbox};

        let ids = [PeerId(1), PeerId(2), PeerId(3)];
        let (mesh, sockets) = MemoryMesh::new(&ids, LinkSettings::default(), 9).unwrap();
        let clock = SessionClock::manual();
        let mut loops: Vec<OnlineLoop<Sandbox>> = sockets
            .into_iter()
            .take(2)
            .enumerate()
            .map(|(slot, socket)| {
                let peers: Vec<(usize, PeerId)> =
                    (0..3).filter(|&s| s != slot).map(|s| (s, ids[s])).collect();
                let settings = SessionSettings {
                    disconnect_notify_delay: Duration::from_millis(100),
                    ..SessionSettings::group()
                };
                let game = Sandbox::new(3, 7, ArenaId::TestArena);
                let mut session = Session::new(game, 3, slot, &peers, socket, settings).unwrap();
                session.set_clock(clock.clone());
                OnlineLoop::new(session)
            })
            .collect();
        let start = Instant::now();
        let frame = |loops: &mut [OnlineLoop<Sandbox>]| {
            for online in loops {
                online.run_frame(STEP, StepInput::default).unwrap();
            }
            mesh.next_tour();
            std::thread::sleep(Duration::from_millis(1));
            assert!(start.elapsed() < DEADLINE);
        };
        while loops[0].group_view().unwrap().sync.missing != [2] {
            frame(&mut loops);
        }
        loops.truncate(1);
        while !matches!(loops[0].status(), OnlineStatus::Interrupted { slot: 1, .. }) {
            frame(&mut loops);
        }
        for _ in 0..10 {
            frame(&mut loops);
        }
        assert!(!loops[0].refused(), "still waiting");
        clock.advance(GROUP_SYNC_TIMEOUT + Duration::from_secs(1));
        frame(&mut loops);
        assert!(matches!(loops[0].status(), OnlineStatus::Failed(_)));
        assert_eq!(loops[0].game().unwrap().step(), 0);
        assert!(loops[0].refused(), "no step was ever asked");
    }
}
