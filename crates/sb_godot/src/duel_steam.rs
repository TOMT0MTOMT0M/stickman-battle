//! Lancement d'un duel par Steam depuis la ligne de commande (spec 003, critère 55, tâche 16 ;
//! ADR 0012). Godot lit `--duel=steam --peer=<identifiant Steam 64 bits de l'adversaire>` et passe
//! le texte tel quel ; tout ce qui décide est ici.
//!
//! Même ordre et mêmes garanties que l'UDP (`duel.rs`) : arguments, refus de l'hôte, Steam,
//! appariement, session, enregistrement, hôte. Un refus ne laisse rien à moitié lancé : l'hôte n'a
//! pas bougé et la partie locale continue. Steam n'est initialisé qu'une fois les arguments lus
//! et l'hôte d'accord, donc jamais pour un identifiant illisible ou pendant un duel.
//!
//! `--duel=steam` sans `--peer` n'ouvre pas de duel : il initialise Steam pour afficher
//! l'identifiant du joueur local, celui qu'il donne à l'autre joueur (critère 55).
//!
//! La session n'accepte qu'un adversaire qui a la même carte de partie (`duel::match_card`, critère
//! 58) : une autre version du jeu est refusée des deux côtés avant le premier pas.
//!
//! Emplacement et graine viennent de `SteamPairing` (ADR 0012, point 4) : les deux machines les
//! calculent sans rien échanger. Réglages de session, boucle en ligne, textes, ping et
//! enregistrement sont ceux de l'UDP.
//!
//! Sans la feature `steam`, rien de Steam n'est compilé : `--duel=steam` rend un message qui dit
//! comment compiler. La partie qui appelle Steam (`SteamSide` pour `SteamClient`) est derrière la
//! feature ; le reste est testé sans Steam, avec le transport en mémoire à la place du relais.

use sb_net::transport::card::MatchCard;
use sb_net::transport::steam::SteamPairing;
use sb_net::{DuelSession, PeerId};
use sb_replay::{Game, SABRE_GAME_ID};
use sb_sim::SabreArenaId;

use crate::duel::{Meeting, game_tracks, match_card, read_arena, sabre_header};
#[cfg(not(feature = "steam"))]
use crate::host::note_detail;
use crate::host::{Host, internal_refusal};
use crate::match_end::end_step;
use crate::online_loop::{OnlineLoop, Relaunch};
use crate::recording::Recording;

/// Message de `--duel=steam` dans un binaire compilé sans la feature `steam`.
#[cfg(not(feature = "steam"))]
pub const NO_STEAM_BUILD: &str = "cette version du jeu ne contient pas Steam : le jeu en ligne \
     par Steam n'y est pas disponible. Demande la version avec Steam à la personne qui t'a \
     envoyé le jeu.";

/// Ce que le joueur lit quand Steam refuse ; le détail de Steam va au journal.
pub const STEAM_NOT_RUNNING: &str = "Steam n'est pas lancé, ou le jeu ne le joint pas. Ouvre \
     Steam, connecte-toi, puis relance le jeu.";
pub const STEAM_OUTDATED: &str = "Steam n'est pas à jour. Mets Steam à jour, puis relance le jeu.";
pub const STEAM_INIT_FAILED: &str = "Steam n'a pas répondu au jeu. Ouvre Steam, connecte-toi, \
     puis relance le jeu.";

/// Note au journal comment compiler le pont avec Steam.
#[cfg(not(feature = "steam"))]
pub(crate) fn note_no_steam() {
    note_detail("built without Steam (cargo build -p sb_godot --features steam)");
}

/// Les 32 bits hauts de l'identifiant Steam 64 bits d'un compte de joueur : univers public (1),
/// compte individuel (1), instance du bureau (1). Les 32 bits bas sont le numéro du compte.
const INDIVIDUAL_PUBLIC: u64 = 0x0110_0001;

/// L'identifiant a-t-il la forme d'un compte de joueur (voir `INDIVIDUAL_PUBLIC`) ? Partagé avec
/// la liste d'un groupe (`room.rs`).
pub(crate) fn steam_id_shape_ok(id: u64) -> bool {
    id >> 32 == INDIVIDUAL_PUBLIC && id & 0xffff_ffff != 0
}

/// Ce que le joueur demande avec `--duel=steam`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SteamRequest {
    /// `--peer` absent ou vide : afficher l'identifiant Steam du joueur local, sans duel.
    ShowOwnId,
    /// Un duel contre ce joueur.
    Duel(PeerId),
}

impl SteamRequest {
    /// Lit le texte de `--peer`. Un identifiant doit avoir la forme d'un compte de joueur (voir
    /// `INDIVIDUAL_PUBLIC`) : un identifiant tronqué, un code ami ou un nombre au hasard est
    /// refusé au lancement, au lieu d'attendre une synchronisation qui ne viendrait jamais.
    pub fn parse(peer: &str) -> Result<Self, String> {
        let text = peer.trim();
        if text.is_empty() {
            return Ok(SteamRequest::ShowOwnId);
        }
        let id: u64 = text.parse().map_err(|_| {
            format!(
                "identifiant Steam « {text} » illisible. Il faut celui de l'autre joueur, 17 \
                 chiffres (en général 7656119…) : il l'obtient avec « Afficher mon identifiant \
                 Steam » sur l'écran « SABRE »."
            )
        })?;
        if !steam_id_shape_ok(id) {
            return Err(format!(
                "« {text} » n'est pas l'identifiant Steam d'un joueur (17 chiffres, en général \
                 7656119…). Le code ami de Steam ne convient pas : l'autre joueur obtient le bon \
                 avec « Afficher mon identifiant Steam » sur l'écran « SABRE »."
            ));
        }
        Ok(SteamRequest::Duel(PeerId(id)))
    }
}

/// Ce qui ouvre un duel par Steam : le vrai client Steam (feature `steam`), ou le transport en
/// mémoire dans les tests. `session` crée la session sur son transport, avec l'emplacement et
/// l'adversaire de `pairing` et les réglages du pont, et seulement avec une machine qui a la même
/// `card`. Appelée une fois par match : une revanche ouvre un nouveau socket sur le même client,
/// l'ancien étant déjà fermé.
pub trait SteamSide {
    /// Identifiant Steam 64 bits du joueur connecté.
    fn local_id(&self) -> PeerId;
    fn session(
        &self,
        game: Game,
        pairing: &SteamPairing,
        card: MatchCard,
        meeting: Meeting,
    ) -> Result<DuelSession<Game>, String>;
}

/// Un lancement réussi : le texte à afficher et l'identifiant Steam du joueur local.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SteamStarted {
    pub message: String,
    pub local_id: PeerId,
    /// Vrai si un duel a remplacé la partie locale ; faux pour `ShowOwnId`.
    pub duel: bool,
    /// Numéro de l'arène, lu dans la partie lancée ; `None` pour `ShowOwnId`.
    pub arena: Option<u8>,
}

