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
use sb_replay::Game;

use crate::duel::{Meeting, match_card, sabre_header};
use crate::host::Host;
use crate::match_end::end_step;
use crate::online_loop::{OnlineLoop, Relaunch};
use crate::recording::Recording;

/// Message de `--duel=steam` dans un binaire compilé sans la feature `steam`.
#[cfg(not(feature = "steam"))]
pub const NO_STEAM_BUILD: &str = "ce binaire est compilé sans Steam. Pour un duel par Steam, \
     compilez le pont avec « cargo build -p sb_godot --features steam », copiez la bibliothèque \
     Steam avec « scripts/steam/copy-steam-lib.ps1 », puis relancez le jeu \
     (docs/duel-a-la-main.md).";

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
                "--peer={text} : identifiant Steam illisible. Il faut l'identifiant Steam 64 bits \
                 de l'autre joueur, 17 chiffres (en général 7656119…), affiché par son jeu lancé \
                 avec --duel=steam sans --peer."
            )
        })?;
        if !steam_id_shape_ok(id) {
            return Err(format!(
                "--peer={text} : ce n'est pas l'identifiant Steam 64 bits d'un joueur (17 \
                 chiffres, en général 7656119…). Le code ami de Steam ne convient pas : prenez \
                 l'identifiant affiché par le jeu de l'autre joueur lancé avec --duel=steam sans \
                 --peer."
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
}

/// Refus d'un adversaire qui est le joueur local (critère 59).
fn own_id_refusal() -> String {
    "C'est votre propre identifiant Steam : il faut celui de l'autre joueur.".to_owned()
}

/// Le Sabre à 2 joueurs sous une session Steam, prêt à être confié à l'hôte : emplacement et
/// graine d'après les deux identifiants (`SteamPairing`), enregistrement depuis le pas 0.
pub fn launch_steam<S: SteamSide>(
    steam: &S,
    peer: PeerId,
) -> Result<(OnlineLoop<Game>, SteamPairing), String> {
    let pairing = SteamPairing::new(steam.local_id(), peer).ok_or_else(own_id_refusal)?;
    let online = steam_match(steam, &pairing, pairing.seed, Meeting::First)?;
    Ok((online, pairing))
}

/// Un match entre les deux joueurs de `pairing`, sur la graine `seed`.
fn steam_match<S: SteamSide>(
    steam: &S,
    pairing: &SteamPairing,
    seed: u64,
    meeting: Meeting,
) -> Result<OnlineLoop<Game>, String> {
    let header = sabre_header(seed);
    let game = Game::from_header(&header).map_err(|error| format!("jeu refusé : {error}"))?;
    let session = steam.session(game, pairing, match_card(&header), meeting)?;
    let recording = Recording::new(header).map_err(|error| format!("replay refusé : {error}"))?;
    Ok(OnlineLoop::new(session)
        .with_duel_texts()
        .with_recording(recording))
}

/// Tout le lancement, Steam fourni par `init`, appelé seulement si les arguments sont lus et
/// que l'hôte accepte un duel. En cas de refus, l'hôte n'a pas bougé ; le client Steam éventuel
/// est relâché (Steam s'arrête avec lui s'il n'a pas donné de socket). Une fois le duel lancé, la
/// partie garde le client pour une revanche (ADR 0012).
pub fn start_with<S: SteamSide + 'static>(
    host: &mut Host,
    request: SteamRequest,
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
                    "Votre identifiant Steam : {}. Donnez-le à l'autre joueur, puis relancez le \
                     jeu avec --duel=steam --peer=<son identifiant>.",
                    local_id.0
                ),
                local_id,
                duel: false,
            });
        }
        SteamRequest::Duel(peer) => peer,
    };
    let (online, pairing) = launch_steam(&steam, peer)?;
    let online = online.with_relaunch(Relaunch::new(pairing.seed, end_step, move |seed| {
        steam_match(&steam, &pairing, seed, Meeting::Rematch)
    }));
    host.start_online(online)?;
    Ok(SteamStarted {
        message: format!(
            "Duel en ligne (Steam) : vous êtes {}, emplacement {} ; adversaire {}. \
             Synchronisation en cours.",
            local_id.0, pairing.local_slot, peer.0
        ),
        local_id,
        duel: true,
    })
}

/// `--duel=steam --peer=<texte>` : lit le texte, puis initialise Steam et ouvre le duel.
#[cfg(feature = "steam")]
pub fn start_steam(host: &mut Host, peer: &str) -> Result<SteamStarted, String> {
    let request = SteamRequest::parse(peer)?;
    start_with(host, request, real::init)
}

