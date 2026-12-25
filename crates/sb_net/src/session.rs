//! Session pair à pair d'un mini-jeu (ADR 0010, points 2 et 3 ; spec 003, critères 30 à 38),
//! de 1 à 8 joueurs (ADR 0014, point 1 ; spec 006, critère 23). Le duel en est le cas à
//! 2 joueurs : `DuelSession` et `DuelSettings` restent, comme alias de `Session` et de
//! `SessionSettings`, et rien ne s'y comporte autrement. À 3 joueurs ou plus, une déconnexion
//! finit aussi la session, pour tout le groupe, comme au duel (décision de Tom du 19 décembre
//! 2026, option 3 de `docs/specs/006-experience-deconnexion.md`) : la politique `Continue` de
//! l'ADR 0014 n'est pas écrite, car GGRS 0.13.0 peut paniquer chez un survivant qui continue.
//! `Session` possède le jeu et la session P2P de GGRS. Le pont ne manipule aucun type de
//! GGRS : seul le socket donné à `new` doit suivre un trait de GGRS (`NonBlockingSocket`), et le
//! pont le reçoit tout fait de `sb_net::transport`. Toutes les requêtes passent par
//! `apply_requests_observed` (ADR 0007), dont l'observateur tient le journal de `take_confirmed`.
//!
//! Lu dans le code de `ggrs` 0.13.0 (`src/sessions/p2p_session.rs`, `src/input_queue.rs`) :
//!
//! - `advance_frame` lit d'abord le réseau (`poll_remote_clients`), puis rend `NotSynchronized`
//!   tant que la poignée de main n'est pas finie ; l'entrée locale n'est alors pas prise ;
//! - une fois en jeu, chaque appel commence par un éventuel rollback (chargement, puis rejeu
//!   avec une sauvegarde avant chaque pas sauf le premier), sauvegarde l'image courante, prend
//!   l'entrée locale, puis avance d'une image seulement si l'image courante a moins de
//!   `max_prediction` images d'avance sur la dernière image confirmée. Fenêtre pleine : pas
//!   d'erreur (la doc de `advance_frame` annonce `PredictionThreshold`, le code ne la rend pas),
//!   seulement des requêtes sans nouvelle avance ;
//! - l'entrée locale est datée de l'image courante. La file d'entrées n'accepte qu'une entrée
//!   par image, la première : tant que l'image est bloquée, les entrées données ensuite sont
//!   jetées sans erreur. L'entrée locale est donc prise au premier appel en jeu pour une image,
//!   et à lui seul. Avec un délai d'entrée de `d`, l'entrée prise à l'image `f` joue à l'image
//!   `f + d` ; les `d` premières images reçoivent l'entrée vide ;
//! - l'avance de l'image `f` à `f + 1` (`AdvanceFrame`) joue les entrées de l'image `f`
//!   (`synchronized_inputs` à l'image courante, puis `advance_frame` de la couche de
//!   synchronisation) : c'est le pas `f + 1` du jeu ;
//! - `confirmed_frame()` est le minimum, sur les joueurs non déconnectés, de la dernière image
//!   dont on a l'entrée (`local_connect_status[..].last_frame`). Pour un joueur distant, elle
//!   n'avance qu'à la réception (`poll_remote_clients`, appelé aussi au début d'`advance_frame`),
//!   image par image et dans l'ordre (GGRS le vérifie) ; pour le joueur local, à la prise de son
//!   entrée, datée de l'image courante plus le délai, après le rollback du même appel. Chaque
//!   entrée reçue est comparée à sa prédiction dès sa réception, mais le chargement et le rejeu
//!   qu'elle demande n'ont lieu qu'au prochain `advance_frame`. Lue juste après les requêtes
//!   d'un `advance`, l'image confirmée `c` dit donc que les pas 1 à `c + 1` déjà simulés l'ont
//!   été avec les entrées de tous les joueurs. Lue après un `poll`, elle peut couvrir des pas
//!   simulés avec une prédiction que la réception vient de démentir, et pas encore rejoués ;
//! - après chaque appel en jeu, l'image courante a au plus `max_prediction` images d'avance sur
//!   l'image confirmée, exactement `max_prediction` quand la fenêtre est pleine. Exception :
//!   tant qu'aucune entrée distante n'est arrivée (image confirmée `NULL_FRAME`, soit -1), GGRS
//!   compte l'avance depuis l'image 0.
//!
//! Événements (tâche 7b), lus dans le même code :
//!
//! - `events()` vide la file, qui garde les 100 derniers. Ils naissent pendant la réception
//!   (`poll_remote_clients`, donc aussi au début d'`advance_frame`), sauf la désynchronisation et
//!   le conseil d'attente, qui ne naissent que dans `advance_frame` ;
//! - interruption et déconnexion se mesurent en temps réel depuis le dernier message reçu, une
//!   fois synchronisé seulement. `NetworkInterrupted` donne le temps restant avant la
//!   déconnexion ; tout message reçu ensuite donne `NetworkResumed`. Quand le jeu est bloqué,
//!   GGRS n'envoie qu'un message de maintien toutes les 200 ms : le délai d'interruption doit
//!   rester bien au-dessus ;
//! - `Disconnected` suit toujours la déconnexion du joueur dans `confirmed_frame()`, sauf dans
//!   `update_player_disconnects`, qui ne déconnecte sans événement qu'un joueur signalé par un
//!   troisième pair : jamais à 2 joueurs. À 3 joueurs ou plus, ce signalement peut donc arriver
//!   avant l'événement (vu sur la CI Windows, PR 84) : les requêtes portent alors l'entrée
//!   `Disconnected` d'un joueur dont aucune déconnexion n'est lue ;
//! - `DesyncDetected` compare la somme d'une image sur `desync_interval`, une fois cette image
//!   confirmée des deux côtés : la détection arrive après la faute. Le rapport de somme est mis
//!   en file au début d'`advance_frame`, et ne part qu'avec une entrée locale ou au passage
//!   suivant au réseau ;
//! - `WaitRecommendation` arrive au plus une fois toutes les 60 images, quand l'avance estimée
//!   sur l'autre bout (moyenne sur les 30 dernières entrées envoyées) atteint 3 images ;
//! - `network_stats` rend `NotEnoughData` pendant la première seconde depuis la création de la
//!   session, puis `Ok` même pendant la poignée de main, avec l'aller-retour à 0 tant qu'aucune
//!   mesure n'a eu lieu : les rapports de qualité ne partent qu'en jeu, toutes les 200 ms. Rien
//!   ne distingue « pas encore mesuré » d'une mesure de 0 ms. `NotSynchronized` une fois le pair
//!   déconnecté. L'âge de la session y est « heure courante moins heure de création »
//!   (`SystemTime`), dans un entier sans signe : une horloge du PC revenue avant la création fait
//!   paniquer GGRS. `Session::network_stats` ne l'interroge alors pas (spec 014, règle 4) ;
//! - coupure d'un seul sens : le bout qui reçoit encore (rapports de qualité, maintien, renvois
//!   d'entrées) ne voit jamais d'interruption, seulement sa fenêtre pleine, et ne déclare la
//!   déconnexion que quand l'autre bout, déconnecté de son côté, se tait : vers deux fois le
//!   délai. D'où le blocage compté par `Session` (ADR 0010, point 3).
//!
//! Lectures par pair (spec 006, critères 26 et 27 ; ADR 0014, point 4 ; tâche 8), en lecture
//! seule : elles ne changent ni l'état de la session ni les appels faits à GGRS.
//!
//! - `sync_progress` et `peers` suivent la poignée de main de chaque pair par les événements
//!   `Synchronizing` et `Synchronized` de GGRS (5 allers-retours par pair, `SYNC_ROUNDTRIPS`).
//!   Une fois la session en jeu, tous les pairs sont synchronisés (`check_initial_sync`), même si
//!   un événement a été perdu (la file de GGRS n'en garde que 100) ;
//! - l'interruption d'un pair est celle que GGRS signale pour lui (silence) : exacte ;
//! - le ping et l'avance de chaque pair viennent de `network_stats`, avec les limites de
//!   `ping_ms` ; les compteurs (`counters`) relèvent le ping à chaque `poll` et `advance` en jeu ;
//! - les messages et octets de chaque pair sont comptés sous GGRS (`counters::Counted`).
//!
//! Déconnexion à N (spec 006, tâche 7, option 3 décidée par Tom le 19 décembre 2026) :
//!
//! - **Qui un blocage attend** (`waiting_for`). GGRS ne le dit pas : son image confirmée est le
//!   minimum, sur les joueurs, de la dernière entrée reçue, et il ne publie que ce minimum. Les
//!   statuts `Predicted` des requêtes n'y suffisent pas (une entrée arrivée conforme à sa
//!   prédiction ne fait rien rejouer, son statut n'est jamais corrigé), ni `network_stats`
//!   (rien pendant la première seconde, et une avance qui mêle le ping). La session lit donc,
//!   sous GGRS, la dernière entrée de chaque pair dont GGRS lui accuse réception
//!   (`counters::acked_frame`), et nomme les pairs dont cette dernière entrée est la plus
//!   ancienne : exactement ceux qui retiennent l'image confirmée de GGRS. Plusieurs pairs à
//!   égalité sont tous attendus ; `status` et la déconnexion nomment le plus petit emplacement.
//!   Limites : un pair dont aucune entrée n'est arrivée compte comme le plus ancien ; le coupé
//!   lui-même ne sait pas que c'est lui qui est coupé, il nomme les pairs qu'il a entendus en
//!   dernier le moins loin (tous, s'ils étaient au même pas) ; une coupure d'un seul lien A–B
//!   fait nommer A ou B (ou les deux) par les autres, qui les attendent vraiment tous les deux ;
//! - **Déclaration** : un blocage qui dure le délai de déconnexion déclare déconnectés tous les
//!   pairs attendus (`disconnected`, liste croissante), et la session finit
//!   (`Disconnected { slot }`, le plus petit). La session n'appelle plus GGRS ensuite, et
//!   n'appelle jamais `disconnect_player` : aucun signalement de coupure ne part vers les autres,
//!   ce qui évite la panique de GGRS vue à la tâche 6. Plusieurs événements `Disconnected` lus
//!   au même appel : tous dans la liste, l'état nomme le plus petit (l'ordre des événements de
//!   GGRS suit une table de hachage) ;
//! - **Déconnexion signalée par un pair avant l'événement** (suite de la tâche 7) : quand les
//!   requêtes d'un `advance` portent l'entrée `Disconnected` d'un joueur dont la session n'a lu
//!   aucune déconnexion, un groupe finit comme si l'événement de ce joueur était lu dans le même
//!   appel (`unread_disconnection`, `end_disconnected`) : requêtes non exécutées, état
//!   `Disconnected { slot }`, plusieurs joueurs signalés au même appel tous dans la liste, l'état
//!   nommant le plus petit. Au duel, le garde-fou `NetError::UnreadDisconnection` reste ;
//!   Depuis la spec 013 (tâche 3b), les garde-fous des messages d'entrées (`input_guard`) effacent
//!   les signalements reçus avant GGRS : ce chemin ne sert plus que de filet, et chaque machine
//!   constate la déconnexion par son propre délai ;
//! - **Interrompus** (`interrupted`, et `PeerLink::Interrupted` dans `peers`) : les pairs dont
//!   GGRS signale le silence, plus, une fois la session bloquée depuis le délai d'interruption,
//!   les pairs qu'elle attend ;
//! - **Échéance de la poignée de main** (`SessionSettings::sync_timeout`, critère 26) : comptée
//!   depuis le premier `poll` ou `advance` ; passée sans être en jeu, la session s'arrête sur
//!   `NetError::SyncTimeout`, qui nomme les emplacements manquants, sans lancer la partie ;
//! - **Horloge** : la session mesure elle-même le blocage, l'échéance et le temps restant d'une
//!   interruption sur son horloge (`SessionClock`), réelle par défaut ; une horloge à la main
//!   rend ces délais déterministes dans les tests. GGRS garde son horloge réelle (interruption
//!   et déconnexion par silence, renvois, rapports de qualité).

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ggrs::{
    DesyncDetection, Frame, GgrsError, GgrsEvent, GgrsRequest, InputStatus, NetworkStats,
    NonBlockingSocket, P2PSession, PlayerType, SessionBuilder, SessionState,
};
use sb_sim::{MAX_PLAYERS, MiniGame, StepInput};