/// Refus d'un adversaire qui est le joueur local (critère 59).
pub(crate) fn own_id_refusal() -> String {
    "C'est ton propre identifiant Steam : il faut celui de l'autre joueur.".to_owned()
}

/// Le Sabre à 2 joueurs sur `arena` sous une session Steam, prêt à être confié à l'hôte :
/// emplacement et graine d'après les deux identifiants (`SteamPairing`), enregistrement depuis le
/// pas 0.
pub fn launch_steam<S: SteamSide>(
    steam: &S,
    peer: PeerId,
    arena: SabreArenaId,
) -> Result<(OnlineLoop<Game>, SteamPairing), String> {
    let pairing = SteamPairing::new(steam.local_id(), peer).ok_or_else(own_id_refusal)?;
    let online = steam_match(steam, &pairing, arena, pairing.seed, Meeting::First)?;
    Ok((online, pairing))
}

/// Un match entre les deux joueurs de `pairing`, sur `arena` et la graine `seed`.
fn steam_match<S: SteamSide>(
    steam: &S,
    pairing: &SteamPairing,
    arena: SabreArenaId,
    seed: u64,
    meeting: Meeting,
) -> Result<OnlineLoop<Game>, String> {
    let header = sabre_header(seed, arena);
    let game = Game::from_header(&header).map_err(internal_refusal)?;
    let session = steam.session(game, pairing, match_card(&header), meeting)?;
    let recording = Recording::new(header).map_err(internal_refusal)?;
    Ok(OnlineLoop::new(session)
        .with_duel_texts()
        .with_recording(recording)
        .with_smoothing(game_tracks))
}

/// Tout le lancement, Steam fourni par `init`, appelé seulement si les arguments sont lus et
/// que l'hôte accepte un duel. En cas de refus, l'hôte n'a pas bougé ; le client Steam éventuel
/// est relâché (Steam s'arrête avec lui s'il n'a pas donné de socket). Une fois le duel lancé, la
/// partie garde le client pour une revanche (ADR 0012).
pub fn start_with<S: SteamSide + 'static>(
    host: &mut Host,
    request: SteamRequest,
    arena: SabreArenaId,
    init: impl FnOnce() -> Result<S, String>,
) -> Result<SteamStarted, String> {
    if let Some(refusal) = host.online_refusal() {
        return Err(refusal);
    }
    let steam = init()?;
    let local_id = steam.local_id();
    let peer = match request {
        SteamRequest::ShowOwnId => {
            return Ok(SteamStarted {
                message: format!(
                    "Ton identifiant Steam : {}. Donne-le à l'autre joueur, tape le sien \
                     sur l'écran « SABRE », puis lance.",
                    local_id.0
                ),
                local_id,
                duel: false,
                arena: None,
            });
        }
        SteamRequest::Duel(peer) => peer,
    };
    let (online, pairing) = launch_steam(&steam, peer, arena)?;
    // `arena` est celle du premier match, retenue ici (spec 016) : la revanche rejoue la même, quoi
    // que le joueur ait choisi depuis dans son menu.
    let online = online.with_relaunch(Relaunch::new(pairing.seed, end_step, move |seed| {
        steam_match(&steam, &pairing, arena, seed, Meeting::Rematch)
    }));
    host.start_online(online)?;
    Ok(SteamStarted {
        message: format!(
            "Duel en ligne (Steam) : tu es {}, emplacement {} ; adversaire {}. \
             Synchronisation en cours.",
            local_id.0, pairing.local_slot, peer.0
        ),
        local_id,
        duel: true,
        arena: Some(host.arena_number()),
    })
}

/// Lit l'identifiant et le numéro d'arène (`SabreArenaId`, 0 : l'arène plate), puis `start_with` :
/// un texte ou un numéro refusé n'ouvre pas Steam et ne touche à rien.
fn read_and_start<S: SteamSide + 'static>(
    host: &mut Host,
    peer: &str,
    arena: i64,
    init: impl FnOnce() -> Result<S, String>,
) -> Result<SteamStarted, String> {
    let request = SteamRequest::parse(peer)?;
    let arena = read_arena(arena, SABRE_GAME_ID, SabreArenaId::from_u8)?;
    start_with(host, request, arena, init)
}

/// `--duel=steam --peer=<texte>` : lit les arguments, puis initialise Steam et ouvre le duel.
#[cfg(feature = "steam")]
pub fn start_steam(host: &mut Host, peer: &str, arena: i64) -> Result<SteamStarted, String> {
    read_and_start(host, peer, arena, real::init)
}

/// `--duel=steam` dans un binaire sans la feature `steam` : refusé avec le moyen de compiler,
/// avant même de lire l'identifiant. Une arène inconnue garde son propre refus.
#[cfg(not(feature = "steam"))]
pub fn start_steam(_host: &mut Host, _peer: &str, arena: i64) -> Result<SteamStarted, String> {
    read_arena(arena, SABRE_GAME_ID, SabreArenaId::from_u8)?;
    note_no_steam();
    Err(NO_STEAM_BUILD.to_owned())
}

/// Le binaire a-t-il été compilé avec la feature `steam` ?
pub const fn steam_build() -> bool {
    cfg!(feature = "steam")
}

/// Langue du joueur ("fr", "en" ou "es") lue la dernière fois que Steam a été ouvert (duel,
/// groupe ou affichage de l'identifiant), ou "" : Steam jamais ouvert avec succès dans ce
/// lancement, ou binaire sans la feature `steam`. **Aucun appel à Steam** : lire la langue ne l'ouvre jamais,
/// pour que les amis du joueur ne le voient pas en jeu dès le lancement (ADR 0012).
/// `steam_language()` rend "" tant que Steam n'a pas été ouvert pour une partie ; le menu
/// choisit alors la langue (spec 008, tâche 17).
pub fn steam_language() -> &'static str {
    sb_net::transport::steam::noted_language().unwrap_or("")
}

/// Le vrai client Steam, seule partie du pont qui appelle Steam (par `sb_net`).
#[cfg(feature = "steam")]
pub(crate) mod real {
    use sb_net::DuelSession;
    use sb_net::transport::card::MatchCard;
    use sb_net::transport::steam::{SteamClient, SteamError, SteamPairing};
    use sb_replay::Game;

    use super::{STEAM_INIT_FAILED, STEAM_NOT_RUNNING, STEAM_OUTDATED, SteamSide, own_id_refusal};
    use crate::duel::{Meeting, card_session};
    use crate::host::note_detail;

    impl SteamSide for SteamClient {
        fn local_id(&self) -> sb_net::PeerId {
            SteamClient::local_id(self)
        }

        fn session(
            &self,
            game: Game,
            pairing: &SteamPairing,
            card: MatchCard,
            meeting: Meeting,
        ) -> Result<DuelSession<Game>, String> {
            let socket = self.socket(pairing.peer.1).map_err(|e| error_text(&e))?;
            card_session(
                game,
                pairing.local_slot,
                pairing.peer,
                socket,
                card,
                meeting,
            )
        }
    }