/// `--duel=steam` dans un binaire sans la feature `steam` : refusé avec le moyen de compiler,
/// avant même de lire l'identifiant.
#[cfg(not(feature = "steam"))]
pub fn start_steam(_host: &mut Host, _peer: &str) -> Result<SteamStarted, String> {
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

    use super::{SteamSide, own_id_refusal};
    use crate::duel::{Meeting, card_session};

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

    /// Les erreurs de Steam, pour le joueur. Le détail donné par Steam est gardé entre
    /// parenthèses : c'est lui qu'il faut noter si rien ne marche.
    pub fn error_text(error: &SteamError) -> String {
        let (sentence, detail) = match error {
            SteamError::NotRunning(detail) => (
                "Steam n'est pas lancé, ou ce jeu ne le joint pas : lancez Steam, connectez-vous, \
                 puis relancez le jeu",
                detail,
            ),
            SteamError::OutdatedClient(detail) => (
                "le client Steam n'est pas à jour : mettez Steam à jour, puis relancez le jeu",
                detail,
            ),
            SteamError::InitFailed(detail) => (
                "Steam n'a pas pu s'initialiser pour l'application 480 (Spacewar) : vérifiez que \
                 Steam est lancé et connecté, puis relancez le jeu",
                detail,
            ),
            SteamError::SelfAsPeer(_) => return own_id_refusal(),
        };
        match detail.trim() {
            "" => format!("{sentence}."),
            detail => format!("{sentence} (Steam : {detail})."),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        // Ces tests construisent les erreurs sans appeler Steam.
        #[test]
        fn steam_errors_read_in_french() {
            let text = error_text(&SteamError::NotRunning("no pipe".to_owned()));
            assert!(text.starts_with("Steam n'est pas lancé"), "{text}");
            assert!(text.ends_with("(Steam : no pipe)."), "{text}");
            assert!(error_text(&SteamError::OutdatedClient(" ".to_owned())).ends_with("jeu."));
            assert!(error_text(&SteamError::InitFailed("x".to_owned())).contains("480"));
            let own = error_text(&SteamError::SelfAsPeer(sb_net::PeerId(7)));
            assert!(own.contains("votre propre identifiant"), "{own}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use sb_net::transport::memory::{LinkSettings, MemoryLink, MemorySocket};
    use sb_net::transport::udp::UdpPeerSocket;
    use sb_sim::{Sabre, StepInput};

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
            assert!(error.contains(&format!("--peer={text}")), "{error}");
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
            assert!(error.contains("ce n'est pas l'identifiant"), "{error}");
        }
    }

    #[test]
    fn without_the_feature_the_message_says_how_to_build() {
        if steam_build() {
            return;
        }
        let mut host = sabre_host();
        let epoch = host.epoch();
        for peer in ["", "abc", &HIGH.0.to_string()] {
            let error = start_steam(&mut host, peer).unwrap_err();
            assert!(error.contains("compilé sans Steam"), "{error}");
            assert!(error.contains("--features steam"), "{error}");
            assert!(error.contains("scripts/steam/"), "{error}");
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
        let error = start_steam(&mut host, "abc").unwrap_err();
        assert!(error.contains("illisible"), "{error}");
        let error = start_steam(&mut host, "42").unwrap_err();
        assert!(error.contains("ce n'est pas l'identifiant"), "{error}");
        assert!(!host.is_online() && host.lp().is_some());
        // Un duel en UDP occupe l'hôte : le duel par Steam est refusé avant Steam.
        let probe =
            || sb_net::transport::udp::UdpPeerSocket::bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let (a, b) = (probe(), probe());
        let (a_addr, b_addr) = (a.local_addr().unwrap(), b.local_addr().unwrap());
        drop((a, b));
        crate::duel::start_udp(&mut host, "0", &a_addr.to_string(), &b_addr.to_string()).unwrap();
        let error = start_steam(&mut host, &HIGH.0.to_string()).unwrap_err();
        assert!(error.contains("déjà"), "{error}");
    }

    #[test]
    fn a_refusal_before_steam_never_initializes_it() {
        // Duel déjà en cours : refus de l'hôte avant Steam.
        let (_link, low, high) = linked();
        let mut host = sabre_host();
        start_with(&mut host, SteamRequest::Duel(HIGH), || Ok(low)).unwrap();
        let called = Cell::new(false);
        let error = start_with(&mut host, SteamRequest::Duel(LOW), || {
            called.set(true);
            Ok(high)
        })
        .unwrap_err();
        assert!(error.contains("déjà"), "{error}");
        assert!(!called.get(), "Steam is not initialized for a refused duel");
    }

    #[test]
    fn steam_not_running_leaves_the_local_game() {
        let mut host = sabre_host();
        let epoch = host.epoch();
        for request in [SteamRequest::ShowOwnId, SteamRequest::Duel(HIGH)] {
            let error = start_with::<FakeSteam>(&mut host, request, || {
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
        let error = start_with(&mut host, SteamRequest::Duel(LOW), || Ok(low)).unwrap_err();
        assert_eq!(
            error,
            "C'est votre propre identifiant Steam : il faut celui de l'autre joueur."
        );
        assert!(!host.is_online() && host.lp().is_some());
        assert_eq!(host.epoch(), epoch);
    }

    #[test]
    fn without_a_peer_the_own_identifier_is_shown_and_no_duel_starts() {
        let (_link, low, _high) = linked();
        let mut host = sabre_host();
        let epoch = host.epoch();
        let started = start_with(&mut host, SteamRequest::ShowOwnId, || Ok(low)).unwrap();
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
        let on_low = start_with(&mut hosts[0], SteamRequest::Duel(HIGH), || Ok(low)).unwrap();
        let on_high = start_with(&mut hosts[1], SteamRequest::Duel(LOW), || Ok(high)).unwrap();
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
            let (mut online, _) = launch_steam(&steam, peer).unwrap();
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
        let (_link, low, high) = linked();
        let (_, pairing) = launch_steam(&low, HIGH).unwrap();
        launch_steam(&high, LOW).unwrap();
        let card = MatchCard {
            game: sb_replay::SABRE_GAME_ID,
            sim_version: sb_sim::SIM_VERSION,
            players: 2,
            seed: pairing.seed,
        };
        assert_eq!(low.card.get(), Some(card));
        assert_eq!(high.card.get(), Some(card));
    }

    /// Un faux client Steam qui ouvre un socket UDP neuf par match, sur la même adresse, et compte
    /// ce qui est ouvert : le port encore pris, un second socket actif serait refusé.
    struct OneClient {
        id: PeerId,
        local: std::net::SocketAddr,
        peer: std::net::SocketAddr,
        clients: std::rc::Rc<Cell<usize>>,
        matches: std::rc::Rc<RefCell<Vec<(u64, Meeting)>>>,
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
        let addresses = {
            let probes =
                [0, 1].map(|_| UdpPeerSocket::bind("127.0.0.1:0".parse().unwrap()).unwrap());
            probes.each_ref().map(|s| s.local_addr().unwrap())
        };
        let mut hosts = [sabre_host(), sabre_host()];
        let clients = [0, 1].map(|_| std::rc::Rc::new(Cell::new(0)));
        let matches = [0, 1].map(|_| std::rc::Rc::new(RefCell::new(Vec::new())));
        for (slot, (id, peer)) in [(LOW, HIGH), (HIGH, LOW)].into_iter().enumerate() {
            start_with(&mut hosts[slot], SteamRequest::Duel(peer), || {
                clients[slot].set(clients[slot].get() + 1);
                Ok(OneClient {
                    id,
                    local: addresses[slot],
                    peer: addresses[1 - slot],
                    clients: clients[slot].clone(),
                    matches: matches[slot].clone(),
                })
            })
            .unwrap();
        }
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

    // Critère 58 : le lancement par Steam arrête les deux duels de versions différentes avant le
    // premier pas, avec le texte du duel. La session est ouverte par `card_session`, comme avec le
    // vrai client ; seul le socket n'est pas celui de Steam.
    #[test]
    fn two_versions_never_enter_a_steam_duel() {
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
        let mut hosts = [sabre_host(), sabre_host()];
        start_with(&mut hosts[0], SteamRequest::Duel(HIGH), || {
            Ok(fake(LOW, low, 9))
        })
        .unwrap();
        start_with(&mut hosts[1], SteamRequest::Duel(LOW), || {
            Ok(fake(HIGH, high, 10))
        })
        .unwrap();
        let start = std::time::Instant::now();
        while hosts.iter().any(Host::online_active) {
            for host in &mut hosts {
                host.update(STEP, StepInput::default).unwrap();
            }
            assert!(start.elapsed().as_secs() < 30, "the duels never stopped");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        for (host, [there, here]) in hosts.iter().zip([[10, 9], [9, 10]]) {
            let text = host.failure().unwrap();
            assert!(
                text.contains(&format!(
                    "votre adversaire a les règles {there}, vous les règles {here}."
                )),
                "{text}"
            );
            assert_eq!(sb_sim::MiniGame::step(host.game().unwrap()), 0);
            assert!(host.online_refused());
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