use crate::MAX_PREDICTION;
use crate::counters::{Counted, PeerCounters, SessionCounters, Traffic, now_ms};
use crate::input::NetInput;
use crate::input_guard::InputGuard;
use crate::rollback::{PeerId, Request, RollbackError, SbConfig, apply_requests_observed};
use crate::transport::card::{MatchCheck, MatchDifference};

/// Frames by which local inputs are delayed (ADR 0010, point 3; fiche du Sabre).
pub const INPUT_DELAY: usize = 2;

/// Simulation steps per second (ADR 0002): GGRS uses it to estimate the frame advantage.
pub const FPS: usize = 60;

/// Real time without any message from a peer after which GGRS declares it disconnected
/// (ADR 0010, point 3; fiche du Sabre).
pub const DISCONNECT_TIMEOUT: Duration = Duration::from_secs(60);

/// Real time without any message from a peer after which GGRS signals an interruption
/// (ADR 0010, point 3).
pub const DISCONNECT_NOTIFY_DELAY: Duration = Duration::from_secs(1);

/// Frames between two checksum comparisons with the other machines (ADR 0010, point 3).
pub const DESYNC_INTERVAL: u32 = 10;

/// Round trips of the handshake with each peer: `NUM_SYNC_PACKETS` of GGRS 0.13.0, not public.
/// The events of GGRS carry it; this value serves before the first one.
pub const SYNC_ROUNDTRIPS: u32 = 5;

/// Longest handshake of a group before the session stops (spec 006, criterion 26: (P) 30 s).
pub const GROUP_SYNC_TIMEOUT: Duration = Duration::from_secs(30);

/// Settings of a session (`DuelSettings` for a duel). `Default` gives those of ADR 0010: input delay of 2 frames,
/// 8 frames of prediction, 60 frames per second, checksums compared every 10 frames,
/// disconnection after 60 s of silence with an interruption signalled after 1 s, no limit on
/// the handshake. `group` adds the handshake limit of a group. Tests pass shorter delays; the
/// interruption delay must stay well above 200 ms (module doc).
///
/// Every machine of a session must have the same settings. GGRS does not check it: with the
/// desync detection on one side and off on the other, it panics in debug builds when the
/// checksum reports arrive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionSettings {
    pub input_delay: usize,
    pub max_prediction: usize,
    pub fps: usize,
    /// Frames between two checksum comparisons; 0 turns the desync detection off.
    pub desync_interval: u32,
    pub disconnect_timeout: Duration,
    pub disconnect_notify_delay: Duration,
    /// Longest handshake, from the first `poll` or `advance`, measured on the session clock:
    /// past it without being in game, the session stops on `NetError::SyncTimeout`. `None`
    /// waits without end (the duel, ADR 0010).
    pub sync_timeout: Option<Duration>,
}

impl Default for SessionSettings {
    fn default() -> Self {
        SessionSettings {
            input_delay: INPUT_DELAY,
            max_prediction: MAX_PREDICTION,
            fps: FPS,
            desync_interval: DESYNC_INTERVAL,
            disconnect_timeout: DISCONNECT_TIMEOUT,
            disconnect_notify_delay: DISCONNECT_NOTIFY_DELAY,
            sync_timeout: None,
        }
    }
}

impl SessionSettings {
    /// Settings of a group of 3 to 8 players (spec 006): those of the duel, with a handshake
    /// limited to `GROUP_SYNC_TIMEOUT` (criterion 26). A disconnection ends the session of the
    /// whole group, as in a duel (option 3, decided by Tom on 19 December 2026), after the
    /// disconnection delay of the duel: how long a group waits for a silent player is question
    /// H10 of Hugo, still open.
    pub fn group() -> Self {
        SessionSettings {
            sync_timeout: Some(GROUP_SYNC_TIMEOUT),
            ..SessionSettings::default()
        }
    }
}

/// The clock of the delays a `Session` measures itself: blocking, handshake limit, time left of
/// an interruption, longest wait. Real by default (`real`). A manual clock (`manual`) only moves
/// when `advance` is called on it, or on one of its clones: tests use it to reach a delay without
/// waiting and without depending on the speed of the machine. GGRS keeps its own real clock
/// (module doc).
#[derive(Clone, Debug, Default)]
pub struct SessionClock {
    manual: Option<Rc<ManualTime>>,
}

/// Time of a manual clock: a fixed origin and what was added to it.
#[derive(Debug)]
struct ManualTime {
    origin: Instant,
    elapsed: Cell<Duration>,
}

impl SessionClock {
    /// The real clock (`Instant::now`).
    pub fn real() -> Self {
        Self::default()
    }

    /// A clock that stands still until `advance` moves it. Its clones share its time.
    pub fn manual() -> Self {
        SessionClock {
            manual: Some(Rc::new(ManualTime {
                origin: Instant::now(),
                elapsed: Cell::new(Duration::ZERO),
            })),
        }
    }

    /// Moves a manual clock forward by `by`; does nothing to the real clock.
    pub fn advance(&self, by: Duration) {
        if let Some(time) = &self.manual {
            time.elapsed.set(time.elapsed.get().saturating_add(by));
        }
    }

    fn now(&self) -> Instant {
        match &self.manual {
            Some(time) => time
                .origin
                .checked_add(time.elapsed.get())
                .unwrap_or(time.origin),
            None => Instant::now(),
        }
    }
}

/// Where a session stands. The states change at `poll` and `advance`, except
/// `Interrupted`, whose remaining time follows the clock, and which a session blocked with a
/// full prediction window reaches by the clock alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionStatus {
    /// Handshake with the other machines: nothing advances, no local input is taken.
    Synchronizing,
    /// Synchronized: the game advances.
    Running,
    /// Synchronized, but nothing came from the machine of `slot` for the interruption delay,
    /// or the game has been blocked that long with a full prediction window, waiting for its
    /// inputs (a link cut one way only: messages still come, inputs do not). The game goes on
    /// until the window is full, then waits (the pause of the fiche). Back to `Running` at its
    /// next message, or at the next new step; declared disconnected after `remaining` more.
    /// With several causes or silent machines, the one closest to it; when the game waits for
    /// several machines, the smallest of their slots (`Session::waiting_for`).
    Interrupted { slot: usize, remaining: Duration },
    /// The machine of `slot` was declared disconnected, by GGRS (silence, or with 3 players or
    /// more the report of a peer read before the event) or by the session (blocked for the
    /// disconnection delay): the session is over, without an error, a game
    /// outcome and not a fault. Nothing advances any more and nothing is received or sent;
    /// `advance` gives `Ok` without a step. With 2 players, the bridge announces the forfeit;
    /// with more, the game of the whole group is over (option 3). Several machines declared at
    /// once: the smallest slot, all of them in `Session::disconnected`. Final.
    Disconnected { slot: usize },
    /// The machines computed different states: stopped for good, as `Failed`, and `advance`
    /// gives back `NetError::Desync`.
    Desynchronized,
    /// Stopped for good by an error, which `advance` gives back: nothing advances any more,
    /// nothing is received or sent. Among them, a handshake past `sync_timeout`
    /// (`NetError::SyncTimeout`), or a machine in another match (`NetError::OtherMatch`).
    Failed,
}

/// How far the handshake is, from this machine (spec 006, criterion 26): `synchronized` of the
/// `total` remote players have finished it, `missing` are the slots of the others, ascending.
/// Each machine sees its own: a link cut between two machines leaves both waiting for each
/// other while a third one is synchronized with both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncProgress {
    pub synchronized: usize,
    pub total: usize,
    pub missing: Vec<usize>,
}

/// One remote player as this machine sees it (ADR 0014, point 4). No GGRS type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeerView {
    pub slot: usize,
    pub link: PeerLink,
    /// Round trip to that machine, in milliseconds, with the limits of `Session::ping_ms`:
    /// only in game, never during the first second, 0 until GGRS has measured it.
    pub ping_ms: Option<u32>,
    /// Frames this machine runs behind that one, as GGRS estimates it; negative: ahead. Only
    /// when `ping_ms` is given.
    pub frames_behind: Option<i32>,
}

/// The link with one remote player, from the events of GGRS for that player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeerLink {
    /// Handshake under way: `count` of `total` round trips done.
    Synchronizing { count: u32, total: u32 },
    /// Handshake done. The session may still wait for other players before the game starts.
    Running,
    /// Nothing came from that machine for the interruption delay; declared disconnected after
    /// `remaining` more, unless a message comes.
    Interrupted { remaining: Duration },
    /// Declared disconnected (see `Session::disconnected`). Final.
    Disconnected,
}

/// What one call to `Session::advance` did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Advance {
    /// A step beyond every step simulated before was simulated.
    pub new_step: bool,
    /// Steps simulated again after a load, with corrected inputs. Can be above 0 without a new
    /// step.
    pub replayed: usize,
    /// GGRS took the local input given to this call. While it is false (handshake not done,
    /// prediction window full), the caller keeps its presses pending and gives them again, so
    /// that no `pressed` is lost or doubled.
    pub input_taken: bool,
}

/// A step whose inputs every machine has: what `Session::take_confirmed` gives, what an
/// online replay records (ADR 0008).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfirmedStep {
    /// Step number, from 1.
    pub step: u32,
    /// Inputs of this step, one per player, as the game received them.
    pub inputs: Vec<StepInput>,
    /// Checksum of the state after this step.
    pub checksum: u64,
}