    /// Steam initialisé sous l'identifiant 480 (`sb_net`), ou le refus en français.
    pub fn init() -> Result<SteamClient, String> {
        SteamClient::init().map_err(|error| error_text(&error))
    }

    /// Les erreurs de Steam, pour le joueur. Le détail donné par Steam va au journal.
    pub fn error_text(error: &SteamError) -> String {
        let (sentence, detail) = match error {
            SteamError::NotRunning(detail) => (STEAM_NOT_RUNNING, detail),
            SteamError::OutdatedClient(detail) => (STEAM_OUTDATED, detail),
            SteamError::InitFailed(detail) => (STEAM_INIT_FAILED, detail),
            SteamError::SelfAsPeer(_) => return own_id_refusal(),
        };
        note_detail(format!("Steam: {}", detail.trim()));
        sentence.to_owned()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        // Ces tests construisent les erreurs sans appeler Steam.
        #[test]
        fn steam_errors_read_in_french() {
            let text = error_text(&SteamError::NotRunning("no pipe".to_owned()));
            assert!(text.starts_with("Steam n'est pas lancé"), "{text}");
            assert!(!text.contains("no pipe"), "{text}");
            assert!(error_text(&SteamError::OutdatedClient(" ".to_owned())).ends_with("jeu."));
            assert_eq!(
                error_text(&SteamError::InitFailed("x".to_owned())),
                STEAM_INIT_FAILED
            );
            let own = error_text(&SteamError::SelfAsPeer(sb_net::PeerId(7)));
            assert!(own.contains("ton propre identifiant"), "{own}");
        }
    }
}

/// Un faux Steam dont la file de messages survit à une partie, pour les tests du duel et du groupe.
#[cfg(test)]
pub(crate) mod fake_relay {
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;
    use std::net::{SocketAddr, UdpSocket};

    use sb_net::PeerId;
    use sb_net::transport::udp::UdpPeerSocket;

    use crate::duel::match_card;
    use crate::host::{Host, RematchState};

    /// Les messages qui attendent sur une machine : qui les a envoyés, et leurs octets.
    type Queue = VecDeque<(usize, Vec<u8>)>;

    /// Le relais et le client Steam de chaque machine. `wires[me][other]` est l'adresse de `other`
    /// vue par le jeu de `me` ; ces sockets sont gardés d'un bout à l'autre. Un message attend dans
    /// la file de sa machine jusqu'à ce qu'un jeu la lise : le jeu d'après aussi.
    pub struct FakeRelay {
        ids: Vec<PeerId>,
        wires: Vec<Vec<UdpSocket>>,
        queues: Vec<RefCell<Queue>>,
        /// Adresse du dernier jeu lancé sur chaque machine.
        games: Vec<Cell<Option<SocketAddr>>>,
    }

    impl FakeRelay {
        pub fn new(ids: &[PeerId]) -> Self {
            let wire = |_| {
                let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
                socket.set_nonblocking(true).unwrap();
                socket
            };
            FakeRelay {
                ids: ids.to_vec(),
                wires: ids
                    .iter()
                    .map(|_| (0..ids.len()).map(wire).collect())
                    .collect(),
                queues: ids.iter().map(|_| RefCell::default()).collect(),
                games: ids.iter().map(|_| Cell::new(None)).collect(),
            }
        }

        pub fn id(&self, me: usize) -> PeerId {
            self.ids[me]
        }

        /// Le socket d'un nouveau jeu sur la machine `me` : il trouve d'abord ce qui attendait.
        pub fn open(&self, me: usize) -> UdpPeerSocket {
            let mut socket = UdpPeerSocket::bind("127.0.0.1:0".parse().unwrap()).unwrap();
            for other in (0..self.ids.len()).filter(|&other| other != me) {
                let address = self.wires[me][other].local_addr().unwrap();
                socket.add_peer(self.ids[other], address).unwrap();
            }
            self.games[me].set(Some(socket.local_addr().unwrap()));
            self.carry();
            self.deliver(me);
            // Le temps que la boucle locale les remette.
            std::thread::sleep(std::time::Duration::from_millis(30));
            socket
        }

        /// Range ce que les jeux ont envoyé dans la file de chaque destinataire.
        fn carry(&self) {
            let mut buffer = [0; 2048];
            for (me, wires) in self.wires.iter().enumerate() {
                for (other, wire) in wires.iter().enumerate() {
                    loop {
                        match wire.recv_from(&mut buffer) {
                            Ok((length, _)) => self.queues[other]
                                .borrow_mut()
                                .push_back((me, buffer[..length].to_vec())),
                            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                            // Windows : le jeu d'avant a fermé son port.
                            Err(_) => {}
                        }
                    }
                }
            }
        }

        fn deliver(&self, me: usize) {
            let game = self.games[me].get().unwrap();
            for (from, bytes) in self.queues[me].borrow_mut().drain(..) {
                self.wires[me][from].send_to(&bytes, game).unwrap();
            }
        }

        /// Messages qui attendent sur la machine `me`.
        pub fn waiting(&self, me: usize) -> usize {
            self.queues[me].borrow().len()
        }

        /// Ajoute `count` copies du dernier message qui attend sur la machine `me`.
        pub fn repeat_last(&self, me: usize, count: usize) {
            let mut queue = self.queues[me].borrow_mut();
            let last = queue.back().unwrap().clone();
            queue.extend(std::iter::repeat_n(last, count));
        }

