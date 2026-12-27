//! La revanche en ligne côté hôte (spec 008, critère 31 bis ; ADR 0011, « Revanche en ligne ») : suit
//! le vote (`crate::rematch`), ferme la session du match fini et en ouvre une autre, ou dit qui est
//! parti. Godot lit un état (`RematchState`) et transmet un choix : rien ne se décide là-bas.
//!
//! **Fermer sans perdre personne.** La première machine qui ferme sa session le fait, en règle
//! générale, sûre que toutes ont lu la décision (`KNOWN_AFTER` pas confirmés plus loin). Une machine
//! à qui manquent alors les derniers paquets connaît donc déjà la décision : si plus rien n'est
//! confirmé pendant `STALL_LIMIT`, elle passe aussi au match suivant. Ce second chemin ne prouve
//! rien sur les autres : après une vraie coupure, l'un peut ouvrir la revanche et l'autre avoir
//! renoncé. Aucun match ne commence alors, puisqu'il faut tout le monde, et `JOIN_LIMIT` y met fin.
//!
//! **Se retrouver.** Pendant ce décalage, la machine en retard répond aux demandes de la nouvelle
//! session par sa carte de l'ancien match (`sb_net::transport::card`). La session d'une revanche ne
//! surveille donc pas les cartes différentes (`duel::Meeting::Rematch`) : le socket continue de
//! jeter tout ce qui n'a pas la bonne carte, et la poignée de main aboutit quand l'autre arrive. Son
//! échéance est comptée ici (`JOIN_LIMIT`).
//!
//! Les durées sont comptées en temps d'image (`dt`), comme les pas.

use super::{Host, Start};
use crate::online_loop::OnlineStatus;
use crate::recording::Recording;
use crate::rematch::{KNOWN_AFTER, Verdict, Vote, rematch_seed};

/// Après la décision, attente d'un nouveau pas confirmé avant de changer de match sans lui. Assez
/// long pour une coupure passagère : partir trop tôt priverait l'autre des pas qui lui manquent.
const STALL_LIMIT: f64 = 2.0;

/// Silence d'un joueur, compté depuis l'interruption signalée par la session (1 s), au bout
/// duquel, le match fini, il est tenu pour parti : 5 s en tout (P).
const SILENCE_LIMIT: f64 = 4.0;

/// Le plus long départ : au-delà, « Retour au menu » n'attend plus que les autres l'aient lu.
const LEAVE_LIMIT: f64 = 1.5;

/// La plus longue poignée de main d'une revanche (P).
const JOIN_LIMIT: f64 = 10.0;

/// Ce que l'écran de résultat doit montrer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RematchState {
    /// Pas de match en ligne fini : rien à montrer.
    #[default]
    Off,
    /// Le joueur local n'a pas encore choisi.
    Vote,
    /// Il a accepté, d'autres n'ont pas répondu.
    Waiting,
    /// Il part : les autres sont prévenus.
    Leaving,
    /// Tous ont accepté : le match suivant se prépare.
    Starting,
    /// Un joueur est parti : pas de revanche.
    Left,
    /// Le joueur local peut quitter la partie.
    Bye,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Stage {
    /// Partie en cours, ou vote (l'état du vote est dans la boucle en ligne).
    #[default]
    Idle,
    /// La session de la revanche est ouverte, aucun pas n'y est encore confirmé.
    Joining,
    /// Fini : ces joueurs sont partis (vide : la revanche n'a pas pu s'ouvrir). `parked` : il n'y a
    /// plus de session à faire avancer.
    Left {
        slots: Vec<usize>,
        parked: bool,
    },
    Bye,
}

/// Le relevé d'un match que sa revanche vient de remplacer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FinishedMatch {
    pub report: String,
    pub local_slot: Option<usize>,
}

/// Où en est la revanche, et depuis quand.
#[derive(Debug, Default)]
pub(super) struct Rematch {
    stage: Stage,
    /// Dernier pas confirmé vu, et temps écoulé depuis.
    confirmed: u32,
    stalled: f64,
    silent: f64,
    leaving: f64,
    joining: f64,
    finished: Option<FinishedMatch>,
    /// Le match fini, tant que le suivant n'a aucun pas : F5 écrit encore celui-là.
    kept: Option<(Recording, FinishedMatch)>,
}

impl Rematch {
    /// La session de la revanche s'ouvre, personne n'est sûr d'y jouer avec tous.
    pub(super) fn is_opening(&self) -> bool {
        self.stage == Stage::Joining
    }

    /// Il ne reste aucune session à faire avancer.
    pub(super) fn is_parked(&self) -> bool {
        matches!(self.stage, Stage::Left { parked: true, .. })
    }
}