/// Why a session cannot go on. The messages come from GGRS, its types stay inside `sb_net`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetError {
    /// Players or settings refused at creation.
    Setup(String),
    /// GGRS refused a call during the game.
    Session(String),
    /// The requests of GGRS do not fit the game (ADR 0007): the game stops, as for a panic of
    /// the simulation (ADR 0002).
    Rollback(RollbackError),
    /// Step `step` was simulated again although steps up to `confirmed` were confirmed: a step
    /// given or to be given by `take_confirmed` would not be the one played. The game stops
    /// (ADR 0002).
    ConfirmedStepReplayed { step: u32, confirmed: u32 },
    /// Step `step` was simulated right after a step that leaves `expected` as the next one: the
    /// journal of `take_confirmed` would have a gap. The game stops (ADR 0002).
    StepSkipped { step: u32, expected: u32 },
    /// The checksum of the state after step `step` differs between this machine and another:
    /// the first step checked found different. Steps since the previous check may differ too.
    /// The game stops (ADR 0002).
    Desync { step: u32 },
    /// GGRS gave a step with the input of a disconnected player although no disconnection was
    /// read. Such a step would be confirmed with an input that depends on the clock of each
    /// machine: the game stops instead. A guard: GGRS never does it with 2 players. With 3
    /// players or more, a peer can report a disconnection this machine has not seen yet
    /// (`update_player_disconnects`): the session then ends `Disconnected` instead, on the slot
    /// reported, as if it had read the event.
    UnreadDisconnection,
    /// The handshake was not over after `SessionSettings::sync_timeout`: these remote slots,
    /// ascending, had not finished it with this machine (spec 006, criterion 26). The game never
    /// started.
    SyncTimeout { missing: Vec<usize> },
    /// These remote slots, ascending, are in another match: another version, game, number of
    /// players or list (`transport::card`). Seen during the handshake: the game never started.
    OtherMatch {
        others: Vec<(usize, MatchDifference)>,
    },
    /// The inputs of the player of `slot` would reach `frame`, too far past `needed`, the first
    /// frame this machine still needs: GGRS would panic on its full input queue (spec 013, rule
    /// A). Between machines that wait for each other, only a forged message does it. The game
    /// stops.
    InputsTooFarAhead {
        slot: usize,
        frame: Frame,
        needed: Frame,
    },
    /// GGRS has not read the inputs of the player of `slot` as the session did before handing them
    /// to it: nothing guards its input queue any more. A guard, never seen. The game stops.
    InputsMisread { slot: usize },
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Setup(info) => write!(f, "session refused: {info}"),
            Self::Session(info) => write!(f, "session error: {info}"),
            Self::Rollback(error) => write!(f, "rollback error: {error}"),
            Self::ConfirmedStepReplayed { step, confirmed } => write!(
                f,
                "step {step} simulated again, steps up to {confirmed} were confirmed"
            ),
            Self::StepSkipped { step, expected } => {
                write!(f, "step {step} simulated, step {expected} expected")
            }
            Self::Desync { step } => {
                write!(
                    f,
                    "desync: another machine has another state after step {step}"
                )
            }
            Self::UnreadDisconnection => {
                write!(
                    f,
                    "input of a disconnected player without a disconnection read"
                )
            }
            Self::SyncTimeout { missing } => {
                write!(f, "handshake not over in time, slots {missing:?} missing")
            }
            Self::OtherMatch { others } => write!(f, "slots in another match: {others:?}"),
            Self::InputsTooFarAhead {
                slot,
                frame,
                needed,
            } => write!(
                f,
                "inputs of slot {slot} up to frame {frame}, frame {needed} still needed"
            ),
            Self::InputsMisread { slot } => {
                write!(f, "inputs of slot {slot} not read as GGRS reads them")
            }
        }
    }
}

impl std::error::Error for NetError {}

impl From<RollbackError> for NetError {
    fn from(error: RollbackError) -> Self {
        Self::Rollback(error)
    }
}

/// A mini-game `G` played peer to peer under GGRS by 1 to `MAX_PLAYERS` players (ADR 0014).
/// The caller gives one local input per call
/// to `advance`, at the rate of the game (60 per second), and reads the game with `game`.
pub struct Session<G: MiniGame + 'static> {
    game: G,
    players: usize,
    local: usize,
    session: P2PSession<SbConfig<G>>,
    /// When the session was created, in milliseconds since 1970 (`network_stats`).
    created_ms: u128,
    /// `(slot, peer)` of every remote player.
    peers: Vec<(usize, PeerId)>,
    /// Silent machines: slot, instant GGRS signalled it, time left then before disconnection.
    interrupted: Vec<(usize, Instant, Duration)>,
    /// Slot named when the session ended by a disconnection: the session is over.
    disconnected: Option<usize>,
    /// Since when the calls in game give no new step (prediction window full).
    blocked_since: Option<Instant>,
    /// Interruption and disconnection delays of the settings, for the blocking.
    notify_delay: Duration,
    disconnect_timeout: Duration,
    /// Handshake limit of the settings, and the instant of the first `poll` or `advance`.
    sync_timeout: Option<Duration>,
    sync_started: Option<Instant>,
    /// Clock of the delays above (`SessionClock`).
    clock: SessionClock,
    /// Wait advice of GGRS not read yet, in frames.
    skip: u32,
    /// GGRS frame of the last call that ran while synchronized: GGRS took the local input of
    /// that call if it was the first one for its frame.
    offered_frame: Option<Frame>,
    /// The error that stopped the session: every later `advance` gives it back.
    failure: Option<NetError>,
    /// Steps simulated after the last one `take_confirmed` gave, in order and without a gap,
    /// each as last simulated: a replay after a load replaces the steps it replays.
    journal: Vec<ConfirmedStep>,
    /// Last step given by `take_confirmed`, 0 before the first.
    taken: u32,
    /// Last confirmed step, read right after the requests of the last successful `advance`.
    confirmed: u32,
    /// What GGRS said of each remote player, by ascending slot. Read only by the views and the
    /// counters: nothing in the session depends on it.
    tracks: Vec<PeerTrack>,
    /// Slots declared disconnected, ascending: every `Disconnected` event read, and the slot the
    /// blocking named. The status keeps the first one (`disconnected`).
    disconnected_slots: Vec<usize>,
    /// Messages and bytes per slot, counted by the socket wrapper.
    traffic: Rc<RefCell<Traffic>>,
    /// Counters of the calls to `advance`.
    calls: CallCounters,
    /// Machines the socket saw in another match (`watch_match`).
    match_check: Option<MatchCheck>,
}

/// What GGRS said of one remote player.
#[derive(Clone, Copy, Debug)]
struct PeerTrack {
    slot: usize,
    /// Round trips of the handshake done, of `sync_total`.
    sync_count: u32,
    sync_total: u32,
    synchronized: bool,
    interruptions: u64,
    last_ping_ms: Option<u32>,
    max_ping_ms: Option<u32>,
}

/// Counters of the calls to `advance` (spec 006, criterion 27).
#[derive(Clone, Copy, Debug, Default)]
struct CallCounters {
    new_steps: u64,
    replayed_steps: u64,
    rollbacks: u64,
    deepest_rollback: u64,
    blocked_calls: u64,
    /// Blocked calls since the last new step.
    current_wait_calls: u64,
    longest_wait_calls: u64,
    /// Longest real time of an ended run of blocked calls.
    longest_wait: Duration,
}

/// The session of a duel (ADR 0010): a `Session` with 2 players. Kept for the bridge and the
/// tests of spec 003 (ADR 0014, point 1).
pub type DuelSession<G> = Session<G>;

/// The settings of a duel session: `SessionSettings`, whose `Default` is the duel's (ADR 0010).
pub type DuelSettings = SessionSettings;