        /// Un match sur l'arène `arena`, puis sa revanche, chaque jeu lancé par `launch`. La machine 1
        /// ouvre la revanche la dernière : elle y trouve de vieilles cartes, plus que ce qu'un appel
        /// lit, et les premières demandes des autres. Pendant le match, chacun a demandé l'arène
        /// `other` : rien ne change. Tous rejouent sur la même arène et la même graine, tirée de
        /// `seed`, avec la même carte.
        pub fn play_a_rematch(
            &self,
            hosts: &mut [Host],
            launch: impl Fn(&mut Host, usize, u8) -> Result<(), String>,
            [arena, other]: [u8; 2],
            seed: u64,
        ) {
            const LATE: usize = 1;
            let everybody: Vec<usize> = (0..hosts.len()).collect();
            launch(&mut hosts[0], 0, arena).unwrap();
            self.run(hosts, &[0], |_| self.waiting(LATE) > 0);
            let old_card = self.queues[LATE].borrow().back().unwrap().clone();
            for &me in &everybody[1..] {
                launch(&mut hosts[me], me, arena).unwrap();
            }
            let mut tour = 0;
            // `late` : la machine 1 tourne-t-elle, et reçoit-elle ses messages ?
            let mut turn = |hosts: &mut [Host], late: [bool; 2], real: u64| {
                for &me in &everybody {
                    let [runs, receives] = if me == LATE { late } else { [true; 2] };
                    if !runs {
                        continue;
                    }
                    if receives {
                        self.deliver(me);
                    }
                    let slot = hosts[me].online().and_then(|o| o.local_slot());
                    crate::host::play_rematch_frame(&mut hosts[me], slot.unwrap(), tour);
                    self.carry();
                }
                tour += 1;
                assert!(tour < 40_000, "stuck");
                std::thread::sleep(std::time::Duration::from_millis(real));
            };
            let header = |host: &Host| {
                let replay = host
                    .online()
                    .unwrap()
                    .recording()
                    .unwrap()
                    .replay()
                    .unwrap();
                *replay.header()
            };
            while hosts
                .iter()
                .any(|h| h.rematch_state() != RematchState::Vote)
            {
                turn(hosts, [true; 2], 1);
            }
            let first = header(&hosts[0]);
            assert_eq!(first.seed, seed);
            for (me, host) in hosts.iter_mut().enumerate() {
                assert_eq!(host.arena_number(), arena);
                assert!(launch(host, me, other).is_err(), "a match is still open");
                assert!(host.accept_rematch());
            }
            // La machine 1 s'arrête une fois la décision lue, le temps qu'une autre change de match ;
            // ensuite plus rien ne lui arrive avant qu'elle change à son tour.
            while hosts.iter().all(|host| host.online_seed() == Some(seed)) {
                let ballot = hosts[LATE].online().and_then(|online| online.ballot());
                let decided = ballot.is_some_and(|ballot| ballot.verdict().is_some());
                turn(hosts, [!decided; 2], 16);
            }
            assert_eq!(hosts[LATE].online_seed(), Some(seed), "the last to open");
            self.queues[LATE]
                .borrow_mut()
                .extend(std::iter::repeat_n(old_card, 200));
            let before = self.waiting(LATE);
            while hosts[LATE].online_seed() == Some(seed) {
                turn(hosts, [true, false], 16);
            }
            assert!(before >= 200);
            while hosts.iter().any(|host| {
                host.rematch_state() != RematchState::Off || host.online_confirmed_steps() < 60
            }) {
                let states: Vec<_> = hosts.iter().map(Host::rematch_state).collect();
                assert!(!states.contains(&RematchState::Left), "{states:?}");
                turn(hosts, [true; 2], 16);
            }
            for host in hosts.iter() {
                assert_eq!(host.failure(), None);
                assert_eq!(host.arena_number(), arena, "the arena of the first match");
                let again = header(host);
                assert_eq!(again.seed, crate::rematch::rematch_seed(seed, 1));
                assert_eq!((again.game, again.players), (first.game, first.players));
                assert!(match_card(&again) == match_card(&header(&hosts[0])));
            }
        }