impl Host {
    pub fn rematch_state(&self) -> RematchState {
        // Panique ou erreur de session, même pendant l'ouverture d'une revanche : l'écran d'erreur.
        if self.failure().is_some() {
            return RematchState::Off;
        }
        match self.rematch.stage {
            Stage::Joining => return RematchState::Starting,
            Stage::Left { .. } => return RematchState::Left,
            Stage::Bye => return RematchState::Bye,
            Stage::Idle => {}
        }
        let Some((online, ballot)) = self.online.as_ref().and_then(|o| Some((o, o.ballot()?)))
        else {
            return RematchState::Off;
        };
        match online.vote() {
            Some(Vote::Leave) => RematchState::Leaving,
            _ if ballot.agreed() => RematchState::Starting,
            Some(Vote::Rematch) => RematchState::Waiting,
            None => RematchState::Vote,
        }
    }

    /// Les joueurs que l'écran nomme : qui est attendu, ou qui est parti.
    pub fn rematch_slots(&self) -> Vec<usize> {
        if let Stage::Left { slots, .. } = &self.rematch.stage {
            return slots.clone();
        }
        let local = self.online.as_ref().and_then(|online| online.local_slot());
        self.online
            .as_ref()
            .and_then(|online| online.ballot())
            .map_or_else(Vec::new, |ballot| ballot.undecided())
            .into_iter()
            .filter(|&slot| Some(slot) != local)
            .collect()
    }

    /// Graine du match en ligne, une autre à chaque revanche.
    pub fn online_seed(&self) -> Option<u64> {
        self.online.as_ref()?.seed()
    }

    /// Les autres joueurs qui ont accepté.
    pub fn rematch_accepted(&self) -> Vec<usize> {
        let Some(online) = &self.online else {
            return Vec::new();
        };
        online
            .ballot()
            .map_or_else(Vec::new, |ballot| ballot.accepted())
            .into_iter()
            .filter(|&slot| Some(slot) != online.local_slot())
            .collect()
    }

    /// Le joueur choisit « Revanche ». Faux si ce n'est pas le moment.
    pub fn accept_rematch(&mut self) -> bool {
        if self.rematch_state() != RematchState::Vote {
            return false;
        }
        if let Some(online) = self.online.as_mut() {
            online.set_vote(Vote::Rematch);
        }
        true
    }

    /// Le joueur choisit « Retour au menu », possible à tout moment après la fin. Tant que l'accord
    /// n'est pas lu, son départ est un vote que tous liront ; après, il part tout de suite.
    pub fn leave_rematch(&mut self) -> bool {
        match self.rematch_state() {
            RematchState::Off => false,
            RematchState::Vote | RematchState::Waiting => {
                if let Some(online) = self.online.as_mut() {
                    online.set_vote(Vote::Leave);
                }
                true
            }
            RematchState::Leaving => true,
            RematchState::Starting | RematchState::Left | RematchState::Bye => {
                self.rematch.stage = Stage::Bye;
                true
            }
        }
    }

    /// Le relevé du match remplacé par sa revanche, une seule fois.
    pub fn take_finished_match(&mut self) -> Option<FinishedMatch> {
        self.rematch.finished.take()
    }

    /// L'enregistrement du match fini, tant que sa revanche n'a aucun pas confirmé.
    pub fn kept_recording(&self) -> Option<&Recording> {
        self.rematch.kept.as_ref().map(|(recording, _)| recording)
    }

    /// Le relevé qui va avec `kept_recording`.
    pub fn kept_match(&self) -> Option<&FinishedMatch> {
        self.rematch.kept.as_ref().map(|(_, finished)| finished)
    }

    /// Après chaque image en ligne.
    pub(super) fn follow_rematch(&mut self, dt: f64) {
        match self.rematch.stage {
            Stage::Idle => self.follow_vote(dt),
            Stage::Joining => self.follow_join(dt),
            Stage::Left { .. } | Stage::Bye => {}
        }
    }