impl<G: MiniGame + 'static> Session<G> {
    /// A session over `game` for `players` players, the local one in slot `local`, every other
    /// slot `slot` played from the machine `peer` given as `(slot, peer)` in `peers`. `game`
    /// has never advanced; `players` is its player count (the `MiniGame` trait does not expose
    /// it, ADR 0007). The handshake starts at the first `poll` or `advance`.
    pub fn new<S>(
        game: G,
        players: usize,
        local: usize,
        peers: &[(usize, PeerId)],
        socket: S,
        settings: SessionSettings,
    ) -> Result<Self, NetError>
    where
        S: NonBlockingSocket<PeerId> + 'static,
    {
        check_players(players, local, peers)?;
        if game.step() != 0 {
            return Err(NetError::Setup(format!(
                "the game has already simulated {} steps",
                game.step()
            )));
        }
        let setup = |error: GgrsError| NetError::Setup(error.to_string());
        let mut builder = SessionBuilder::<SbConfig<G>>::new()
            .with_num_players(players)
            .map_err(setup)?
            .with_input_delay(settings.input_delay)
            .with_max_prediction_window(settings.max_prediction)
            .with_disconnect_timeout(settings.disconnect_timeout)
            .with_disconnect_notify_delay(settings.disconnect_notify_delay)
            .with_desync_detection_mode(match settings.desync_interval {
                0 => DesyncDetection::Off,
                interval => DesyncDetection::On { interval },
            })
            .with_fps(settings.fps)
            .map_err(setup)?
            .add_player(PlayerType::Local, local)
            .map_err(setup)?;
        for &(slot, peer) in peers {
            builder = builder
                .add_player(PlayerType::Remote(peer), slot)
                .map_err(setup)?;
        }
        let guard = InputGuard::new(players, settings.input_delay, settings.max_prediction);
        let (socket, traffic) = Counted::new(socket, peers, guard);
        let session = builder.start_p2p_session(socket).map_err(setup)?;
        // Lue après : GGRS a pris la sienne pour chaque pair pendant `start_p2p_session`.
        let created_ms = now_ms();
        let mut tracks: Vec<PeerTrack> = peers
            .iter()
            .map(|&(slot, _)| PeerTrack {
                slot,
                sync_count: 0,
                sync_total: SYNC_ROUNDTRIPS,
                synchronized: false,
                interruptions: 0,
                last_ping_ms: None,
                max_ping_ms: None,
            })
            .collect();
        tracks.sort_unstable_by_key(|track| track.slot);
        Ok(Session {
            game,
            players,
            local,
            session,
            created_ms,
            peers: peers.to_vec(),
            interrupted: Vec::new(),
            disconnected: None,
            blocked_since: None,
            notify_delay: settings.disconnect_notify_delay,
            disconnect_timeout: settings.disconnect_timeout,
            sync_timeout: settings.sync_timeout,
            sync_started: None,
            clock: SessionClock::real(),
            skip: 0,
            offered_frame: None,
            failure: None,
            journal: Vec::new(),
            taken: 0,
            confirmed: 0,
            tracks,
            disconnected_slots: Vec::new(),
            traffic,
            calls: CallCounters::default(),
            match_check: None,
        })
    }

    /// Stops the session on `NetError::OtherMatch` if its socket sees a machine in another
    /// match during the handshake. `check` comes from `require_card` on the socket given to
    /// `new`.
    pub fn watch_match(&mut self, check: MatchCheck) {
        self.match_check = Some(check);
    }

    /// The error that stopped the session for good, if any: what `advance` gives back.
    pub fn failure(&self) -> Option<&NetError> {
        self.failure.as_ref()
    }

    /// Receives and handles the messages of the other machines, sends the pending ones, and
    /// reads what GGRS signals (interruption, resumption, disconnection). `advance` does it too;
    /// `poll` serves while the game does not advance. Does nothing once the session has failed
    /// or a machine was declared disconnected.
    pub fn poll(&mut self) {
        if self.is_over() {
            return;
        }
        self.start_handshake_clock();
        self.session.poll_remote_clients();
        self.read_events();
        self.check_inputs();
        self.sample_pings();
        self.check_blocking();
        self.check_match();
        self.check_sync_timeout();
    }

    /// Measures the delays of the session (blocking, handshake limit, interruptions) on `clock`
    /// instead of the real clock. To call before the first `poll` or `advance`: instants already
    /// taken stay on the previous clock.
    pub fn set_clock(&mut self, clock: SessionClock) {
        self.clock = clock;
    }

    /// Gives the local input of the current frame and runs what GGRS asks: rollback, replay,
    /// new step. Not synchronized yet, or prediction window full: `Ok`, without a new step.
    /// An error stops the session for good, and every later call gives the same error. The game
    /// stays as it was before the call, except after `ConfirmedStepReplayed` or `StepSkipped`:
    /// those are seen once the requests have run, and the game stays as the call simulated it.
    ///
    /// A desync or a disconnection read during the call stops the session before the requests
    /// run: the game stays as before the call, and the confirmed steps stay where the previous
    /// call left them. Desync: `Err(NetError::Desync)`, now and later. Disconnection, read from
    /// GGRS (event, or with 3 players or more the input of a player a peer reported
    /// disconnected) or declared after a blocking (see `Interrupted`): `Ok` without a step, now
    /// and later; a game outcome, not a fault. Handshake past `sync_timeout`:
    /// `Err(NetError::SyncTimeout)`, now and later.
    pub fn advance(&mut self, local: StepInput) -> Result<Advance, NetError> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        self.check_blocking();
        if self.disconnected.is_some() {
            return Ok(Advance::default());
        }
        self.start_handshake_clock();
        let frame = self.session.current_frame();
        let result = self
            .session
            .add_local_input(self.local, NetInput::from(local))
            .and_then(|()| self.session.advance_frame());
        if result.is_ok() {
            // Ici et jamais après un `poll` : GGRS vient de libérer ses files d'entrées.
            let (confirmed, current) =
                (self.session.confirmed_frame(), self.session.current_frame());
            let mut traffic = self.traffic.borrow_mut();
            traffic.guard.advanced(confirmed, current);
        }
        // Événements d'abord : une désynchronisation ou une déconnexion lue ici arrête la
        // session avant les requêtes, et l'image confirmée retenue ne bouge plus (ADR 0010).
        self.read_events();
        self.check_inputs();
        self.sample_pings();
        self.check_match();
        self.check_sync_timeout();
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        if self.disconnected.is_some() {
            return Ok(Advance::default());
        }
        let requests = match result {
            Ok(requests) => requests,
            Err(GgrsError::NotSynchronized) => return Ok(Advance::default()),
            Err(error) => return Err(self.fail(NetError::Session(error.to_string()))),
        };
        // Entrée d'un joueur déconnecté sans déconnexion lue : dans un groupe, un pair l'a
        // signalée avant l'événement de cette machine, et la session finit comme si l'événement
        // était lu ici (requêtes non exécutées) ; au duel, garde-fou (module doc).
        match unread_disconnection(self.players, &requests, &self.disconnected_slots) {
            None => {}
            Some(DisconnectedInput::Reported(slots)) => {
                self.end_disconnected(&slots);
                return Ok(Advance::default());
            }
            Some(DisconnectedInput::Guard) => {
                return Err(self.fail(NetError::UnreadDisconnection));
            }
        }
        let input_taken = self.offered_frame != Some(frame);
        self.offered_frame = Some(frame);
        let new_step = self.session.current_frame() > frame;
        let advances = requests
            .iter()
            .filter(|request| matches!(request, GgrsRequest::AdvanceFrame { .. }))
            .count();
        let (taken, confirmed) = (self.taken, self.confirmed);
        let journal = &mut self.journal;
        let mut refused = None;
        let applied = apply_requests_observed(
            &mut self.game,
            self.players,
            requests,
            |step, inputs, checksum| {
                if refused.is_none() {
                    let noted = note_step(journal, taken, confirmed, step, inputs, checksum);
                    refused = noted.err();
                }
            },
        );
        applied.map_err(|error| self.fail(error.into()))?;
        if let Some(error) = refused {
            return Err(self.fail(error));
        }
        // Image confirmée lue juste après les requêtes, sans réception entre les deux : chaque
        // entrée reçue a été vérifiée, et rejouée si elle démentait une prédiction. Les entrées
        // de l'image `c` font le pas `c + 1`. Aucun joueur n'est déconnecté ici : sinon l'appel
        // se serait arrêté plus haut, et `confirmed_frame()` l'ignorerait.
        let through = u32::try_from(self.session.confirmed_frame().saturating_add(1)).unwrap_or(0);
        self.confirmed = self.confirmed.max(through.min(self.game.step()));
        let replayed = advances - usize::from(new_step);
        self.count_call(new_step, replayed);
        if new_step {
            self.blocked_since = None;
        } else {
            let now = self.clock.now();
            self.blocked_since.get_or_insert(now);
        }
        Ok(Advance {
            new_step,
            replayed,
            input_taken,
        })
    }

    /// The steps confirmed since the last call, each with its inputs and the checksum after it:
    /// every confirmed step comes out once, in order, without a gap, from step 1 on. A step is
    /// confirmed when GGRS had the inputs of every player for it at the end of an `advance`
    /// (never at a `poll`). The steps simulated beyond wait for a later call, as last
    /// simulated. The only source of an online replay (ADR 0008, ADR 0010).
    ///
    /// Call it after each `advance`, even without a recording: the steps not taken stay in
    /// memory, one entry per step. After a failure, it still gives the steps confirmed before
    /// it. A step confirmed and then simulated again, or a gap in the steps simulated, stops the
    /// session (`ConfirmedStepReplayed`, `StepSkipped`): the steps confirmed are never changed.
    ///
    /// Disconnection: the steps confirmed before it was read, then nothing. GGRS leaves the
    /// disconnected player out of its confirmed frame, and would confirm steps played with its
    /// empty input from a frame that depends on the clock of each machine: none is given.
    ///
    /// Desync: the steps confirmed before it was read, then nothing. GGRS sees a desync late
    /// (checksums compared every `desync_interval` frames, once confirmed on both sides): the
    /// last steps given before it, at least those after the previous check, may already differ
    /// from those of the other machine. Each machine keeps what it computed.
    pub fn take_confirmed(&mut self) -> Vec<ConfirmedStep> {
        let count = usize::try_from(self.confirmed.saturating_sub(self.taken))
            .unwrap_or(usize::MAX)
            .min(self.journal.len());
        let steps: Vec<ConfirmedStep> = self.journal.drain(..count).collect();
        if let Some(last) = steps.last() {
            self.taken = last.step;
        }
        steps
    }

    /// The game, after the last step simulated (predicted inputs included).
    pub fn game(&self) -> &G {
        &self.game
    }

    pub fn status(&self) -> SessionStatus {
        match self.failure {
            Some(NetError::Desync { .. }) => return SessionStatus::Desynchronized,
            Some(_) => return SessionStatus::Failed,
            None => {}
        }
        if let Some(slot) = self.disconnected {
            return SessionStatus::Disconnected { slot };
        }
        let blocked = self
            .blocked_wait()
            .and_then(|(left, waited)| Some((left, *waited.first()?)));
        let closest = self
            .interrupted
            .iter()
            .map(|&(slot, at, left)| (left.saturating_sub(self.since(at)), slot))
            .chain(blocked)
            .min();
        if let Some((remaining, slot)) = closest {
            return SessionStatus::Interrupted { slot, remaining };
        }
        match self.session.current_state() {
            SessionState::Synchronizing => SessionStatus::Synchronizing,
            SessionState::Running => SessionStatus::Running,
        }
    }

    /// Round trip to the other machine measured by GGRS, in milliseconds; with several, the
    /// longest. Only in game (`Running` or `Interrupted`): `None` during the handshake, during
    /// the first second of the session, once it is over (failure, desync, disconnection), and
    /// while the clock of the PC is set back before the creation of the session.
    ///
    /// Known limit: GGRS measures the first round trip only once in game (a quality report every
    /// 200 ms), and gives 0 until then; this method cannot tell that 0 from a measured one. It
    /// lasts one round trip after the start of the game, or after the first second if the
    /// handshake took less.
    pub fn ping_ms(&self) -> Option<u32> {
        if self.is_over() || self.session.current_state() != SessionState::Running {
            return None;
        }
        self.peers
            .iter()
            .filter_map(|&(slot, _)| self.network_stats(slot))
            .map(|stats| u32::try_from(stats.ping).unwrap_or(u32::MAX))
            .max()
    }

    /// The largest wait advice of GGRS not read yet, then 0 until the next one: this machine
    /// runs ahead of the others, and should let that many frames pass without calling `advance`
    /// (still calling `poll`) so that they catch up. 0 without advice.
    pub fn skip_frames(&mut self) -> u32 {
        std::mem::take(&mut self.skip)
    }

    /// Slot of the local player.
    pub fn local_slot(&self) -> usize {
        self.local
    }

    /// How many remote players have finished the handshake with this machine, of how many, and
    /// which are missing (spec 006, criterion 26). Changes at `poll` and `advance` only. All of
    /// them once the session is in game; after the end of the session, as it was then.
    pub fn sync_progress(&self) -> SyncProgress {
        let running = self.session.current_state() == SessionState::Running;
        let missing: Vec<usize> = self
            .tracks
            .iter()
            .filter(|track| !(track.synchronized || running))
            .map(|track| track.slot)
            .collect();
        SyncProgress {
            synchronized: self.tracks.len() - missing.len(),
            total: self.tracks.len(),
            missing,
        }
    }

    /// Every remote player, by ascending slot: its link as GGRS reported it, its ping and how
    /// far this machine runs behind it (ADR 0014, point 4). `Interrupted`: GGRS signals the
    /// silence of that machine, or the game has been blocked for the interruption delay waiting
    /// for it (`waiting_for`); with both, the shorter time left. Ping and frames only in game,
    /// as `ping_ms`.
    pub fn peers(&self) -> Vec<PeerView> {
        let running = self.session.current_state() == SessionState::Running;
        let in_game = running && !self.is_over();
        let blocked = self.blocked_wait();
        self.tracks
            .iter()
            .map(|track| {
                let slot = track.slot;
                let silent = self
                    .interrupted
                    .iter()
                    .find(|&&(other, ..)| other == slot)
                    .map(|&(_, at, left)| left.saturating_sub(self.since(at)));
                let waited = blocked
                    .as_ref()
                    .filter(|(_, waited)| waited.contains(&slot))
                    .map(|&(left, _)| left);
                let interrupted = match (silent, waited) {
                    (Some(silent), Some(waited)) => Some(silent.min(waited)),
                    (silent, waited) => silent.or(waited),
                };
                let link = if self.disconnected_slots.contains(&slot) {
                    PeerLink::Disconnected
                } else if let Some(remaining) = interrupted {
                    PeerLink::Interrupted { remaining }
                } else if track.synchronized || running {
                    PeerLink::Running
                } else {
                    PeerLink::Synchronizing {
                        count: track.sync_count,
                        total: track.sync_total,
                    }
                };
                let stats = (in_game && link != PeerLink::Disconnected)
                    .then(|| self.network_stats(slot))
                    .flatten();
                PeerView {
                    slot,
                    link,
                    ping_ms: stats.map(|stats| u32::try_from(stats.ping).unwrap_or(u32::MAX)),
                    frames_behind: stats.map(|stats| stats.local_frames_behind),
                }
            })
            .collect()
    }

    /// Slots declared disconnected, ascending: by GGRS (several can come in the same call, by
    /// events or, with 3 players or more, by the report of a peer read before them) or
    /// after a blocking, every slot the game was waiting for then (`waiting_for`). Empty while
    /// no one is. The session is over from the first call that declares one; `status` names the
    /// smallest slot that call declared. The same on every machine of the group only when the
    /// same machine went silent for all (spec 006, criterion 26).
    pub fn disconnected(&self) -> &[usize] {
        &self.disconnected_slots
    }

    /// Slots shown `Interrupted` in `peers`, ascending: GGRS signals their silence, or the game
    /// has been blocked for the interruption delay waiting for them. Empty once the session is
    /// over by a blocking or an error.
    pub fn interrupted(&self) -> Vec<usize> {
        self.peers()
            .into_iter()
            .filter(|peer| matches!(peer.link, PeerLink::Interrupted { .. }))
            .map(|peer| peer.slot)
            .collect()
    }

    /// Slots whose inputs the game waits for, ascending: while the last `advance` in game gave
    /// no new step (prediction window full), the remote players still connected whose last
    /// input received is the oldest (module doc). Empty when the game advances, before the
    /// game and once the session is over. Unlike `interrupted`, from the first blocked call.
    pub fn waiting_for(&self) -> Vec<usize> {
        if self.is_over() || self.blocked_since.is_none() {
            return Vec::new();
        }
        self.slowest_peers()
    }

    /// What the session did since it was created (spec 006, criterion 27). `to_string()` gives
    /// the text log, one counter per line, slots only.
    pub fn counters(&self) -> SessionCounters {
        let calls = self.calls;
        let current_wait = self
            .blocked_since
            .map_or(Duration::ZERO, |since| self.since(since));
        let traffic = self.traffic.borrow();
        SessionCounters {
            players: self.players,
            local_slot: self.local,
            new_steps: calls.new_steps,
            replayed_steps: calls.replayed_steps,
            rollbacks: calls.rollbacks,
            deepest_rollback: calls.deepest_rollback,
            blocked_calls: calls.blocked_calls,
            longest_wait_calls: calls.longest_wait_calls.max(calls.current_wait_calls),
            longest_wait: calls.longest_wait.max(current_wait),
            unknown_received: traffic.unknown_received,
            peers: self
                .tracks
                .iter()
                .map(|track| {
                    let bytes = traffic.by_slot[track.slot];
                    PeerCounters {
                        slot: track.slot,
                        interruptions: track.interruptions,
                        last_ping_ms: track.last_ping_ms,
                        max_ping_ms: track.max_ping_ms,
                        sent: bytes.sent,
                        sent_bytes: bytes.sent_bytes,
                        received: bytes.received,
                        received_bytes: bytes.received_bytes,
                        corrected: bytes.corrected,
                        dropped: bytes.dropped,
                        rewritten: bytes.rewritten,
                        refused: bytes.refused,
                    }
                })
                .collect(),
        }
    }

    /// What GGRS measured about the player of `slot`, `None` when it gives nothing. The only
    /// call to its `network_stats`, which panics on a clock before the creation of the session
    /// (spec 014, rule 4): GGRS is not asked then.
    fn network_stats(&self, slot: usize) -> Option<NetworkStats> {
        if !stats_readable(now_ms(), self.created_ms) {
            return None;
        }
        self.session.network_stats(slot).ok()
    }

    fn is_over(&self) -> bool {
        self.failure.is_some() || self.disconnected.is_some()
    }

    /// Counts a successful call to `advance` in game.
    fn count_call(&mut self, new_step: bool, replayed: usize) {
        let calls = &mut self.calls;
        let replayed = u64::try_from(replayed).unwrap_or(u64::MAX);
        calls.new_steps += u64::from(new_step);
        calls.replayed_steps += replayed;
        if replayed > 0 {
            calls.rollbacks += 1;
            calls.deepest_rollback = calls.deepest_rollback.max(replayed);
        }
        if new_step {
            if let Some(since) = self.blocked_since {
                let waited = self.clock.now().saturating_duration_since(since);
                calls.longest_wait = calls.longest_wait.max(waited);
            }
            calls.current_wait_calls = 0;
        } else {
            calls.blocked_calls += 1;
            calls.current_wait_calls += 1;
            calls.longest_wait_calls = calls.longest_wait_calls.max(calls.current_wait_calls);
        }
    }

    /// Reads the round trip of every remote player still connected into its counters. In game
    /// only, as `ping_ms`.
    fn sample_pings(&mut self) {
        if self.is_over() || self.session.current_state() != SessionState::Running {
            return;
        }
        for index in 0..self.tracks.len() {
            let slot = self.tracks[index].slot;
            if self.disconnected_slots.contains(&slot) {
                continue;
            }
            if let Some(stats) = self.network_stats(slot) {
                let track = &mut self.tracks[index];
                let ping = u32::try_from(stats.ping).unwrap_or(u32::MAX);
                track.last_ping_ms = Some(ping);
                track.max_ping_ms = Some(track.max_ping_ms.map_or(ping, |max| max.max(ping)));
            }
        }
    }

    /// Adds `slot` to the slots declared disconnected, kept ascending.
    fn note_disconnected(&mut self, slot: usize) {
        if let Err(at) = self.disconnected_slots.binary_search(&slot) {
            self.disconnected_slots.insert(at, slot);
        }
    }

    /// Ends the session on the disconnection of `slots`, in any order (nothing when empty): all
    /// of them in `disconnected`, and the status names the smallest, not the first, since the
    /// order of the events of GGRS follows a hash table. Common to the events `Disconnected`
    /// read in one call and to a disconnection reported by a peer before its event
    /// (`unread_disconnection`). A session already over keeps the slot it names.
    fn end_disconnected(&mut self, slots: &[usize]) {
        for &slot in slots {
            self.note_disconnected(slot);
        }
        if let Some(&smallest) = slots.iter().min() {
            self.disconnected.get_or_insert(smallest);
        }
    }

    fn track_mut(&mut self, slot: usize) -> Option<&mut PeerTrack> {
        self.tracks.iter_mut().find(|track| track.slot == slot)
    }

    /// Now, on the session clock.
    fn now(&self) -> Instant {
        self.clock.now()
    }

    /// Time since `at`, on the session clock.
    fn since(&self, at: Instant) -> Duration {
        self.now().saturating_duration_since(at)
    }

    /// Starts the handshake limit at the first `poll` or `advance`.
    fn start_handshake_clock(&mut self) {
        if self.sync_started.is_none() {
            self.sync_started = Some(self.now());
        }
    }

    /// Stops the session when the rules on the input messages ask for it (`InputGuard::check`).
    /// Called after every passage through the network, after the events: a disconnection or a
    /// desync read in the same call names the end.
    fn check_inputs(&mut self) {
        if self.is_over() {
            return;
        }
        let stop = self.traffic.borrow_mut().check_inputs();
        if let Some(error) = stop {
            self.fail(error);
        }
    }

    /// Stops the session on `NetError::OtherMatch` once a machine was seen in another match.
    /// Only while the game has not started: afterwards every machine has shown the same card, and
    /// one that comes back with another is a disconnection.
    fn check_match(&mut self) {
        if self.is_over() || self.session.current_state() != SessionState::Synchronizing {
            return;
        }
        let Some(check) = &self.match_check else {
            return;
        };
        let mut others: Vec<(usize, MatchDifference)> = check
            .others()
            .into_iter()
            .map(|(peer, difference)| (self.slot_of(peer), difference))
            .collect();
        if !others.is_empty() {
            others.sort_unstable_by_key(|&(slot, _)| slot);
            self.fail(NetError::OtherMatch { others });
        }
    }

    /// Stops the session on `NetError::SyncTimeout` once the handshake has lasted
    /// `sync_timeout` without the game starting. Read after the events, so that a peer whose
    /// handshake ends in the same call counts as synchronized.
    fn check_sync_timeout(&mut self) {
        if self.is_over() || self.session.current_state() != SessionState::Synchronizing {
            return;
        }
        let (Some(limit), Some(started)) = (self.sync_timeout, self.sync_started) else {
            return;
        };
        if self.since(started) >= limit {
            let missing = self.sync_progress().missing;
            self.fail(NetError::SyncTimeout { missing });
        }
    }

    /// Declares the disconnection of the machines waited for once the calls in game have given
    /// no new step for the disconnection delay (ADR 0010, point 3): every slot of
    /// `waiting_for`, the status naming the smallest. Same stop as a disconnection read from
    /// GGRS: the confirmed frame no longer moves, GGRS is no longer called, and
    /// `disconnect_player` is never called (no report of the cut leaves, module doc).
    fn check_blocking(&mut self) {
        if self.is_over() {
            return;
        }
        let Some(since) = self.blocked_since else {
            return;
        };
        if self.since(since) >= self.disconnect_timeout {
            let waited = self.slowest_peers();
            for &slot in &waited {
                self.note_disconnected(slot);
            }
            self.disconnected = Some(waited.first().copied().unwrap_or(self.local));
        }
    }

    /// While the session has been blocked for the interruption delay and is not over: the time
    /// left before the blocking declares a disconnection, and the slots waited for.
    fn blocked_wait(&self) -> Option<(Duration, Vec<usize>)> {
        if self.is_over() {
            return None;
        }
        let blocked = self.since(self.blocked_since?);
        (blocked >= self.notify_delay).then(|| {
            (
                self.disconnect_timeout.saturating_sub(blocked),
                self.slowest_peers(),
            )
        })
    }

    /// The remote slots not declared disconnected whose last input received is the oldest,
    /// ascending (module doc): those that hold the confirmed frame of GGRS. A slot with no
    /// input received yet counts as the oldest. Empty only without such a slot.
    fn slowest_peers(&self) -> Vec<usize> {
        let traffic = self.traffic.borrow();
        let connected = || {
            self.tracks
                .iter()
                .map(|track| track.slot)
                .filter(|slot| !self.disconnected_slots.contains(slot))
        };
        let Some(oldest) = connected()
            .map(|slot| traffic.acked_input_frame[slot])
            .min()
        else {
            return Vec::new();
        };
        connected()
            .filter(|&slot| traffic.acked_input_frame[slot] == oldest)
            .collect()
    }

    /// Empties the event queue of GGRS into the state of the session. Called after every
    /// passage through the network, and only then.
    fn read_events(&mut self) {
        let events: Vec<GgrsEvent<SbConfig<G>>> = self.session.events().collect();
        let mut desync: Option<Frame> = None;
        let mut newly_disconnected: Vec<usize> = Vec::new();
        for event in events {
            match event {
                GgrsEvent::NetworkInterrupted {
                    addr,
                    disconnect_timeout,
                } => {
                    let slot = self.slot_of(addr);
                    let left = Duration::from_millis(
                        u64::try_from(disconnect_timeout).unwrap_or(u64::MAX),
                    );
                    let now = self.now();
                    self.interrupted.retain(|&(other, ..)| other != slot);
                    self.interrupted.push((slot, now, left));
                    if let Some(track) = self.track_mut(slot) {
                        track.interruptions += 1;
                    }
                }
                GgrsEvent::NetworkResumed { addr } => {
                    let slot = self.slot_of(addr);
                    self.interrupted.retain(|&(other, ..)| other != slot);
                }
                GgrsEvent::Disconnected { addr } => {
                    newly_disconnected.push(self.slot_of(addr));
                }
                GgrsEvent::WaitRecommendation { skip_frames } => {
                    self.skip = self.skip.max(skip_frames);
                }
                GgrsEvent::DesyncDetected { frame, .. } => {
                    desync = Some(desync.map_or(frame, |first| first.min(frame)));
                }
                GgrsEvent::Synchronizing { addr, total, count } => {
                    let slot = self.slot_of(addr);
                    if let Some(track) = self.track_mut(slot) {
                        track.sync_total = total;
                        track.sync_count = track.sync_count.max(count);
                    }
                }
                GgrsEvent::Synchronized { addr } => {
                    let slot = self.slot_of(addr);
                    if let Some(track) = self.track_mut(slot) {
                        track.sync_count = track.sync_total;
                        track.synchronized = true;
                    }
                }
            }
        }
        self.end_disconnected(&newly_disconnected);
        if let Some(frame) = desync {
            // Dernier passage au réseau : le rapport de somme de cette machine, mis en file au
            // début d'`advance_frame`, part pour que l'autre bout voie aussi la
            // désynchronisation. Rien de ce qui arrive n'est plus lu.
            self.session.poll_remote_clients();
            drop(self.session.events());
            let step = u32::try_from(frame).unwrap_or(0);
            self.fail(NetError::Desync { step });
        }
    }

    /// Slot played from the machine `peer`. GGRS only names the peers given to `new`; with
    /// another, the first remote slot, so that an event is never lost.
    fn slot_of(&self, peer: PeerId) -> usize {
        self.peers
            .iter()
            .find(|&&(_, known)| known == peer)
            .or(self.peers.first())
            .map_or(self.local, |&(slot, _)| slot)
    }

    fn fail(&mut self, error: NetError) -> NetError {
        self.failure = Some(error.clone());
        error
    }
}