        /// Fait tourner les jeux des machines `who`, et elles seules, jusqu'à `done`. Un jeu arrêté
        /// ne lit plus sa file.
        pub fn run(&self, hosts: &mut [Host], who: &[usize], done: impl Fn(&[Host]) -> bool) {
            let start = std::time::Instant::now();
            while !done(hosts) {
                for &me in who {
                    if hosts[me].online_active() {
                        self.deliver(me);
                    }
                    hosts[me]
                        .update(1.0 / 60.0, sb_sim::StepInput::default)
                        .unwrap();
                    self.carry();
                }
                let failures: Vec<_> = hosts.iter().map(Host::failure).collect();
                assert!(start.elapsed().as_secs() < 30, "stuck: {failures:?}");
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use sb_net::transport::memory::{LinkSettings, MemoryLink, MemorySocket};
    use sb_net::transport::udp::UdpPeerSocket;
    use sb_sim::{Sabre, StepInput};

    use super::fake_relay::FakeRelay;
    use super::*;
    use crate::duel::{card_session, duel_settings};

    // Identifiants de forme Steam (univers public, compte individuel), inventés pour le test.
    const LOW: PeerId = PeerId(0x0110_0001_0000_0001);
    const HIGH: PeerId = PeerId(0x0110_0001_0000_0002);
    const STEP: f64 = 1.0 / 60.0;

    /// Un faux Steam : un identifiant et un bout du transport en mémoire à la place du relais. Ce
    /// transport ne lit pas de carte : la carte reçue du lancement est gardée pour le test.
    struct FakeSteam {
        id: PeerId,
        socket: RefCell<Option<MemorySocket>>,
        card: Cell<Option<MatchCard>>,
    }

    impl SteamSide for FakeSteam {
        fn local_id(&self) -> PeerId {
            self.id
        }

        fn session(
            &self,
            game: Game,
            pairing: &SteamPairing,
            card: MatchCard,
            _meeting: Meeting,
        ) -> Result<DuelSession<Game>, String> {
            self.card.set(Some(card));
            let socket = self
                .socket
                .borrow_mut()
                .take()
                .ok_or("socket already taken")?;
            DuelSession::new(
                game,
                Sabre::PLAYERS,
                pairing.local_slot,
                &[pairing.peer],
                socket,
                duel_settings(),
            )
            .map_err(|error| format!("duel refusé : {error}"))
        }
    }

    /// Deux faux Steam reliés : celui de `LOW` et celui de `HIGH`.
    fn linked() -> (MemoryLink, FakeSteam, FakeSteam) {
        let (link, low, high) = MemoryLink::new([LOW, HIGH], LinkSettings::default(), 3);
        let fake = |id, socket| FakeSteam {
            id,
            socket: RefCell::new(Some(socket)),
            card: Cell::new(None),
        };
        (link, fake(LOW, low), fake(HIGH, high))
    }

    fn sabre_host() -> Host {
        let mut host = Host::default();
        assert!(host.start(crate::host::Start::sabre()));
        host
    }

    #[test]
    fn a_steam_identifier_is_read() {
        assert_eq!(
            SteamRequest::parse(" 76561197960265729 "),
            Ok(SteamRequest::Duel(PeerId(0x0110_0001_0000_0001)))
        );
        assert_eq!(
            SteamRequest::parse(&HIGH.0.to_string()),
            Ok(SteamRequest::Duel(HIGH))
        );
        assert_eq!(
            SteamRequest::parse(&(0x0110_0001_ffff_ffff_u64).to_string()),
            Ok(SteamRequest::Duel(PeerId(0x0110_0001_ffff_ffff)))
        );
    }

    #[test]
    fn no_peer_asks_for_the_own_identifier() {
        assert_eq!(SteamRequest::parse(""), Ok(SteamRequest::ShowOwnId));
        assert_eq!(SteamRequest::parse("  "), Ok(SteamRequest::ShowOwnId));
    }

    #[test]
    fn an_unreadable_identifier_is_refused_with_its_text() {
        for text in [
            "abc",
            "7656119796026572x",
            "-1",
            "1.5",
            "99999999999999999999",
        ] {
            let error = SteamRequest::parse(text).unwrap_err();
            assert!(error.contains(&format!("« {text} »")), "{error}");
            assert!(error.contains("illisible"), "{error}");
        }
    }

    #[test]
    fn an_identifier_that_is_not_a_player_is_refused() {
        // Code ami (numéro de compte seul), compte 0, autre univers, autre type de compte,
        // identifiant tronqué.
        for id in [
            1_u64,
            4_294_967_295,
            0x0110_0001_0000_0000,
            0x0210_0001_0000_0001,
            0x0170_0000_0000_0001,
            7_656_119_796_026_572,
        ] {
            let error = SteamRequest::parse(&id.to_string()).unwrap_err();
            assert!(error.contains("n'est pas l'identifiant"), "{error}");
        }
    }

    #[test]
    fn without_the_feature_the_message_says_steam_is_missing() {
        if steam_build() {
            return;
        }
        let mut host = sabre_host();
        let epoch = host.epoch();
        for peer in ["", "abc", &HIGH.0.to_string()] {
            let error = start_steam(&mut host, peer, 0).unwrap_err();
            assert!(error.contains("ne contient pas Steam"), "{error}");
            assert!(!error.contains("--"), "{error}");
        }
        assert!(!host.is_online() && host.lp().is_some());
        assert_eq!(host.epoch(), epoch);
    }

    // Aucun test n'ouvre Steam : rien n'est donc noté, avec ou sans la feature.
    #[test]
    fn no_language_before_steam_is_opened() {
        assert_eq!(steam_language(), "");
    }

    // Avec la feature : les refus d'avant Steam passent par le vrai lancement sans jamais
    // initialiser Steam (identifiant illisible, duel déjà en cours). Aucun test n'atteint
    // `SteamClient::init`.
    #[cfg(feature = "steam")]
    #[test]
    fn with_the_feature_refusals_come_before_steam() {
        let mut host = sabre_host();
        let error = start_steam(&mut host, "abc", 0).unwrap_err();
        assert!(error.contains("illisible"), "{error}");
        let error = start_steam(&mut host, "42", 0).unwrap_err();
        assert!(error.contains("n'est pas l'identifiant"), "{error}");
        assert!(!host.is_online() && host.lp().is_some());
        // Un duel en UDP occupe l'hôte : le duel par Steam est refusé avant Steam.
        let probe =
            || sb_net::transport::udp::UdpPeerSocket::bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let (a, b) = (probe(), probe());
        let (a_addr, b_addr) = (a.local_addr().unwrap(), b.local_addr().unwrap());
        drop((a, b));
        crate::duel::start_udp(&mut host, "0", &a_addr.to_string(), &b_addr.to_string()).unwrap();
        let error = start_steam(&mut host, &HIGH.0.to_string(), 0).unwrap_err();
        assert!(error.contains("déjà"), "{error}");
    }

    #[test]
    fn a_refusal_before_steam_never_initializes_it() {
        // Duel déjà en cours : refus de l'hôte avant Steam.
        let (_link, low, high) = linked();
        let mut host = sabre_host();
        start_with(
            &mut host,
            SteamRequest::Duel(HIGH),
            SabreArenaId::Flat,
            || Ok(low),
        )
        .unwrap();
        let called = Cell::new(false);
        let error = start_with(
            &mut host,
            SteamRequest::Duel(LOW),
            SabreArenaId::Flat,
            || {
                called.set(true);
                Ok(high)
            },
        )
        .unwrap_err();
        assert!(error.contains("déjà"), "{error}");
        assert!(!called.get(), "Steam is not initialized for a refused duel");
    }

    #[test]
    fn steam_not_running_leaves_the_local_game() {
        let mut host = sabre_host();
        let epoch = host.epoch();
        for request in [SteamRequest::ShowOwnId, SteamRequest::Duel(HIGH)] {
            let error = start_with::<FakeSteam>(&mut host, request, SabreArenaId::Flat, || {
                Err("Steam n'est pas lancé".to_owned())
            })
            .unwrap_err();
            assert_eq!(error, "Steam n'est pas lancé");
            assert!(!host.is_online() && host.lp().is_some());
            assert_eq!(host.epoch(), epoch);
        }
    }

    #[test]
    fn the_own_identifier_as_peer_is_refused_after_steam() {
        let (_link, low, _high) = linked();
        let mut host = sabre_host();
        let epoch = host.epoch();
        let error = start_with(
            &mut host,
            SteamRequest::Duel(LOW),
            SabreArenaId::Flat,
            || Ok(low),
        )
        .unwrap_err();
        assert_eq!(
            error,
            "C'est ton propre identifiant Steam : il faut celui de l'autre joueur."
        );
        assert!(!host.is_online() && host.lp().is_some());
        assert_eq!(host.epoch(), epoch);
    }

    #[test]
    fn without_a_peer_the_own_identifier_is_shown_and_no_duel_starts() {
        let (_link, low, _high) = linked();
        let mut host = sabre_host();
        let epoch = host.epoch();
        let started = start_with(
            &mut host,
            SteamRequest::ShowOwnId,
            SabreArenaId::Flat,
            || Ok(low),
        )
        .unwrap();
        assert!(!started.duel);
        assert_eq!(started.local_id, LOW);
        assert!(
            started.message.contains(&LOW.0.to_string()),
            "{}",
            started.message
        );
        assert!(!host.is_online() && host.lp().is_some());
        assert_eq!(host.epoch(), epoch);
    }

    // Appariement de bout en bout sans Steam : chaque machine lancée avec l'identifiant de
    // l'autre prend l'emplacement de `SteamPairing`, la même graine, et les deux duels se
    // synchronisent puis confirment les mêmes pas avec les mêmes sommes.
    #[test]
    fn two_launches_pair_and_play_the_same_duel() {
        let (_first_link, low, high) = linked();
        let mut hosts = [sabre_host(), sabre_host()];
        let on_low = start_with(
            &mut hosts[0],
            SteamRequest::Duel(HIGH),
            SabreArenaId::Flat,
            || Ok(low),
        )
        .unwrap();
        let on_high = start_with(
            &mut hosts[1],
            SteamRequest::Duel(LOW),
            SabreArenaId::Flat,
            || Ok(high),
        )
        .unwrap();
        assert!(on_low.duel && on_high.duel);
        assert!(
            on_low.message.contains("emplacement 0"),
            "{}",
            on_low.message
        );
        assert!(
            on_high.message.contains("emplacement 1"),
            "{}",
            on_high.message
        );
        let seed = SteamPairing::new(LOW, HIGH).unwrap().seed;
        for (host, slot) in hosts.iter().zip([0, 1]) {
            let online = host.online().unwrap();
            assert_eq!(online.local_slot(), Some(slot));
            assert!(online.game().and_then(Game::as_sabre).is_some());
            let header = online.recording().unwrap().replay().unwrap().header().seed;
            assert_eq!(header, seed);
        }

        // Les mêmes lancements, boucles en ligne gardées hors de l'hôte pour les faire tourner
        // sans Godot.
        let (link, low, high) = linked();
        let mut loops = [(low, HIGH), (high, LOW)].map(|(steam, peer)| {
            let (mut online, _) = launch_steam(&steam, peer, SabreArenaId::Flat).unwrap();
            online.keep_confirmed(true);
            online
        });
        for _ in 0..300 {
            for (index, online) in loops.iter_mut().enumerate() {
                online
                    .run_frame(STEP, || input_of(index))
                    .expect("the duel runs");
            }
            link.next_tour();
        }
        let confirmed = loops.each_mut().map(|online| online.take_confirmed());
        let common = confirmed[0].len().min(confirmed[1].len());
        assert!(common > 200, "only {common} common confirmed steps");
        for (a, b) in confirmed[0].iter().zip(&confirmed[1]) {
            assert_eq!(a.step, b.step);
            assert_eq!(a.checksum, b.checksum, "step {}", a.step);
        }
    }

    // Critère 58 : le lancement donne à la session la carte du Sabre à 2 avec la graine de
    // l'appariement, la même des deux côtés.
    #[test]
    fn a_launch_gives_the_session_the_card_of_the_match() {
        // Spec 016, critère 18 : l'arène plate laisse la carte d'avant, une autre s'y ajoute.
        for (arena, game) in [
            (SabreArenaId::Flat, SABRE_GAME_ID),
            (SabreArenaId::Ledges, SABRE_GAME_ID + 16),
        ] {
            let (_link, low, high) = linked();
            let (_, pairing) = launch_steam(&low, HIGH, arena).unwrap();
            launch_steam(&high, LOW, arena).unwrap();
            let card = MatchCard {
                game,
                sim_version: sb_sim::SIM_VERSION,
                players: 2,
                seed: pairing.seed,
            };
            assert_eq!(low.card.get(), Some(card));
            assert_eq!(high.card.get(), Some(card));
        }
    }

    /// Un faux client Steam qui ouvre un socket UDP neuf par match, sur la même adresse, et compte
    /// ce qui est ouvert : le port encore pris, un second socket actif serait refusé.
    struct OneClient {
        id: PeerId,
        local: std::net::SocketAddr,
        peer: std::net::SocketAddr,
        clients: Rc<Cell<usize>>,
        matches: Rc<RefCell<Vec<(u64, Meeting)>>>,
    }

    impl Drop for OneClient {
        fn drop(&mut self) {
            self.clients.set(self.clients.get() - 1);
        }
    }

    impl SteamSide for OneClient {
        fn local_id(&self) -> PeerId {
            self.id
        }

        fn session(
            &self,
            game: Game,
            pairing: &SteamPairing,
            card: MatchCard,
            meeting: Meeting,
        ) -> Result<DuelSession<Game>, String> {
            let mut socket =
                UdpPeerSocket::bind(self.local).map_err(|error| format!("bind : {error}"))?;
            socket
                .add_peer(pairing.peer.1, self.peer)
                .map_err(|error| format!("peer : {error}"))?;
            self.matches.borrow_mut().push((card.seed, meeting));
            card_session(
                game,
                pairing.local_slot,
                pairing.peer,
                socket,
                card,
                meeting,
            )
        }
    }

    // Spec 008, critère 31 bis : un seul client Steam d'un match à l'autre, un seul socket à la
    // fois, et le client part avec la partie.
    #[test]
    fn a_rematch_keeps_one_steam_client_and_one_socket() {
        let _alone = crate::host::alone_for_tests();
        let launch = || -> Result<_, String> {
            let addresses = {
                let probes =
                    [0, 1].map(|_| UdpPeerSocket::bind("127.0.0.1:0".parse().unwrap()).unwrap());
                probes.each_ref().map(|s| s.local_addr().unwrap())
            };
            let mut hosts = [sabre_host(), sabre_host()];
            let clients = [0, 1].map(|_| Rc::new(Cell::new(0)));
            let matches = [0, 1].map(|_| Rc::new(RefCell::new(Vec::new())));
            for (slot, (id, peer)) in [(LOW, HIGH), (HIGH, LOW)].into_iter().enumerate() {
                start_with(
                    &mut hosts[slot],
                    SteamRequest::Duel(peer),
                    SabreArenaId::Ledges,
                    || {
                        clients[slot].set(clients[slot].get() + 1);
                        Ok(OneClient {
                            id,
                            local: addresses[slot],
                            peer: addresses[1 - slot],
                            clients: clients[slot].clone(),
                            matches: matches[slot].clone(),
                        })
                    },
                )?;
            }
            Ok((hosts, clients, matches))
        };
        // Un port sondé peut être repris par un autre test avant d'être lié.
        let mut launched = launch();
        for _ in 1..5 {
            if launched.is_ok() {
                break;
            }
            launched = launch();
        }
        let (mut hosts, clients, matches) = launched.unwrap_or_else(|e| panic!("{e}"));
        crate::host::play_a_sabre_rematch(&mut hosts);
        let seed = SteamPairing::new(LOW, HIGH).unwrap().seed;
        let expected = vec![
            (seed, Meeting::First),
            (crate::rematch::rematch_seed(seed, 1), Meeting::Rematch),
        ];
        for slot in [0, 1] {
            assert_eq!(*matches[slot].borrow(), expected);
            assert_eq!(clients[slot].get(), 1, "one client for the two matches");
        }
        drop(hosts);
        assert!(clients.iter().all(|count| count.get() == 0));
    }

    /// Un faux Steam dont le relais est un socket UDP, qui lit les cartes comme celui de Steam,
    /// et dont le jeu a les règles `sim_version`.
    struct UdpSteam {
        id: PeerId,
        socket: RefCell<Option<UdpPeerSocket>>,
        sim_version: u32,
    }

    impl SteamSide for UdpSteam {
        fn local_id(&self) -> PeerId {
            self.id
        }

        fn session(
            &self,
            game: Game,
            pairing: &SteamPairing,
            card: MatchCard,
            meeting: Meeting,
        ) -> Result<DuelSession<Game>, String> {
            let socket = self.socket.take().ok_or("socket already taken")?;
            let card = MatchCard {
                sim_version: self.sim_version,
                ..card
            };
            card_session(
                game,
                pairing.local_slot,
                pairing.peer,
                socket,
                card,
                meeting,
            )
        }
    }

    /// Deux faux Steam reliés par UDP, celui de `LOW` et celui de `HIGH`. Les ports sont ceux du
    /// système, gardés d'un bout à l'autre.
    fn udp_linked(versions: [u32; 2]) -> [UdpSteam; 2] {
        let mut sockets =
            [0, 1].map(|_| UdpPeerSocket::bind("127.0.0.1:0".parse().unwrap()).unwrap());
        let addresses = sockets.each_ref().map(|s| s.local_addr().unwrap());
        sockets[0].add_peer(HIGH, addresses[1]).unwrap();
        sockets[1].add_peer(LOW, addresses[0]).unwrap();
        let [low, high] = sockets;
        let fake = |id, socket, sim_version| UdpSteam {
            id,
            socket: RefCell::new(Some(socket)),
            sim_version,
        };
        [fake(LOW, low, versions[0]), fake(HIGH, high, versions[1])]
    }

    /// Conduit les deux hôtes jusqu'à la fin de leurs duels.
    fn until_stopped(hosts: &mut [Host; 2]) {
        let start = std::time::Instant::now();
        while hosts.iter().any(Host::online_active) {
            for host in hosts.iter_mut() {
                host.update(STEP, StepInput::default).unwrap();
            }
            assert!(start.elapsed().as_secs() < 30, "the duels never stopped");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    // Spec 016, critère 18 : deux arènes différentes, refus des deux côtés avant le premier pas,
    // avec les deux noms.
    #[test]
    fn two_arenas_never_enter_a_steam_duel() {
        let [low, high] = udp_linked([sb_sim::SIM_VERSION; 2]);
        let mut hosts = [sabre_host(), sabre_host()];
        for (host, peer, steam, arena) in [
            (0, HIGH, low, SabreArenaId::Flat as i64),
            (1, LOW, high, SabreArenaId::Ledges as i64),
        ] {
            let peer = peer.0.to_string();
            let started = read_and_start(&mut hosts[host], &peer, arena, || Ok(steam)).unwrap();
            assert_eq!(started.arena.map(i64::from), Some(arena));
        }
        until_stopped(&mut hosts);
        for (host, text) in hosts.iter().zip([
            "Duel refusé : ton adversaire joue sur Les Corniches, tu joues sur l'arène plate. \
             Choisis la même arène sur les deux PC, puis relance le duel.",
            "Duel refusé : ton adversaire joue sur l'arène plate, tu joues sur Les Corniches. \
             Choisis la même arène sur les deux PC, puis relance le duel.",
        ]) {
            assert_eq!(host.failure().unwrap(), text);
            assert_eq!(sb_sim::MiniGame::step(host.game().unwrap()), 0);
            assert_eq!(host.online_confirmed_steps(), 0);
            assert!(host.online_refused());
        }
    }

    /// La machine `me` d'un `FakeRelay`.
    struct QueuedSteam {
        relay: Rc<FakeRelay>,
        me: usize,
    }

    impl SteamSide for QueuedSteam {
        fn local_id(&self) -> PeerId {
            self.relay.id(self.me)
        }

        fn session(
            &self,
            game: Game,
            pairing: &SteamPairing,
            card: MatchCard,
            meeting: Meeting,
        ) -> Result<DuelSession<Game>, String> {
            let socket = self.relay.open(self.me);
            card_session(
                game,
                pairing.local_slot,
                pairing.peer,
                socket,
                card,
                meeting,
            )
        }
    }

    // Spec 016, critère 18 : après un refus, les deux joueurs relancent sur la même arène et jouent,
    // même si Steam a gardé les cartes de la partie refusée. `first` relance le premier et attend :
    // ce qu'il a envoyé avant l'autre peut être jeté, il n'est pas perdu.
    #[test]
    fn a_duel_starts_again_after_a_refusal() {
        for first in [0, 1] {
            let relay = Rc::new(FakeRelay::new(&[LOW, HIGH]));
            let mut hosts = [sabre_host(), sabre_host()];
            let launch = |hosts: &mut [Host; 2], me: usize, arena: SabreArenaId| {
                let peer = relay.id(1 - me).0.to_string();
                let steam = QueuedSteam {
                    relay: relay.clone(),
                    me,
                };
                // Comme le jeu, qui relance avec un hôte neuf : l'ancien a fermé son client Steam.
                hosts[me] = sabre_host();
                read_and_start(&mut hosts[me], &peer, arena as i64, || Ok(steam)).unwrap();
            };
            launch(&mut hosts, 0, SabreArenaId::Flat);
            launch(&mut hosts, 1, SabreArenaId::Ledges);
            // Le second refuse le premier et ne lit plus rien, puis le premier refuse à son tour.
            relay.run(&mut hosts, &[0], |_| relay.waiting(1) > 0);
            relay.run(&mut hosts, &[1], |hosts| hosts[1].online_refused());
            relay.run(&mut hosts, &[0], |hosts| hosts[0].online_refused());
            assert!(relay.waiting(1) >= 3, "the cards of the refused duel");
            // Plus que ce qu'un seul appel lit.
            relay.repeat_last(1, 200);

            launch(&mut hosts, first, SabreArenaId::Ledges);
            let before = relay.waiting(1 - first);
            relay.run(&mut hosts, &[first], |_| {
                relay.waiting(1 - first) > before + 1
            });
            launch(&mut hosts, 1 - first, SabreArenaId::Ledges);
            relay.run(&mut hosts, &[0, 1], |hosts| {
                hosts
                    .iter()
                    .all(|h| h.failure().is_some() || h.online_confirmed_steps() > 60)
            });
            for host in &hosts {
                assert_eq!(host.failure(), None, "{first} first");
                assert_eq!(host.arena_number(), SabreArenaId::Ledges as u8);
            }
        }
    }

    // Spec 008, critère 31 bis, et spec 016 : la revanche par Steam (`play_a_rematch`).
    #[test]
    fn a_duel_rematch_keeps_the_arena_despite_the_old_cards() {
        let _alone = crate::host::alone_for_tests();
        let relay = Rc::new(FakeRelay::new(&[LOW, HIGH]));
        let mut hosts = [sabre_host(), sabre_host()];
        let ledges = SabreArenaId::Ledges as u8;
        let launch = |host: &mut Host, me: usize, arena: u8| {
            let steam = QueuedSteam {
                relay: relay.clone(),
                me,
            };
            let peer = relay.id(1 - me).0.to_string();
            read_and_start(host, &peer, i64::from(arena), || Ok(steam)).map(|_| ())
        };
        let seed = SteamPairing::new(LOW, HIGH).unwrap().seed;
        relay.play_a_rematch(&mut hosts, launch, [ledges, 0], seed);
    }

    // Spec 008, critère 31 bis : deux jeux d'avant la revanche, aux règles 10 et 11, sont refusés à la
    // poignée de main avec le numéro de leurs règles, et aucun vote ne s'ouvre. La 0.1.3, elle, a les
    // règles 12, comme ce jeu : c'est le protocole qui la refuse
    // (`room::tests::a_game_of_protocol_1_is_refused_on_both_sides`).
    #[test]
    fn a_game_from_before_the_rematch_is_refused_at_the_start() {
        for old in [10, 11] {
            let now = sb_sim::SIM_VERSION;
            let [low, high] = udp_linked([old, now]);
            let mut hosts = [sabre_host(), sabre_host()];
            let flat = SabreArenaId::Flat;
            start_with(&mut hosts[0], SteamRequest::Duel(HIGH), flat, || Ok(low)).unwrap();
            start_with(&mut hosts[1], SteamRequest::Duel(LOW), flat, || Ok(high)).unwrap();
            until_stopped(&mut hosts);
            let host = &mut hosts[1];
            assert_eq!(
                host.failure().unwrap(),
                format!(
                    "Duel refusé : ton adversaire a les règles {old}, toi les {now}. Mets le jeu à \
                     jour sur les deux PC, puis relance le duel."
                )
            );
            assert!(host.online_refused());
            assert_eq!(host.rematch_state(), crate::host::RematchState::Off);
            assert!(!host.accept_rematch());
        }
    }

    // Spec 016, critère 18 : la même arène nouvelle des deux côtés, cartes comprises. Mêmes pas
    // confirmés, et le replay de chaque machine nomme l'arène et se rejoue à l'identique.
    #[test]
    fn two_machines_on_the_same_arena_play_it_and_record_it() {
        for arena in SabreArenaId::ALL {
            let [low, high] = udp_linked([sb_sim::SIM_VERSION; 2]);
            let mut loops = [(low, HIGH), (high, LOW)].map(|(steam, peer)| {
                let (mut online, _) = launch_steam(&steam, peer, arena).unwrap();
                online.keep_confirmed(true);
                online
            });
            let start = std::time::Instant::now();
            while loops.iter().any(|online| online.confirmed_step() < 300) {
                for (index, online) in loops.iter_mut().enumerate() {
                    online.run_frame(STEP, || input_of(index)).unwrap();
                    assert!(!online.status().is_final(), "{:?}", online.status());
                }
                assert!(start.elapsed().as_secs() < 30, "stuck on {arena:?}");
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            let confirmed = loops.each_mut().map(OnlineLoop::take_confirmed);
            assert_eq!(confirmed[0][..300], confirmed[1][..300], "{arena:?}");
            for (online, confirmed) in loops.iter().zip(&confirmed) {
                let sabre = online.game().and_then(Game::as_sabre).unwrap();
                assert_eq!(sabre.arena_id(), arena);
                let bytes = online.recording().unwrap().replay().unwrap().to_bytes();
                let run = sb_replay::verify_replay(&bytes, sb_replay::Limits::UNLIMITED).unwrap();
                assert_eq!(run.header.game, sb_replay::GameSetup::Sabre { arena });
                assert_eq!(run.steps as usize, confirmed.len());
                assert_eq!(run.final_state, confirmed.last().unwrap().checksum);
            }
        }
    }

    // Spec 016, critère 18 : un numéro que le Sabre n'a pas (15 est réservé à « Au hasard ») est
    // refusé avant Steam, même pour afficher son identifiant ; la partie locale continue.
    #[test]
    fn an_unknown_arena_is_refused_before_steam() {
        let mut host = sabre_host();
        let epoch = host.epoch();
        for arena in [2, 15, 16, 256, -1, i64::MAX, i64::MIN] {
            for peer in [String::new(), HIGH.0.to_string()] {
                let error = read_and_start::<FakeSteam>(&mut host, &peer, arena, || {
                    panic!("Steam is not opened for arena {arena}")
                })
                .unwrap_err();
                assert_eq!(
                    error,
                    "cette arène n'existe pas au Sabre. Choisis une autre arène, puis relance la \
                     partie."
                );
            }
        }
        // Le vrai lancement, avec ou sans la feature `steam` : refusé pour l'arène, sans ouvrir Steam.
        let error = start_steam(&mut host, &HIGH.0.to_string(), 2).unwrap_err();
        assert!(
            error.starts_with("cette arène n'existe pas au Sabre."),
            "{error}"
        );
        assert!(!host.is_online() && host.lp().is_some());
        assert_eq!(host.epoch(), epoch);
    }

    // Critère 58 : le lancement par Steam arrête les deux duels de versions différentes avant le
    // premier pas, avec le texte du duel. La session est ouverte par `card_session`, comme avec le
    // vrai client ; seul le socket n'est pas celui de Steam.
    #[test]
    fn two_versions_never_enter_a_steam_duel() {
        // Avec deux arènes en plus (spec 016), c'est toujours la version qui se dit.
        for other in SabreArenaId::ALL {
            let [low, high] = udp_linked([11, 12]);
            let mut hosts = [sabre_host(), sabre_host()];
            let flat = SabreArenaId::Flat;
            start_with(&mut hosts[0], SteamRequest::Duel(HIGH), flat, || Ok(low)).unwrap();
            start_with(&mut hosts[1], SteamRequest::Duel(LOW), other, || Ok(high)).unwrap();
            until_stopped(&mut hosts);
            for (host, [there, here]) in hosts.iter().zip([[12, 11], [11, 12]]) {
                let text = host.failure().unwrap();
                assert!(
                    text.contains(&format!(
                        "ton adversaire a les règles {there}, toi les {here}."
                    )),
                    "{text}"
                );
                assert!(!text.contains("arène"), "{text}");
                assert_eq!(sb_sim::MiniGame::step(host.game().unwrap()), 0);
                assert!(host.online_refused());
            }
        }
    }

    // ADR 0011 : le duel lancé par Steam lisse les corrections. Lien retardé, sans perte ni gigue
    // (rien n'attend donc la relance de GGRS), et des directions qui changent : la prédiction est
    // fausse, puis plus personne ne bouge.
    #[test]
    fn a_steam_duel_smooths_the_corrections() {
        let lag = LinkSettings {
            delay_tours: 3,
            ..LinkSettings::default()
        };
        let (link, low, high) = MemoryLink::new([LOW, HIGH], lag, 3);
        let fake = |id, socket| FakeSteam {
            id,
            socket: RefCell::new(Some(socket)),
            card: Cell::new(None),
        };
        let mut loops = [(fake(LOW, low), HIGH), (fake(HIGH, high), LOW)]
            .map(|(steam, peer)| launch_steam(&steam, peer, SabreArenaId::Flat).unwrap().0);
        let mut smoothed = [false; 2];
        for tour in 0..400 {
            for (index, online) in loops.iter_mut().enumerate() {
                let input = if (tour / 20) % 2 == 0 {
                    input_of(index)
                } else {
                    input_of(1 - index)
                };
                online.run_frame(STEP, || input).expect("the duel runs");
                // L'adversaire : c'est lui que le réseau corrige.
                let offset = online.display_offset(1 - index);
                smoothed[index] |= offset.x != 0.0 || offset.y != 0.0;
            }
            link.next_tour();
        }
        assert_eq!(
            smoothed, [true; 2],
            "a correction of the opponent is smoothed"
        );
        for _ in 0..200 {
            for online in &mut loops {
                online
                    .run_frame(STEP, StepInput::default)
                    .expect("the duel runs");
            }
            link.next_tour();
        }
        for online in &loops {
            assert!(online.replayed_total() > 0, "there were rollbacks");
            for slot in 0..2 {
                let offset = online.display_offset(slot);
                assert_eq!((offset.x, offset.y), (0.0, 0.0), "back to zero");
            }
        }
    }

    fn input_of(index: usize) -> StepInput {
        let mut input = StepInput::default();
        input.direction.horizontal = if index == 0 {
            sb_sim::Horizontal::Right
        } else {
            sb_sim::Horizontal::Left
        };
        input
    }
}