    fn follow_vote(&mut self, dt: f64) {
        let Some(online) = &self.online else { return };
        let Some(ballot) = online.ballot() else {
            return;
        };
        // Désynchronisation ou erreur : l'écran d'erreur, comme pendant le match.
        if online.failure().is_some() {
            return;
        }
        let status = online.status();
        let confirmed = online.confirmed_step();
        let state = &mut self.rematch;
        if confirmed > state.confirmed {
            state.confirmed = confirmed;
            state.stalled = 0.0;
        } else {
            state.stalled += dt;
        }
        let interrupted = matches!(status, OnlineStatus::Interrupted { .. });
        state.silent = if interrupted { state.silent + dt } else { 0.0 };
        let over = status.is_final();
        // Tous ont lu le pas de la décision.
        let known = |step: u32| confirmed >= step + KNOWN_AFTER;
        if online.vote() == Some(Vote::Leave) {
            state.leaving += dt;
            let told = matches!(ballot.verdict(), Some(Verdict::Left { step }) if known(step));
            if told || over || state.leaving >= LEAVE_LIMIT {
                state.stage = Stage::Bye;
            }
            return;
        }
        match ballot.verdict() {
            Some(Verdict::Rematch { step }) => {
                if known(step) || over || state.stalled >= STALL_LIMIT {
                    self.open_rematch();
                }
            }
            Some(Verdict::Left { .. }) => {
                state.stage = Stage::Left {
                    slots: ballot.left().to_vec(),
                    parked: false,
                };
            }
            None if over || state.silent >= SILENCE_LIMIT => {
                state.stage = Stage::Left {
                    slots: online.absent_slots(),
                    parked: false,
                };
            }
            None => {}
        }
        // Un joueur tenu pour parti peut revenir, tant que cet écran est ouvert : qu'il lise que nous
        // partons, au lieu d'attendre une revanche. S'il a déjà lu l'accord, ce départ arrive trop
        // tard pour changer la décision (la même chez tous) : sa revanche nous attend, puis
        // `JOIN_LIMIT` le lui dit.
        if matches!(self.rematch.stage, Stage::Left { .. })
            && let Some(online) = self.online.as_mut()
        {
            online.set_vote(Vote::Leave);
        }
    }

    fn follow_join(&mut self, dt: f64) {
        let Some(online) = &self.online else { return };
        let status = online.status();
        // Poignée de main faite, `JOIN_LIMIT` ne compte plus : reste le silence, comme pendant le vote.
        match status {
            OnlineStatus::Synchronizing => self.rematch.joining += dt,
            OnlineStatus::Interrupted { .. } => self.rematch.silent += dt,
            _ => self.rematch.silent = 0.0,
        }
        let synchronizing = status == OnlineStatus::Synchronizing;
        // Un pas confirmé : tout le monde joue. Une erreur garde son écran.
        if online.confirmed_step() > 0 {
            self.rematch.stage = Stage::Idle;
            self.rematch.kept = None;
        } else if online.failure().is_some() {
            self.rematch.stage = Stage::Idle;
        } else if status.is_final()
            || (synchronizing && self.rematch.joining >= JOIN_LIMIT)
            || self.rematch.silent >= SILENCE_LIMIT
        {
            self.rematch.stage = Stage::Left {
                slots: online.absent_slots(),
                parked: true,
            };
        }
    }

    /// Ferme la session du match fini, puis ouvre celle de la revanche : jamais deux sockets.
    fn open_rematch(&mut self) {
        let report = self.online_report().unwrap_or_default();
        let Some(mut old) = self.online.take() else {
            return;
        };
        let finished = FinishedMatch {
            report,
            local_slot: old.local_slot(),
        };
        let recording = old.recording().cloned();
        // La même partie, d'après son en-tête : jeu, options, joueurs.
        let replay = recording.as_ref().and_then(|r| r.replay().ok());
        let local = replay.map_or_else(Start::sabre, |replay| Start {
            players: usize::from(replay.header().players),
            seed: replay.header().seed,
            game: replay.header().game,
        });
        let keep = old.keeps_confirmed();
        let relaunch = old.take_relaunch();
        drop(old);
        // Seule la graine change ici : le reste de la partie (jeu, places, options comme l'arène)
        // est retenu par `launch`, écrit au premier lancement (`duel.rs`, `room.rs`...).
        let opened = relaunch.map(|mut relaunch| {
            relaunch.number += 1;
            relaunch.seed = rematch_seed(relaunch.seed, relaunch.number);
            let mut online = (relaunch.launch)(relaunch.seed)?;
            online.keep_confirmed(keep);
            Ok::<_, String>(online.with_relaunch(relaunch))
        });
        let stage = match opened {
            Some(Ok(online)) => {
                self.install_online(online);
                Stage::Joining
            }
            // Port repris entre-temps, Steam arrêté : l'écran garde une partie locale figée,
            // le temps de dire que la revanche n'a pas pu s'ouvrir.
            Some(Err(_)) | None => {
                self.start(local);
                Stage::Left {
                    slots: Vec::new(),
                    parked: true,
                }
            }
        };
        self.rematch = Rematch {
            stage,
            kept: recording.map(|recording| (recording, finished.clone())),
            finished: Some(finished),
            ..Rematch::default()
        };
    }
}