/// Writes step `step` into `journal`, which holds the steps after `taken`: a new step goes at
/// the end, a replayed step replaces its entry and drops the ones after it, which the replay
/// simulates again.
///
/// Refused, without changing `journal`: a step at or before `confirmed`, and a step beyond the
/// one after the end of `journal`. With 2 players, GGRS 0.13.0 does neither: a received input
/// that contradicts a prediction is beyond the confirmed frame, and steps follow each other.
/// With 3 players or more, a peer can report a disconnection older than the one this machine
/// saw (`update_player_disconnects`), and GGRS then replays from that older frame, possibly
/// before the confirmed one. Never resume on a doubtful state (ADR 0002): the session stops.
fn note_step(
    journal: &mut Vec<ConfirmedStep>,
    taken: u32,
    confirmed: u32,
    step: u32,
    inputs: &[StepInput],
    checksum: u64,
) -> Result<(), NetError> {
    if step <= confirmed.max(taken) {
        return Err(NetError::ConfirmedStepReplayed {
            step,
            confirmed: confirmed.max(taken),
        });
    }
    let next = u32::try_from(journal.len())
        .ok()
        .and_then(|len| taken.checked_add(len)?.checked_add(1));
    let index = usize::try_from(step - taken - 1).ok();
    match (next, index) {
        (Some(next), Some(index)) if step <= next => journal.truncate(index),
        (next, _) => {
            return Err(NetError::StepSkipped {
                step,
                expected: next.unwrap_or(u32::MAX),
            });
        }
    }
    journal.push(ConfirmedStep {
        step,
        inputs: inputs.to_vec(),
        checksum,
    });
    Ok(())
}

/// What `advance` does with requests that hold the input of a disconnected player.
#[derive(Clone, Debug, PartialEq, Eq)]
enum DisconnectedInput {
    /// 3 players or more: a peer reported the disconnection of these slots (ascending, never
    /// empty) before this machine read their event (`update_player_disconnects`). The session
    /// ends as if their events had been read in this call: the requests do not run.
    Reported(Vec<usize>),
    /// Stop on `NetError::UnreadDisconnection`: with 2 players (GGRS never disconnects a player
    /// there without the event), or for a slot whose disconnection was already read (the
    /// session then runs no request).
    Guard,
}

/// The decision of `advance` on `requests` for a session of `players`, `read` being the slots
/// whose disconnection it has already read: `None` when no advance holds the input of a
/// disconnected player (the requests run). Otherwise, with 3 players or more, the slots of
/// those inputs not in `read`, ascending (the status names the smallest, as for several events
/// read in one call); with none of them, or with 2 players or fewer, the guard.
fn unread_disconnection<G: MiniGame + 'static>(
    players: usize,
    requests: &[Request<G>],
    read: &[usize],
) -> Option<DisconnectedInput> {
    let mut slots: Vec<usize> = Vec::new();
    for request in requests {
        if let GgrsRequest::AdvanceFrame { inputs } = request {
            for (slot, &(_, status)) in inputs.iter().enumerate() {
                if status == InputStatus::Disconnected && !slots.contains(&slot) {
                    slots.push(slot);
                }
            }
        }
    }
    if slots.is_empty() {
        return None;
    }
    if players < 3 {
        return Some(DisconnectedInput::Guard);
    }
    slots.retain(|slot| !read.contains(slot));
    slots.sort_unstable();
    Some(if slots.is_empty() {
        DisconnectedInput::Guard
    } else {
        DisconnectedInput::Reported(slots)
    })
}

/// Whether GGRS can be asked about its peers: not while the clock (`now_ms`, milliseconds since
/// 1970, `SystemTime`) is before the creation of the session. Its `network_stats` subtracts its
/// own creation time from the clock, unsigned: 1 ms before is enough to panic.
fn stats_readable(now_ms: u128, created_ms: u128) -> bool {
    now_ms >= created_ms
}

/// `players` from 1 to `MAX_PLAYERS`, `local` among them, one peer for every other slot.
fn check_players(players: usize, local: usize, peers: &[(usize, PeerId)]) -> Result<(), NetError> {
    let refuse = |info: String| Err(NetError::Setup(info));
    if players == 0 || players > MAX_PLAYERS {
        return refuse(format!("{players} players, expected 1 to {MAX_PLAYERS}"));
    }
    if local >= players {
        return refuse(format!("local slot {local} for {players} players"));
    }
    let mut seen = [false; MAX_PLAYERS];
    seen[local] = true;
    for &(slot, peer) in peers {
        if slot >= players || seen[slot] {
            return refuse(format!("slot {slot} of {peer:?} is out of range or taken"));
        }
        seen[slot] = true;
    }
    if let Some(slot) = seen[..players].iter().position(|&taken| !taken) {
        return refuse(format!("no peer for slot {slot}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::memory::{LinkSettings, MemoryLink};
    use sb_sim::{ArenaId, Sandbox};

    fn sockets() -> (
        MemoryLink,
        crate::transport::memory::MemorySocket,
        crate::transport::memory::MemorySocket,
    ) {
        MemoryLink::new([PeerId(0), PeerId(1)], LinkSettings::default(), 1)
    }

    fn sandbox() -> Sandbox {
        Sandbox::new(2, 5, ArenaId::TestArena)
    }

    #[test]
    fn the_default_settings_are_those_of_adr_0010() {
        assert_eq!(
            DuelSettings::default(),
            DuelSettings {
                input_delay: 2,
                max_prediction: 8,
                fps: 60,
                desync_interval: 10,
                disconnect_timeout: Duration::from_secs(60),
                disconnect_notify_delay: Duration::from_secs(1),
                sync_timeout: None,
            }
        );
    }

    // Critère 26 : le réglage de groupe est celui du duel, avec une poignée de main limitée à
    // 30 s.
    #[test]
    fn the_group_settings_are_the_duel_s_with_a_handshake_limit() {
        assert_eq!(
            SessionSettings::group(),
            SessionSettings {
                sync_timeout: Some(Duration::from_secs(30)),
                ..SessionSettings::default()
            }
        );
    }

    /// A faulty game: its step count stops at `STUCK_AT`, so GGRS soon asks to save a frame the
    /// game has not reached, and `apply_requests` refuses. Counts every call to `advance`.
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Stuck {
        step: u32,
        advances: u32,
    }

    const STUCK_AT: u32 = 3;

    impl MiniGame for Stuck {
        fn advance(&mut self, inputs: &[StepInput]) {
            assert_eq!(inputs.len(), 2);
            self.advances += 1;
            self.step = (self.step + 1).min(STUCK_AT);
        }

        fn step(&self) -> u32 {
            self.step
        }

        fn checksum(&self) -> u64 {
            u64::from(self.step)
        }

        fn ranking(&self) -> Vec<u8> {
            Vec::new()
        }
    }

    // Échec définitif : la première erreur de `apply_requests` arrête la session. Le jeu reste
    // celui d'avant l'appel fautif, chaque appel suivant rend la même erreur, l'état passe à
    // `Failed`, `poll` ne fait plus rien et le jeu n'avance plus. `take_confirmed` rend encore
    // les pas confirmés avant l'échec, une fois chacun, puis plus rien.
    #[test]
    fn a_rollback_error_stops_the_session_for_good() {
        let (link, socket_0, socket_1) = sockets();
        let stuck = Stuck {
            step: 0,
            advances: 0,
        };
        let new = |slot: usize, socket| {
            let peer = (1 - slot, PeerId(1 - slot as u64));
            DuelSession::new(
                stuck.clone(),
                2,
                slot,
                &[peer],
                socket,
                DuelSettings::default(),
            )
            .unwrap()
        };
        let mut sessions = [new(0, socket_0), new(1, socket_1)];
        let mut error = None;
        let mut confirmed = Vec::new();
        for _ in 0..200 {
            let before = sessions[0].game().clone();
            match sessions[0].advance(StepInput::default()) {
                Ok(_) => confirmed.extend(sessions[0].take_confirmed()),
                Err(failure) => {
                    assert_eq!(sessions[0].game(), &before, "game put back");
                    error = Some(failure);
                    break;
                }
            }
            // Le bout 1 se synchronise mais ne donne aucune entrée : rien n'est confirmé au
            // bout 0, dont le journal accepte le pas 3 simulé de nouveau. Sinon, le pas 3 une
            // fois confirmé, c'est le journal qui arrêterait la session
            // (`a_confirmed_step_simulated_again_stops_the_session`).
            sessions[1].poll();
            link.next_tour();
        }
        let error = error.expect("the faulty game fails");
        assert_eq!(
            error,
            NetError::Rollback(RollbackError::SaveFrame {
                frame: Frame::try_from(STUCK_AT).unwrap() + 1,
                step: STUCK_AT
            })
        );
        assert_eq!(sessions[0].status(), SessionStatus::Failed);
        assert_eq!(sessions[1].status(), SessionStatus::Running);
        confirmed.extend(sessions[0].take_confirmed());
        let steps: Vec<u32> = confirmed.iter().map(|confirmed| confirmed.step).collect();
        assert!(
            steps.iter().copied().eq(1..=steps.len() as u32),
            "confirmed steps {steps:?}"
        );
        assert!(
            steps.len() <= STUCK_AT as usize,
            "confirmed steps {steps:?}"
        );

        let game = sessions[0].game().clone();
        for _ in 0..20 {
            sessions[0].poll();
            assert_eq!(
                sessions[0].advance(StepInput::default()),
                Err(error.clone())
            );
            assert_eq!(sessions[0].status(), SessionStatus::Failed);
            assert_eq!(sessions[0].game(), &game, "nothing advances any more");
            assert_eq!(sessions[0].take_confirmed(), Vec::new());
            let _ = sessions[1].advance(StepInput::default());
            link.next_tour();
        }
    }

    /// A faulty game whose step count jumps from `from - 1` to `to` instead of `from`: forward,
    /// a gap in the steps; backward, a step simulated again.
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Erratic {
        step: u32,
        from: u32,
        to: u32,
    }

    impl MiniGame for Erratic {
        fn advance(&mut self, inputs: &[StepInput]) {
            assert_eq!(inputs.len(), 2);
            self.step += 1;
            if self.step == self.from {
                self.step = self.to;
            }
        }

        fn step(&self) -> u32 {
            self.step
        }

        fn checksum(&self) -> u64 {
            u64::from(self.step)
        }

        fn ranking(&self) -> Vec<u8> {
            Vec::new()
        }
    }

    /// Plays two sessions over `game` until side 0 fails, taking its confirmed steps after
    /// each call. Returns the error, the steps taken before it and the step confirmed then.
    fn play_until_failure(game: Erratic) -> (NetError, Vec<ConfirmedStep>, u32) {
        let (link, socket_0, socket_1) = sockets();
        let new = |slot: usize, socket| {
            let peer = (1 - slot, PeerId(1 - slot as u64));
            DuelSession::new(
                game.clone(),
                2,
                slot,
                &[peer],
                socket,
                DuelSettings::default(),
            )
            .unwrap()
        };
        let mut sessions = [new(0, socket_0), new(1, socket_1)];
        let mut taken = Vec::new();
        for _ in 0..200 {
            let confirmed = sessions[0].confirmed;
            match sessions[0].advance(StepInput::default()) {
                Ok(_) => taken.extend(sessions[0].take_confirmed()),
                Err(error) => {
                    assert_eq!(sessions[0].status(), SessionStatus::Failed);
                    assert_eq!(sessions[0].confirmed, confirmed, "nothing more confirmed");
                    // Les pas confirmés avant l'échec sortent encore, inchangés.
                    taken.extend(sessions[0].take_confirmed());
                    assert_eq!(taken.len() as u32, confirmed);
                    for (index, step) in taken.iter().enumerate() {
                        assert_eq!(step.step as usize, index + 1);
                        assert_eq!(step.checksum, u64::from(step.step));
                    }
                    for _ in 0..5 {
                        sessions[0].poll();
                        assert_eq!(
                            sessions[0].advance(StepInput::default()),
                            Err(error.clone())
                        );
                        assert_eq!(sessions[0].take_confirmed(), Vec::new());
                    }
                    return (error, taken, confirmed);
                }
            }
            let _ = sessions[1].advance(StepInput::default());
            link.next_tour();
        }
        panic!("the erratic game never failed");
    }

    // Revue de la tâche 7a : un trou dans les pas simulés arrête la session, au lieu d'être
    // ignoré par le journal.
    #[test]
    fn a_gap_in_the_steps_stops_the_session() {
        let (error, _, _) = play_until_failure(Erratic {
            step: 0,
            from: 6,
            to: 8,
        });
        assert_eq!(
            error,
            NetError::StepSkipped {
                step: 8,
                expected: 6
            }
        );
    }

    // Revue de la tâche 7a : un pas confirmé simulé de nouveau (possible à 3 joueurs ou plus,
    // voir `note_step`) arrête la session, au lieu d'être ignoré par le journal.
    #[test]
    fn a_confirmed_step_simulated_again_stops_the_session() {
        let (error, taken, confirmed) = play_until_failure(Erratic {
            step: 0,
            from: 30,
            to: 2,
        });
        assert!(confirmed >= 2, "{confirmed} steps confirmed");
        assert_eq!(
            error,
            NetError::ConfirmedStepReplayed { step: 2, confirmed }
        );
        assert!(!taken.is_empty());
    }

    // Le journal ne grossit pas sans borne : appelé après chaque `advance`, `take_confirmed`
    // n'y laisse que les pas au-delà de l'image confirmée, jamais plus de `MAX_PREDICTION`,
    // y compris quand l'autre bout se fige (fenêtre pleine) et pendant un rattrapage. Retard de
    // 3 tours, pour que des pas soient prédits puis rejoués.
    #[test]
    fn the_journal_stays_within_the_prediction_window() {
        let settings = LinkSettings {
            delay_tours: 3,
            ..LinkSettings::default()
        };
        let (link, socket_0, socket_1) = MemoryLink::new([PeerId(0), PeerId(1)], settings, 7);
        let new = |slot: usize, socket| {
            let peer = (1 - slot, PeerId(1 - slot as u64));
            DuelSession::new(sandbox(), 2, slot, &[peer], socket, DuelSettings::default()).unwrap()
        };
        let mut sessions = [new(0, socket_0), new(1, socket_1)];
        let mut taken = [0_u32; 2];
        let mut longest = 0;
        let mut replayed = [0; 2];
        for tour in 0..600 {
            let frozen = (200..260).contains(&tour);
            for (slot, session) in sessions.iter_mut().enumerate() {
                if slot == 1 && frozen {
                    continue;
                }
                // Un saut tous les 7 tours : la prédiction (appuis remis à 0) se trompe.
                let mut input = StepInput::default();
                input.jump.pressed = tour % 7 == slot;
                input.jump.held = input.jump.pressed;
                replayed[slot] += session.advance(input).unwrap().replayed;
                for step in session.take_confirmed() {
                    taken[slot] += 1;
                    assert_eq!(step.step, taken[slot], "side {slot}");
                }
                assert!(
                    session.journal.len() <= MAX_PREDICTION,
                    "side {slot}, tour {tour}: {} steps in the journal",
                    session.journal.len()
                );
                assert_eq!(
                    session.journal.len(),
                    (session.game().step() - taken[slot]) as usize
                );
                longest = longest.max(session.journal.len());
            }
            link.next_tour();
        }
        assert!(sessions.iter().all(|s| s.game().step() > 400));
        assert!(
            replayed.iter().all(|&count| count > 0),
            "replays {replayed:?}"
        );
        assert_eq!(
            longest,
            MAX_PREDICTION - 1,
            "the window filled during the freeze"
        );
    }

    /// Oldest last input received by `session` from a remote player not disconnected, as
    /// `slowest_peers` compares them; `NULL_FRAME` before any.
    fn oldest_tracked(session: &Session<Sandbox>) -> Frame {
        let traffic = session.traffic.borrow();
        session
            .tracks
            .iter()
            .map(|track| traffic.acked_input_frame[track.slot].unwrap_or(ggrs::NULL_FRAME))
            .min()
            .unwrap()
    }

    // Tâche 7 de la spec 006 : la dernière entrée de chaque pair dont GGRS accuse réception
    // (`counters::acked_frame`, forme privée de GGRS 0.13.0) suit ce que GGRS a reçu. Après
    // chaque appel, la plus ancienne n'est jamais avant l'image confirmée de GGRS ; fenêtre
    // pleine, elle lui est égale (c'est elle qui retient l'image confirmée), et la session attend
    // exactement les pairs qui l'ont. À 3 joueurs en mémoire, sans perte, avec des retards
    // différents ; le bout 2 se fige un moment : les deux autres l'attendent, lui seul.
    #[test]
    fn the_last_inputs_read_in_the_messages_follow_the_confirmed_frame_of_ggrs() {
        use crate::transport::mesh::MemoryMesh;
        let ids = [PeerId(0), PeerId(1), PeerId(2)];
        let link = LinkSettings {
            delay_tours: 2,
            jitter_tours: 0,
            loss_percent: 0,
        };
        let (mesh, sockets) = MemoryMesh::new(&ids, link, 3).unwrap();
        let slow = LinkSettings {
            delay_tours: 5,
            ..link
        };
        mesh.set_link_settings(ids[1], ids[0], Some(slow)).unwrap();
        let mut sessions: Vec<Session<Sandbox>> = sockets
            .into_iter()
            .enumerate()
            .map(|(slot, socket)| {
                let peers: Peers = (0..3)
                    .filter(|&other| other != slot)
                    .map(|other| (other, ids[other]))
                    .collect();
                let game = Sandbox::new(3, 5, ArenaId::TestArena);
                // Délais de GGRS hors d'atteinte : rien ici ne dépend de l'horloge réelle.
                let settings = SessionSettings {
                    disconnect_notify_delay: Duration::from_secs(1_800),
                    disconnect_timeout: Duration::from_secs(3_600),
                    ..SessionSettings::default()
                };
                Session::new(game, 3, slot, &peers, socket, settings).unwrap()
            })
            .collect();
        let mut blocked_calls = [0; 3];
        for tour in 0..500 {
            let frozen = (200..240).contains(&tour);
            for (slot, session) in sessions.iter_mut().enumerate() {
                if slot == 2 && frozen {
                    continue;
                }
                let mut input = StepInput::default();
                input.jump.pressed = tour % 5 == slot;
                input.jump.held = input.jump.pressed;
                let advance = session.advance(input).unwrap();
                session.take_confirmed();
                if session.session.current_state() != SessionState::Running {
                    continue;
                }
                let confirmed = session.session.confirmed_frame();
                let oldest = oldest_tracked(session);
                assert!(oldest >= confirmed, "side {slot}, tour {tour}");
                if advance.new_step {
                    assert!(session.waiting_for().is_empty());
                } else {
                    blocked_calls[slot] += 1;
                    assert_eq!(oldest, confirmed, "side {slot}, tour {tour}");
                    let waited = session.waiting_for();
                    assert!(!waited.is_empty() && !waited.contains(&slot));
                    if frozen && tour >= 220 {
                        assert_eq!(waited, [2], "side {slot}, tour {tour}");
                    }
                }
            }
            mesh.next_tour();
        }
        assert!(
            blocked_calls[0] > 0 && blocked_calls[1] > 0,
            "{blocked_calls:?}"
        );
        assert!(sessions.iter().all(|session| session.game().step() > 400));
    }

    /// `(slot, peer)` of every remote player.
    type Peers = Vec<(usize, PeerId)>;

    #[test]
    fn wrong_players_are_refused() {
        let peer = PeerId(1);
        let cases: [(usize, usize, Peers); 7] = [
            (0, 0, vec![]),
            (MAX_PLAYERS + 1, 0, vec![]),
            (2, 2, vec![(0, peer)]),
            (2, 0, vec![]),
            (2, 0, vec![(0, peer)]),
            (2, 0, vec![(1, peer), (1, peer)]),
            (2, 0, vec![(2, peer)]),
        ];
        for (players, local, peers) in cases {
            let (_link, socket, _) = sockets();
            let result = DuelSession::new(
                sandbox(),
                players,
                local,
                &peers,
                socket,
                DuelSettings::default(),
            );
            assert!(
                matches!(result, Err(NetError::Setup(_))),
                "{players} players, local {local}, peers {peers:?}"
            );
        }
    }

    #[test]
    fn a_game_that_already_advanced_is_refused() {
        let mut game = sandbox();
        game.advance(&[StepInput::default(); 2]);
        let (_link, socket, _) = sockets();
        let result = DuelSession::new(
            game,
            2,
            0,
            &[(1, PeerId(1))],
            socket,
            DuelSettings::default(),
        );
        assert!(matches!(result, Err(NetError::Setup(_))));
    }

    #[test]
    fn settings_refused_by_ggrs_are_a_setup_error() {
        let (_link, socket, _) = sockets();
        let settings = DuelSettings {
            fps: 0,
            ..DuelSettings::default()
        };
        let result = DuelSession::new(sandbox(), 2, 0, &[(1, PeerId(1))], socket, settings);
        assert!(matches!(result, Err(NetError::Setup(_))));
    }

    // Un intervalle de 0 coupe la détection de désynchronisation, au lieu d'être refusé par
    // GGRS (`DesyncDetection::On { interval: 0 }`).
    #[test]
    fn a_desync_interval_of_0_turns_the_detection_off() {
        let (_link, socket, _) = sockets();
        let settings = DuelSettings {
            desync_interval: 0,
            ..DuelSettings::default()
        };
        let session = DuelSession::new(sandbox(), 2, 0, &[(1, PeerId(1))], socket, settings);
        assert!(session.is_ok());
    }

    /// An `AdvanceFrame` request with these input statuses, one per slot.
    fn advance_with(statuses: &[InputStatus]) -> Request<Sandbox> {
        GgrsRequest::AdvanceFrame {
            inputs: statuses
                .iter()
                .map(|&status| (NetInput::default(), status))
                .collect(),
        }
    }

    const CONFIRMED: InputStatus = InputStatus::Confirmed;
    const PREDICTED: InputStatus = InputStatus::Predicted;
    const GONE: InputStatus = InputStatus::Disconnected;

    // Entrée d'un joueur déconnecté sans déconnexion lue (suite de la tâche 7 ; troisième ajout
    // de `006-experience-deconnexion.md`). Atteignable dans une session seulement avec un
    // troisième pair qui signale une déconnexion avant l'événement de cette machine
    // (`update_player_disconnects`), sur l'horloge réelle de GGRS : la décision est testée
    // seule, son effet sur la session par `a_reported_disconnection_ends_the_group_session`.
    #[test]
    fn requests_without_a_disconnected_input_run() {
        for players in [2, 3, 8] {
            assert_eq!(unread_disconnection::<Sandbox>(players, &[], &[]), None);
            let statuses = vec![CONFIRMED; players];
            let mut predicted = statuses.clone();
            predicted[players - 1] = PREDICTED;
            let requests = [advance_with(&statuses), advance_with(&predicted)];
            assert_eq!(unread_disconnection(players, &requests, &[]), None);
        }
    }

    // Duel : le garde-fou ne change pas, quel que soit l'emplacement.
    #[test]
    fn a_duel_keeps_the_guard() {
        for statuses in [[CONFIRMED, GONE], [GONE, PREDICTED]] {
            let requests = [
                advance_with(&[CONFIRMED, CONFIRMED]),
                advance_with(&statuses),
            ];
            assert_eq!(
                unread_disconnection(2, &requests, &[]),
                Some(DisconnectedInput::Guard)
            );
        }
    }

    // Groupe : fin `Disconnected` qui nomme l'emplacement signalé, et non une erreur.
    #[test]
    fn a_group_ends_on_the_reported_slot() {
        let requests = [
            advance_with(&[CONFIRMED, PREDICTED, CONFIRMED]),
            advance_with(&[CONFIRMED, PREDICTED, GONE]),
        ];
        assert_eq!(
            unread_disconnection(3, &requests, &[]),
            Some(DisconnectedInput::Reported(vec![2]))
        );
    }

    // Plusieurs signalements au même appel, dans n'importe quel ordre : tous, croissants (l'état
    // nomme le plus petit, comme pour plusieurs événements lus au même appel).
    #[test]
    fn several_reported_slots_come_ascending() {
        let requests = [
            advance_with(&[CONFIRMED, CONFIRMED, CONFIRMED, GONE, CONFIRMED]),
            advance_with(&[CONFIRMED, GONE, CONFIRMED, GONE, CONFIRMED]),
            advance_with(&[CONFIRMED, GONE, CONFIRMED, GONE, GONE]),
        ];
        assert_eq!(
            unread_disconnection(5, &requests, &[]),
            Some(DisconnectedInput::Reported(vec![1, 3, 4]))
        );
    }

    // Déconnexions déjà lues : elles ne comptent pas comme signalées. Seule, l'entrée d'un joueur
    // déjà lu garde le garde-fou (impossible : rien n'est exécuté après une déconnexion lue).
    #[test]
    fn slots_already_read_are_not_reported_again() {
        let requests = [advance_with(&[CONFIRMED, GONE, GONE, CONFIRMED])];
        assert_eq!(
            unread_disconnection(4, &requests, &[1]),
            Some(DisconnectedInput::Reported(vec![2]))
        );
        assert_eq!(
            unread_disconnection(4, &requests, &[1, 2]),
            Some(DisconnectedInput::Guard)
        );
    }

    // Effet sur une session de groupe : le même que des événements `Disconnected` lus au même
    // appel (`end_disconnected`, commun aux deux chemins). État final, plus petit emplacement
    // nommé, tous dans `disconnected`, `advance` rend `Ok` sans pas et ne touche plus au jeu.
    #[test]
    fn a_reported_disconnection_ends_the_group_session() {
        let (_link, socket, _other) = sockets();
        let mut session = Session::new(
            Sandbox::new(3, 5, ArenaId::TestArena),
            3,
            0,
            &[(1, PeerId(1)), (2, PeerId(2))],
            socket,
            SessionSettings::group(),
        )
        .unwrap();
        session.set_clock(SessionClock::manual());
        let before = session.game().clone();
        session.end_disconnected(&[1, 2]);
        assert_eq!(session.status(), SessionStatus::Disconnected { slot: 1 });
        assert_eq!(session.disconnected(), &[1, 2]);
        assert_eq!(
            session.advance(StepInput::default()),
            Ok(Advance::default())
        );
        assert_eq!(session.status(), SessionStatus::Disconnected { slot: 1 });
        assert_eq!(session.game(), &before);
        assert!(session.waiting_for().is_empty());
        assert!(session.take_confirmed().is_empty());
        assert!(
            session
                .peers()
                .iter()
                .all(|peer| peer.link == PeerLink::Disconnected)
        );
    }

    // Spec 013, tâche 3b : un miroir des entrées qui ne dit pas ce que GGRS accuse arrête la session
    // sur une erreur nommée, à `advance` comme à `poll`, et pour de bon. Le miroir est faussé à la
    // main : une vraie partie le garde juste (tous les tests de session le vérifient à chaque appel).
    #[test]
    fn a_wrong_mirror_of_the_inputs_stops_the_session() {
        for polls in [false, true] {
            let (link, a, b) = sockets();
            let mut sessions = [(0, a), (1, b)].map(|(slot, socket)| {
                let peer = (1 - slot, PeerId(1 - slot as u64));
                let settings = DuelSettings::default();
                DuelSession::new(sandbox(), 2, slot, &[peer], socket, settings).unwrap()
            });
            while sessions[0].game().step() < 30 {
                for session in &mut sessions {
                    session.advance(StepInput::default()).unwrap();
                }
                link.next_tour();
            }
            let session = &mut sessions[0];
            session.traffic.borrow_mut().acked_input_frame[1] = Some(1_000);
            let error = NetError::InputsMisread { slot: 1 };
            if polls {
                session.poll();
            } else {
                let result = session.advance(StepInput::default());
                assert_eq!(result, Err(error.clone()));
            }
            assert_eq!(session.failure(), Some(&error));
            assert_eq!(session.status(), SessionStatus::Failed);
            let before = session.game().clone();
            assert_eq!(session.advance(StepInput::default()), Err(error));
            assert_eq!(session.game(), &before);
        }
    }

    // Critère 38 : une session seule, restée plus d'une seconde en synchronisation, n'a pas de
    // ping. GGRS répond déjà `Ok` avec un aller-retour de 0, jamais mesuré.
    #[test]
    fn a_session_still_synchronizing_has_no_ping_after_one_second() {
        let (link, socket, _other) = sockets();
        let created = Instant::now();
        let mut session = DuelSession::new(
            sandbox(),
            2,
            0,
            &[(1, PeerId(1))],
            socket,
            DuelSettings::default(),
        )
        .unwrap();
        while created.elapsed() < Duration::from_millis(1200) {
            session.poll();
            link.next_tour();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(
            session.session.network_stats(1).is_ok(),
            "GGRS answers after one second"
        );
        assert_eq!(session.status(), SessionStatus::Synchronizing);
        assert_eq!(session.ping_ms(), None);
    }

    // Spec 014, critère 9 : la décision, sur les heures qu'on lui donne.
    #[test]
    fn ggrs_is_not_asked_before_the_creation_of_the_session() {
        let created = 1_798_156_800_000;
        for now in [0, created - 3_600_000, created - 1] {
            assert!(!stats_readable(now, created), "{now}");
        }
        for now in [created, created + 1, u128::MAX] {
            assert!(stats_readable(now, created), "{now}");
        }
    }

    // Critère 9, sur une session en jeu : une horloge avant la création se simule en repoussant
    // l'heure de création, l'horloge du PC n'étant jamais touchée. Les trois lectures (`ping_ms`,
    // `peers`, relevé des compteurs) n'ont plus de ping, puis le retrouvent.
    #[test]
    fn a_clock_behind_the_creation_hides_the_ping_until_it_has_passed_again() {
        let (link, a, b) = sockets();
        let new = |local: usize, socket| {
            let other = 1 - local;
            let peers = [(other, PeerId(other as u64))];
            DuelSession::new(sandbox(), 2, local, &peers, socket, DuelSettings::default()).unwrap()
        };
        let mut sessions = [new(0, a), new(1, b)];
        let tour = |sessions: &mut [DuelSession<Sandbox>; 2]| {
            for session in sessions {
                session.advance(StepInput::default()).unwrap();
            }
            link.next_tour();
            std::thread::sleep(Duration::from_millis(5));
        };
        let start = Instant::now();
        while sessions[0].ping_ms().is_none() {
            assert!(start.elapsed() < Duration::from_secs(60), "no ping");
            tour(&mut sessions);
        }

        let created = sessions[0].created_ms;
        sessions[0].created_ms = now_ms() + 3_600_000;
        sessions[0].tracks[0].last_ping_ms = None;
        sessions[0].tracks[0].max_ping_ms = None;
        tour(&mut sessions);
        assert_eq!(sessions[0].status(), SessionStatus::Running);
        assert_eq!(sessions[0].ping_ms(), None);
        let peer = sessions[0].peers()[0];
        assert_eq!((peer.ping_ms, peer.frames_behind), (None, None));
        let counted = sessions[0].counters().peers[0];
        assert_eq!((counted.last_ping_ms, counted.max_ping_ms), (None, None));

        sessions[0].created_ms = created;
        tour(&mut sessions);
        assert!(sessions[0].ping_ms().is_some());
        assert!(sessions[0].peers()[0].ping_ms.is_some());
        assert!(sessions[0].counters().peers[0].last_ping_ms.is_some());
    }

    // Une session neuve : pas de ping (GGRS n'a pas de mesure pendant la première seconde), pas
    // de conseil d'attente.
    #[test]
    fn a_new_session_has_neither_ping_nor_wait_advice() {
        let (_link, socket, _) = sockets();
        let mut session = DuelSession::new(
            sandbox(),
            2,
            0,
            &[(1, PeerId(1))],
            socket,
            DuelSettings::default(),
        )
        .unwrap();
        assert_eq!(session.ping_ms(), None);
        assert_eq!(session.skip_frames(), 0);
        assert_eq!(session.status(), SessionStatus::Synchronizing);
    }

    // Sans l'autre bout, la session reste en synchronisation : rien n'avance, aucune entrée
    // n'est prise, aucune erreur.
    #[test]
    fn alone_the_session_keeps_synchronizing() {
        let (link, socket, _other) = sockets();
        let mut session = DuelSession::new(
            sandbox(),
            2,
            0,
            &[(1, PeerId(1))],
            socket,
            DuelSettings::default(),
        )
        .unwrap();
        assert_eq!(session.local_slot(), 0);
        for _ in 0..20 {
            session.poll();
            assert_eq!(
                session.advance(StepInput::default()),
                Ok(Advance::default())
            );
            assert_eq!(session.status(), SessionStatus::Synchronizing);
            link.next_tour();
        }
        assert_eq!(session.game().step(), 0);
    }

    // Critère 26 à 2 : seule, la session dit 0 pair synchronisé sur 1, l'emplacement 1 manquant,
    // sans aller-retour fait ; aucun ping, aucun déconnecté.
    #[test]
    fn alone_the_session_says_which_peer_is_missing() {
        let (link, socket, _other) = sockets();
        let mut session = DuelSession::new(
            sandbox(),
            2,
            0,
            &[(1, PeerId(1))],
            socket,
            DuelSettings::default(),
        )
        .unwrap();
        for _ in 0..20 {
            session.poll();
            session.advance(StepInput::default()).unwrap();
            link.next_tour();
        }
        assert_eq!(
            session.sync_progress(),
            SyncProgress {
                synchronized: 0,
                total: 1,
                missing: vec![1],
            }
        );
        assert_eq!(
            session.peers(),
            vec![PeerView {
                slot: 1,
                link: PeerLink::Synchronizing {
                    count: 0,
                    total: SYNC_ROUNDTRIPS,
                },
                ping_ms: None,
                frames_behind: None,
            }]
        );
        assert!(session.disconnected().is_empty());
    }

    // Critère 27 : compteurs d'une session qui n'a pas joué. Ses demandes de synchronisation
    // sont comptées vers l'emplacement 1, comme le lien en mémoire les compte (l'autre bout ne
    // parle pas) ; rien reçu.
    #[test]
    fn a_session_that_never_played_counts_only_its_handshake() {
        let (link, socket, _other) = sockets();
        let mut session = DuelSession::new(
            sandbox(),
            2,
            0,
            &[(1, PeerId(1))],
            socket,
            DuelSettings::default(),
        )
        .unwrap();
        session.poll();
        link.next_tour();
        let counters = session.counters();
        let link_stats = link.stats();
        assert_eq!(counters.players, 2);
        assert_eq!(counters.local_slot, 0);
        assert_eq!(
            (
                counters.new_steps,
                counters.replayed_steps,
                counters.rollbacks,
                counters.deepest_rollback,
                counters.blocked_calls,
                counters.longest_wait_calls,
                counters.longest_wait,
                counters.unknown_received
            ),
            (0, 0, 0, 0, 0, 0, Duration::ZERO, 0)
        );
        assert_eq!(counters.peers.len(), 1);
        let peer = counters.peers[0];
        assert_eq!(peer.slot, 1);
        assert!(peer.sent >= 1, "the first sync request");
        assert_eq!((peer.received, peer.received_bytes), (0, 0));
        assert_eq!((peer.last_ping_ms, peer.max_ping_ms), (None, None));
        assert_eq!(peer.interruptions, 0);
        assert_eq!(
            peer.sent, link_stats.sent,
            "counted as the link counts {link_stats:?}"
        );
    }
}
