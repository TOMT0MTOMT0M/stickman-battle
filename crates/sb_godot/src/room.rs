//! Lancement d'un groupe de 2 à 8 joueurs en ligne depuis la ligne de commande (spec 006, critère
//! 37, tâche 20), avec les réglages de groupe (`SessionSettings::group`). Godot lit les arguments
//! et les passe tels quels ; tout ce qui décide est ici.
//!
//! Le jeu est Last Stand. `--room-game=sandbox` lance le bac à sable à la place, pour les tests et
//! les mesures (H) ; `--room-game=last-stand` dit le défaut en toutes lettres.
//!
//! Tous les joueurs doivent jouer à la même partie : chaque socket exige la carte de la partie
//! (`duel::match_card` : jeu, version des règles, nombre de joueurs, graine). Une machine qui diffère est
//! refusée pendant la poignée de main, avant le premier pas, avec un texte qui dit en quoi
//! (`online_texts::net_error_text_for`).
//!
//! - UDP, boucle locale seulement : `--room=udp --slot=<n> --local=<ip:port>
//!   --peers=<ip:port>,<ip:port>,...`. `--peers` liste **les adresses de tous les joueurs**, la
//!   vôtre comprise, dans l'ordre des emplacements : la même liste sur chaque instance. `--local`
//!   doit être l'adresse de l'emplacement `--slot` dans cette liste (une erreur de recopie est
//!   refusée au lancement, pas découverte à la synchronisation). Graine fixe, comme le duel UDP.
//! - Steam : `--room=steam --ids=<id>,<id>,...` ou `--ids-file=<fichier>` (un identifiant par
//!   ligne), la même liste sur chaque machine, par `RoomPairing` (emplacements et graine calculés
//!   des deux côtés sans rien échanger). `--room=steam` seul affiche l'identifiant du joueur.
//!
//! Même ordre et mêmes garanties que le duel (`duel.rs`, `duel_steam.rs`) : arguments, refus de
//! l'hôte, Steam, appariement, socket, session, enregistrement, hôte. Un refus ne laisse rien à
//! moitié lancé : l'hôte n'a pas bougé et aucun socket ne reste lié. Aucun présupposé de 2
//! joueurs ici.

use std::net::SocketAddr;

use sb_net::transport::card::{CardSocket, MatchCard};
use sb_net::transport::pairing::{PairingError, RoomPairing, parse_id_file, parse_id_list};
use sb_net::transport::udp::UdpPeerSocket;
use sb_net::{PeerId, Session, SessionSettings};
use sb_replay::{DEFAULT_CHECKPOINT_INTERVAL, Game, GameSetup, Header, LAST_STAND_GAME_ID};
use sb_sim::{ArenaId, LastStandArenaId, MAX_PLAYERS};

use crate::duel::{Meeting, discard_waiting, game_tracks, match_card, read_arena};
use crate::duel_steam::{SteamStarted, steam_id_shape_ok};
use crate::host::Host;
use crate::host::{internal_refusal, note_detail};
use crate::match_end::end_step;
use crate::online_loop::{OnlineLoop, Relaunch};
use crate::online_texts::{game_title, pairing_text};
use crate::recording::Recording;

/// Graine du groupe en UDP : fixe, la même sur chaque instance (comme `DUEL_SEED`). Par Steam, la
/// graine vient de la liste d'identifiants (`RoomPairing`).
pub const ROOM_SEED: u64 = 0x5ab2_e006;

/// Le jeu d'un groupe, lu dans `--room-game` : Last Stand sans rien (texte vide).
pub fn room_game(text: &str) -> Result<GameSetup, String> {
    match text.trim() {
        "" | "last-stand" => Ok(GameSetup::LastStand {
            arena: sb_sim::LastStandArenaId::Flat,
        }),
        "sandbox" => Ok(GameSetup::Sandbox {
            arena: ArenaId::TestArena,
        }),
        other => Err(format!(
            "jeu de groupe « {other} » inconnu : « last-stand » (par défaut) ou « sandbox »"
        )),
    }
}

/// Le jeu de `room_game` sur l'arène de numéro `arena` : 0, l'arène plate ; sinon un numéro de
/// `LastStandArenaId`. Le bac à sable n'a que 0.
fn room_setup(game: &str, arena: i64) -> Result<GameSetup, String> {
    match room_game(game)? {
        GameSetup::LastStand { .. } => Ok(GameSetup::LastStand {
            arena: read_arena(arena, LAST_STAND_GAME_ID, LastStandArenaId::from_u8)?,
        }),
        other => read_arena(arena, other.game_id(), |number| {
            (number == 0).then_some(other)
        }),
    }
}

/// La session d'un groupe sur `socket`, UDP ou Steam : elle ne joue qu'avec des machines qui ont la
/// même `card` (comme `duel::card_session`, revanche comprise).
fn card_session(
    game: Game,
    local_slot: usize,
    peers: &[(usize, PeerId)],
    mut socket: impl CardSocket,
    card: MatchCard,
    meeting: Meeting,
) -> Result<Session<Game>, String> {
    discard_waiting(&mut socket);
    let check = socket.require_card(card);
    let mut session = Session::new(
        game,
        peers.len() + 1,
        local_slot,
        peers,
        socket,
        SessionSettings::group(),
    )
    .map_err(internal_refusal)?;
    if meeting == Meeting::First {
        session.watch_match(check);
    }
    Ok(session)
}

/// En-tête d'une partie de groupe de `players` joueurs.
pub fn room_header(game: GameSetup, players: usize, seed: u64) -> Header {
    Header {
        game,
        players: players as u8,
        seed,
        checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
    }
}

/// Arguments d'un groupe en UDP, lus et vérifiés.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomUdpArgs {
    pub slot: usize,
    pub local: SocketAddr,
    /// Les adresses de tous les joueurs, par emplacement ; `peers[slot] == local`.
    pub peers: Vec<SocketAddr>,
}

impl RoomUdpArgs {
    /// Lit les trois textes. Chaque refus dit quel argument est en cause.
    pub fn parse(slot: &str, local: &str, peers: &str) -> Result<Self, String> {
        let peers = address_list(peers)?;
        let count = peers.len();
        let slot = match slot.trim() {
            "" => {
                return Err(format!(
                    "il manque ton emplacement : un nombre de 0 à {}",
                    count - 1
                ));
            }
            text => text
                .parse::<usize>()
                .ok()
                .filter(|&slot| slot < count)
                .ok_or_else(|| {
                    format!(
                        "emplacement « {text} » : un nombre de 0 à {} est attendu ({count} joueurs \
                         dans la liste des adresses)",
                        count - 1
                    )
                })?,
        };
        let local_text = local.trim();
        let local = address("ton adresse", local_text)?;
        if peers[slot] != local {
            return Err(format!(
                "ton adresse ({local}) n'est pas celle de l'emplacement {slot} dans la liste \
                 ({}) : la liste donne les adresses de tous les joueurs, la tienne comprise, dans \
                 l'ordre des emplacements",
                peers[slot]
            ));
        }
        Ok(Self { slot, local, peers })
    }
}

/// Une adresse `ip:port` de la boucle locale avec un port fixe (mêmes règles que le duel UDP).
fn address(name: &str, text: &str) -> Result<SocketAddr, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(format!("il manque {name} (ip:port)"));
    }
    let address: SocketAddr = text.parse().map_err(|_| {
        format!(
            "{name} « {text} » est illisible : ip:port est attendu (par exemple 127.0.0.1:7000)"
        )
    })?;
    if address.port() == 0 {
        return Err(format!("{name} « {text} » : le port doit être fixe, pas 0"));
    }
    if !address.ip().is_loopback() {
        return Err(format!(
            "{name} « {text} » : seule la boucle locale (127.0.0.1 ou [::1]) est acceptée ici. \
             Entre plusieurs PC, choisis « LAST STAND, 2 à 8 » dans « JOUER EN LIGNE »."
        ));
    }
    Ok(address)
}

/// La liste de `--peers` : 2 à `MAX_PLAYERS` adresses distinctes, toutes de la même famille.
fn address_list(text: &str) -> Result<Vec<SocketAddr>, String> {
    if text.trim().is_empty() {
        return Err(
            "il manque la liste des adresses ip:port de tous les joueurs, séparées par des \
             virgules, dans l'ordre des emplacements"
                .to_owned(),
        );
    }
    let list = text
        .split(',')
        .map(|item| address("une adresse de la liste", item))
        .collect::<Result<Vec<_>, _>>()?;
    if list.len() < 2 {
        return Err("la liste doit contenir au moins 2 adresses, la tienne comprise".to_owned());
    }
    if list.len() > MAX_PLAYERS {
        return Err(format!(
            "la liste contient {} adresses : {MAX_PLAYERS} au plus, la tienne comprise",
            list.len()
        ));
    }
    if let Some(other) = list.iter().find(|a| a.is_ipv4() != list[0].is_ipv4()) {
        return Err(format!(
            "les adresses {} et {other} ne sont pas de la même famille (IPv4 ou IPv6)",
            list[0]
        ));
    }
    for (index, one) in list.iter().enumerate() {
        if list[..index].contains(one) {
            return Err(format!(
                "l'adresse {one} figure deux fois dans la liste, chaque joueur a la sienne"
            ));
        }
    }
    Ok(list)
}

/// Le groupe sous une session UDP, prêt à être confié à l'hôte. Le socket est lié ici : un port
/// pris donne une erreur et rien n'est gardé. La poignée de main commence au premier appel de la
/// boucle.
pub fn launch_udp(args: &RoomUdpArgs, setup: GameSetup) -> Result<OnlineLoop<Game>, String> {
    let first = launch_udp_with(args, setup, ROOM_SEED, Meeting::First, match_card)?;
    let args = args.clone();
    Ok(
        first.with_relaunch(Relaunch::new(ROOM_SEED, end_step, move |seed| {
            launch_udp_with(&args, setup, seed, Meeting::Rematch, match_card)
        })),
    )
}

/// Un match de `launch_udp`, avec la carte que rend `card` : le jeu n'y passe que `match_card`, les
/// tests celle d'une autre version (comme `duel.rs`).
fn launch_udp_with(
    args: &RoomUdpArgs,
    setup: GameSetup,
    seed: u64,
    meeting: Meeting,
    card: impl FnOnce(&Header) -> MatchCard,
) -> Result<OnlineLoop<Game>, String> {
    let players = args.peers.len();
    let header = room_header(setup, players, seed);
    let game = Game::from_header(&header).map_err(internal_refusal)?;
    let mut socket = UdpPeerSocket::bind(args.local).map_err(|error| {
        note_detail(format!("cannot bind {}: {error}", args.local));
        format!(
            "impossible d'utiliser l'adresse {} : le port est déjà pris, ou l'adresse n'est pas \
             sur ce PC. Change-la, puis relance.",
            args.local
        )
    })?;
    let mut remote = Vec::with_capacity(players - 1);
    for (slot, address) in args
        .peers
        .iter()
        .enumerate()
        .filter(|&(s, _)| s != args.slot)
    {
        let peer = PeerId(slot as u64);
        socket.add_peer(peer, *address).map_err(internal_refusal)?;
        remote.push((slot, peer));
    }
    let session = card_session(game, args.slot, &remote, socket, card(&header), meeting)?;
    let recording = Recording::new(header).map_err(internal_refusal)?;
    Ok(OnlineLoop::new(session)
        .with_recording(recording)
        .with_smoothing(game_tracks))
}

/// Tout le lancement UDP : lit les arguments, demande à l'hôte, lie le socket, crée la session,
/// puis seulement confie la partie à l'hôte. Le message rendu est celui à afficher, succès ou
/// refus ; en cas de refus l'hôte n'a pas bougé et aucun socket ne reste ouvert.
pub fn start_udp(
    host: &mut Host,
    slot: &str,
    local: &str,
    peers: &str,
    game: &str,
) -> Result<String, String> {
    start_udp_on(
        host,
        RoomUdpArgs::parse(slot, local, peers)?,
        room_game(game)?,
    )
}

/// RÉSERVÉ AUX TESTS et aux captures : `start_udp` du Last Stand sur l'arène de numéro `arena`. Le
/// lancement `--room=udp` reste sur l'arène plate (spec 016).
pub fn start_udp_arena(
    host: &mut Host,
    slot: &str,
    local: &str,
    peers: &str,
    arena: i64,
) -> Result<String, String> {
    start_udp_on(
        host,
        RoomUdpArgs::parse(slot, local, peers)?,
        room_setup("", arena)?,
    )
}

fn start_udp_on(host: &mut Host, args: RoomUdpArgs, setup: GameSetup) -> Result<String, String> {
    if let Some(refusal) = host.online_refusal() {
        return Err(refusal);
    }
    let online = launch_udp(&args, setup)?;
    host.start_online(online)?;
    Ok(format!(
        "{} en ligne (UDP) : {} joueurs, tu es J{} ({}). Synchronisation en cours.",
        game_title(setup.game_id()),
        args.peers.len(),
        args.slot + 1,
        args.local
    ))
}

/// Ce que le joueur demande avec `--room=steam`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoomRequest {
    /// Ni `--ids` ni `--ids-file` : afficher l'identifiant Steam du joueur local, sans partie.
    ShowOwnId,
    /// Une partie entre ces joueurs (la liste complète, le joueur local compris).
    Room(Vec<PeerId>),
}

impl RoomRequest {
    /// Lit `--ids` (texte) et `--ids-file` (chemin d'un fichier). Les deux ensemble sont refusés.
    /// Le fichier est lu ici, avant tout appel à Steam.
    pub fn read(ids: &str, ids_file: &str) -> Result<Self, String> {
        let file = ids_file.trim();
        if !file.is_empty() && !ids.trim().is_empty() {
            return Err(
                "deux listes de joueurs données à la fois : une seule est permise".to_owned(),
            );
        }
        if file.is_empty() {
            return Self::from_texts(ids, None);
        }
        let contents = std::fs::read_to_string(file).map_err(|error| {
            note_detail(format!("cannot read {file}: {error}"));
            format!("fichier des identifiants « {file} » illisible")
        })?;
        Self::from_texts(ids, Some(&contents))
    }

    /// Même lecture à partir du texte de `--ids` ou du contenu du fichier.
    pub fn from_texts(ids: &str, file_contents: Option<&str>) -> Result<Self, String> {
        let list = match file_contents {
            Some(contents) => parse_id_file(contents)
                .map_err(|e| format!("fichier des identifiants, {}", pairing_text(&e)))?,
            None if ids.trim().is_empty() => return Ok(RoomRequest::ShowOwnId),
            None => parse_id_list(ids).map_err(|e| pairing_text(&e))?,
        };
        if let Some(wrong) = list.iter().find(|id| !steam_id_shape_ok(id.0)) {
            return Err(format!(
                "{} n'est pas l'identifiant Steam d'un joueur (17 chiffres, en général \
                 7656119…). Le code ami de Steam ne convient pas : chaque joueur obtient le bon \
                 avec « Afficher mon identifiant Steam » sur l'écran « LAST STAND ».",
                wrong.0
            ));
        }
        // Doublons et nombre : `RoomPairing::new` les refuse aussi, mais ici Steam n'est pas encore
        // initialisé.
        let mut sorted = list.clone();
        sorted.sort_unstable();
        if let Some(pair) = sorted.windows(2).find(|pair| pair[0] == pair[1]) {
            return Err(pairing_text(&PairingError::Duplicate(pair[0])));
        }
        match list.len() {
            n if n < 2 => Err(pairing_text(&PairingError::TooFew { count: n })),
            n if n > MAX_PLAYERS => Err(pairing_text(&PairingError::TooMany { count: n })),
            _ => Ok(RoomRequest::Room(list)),
        }
    }
}

/// Ce qui ouvre un groupe par Steam : le vrai client Steam (feature `steam`), ou le transport en
/// mémoire dans les tests.
pub trait RoomSide {
    /// Identifiant Steam 64 bits du joueur connecté.
    fn local_id(&self) -> PeerId;
    /// Crée la session sur son transport, avec l'emplacement et les pairs de `pairing`, et
    /// seulement avec des machines qui ont la même `card`.
    fn session(
        &self,
        game: Game,
        pairing: &RoomPairing,
        card: MatchCard,
        meeting: Meeting,
    ) -> Result<Session<Game>, String>;
}

/// Le groupe sous une session Steam, prêt à être confié à l'hôte : emplacements et graine d'après
/// la liste (`RoomPairing`), enregistrement depuis le pas 0.
pub fn launch_steam<S: RoomSide>(
    steam: &S,
    ids: &[PeerId],
    setup: GameSetup,
) -> Result<(OnlineLoop<Game>, RoomPairing), String> {
    let pairing = RoomPairing::new(steam.local_id(), ids).map_err(|error| pairing_text(&error))?;
    let online = steam_match(steam, &pairing, setup, pairing.seed, Meeting::First)?;
    Ok((online, pairing))
}

/// Un match entre les joueurs de `pairing`, sur la graine `seed`.
fn steam_match<S: RoomSide>(
    steam: &S,
    pairing: &RoomPairing,
    setup: GameSetup,
    seed: u64,
    meeting: Meeting,
) -> Result<OnlineLoop<Game>, String> {
    let header = room_header(setup, pairing.players(), seed);
    let game = Game::from_header(&header).map_err(internal_refusal)?;
    let session = steam.session(game, pairing, match_card(&header), meeting)?;
    let recording = Recording::new(header).map_err(internal_refusal)?;
    Ok(OnlineLoop::new(session)
        .with_recording(recording)
        .with_smoothing(game_tracks))
}

/// Tout le lancement par Steam, Steam fourni par `init`, appelé seulement si les arguments sont
/// lus et que l'hôte accepte une partie en ligne. En cas de refus, l'hôte n'a pas bougé.
pub fn start_with<S: RoomSide + 'static>(
    host: &mut Host,
    request: RoomRequest,
    setup: GameSetup,
    init: impl FnOnce() -> Result<S, String>,
) -> Result<SteamStarted, String> {
    if let Some(refusal) = host.online_refusal() {
        return Err(refusal);
    }
    let steam = init()?;
    let local_id = steam.local_id();
    let ids = match request {
        RoomRequest::ShowOwnId => {
            return Ok(SteamStarted {
                message: format!(
                    "Ton identifiant Steam : {}. Donne-le aux autres joueurs, entre \
                     sur l'écran « LAST STAND » les identifiants de tous les joueurs, le tien compris, \
                     séparés par des virgules, puis lance.",
                    local_id.0
                ),
                local_id,
                duel: false,
                arena: None,
            });
        }
        RoomRequest::Room(ids) => ids,
    };
    let (online, pairing) = launch_steam(&steam, &ids, setup)?;
    // `setup` porte le jeu et son arène (spec 016), ceux du premier match : la revanche rejoue les
    // mêmes, quoi que le joueur ait choisi depuis dans son menu.
    let again = pairing.clone();
    let online = online.with_relaunch(Relaunch::new(pairing.seed, end_step, move |seed| {
        steam_match(&steam, &again, setup, seed, Meeting::Rematch)
    }));
    host.start_online(online)?;
    Ok(SteamStarted {
        message: format!(
            "{} en ligne (Steam) : {} joueurs, tu es J{} ({}). Synchronisation en cours.",
            game_title(setup.game_id()),
            pairing.players(),
            pairing.local_slot + 1,
            local_id.0
        ),
        local_id,
        duel: true,
        arena: Some(host.arena_number()),
    })
}

/// Lit la liste, le jeu et le numéro d'arène, puis `start_with` : un argument refusé n'ouvre pas
/// Steam et ne touche à rien.
fn read_and_start<S: RoomSide + 'static>(
    host: &mut Host,
    [ids, ids_file, game]: [&str; 3],
    arena: i64,
    init: impl FnOnce() -> Result<S, String>,
) -> Result<SteamStarted, String> {
    let request = RoomRequest::read(ids, ids_file)?;
    start_with(host, request, room_setup(game, arena)?, init)
}

/// `--room=steam` : lit les arguments, puis initialise Steam et ouvre la partie.
#[cfg(feature = "steam")]
pub fn start_steam(
    host: &mut Host,
    ids: &str,
    ids_file: &str,
    game: &str,
    arena: i64,
) -> Result<SteamStarted, String> {
    let init = crate::duel_steam::real::init;
    read_and_start(host, [ids, ids_file, game], arena, init)
}

/// `--room=steam` dans un binaire sans la feature `steam` : même refus que le duel, avec le moyen
/// de compiler, avant même de lire la liste.
#[cfg(not(feature = "steam"))]
pub fn start_steam(
    _host: &mut Host,
    _ids: &str,
    _ids_file: &str,
    game: &str,
    arena: i64,
) -> Result<SteamStarted, String> {
    // Une arène inconnue garde son propre refus.
    if room_game(game).is_ok() {
        room_setup(game, arena)?;
    }
    crate::duel_steam::note_no_steam();
    Err(crate::duel_steam::NO_STEAM_BUILD.to_owned())
}

#[cfg(feature = "steam")]
impl RoomSide for sb_net::transport::steam::SteamClient {
    fn local_id(&self) -> PeerId {
        sb_net::transport::steam::SteamClient::local_id(self)
    }

    fn session(
        &self,
        game: Game,
        pairing: &RoomPairing,
        card: MatchCard,
        meeting: Meeting,
    ) -> Result<Session<Game>, String> {
        let socket = self
            .room_socket(pairing)
            .map_err(|e| crate::duel_steam::real::error_text(&e))?;
        card_session(
            game,
            pairing.local_slot,
            &pairing.peers,
            socket,
            card,
            meeting,
        )
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use sb_net::transport::card::PROTOCOL;
    use sb_net::transport::memory::LinkSettings;
    use sb_net::transport::mesh::{MemoryMesh, MeshSocket};

    use super::*;
    use crate::duel;
    use crate::duel_steam::fake_relay::FakeRelay;
    use crate::online_loop::OnlineStatus;

    fn free_addrs(count: usize) -> Vec<String> {
        let sockets: Vec<UdpPeerSocket> = (0..count)
            .map(|_| UdpPeerSocket::bind("127.0.0.1:0".parse().unwrap()).unwrap())
            .collect();
        sockets
            .iter()
            .map(|s| s.local_addr().unwrap().to_string())
            .collect()
    }

    fn list(addrs: &[String]) -> String {
        addrs.join(",")
    }

    fn refused(slot: &str, local: &str, peers: &str) -> String {
        RoomUdpArgs::parse(slot, local, peers).expect_err("these arguments are invalid")
    }

    const A: &str = "127.0.0.1:47001";
    const B: &str = "127.0.0.1:47002";
    const C: &str = "127.0.0.1:47003";

    #[test]
    fn valid_arguments_are_read() {
        let args = RoomUdpArgs::parse("1", B, &format!("{A},{B},{C}")).unwrap();
        assert_eq!(args.slot, 1);
        assert_eq!(args.local, B.parse().unwrap());
        assert_eq!(args.peers.len(), 3);
        // Espaces tolérés, IPv6 et 8 joueurs.
        assert!(RoomUdpArgs::parse(" 0 ", A, &format!(" {A} , {B} ")).is_ok());
        assert!(RoomUdpArgs::parse("1", "[::1]:47002", "[::1]:47001,[::1]:47002").is_ok());
        let eight: Vec<String> = (0..8).map(|i| format!("127.0.0.1:{}", 47100 + i)).collect();
        assert_eq!(
            RoomUdpArgs::parse("7", &eight[7], &list(&eight))
                .unwrap()
                .peers
                .len(),
            8
        );
    }

    #[test]
    fn a_missing_or_invalid_argument_names_itself() {
        let three = format!("{A},{B},{C}");
        assert!(refused("", A, &three).contains("ton emplacement"));
        assert!(refused("3", A, &three).contains("emplacement « 3 »"));
        assert!(refused("-1", A, &three).contains("emplacement « -1 »"));
        assert!(refused("x", A, &three).contains("emplacement « x »"));
        assert!(refused("0", "", &three).contains("ton adresse"));
        assert!(refused("0", "nope", &three).contains("ton adresse « nope »"));
        assert!(refused("0", A, "").contains("la liste des adresses"));
        assert!(refused("0", A, &format!("{A},")).contains("une adresse de la liste"));
        assert!(refused("0", A, &format!("{A},nope:1")).contains("« nope:1 »"));
        assert!(refused("0", A, A).contains("au moins 2"));
    }

    #[test]
    fn the_list_and_the_local_address_must_agree() {
        let three = format!("{A},{B},{C}");
        assert!(
            refused("1", A, &three).contains("emplacement 1"),
            "slot 1 is B, not A"
        );
        assert!(refused("0", "127.0.0.1:47009", &three).contains("ton adresse"));
        assert!(refused("0", A, &format!("{A},{A},{B}")).contains("deux fois"));
        assert!(refused("0", A, &format!("{A},127.0.0.1:0")).contains("port"));
        assert!(refused("0", A, &format!("{A},[::1]:47002")).contains("famille"));
        let nine: Vec<String> = (0..9).map(|i| format!("127.0.0.1:{}", 47100 + i)).collect();
        assert!(refused("0", &nine[0], &list(&nine)).contains("8 au plus"));
    }

    #[test]
    fn addresses_off_the_loopback_are_refused() {
        assert!(
            refused("0", "0.0.0.0:47001", &format!("0.0.0.0:47001,{B}")).contains("0.0.0.0:47001")
        );
        assert!(
            refused("0", A, &format!("{A},192.168.1.6:47002"))
                .contains("« LAST STAND, 2 à 8 » dans « JOUER EN LIGNE »")
        );
        assert!(refused("0", A, &format!("{A},10.0.0.2:47002,{C}")).contains("« 10.0.0.2"));
        assert!(refused("0", "[::]:47001", "[::]:47001,[::1]:47002").contains("boucle locale"));
        assert!(
            RoomUdpArgs::parse("0", "127.0.0.2:47001", "127.0.0.2:47001,127.1.2.3:47002").is_ok()
        );
    }

    #[test]
    fn a_taken_port_is_an_error_not_a_panic() {
        let taken = UdpPeerSocket::bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let mut addrs = free_addrs(2);
        addrs.insert(0, taken.local_addr().unwrap().to_string());
        let args = RoomUdpArgs::parse("0", &addrs[0], &list(&addrs)).unwrap();
        let error = launch_udp(
            &args,
            GameSetup::LastStand {
                arena: sb_sim::LastStandArenaId::Flat,
            },
        )
        .expect_err("the port is taken");
        assert!(
            error.contains("déjà pris") && error.contains(&addrs[0]),
            "{error}"
        );
    }

    #[test]
    fn a_refused_launch_leaves_the_local_game_and_no_socket() {
        let mut host = Host::default();
        assert!(host.start(crate::host::Start::sabre()));
        let taken = UdpPeerSocket::bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let taken_addr = taken.local_addr().unwrap().to_string();
        let others = free_addrs(2);
        let with_taken = list(&[taken_addr.clone(), others[0].clone(), others[1].clone()]);
        let fine = list(&[
            others[0].clone(),
            others[1].clone(),
            free_addrs(1).remove(0),
        ]);
        let epoch = host.epoch();
        for (slot, local, peers) in [
            ("3", others[0].as_str(), fine.as_str()),
            ("0", "x", fine.as_str()),
            ("0", others[0].as_str(), ""),
            ("0", others[1].as_str(), fine.as_str()),
            ("0", "192.168.1.5:47001", "192.168.1.5:47001,127.0.0.1:1"),
            ("0", taken_addr.as_str(), with_taken.as_str()),
        ] {
            assert!(
                start_udp(&mut host, slot, local, peers, "").is_err(),
                "{slot} {local} {peers}"
            );
            assert!(!host.is_online());
            assert!(host.lp().is_some());
            assert_eq!(host.epoch(), epoch);
        }
        // Le port refusé est libre dès que le refus est rendu : rien n'est resté lié.
        drop(taken);
        let message = start_udp(&mut host, "0", &taken_addr, &with_taken, "").unwrap();
        assert!(
            message.contains("3 joueurs") && message.contains("J1"),
            "{message}"
        );
        assert!(host.is_online() && host.lp().is_none());
        // Pas de seconde partie pendant la première, et pas de socket lié pour rien.
        let error = start_udp(&mut host, "1", &others[0], &with_taken, "").unwrap_err();
        assert!(
            error.contains("ton adresse") || error.contains("déjà"),
            "{error}"
        );
        let error = start_udp(&mut host, "0", &others[0], &fine, "").unwrap_err();
        assert!(error.contains("déjà"), "{error}");
        assert!(UdpPeerSocket::bind(others[0].parse().unwrap()).is_ok());
    }

    #[test]
    fn a_valid_launch_gives_a_synchronizing_last_stand_in_the_asked_slot() {
        for players in [2, 3, 8] {
            let addrs = free_addrs(players);
            for slot in [0, players - 1] {
                let args =
                    RoomUdpArgs::parse(&slot.to_string(), &addrs[slot], &list(&addrs)).unwrap();
                let online = launch_udp(
                    &args,
                    GameSetup::LastStand {
                        arena: sb_sim::LastStandArenaId::Flat,
                    },
                )
                .unwrap();
                assert_eq!(online.local_slot(), Some(slot));
                assert_eq!(online.players(), players);
                assert_eq!(online.status(), OnlineStatus::Synchronizing);
                let game = online.game().unwrap();
                assert!(game.as_last_stand().is_some());
            }
        }
    }

    // Identifiants de forme Steam (univers public, compte individuel), inventés pour le test.
    fn id(n: u64) -> PeerId {
        PeerId(0x0110_0001_0000_0000 + n)
    }

    #[test]
    fn steam_lists_are_read_from_an_argument_or_a_file() {
        let text = format!("{}, {} ,{}", id(3).0, id(1).0, id(2).0);
        assert_eq!(
            RoomRequest::from_texts(&text, None),
            Ok(RoomRequest::Room(vec![id(3), id(1), id(2)]))
        );
        let file = format!("# the room\n{}\n\n{} # me\n{}\n", id(1).0, id(2).0, id(3).0);
        assert_eq!(
            RoomRequest::from_texts("", Some(&file)),
            Ok(RoomRequest::Room(vec![id(1), id(2), id(3)]))
        );
        assert_eq!(
            RoomRequest::from_texts("  ", None),
            Ok(RoomRequest::ShowOwnId)
        );
        assert_eq!(RoomRequest::read("", ""), Ok(RoomRequest::ShowOwnId));
    }

    #[test]
    fn bad_steam_lists_are_refused_with_the_argument_named() {
        let err = |ids: &str| RoomRequest::from_texts(ids, None).unwrap_err();
        assert!(err("abc,def").contains("abc"));
        assert!(err(&format!("{},", id(1).0)).contains("identifiant vide"));
        assert!(err(&format!("{},12345", id(1).0)).contains("12345"));
        assert!(err(&format!("{}", id(1).0)).contains("trop courte"));
        assert!(err(&format!("{0},{1},{0}", id(1).0, id(2).0)).contains("deux fois"));
        let nine: Vec<String> = (1..=9).map(|n| id(n).0.to_string()).collect();
        assert!(err(&nine.join(",")).contains("trop longue"));
        let error = RoomRequest::from_texts("", Some("bad line\n")).unwrap_err();
        assert!(
            error.contains("fichier des identifiants") && error.contains("ligne 1"),
            "{error}"
        );
        let both = RoomRequest::read(&id(1).0.to_string(), "some-file").unwrap_err();
        assert!(both.contains("à la fois"), "{both}");
        let missing = RoomRequest::read("", "this-file-does-not-exist.txt").unwrap_err();
        assert!(
            missing.contains("« this-file-does-not-exist.txt »"),
            "{missing}"
        );
    }

    /// Un faux Steam : un identifiant et un bout du transport en mémoire.
    struct FakeSteam {
        id: PeerId,
        socket: RefCell<Option<MeshSocket>>,
    }

    impl RoomSide for FakeSteam {
        fn local_id(&self) -> PeerId {
            self.id
        }

        fn session(
            &self,
            game: Game,
            pairing: &RoomPairing,
            _card: MatchCard,
            _meeting: Meeting,
        ) -> Result<Session<Game>, String> {
            let socket = self
                .socket
                .borrow_mut()
                .take()
                .ok_or("socket already taken")?;
            Session::new(
                game,
                pairing.players(),
                pairing.local_slot,
                &pairing.peers,
                socket,
                SessionSettings::group(),
            )
            .map_err(|error| format!("groupe refusé : {error}"))
        }
    }

    /// Le faux Steam de `ids[index]`, sur un réseau en mémoire neuf entre tous les joueurs.
    fn fake(ids: &[PeerId], index: usize) -> FakeSteam {
        let (_mesh, mut sockets) = MemoryMesh::new(ids, LinkSettings::default(), 5).unwrap();
        FakeSteam {
            id: ids[index],
            socket: RefCell::new(Some(sockets.swap_remove(index))),
        }
    }

    #[test]
    fn a_steam_room_starts_in_the_slot_of_its_rank_and_a_refusal_changes_nothing() {
        let ids = [id(7), id(2), id(5)];
        let mut host = Host::default();
        assert!(host.start(crate::host::Start::sabre()));
        let epoch = host.epoch();
        // Le joueur local n'est pas dans la liste : refus, l'hôte n'a pas bougé.
        let wrong = RoomRequest::Room(vec![id(1), id(2), id(3)]);
        let error = start_with(
            &mut host,
            wrong,
            GameSetup::LastStand {
                arena: sb_sim::LastStandArenaId::Flat,
            },
            || Ok(fake(&ids, 0)),
        )
        .unwrap_err();
        assert!(error.contains("pas dans la liste"), "{error}");
        assert!(!host.is_online() && host.lp().is_some() && host.epoch() == epoch);
        // Un Steam qui refuse de s'initialiser : idem, et la liste n'est pas lue plus loin.
        let error = start_with::<FakeSteam>(
            &mut host,
            RoomRequest::Room(ids.to_vec()),
            GameSetup::LastStand {
                arena: sb_sim::LastStandArenaId::Flat,
            },
            || Err("Steam n'est pas lancé".to_owned()),
        )
        .unwrap_err();
        assert!(error.contains("Steam"));
        assert!(!host.is_online() && host.epoch() == epoch);
        // Afficher son identifiant ne lance rien.
        let shown = start_with(
            &mut host,
            RoomRequest::ShowOwnId,
            GameSetup::LastStand {
                arena: sb_sim::LastStandArenaId::Flat,
            },
            || Ok(fake(&ids, 0)),
        )
        .unwrap();
        assert!(!shown.duel && shown.message.contains(&ids[0].0.to_string()));
        assert!(!host.is_online());
        // Bon lancement : id(7) est le rang 2 de la liste triée (2, 5, 7).
        let started = start_with(
            &mut host,
            RoomRequest::Room(ids.to_vec()),
            GameSetup::LastStand {
                arena: sb_sim::LastStandArenaId::Flat,
            },
            || Ok(fake(&ids, 0)),
        )
        .unwrap();
        assert!(
            started.duel && started.message.contains("3 joueurs"),
            "{}",
            started.message
        );
        assert!(started.message.contains("J3"), "{}", started.message);
        assert_eq!(host.online().unwrap().local_slot(), Some(2));
        assert_eq!(host.online().unwrap().players(), 3);
        // Pas de seconde partie : Steam n'est même pas demandé.
        let mut called = false;
        let error = start_with(
            &mut host,
            RoomRequest::Room(ids.to_vec()),
            GameSetup::LastStand {
                arena: sb_sim::LastStandArenaId::Flat,
            },
            || {
                called = true;
                Ok(fake(&ids, 1))
            },
        )
        .unwrap_err();
        assert!(error.contains("déjà") && !called, "{error}");
    }

    #[test]
    fn the_game_is_the_last_stand_unless_the_sandbox_is_asked() {
        assert_eq!(
            room_game(""),
            Ok(GameSetup::LastStand {
                arena: sb_sim::LastStandArenaId::Flat
            })
        );
        assert_eq!(
            room_game(" last-stand "),
            Ok(GameSetup::LastStand {
                arena: sb_sim::LastStandArenaId::Flat
            })
        );
        let sandbox = room_game("sandbox").unwrap();
        assert_eq!(sandbox.game_id(), sb_replay::SANDBOX_GAME_ID);
        let error = room_game("sabre").unwrap_err();
        assert!(
            error.contains("« sabre »") && error.contains("last-stand"),
            "{error}"
        );
        // Un jeu inconnu est refusé avant de lier le socket ou de toucher à l'hôte.
        let addrs = free_addrs(2);
        let mut host = Host::default();
        assert!(start_udp(&mut host, "0", &addrs[0], &list(&addrs), "sabre").is_err());
        assert!(!host.is_online());
        assert!(UdpPeerSocket::bind(addrs[0].parse().unwrap()).is_ok());
        let message = start_udp(&mut host, "0", &addrs[0], &list(&addrs), "sandbox").unwrap();
        assert!(message.starts_with("Bac à sable en ligne"), "{message}");
        assert!(host.game().unwrap().as_sandbox().is_some());
    }

    /// Conduit les hôtes jusqu'à ce que tous soient arrêtés (l'image ne dure rien : seule la
    /// poignée de main avance, en temps réel).
    fn until_stopped(hosts: &mut [Host]) {
        for _ in 0..5_000 {
            for host in hosts.iter_mut() {
                host.update(1.0 / 60.0, sb_sim::StepInput::default).unwrap();
            }
            if hosts.iter().all(|host| !host.online_active()) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        panic!("the hosts never refused each other");
    }

    /// Deux hôtes lancés par `start` sur `count` adresses libres. Un port sondé peut être repris par
    /// un autre test avant d'être lié : cinq essais, chacun avec des ports et des hôtes neufs.
    fn two_started(
        count: usize,
        start: impl Fn(&mut [Host; 2], &[String]) -> Result<(), String>,
    ) -> [Host; 2] {
        let mut last = String::new();
        for _ in 0..5 {
            let mut hosts = [Host::default(), Host::default()];
            match start(&mut hosts, &free_addrs(count)) {
                Ok(()) => return hosts,
                Err(message) => last = message,
            }
        }
        panic!("{last}");
    }

    // Deux machines qui ne lancent pas le même jeu : refus des deux côtés, avec les deux noms,
    // sans un pas joué ni enregistré, et une nouvelle partie locale peut démarrer.
    #[test]
    fn two_machines_with_two_games_both_refuse_clearly() {
        let mut hosts = two_started(2, |hosts, addrs| {
            for (slot, game) in ["", "sandbox"].into_iter().enumerate() {
                let text = slot.to_string();
                start_udp(&mut hosts[slot], &text, &addrs[slot], &list(addrs), game)?;
            }
            Ok(())
        });
        until_stopped(&mut hosts);
        for (slot, host) in hosts.iter_mut().enumerate() {
            let text = host.failure().unwrap().to_owned();
            assert!(
                text.contains(&format!("J{}", 2 - slot))
                    && text.contains("Last Stand")
                    && text.contains("bac à sable"),
                "{text}"
            );
            assert_eq!(sb_sim::MiniGame::step(host.game().unwrap()), 0);
            assert_eq!(host.online_confirmed_steps(), 0);
            assert!(host.recording_refusal().is_some());
        }
    }

    // Un groupe de 3 dont J3 a une version des règles en arrière : refus sur les trois machines avant
    // le premier pas, avec le texte du groupe.
    #[test]
    fn a_group_with_another_version_is_refused_everywhere() {
        let older = |header: &Header| MatchCard {
            sim_version: sb_sim::SIM_VERSION - 1,
            ..match_card(header)
        };
        let mut hosts = [Host::default(), Host::default(), Host::default()];
        // Un port sondé peut être repris par un autre test : cinq essais.
        let loops = (0..5)
            .find_map(|_| {
                let addrs = free_addrs(3);
                (0..3)
                    .map(|slot| {
                        let args =
                            RoomUdpArgs::parse(&slot.to_string(), &addrs[slot], &list(&addrs))?;
                        if slot == 2 {
                            launch_udp_with(
                                &args,
                                GameSetup::LastStand {
                                    arena: sb_sim::LastStandArenaId::Flat,
                                },
                                ROOM_SEED,
                                Meeting::First,
                                older,
                            )
                        } else {
                            launch_udp(
                                &args,
                                GameSetup::LastStand {
                                    arena: sb_sim::LastStandArenaId::Flat,
                                },
                            )
                        }
                    })
                    .collect::<Result<Vec<_>, _>>()
                    .ok()
            })
            .expect("three free ports");
        for (host, online) in hosts.iter_mut().zip(loops) {
            assert!(!host.online_refused(), "offline");
            host.start_online(online).unwrap();
            assert!(!host.online_refused(), "synchronizing");
        }
        until_stopped(&mut hosts);
        for (host, who) in hosts.iter().zip([
            "J3 n'a pas la même version du jeu",
            "J3 n'a pas la même version du jeu",
            "pas la même version du jeu",
        ]) {
            let text = host.failure().unwrap();
            assert!(text.contains(who), "{text}");
            assert!(!text.contains("adversaire"), "{text}");
            assert_eq!(sb_sim::MiniGame::step(host.game().unwrap()), 0);
            assert!(host.online_refused());
        }
    }

    /// Le protocole de la 0.1.3, d'avant la revanche.
    const BEFORE_THE_REMATCH: u8 = 1;

    /// Entre une machine à jour et une 0.1.3 : le port par lequel chacune joint l'autre. La carte de
    /// l'ancienne arrive avec le protocole 1, celle de la machine à jour avec un autre que le sien.
    struct OldLink {
        middle: std::net::UdpSocket,
        new: std::net::SocketAddr,
        old: std::net::SocketAddr,
    }

    impl OldLink {
        fn between(new: &str, old: &str) -> Self {
            let middle = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
            middle.set_nonblocking(true).unwrap();
            Self {
                middle,
                new: new.parse().unwrap(),
                old: old.parse().unwrap(),
            }
        }

        fn addr(&self) -> String {
            self.middle.local_addr().unwrap().to_string()
        }

        fn forward(&self) {
            const MAGIC: &[u8] = b"SB-ROOM";
            let mut buffer = [0; 2048];
            // Une erreur : plus rien à lire, ou un bout qui a fermé son port.
            while let Ok((length, from)) = self.middle.recv_from(&mut buffer) {
                let packet = &mut buffer[..length];
                let (to, protocol) = if from == self.old {
                    (self.new, BEFORE_THE_REMATCH)
                } else {
                    (self.old, PROTOCOL + 1)
                };
                if packet.starts_with(MAGIC) {
                    assert_eq!(packet[MAGIC.len()], PROTOCOL);
                    packet[MAGIC.len()] = protocol;
                }
                let _ = self.middle.send_to(packet, to);
            }
        }
    }

    // Spec 008, critère 31 bis : la 0.1.3 a les mêmes règles que la revanche, mais ne vote jamais.
    // Mêmes règles, même jeu, même graine : le protocole seul la refuse, des deux côtés, avant le
    // premier pas. Le texte parle de la version du jeu, sans numéro de règles, qui serait le même.
    #[test]
    fn a_game_of_protocol_1_is_refused_on_both_sides() {
        for count in [2, 3] {
            let old = count - 1;
            // Un port sondé peut être repris par un autre test : cinq essais.
            let (links, loops) = (0..5)
                .find_map(|_| {
                    let addrs = free_addrs(count);
                    let links: Vec<OldLink> = addrs[..old]
                        .iter()
                        .map(|new| OldLink::between(new, &addrs[old]))
                        .collect();
                    let launch = |slot: usize| {
                        let mut seen = addrs.clone();
                        if slot == old {
                            for (addr, link) in seen.iter_mut().zip(&links) {
                                *addr = link.addr();
                            }
                        } else {
                            seen[old] = links[slot].addr();
                        }
                        let slot_text = slot.to_string();
                        if count == 2 {
                            let args =
                                duel::UdpArgs::parse(&slot_text, &seen[slot], &seen[1 - slot])?;
                            return duel::launch_udp(args, sb_sim::SabreArenaId::Flat);
                        }
                        let args = RoomUdpArgs::parse(&slot_text, &seen[slot], &list(&seen))?;
                        let arena = sb_sim::LastStandArenaId::Flat;
                        launch_udp(&args, GameSetup::LastStand { arena })
                    };
                    let loops = (0..count).map(launch).collect::<Result<Vec<_>, _>>().ok()?;
                    Some((links, loops))
                })
                .expect("free ports");
            let mut hosts: Vec<Host> = loops
                .into_iter()
                .map(|online| {
                    let mut host = Host::default();
                    host.start_online(online).unwrap();
                    host
                })
                .collect();
            for _ in 0..5_000 {
                for host in &mut hosts {
                    host.update(1.0 / 60.0, sb_sim::StepInput::default).unwrap();
                }
                links.iter().for_each(OldLink::forward);
                if hosts.iter().all(|host| !host.online_active()) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            for (slot, host) in hosts.iter_mut().enumerate() {
                let text = host.failure().expect("refused").to_owned();
                let expected = match (count, slot == old) {
                    (2, _) => {
                        "Duel refusé : ton adversaire n'a pas la même version du jeu que toi."
                    }
                    (_, false) => "Partie en ligne refusée : J3 n'a pas la même version du jeu.",
                    (_, true) => "pas la même version du jeu.",
                };
                assert!(text.contains(expected), "{count}, slot {slot}: {text}");
                assert!(!text.contains("règles"), "{text}");
                assert!(!text.contains(&sb_sim::SIM_VERSION.to_string()), "{text}");
                assert!(host.online_refused());
                assert_eq!(sb_sim::MiniGame::step(host.game().unwrap()), 0);
                assert_eq!(host.online_confirmed_steps(), 0);
                assert_eq!(host.rematch_state(), crate::host::RematchState::Off);
                assert!(!host.accept_rematch());
            }
        }
    }

    /// Un faux Steam dont le relais est un socket UDP, qui lit les cartes comme celui de Steam.
    struct UdpSteam {
        id: PeerId,
        socket: RefCell<Option<UdpPeerSocket>>,
    }

    impl RoomSide for UdpSteam {
        fn local_id(&self) -> PeerId {
            self.id
        }

        fn session(
            &self,
            game: Game,
            pairing: &RoomPairing,
            card: MatchCard,
            meeting: Meeting,
        ) -> Result<Session<Game>, String> {
            let socket = self.socket.take().ok_or("socket already taken")?;
            let slot = pairing.local_slot;
            card_session(game, slot, &pairing.peers, socket, card, meeting)
        }
    }

    /// `players` faux Steam reliés par UDP et leurs identifiants, par emplacement. Les ports sont
    /// ceux du système, gardés d'un bout à l'autre.
    fn udp_linked(players: usize) -> (Vec<PeerId>, Vec<UdpSteam>) {
        let ids: Vec<PeerId> = (1..=players as u64).map(id).collect();
        let mut sockets: Vec<UdpPeerSocket> = (0..players)
            .map(|_| UdpPeerSocket::bind("127.0.0.1:0".parse().unwrap()).unwrap())
            .collect();
        let addresses: Vec<SocketAddr> = sockets.iter().map(|s| s.local_addr().unwrap()).collect();
        for (slot, socket) in sockets.iter_mut().enumerate() {
            for other in (0..players).filter(|&other| other != slot) {
                socket.add_peer(ids[other], addresses[other]).unwrap();
            }
        }
        let steams = ids.iter().zip(sockets).map(|(&id, socket)| UdpSteam {
            id,
            socket: RefCell::new(Some(socket)),
        });
        (ids.clone(), steams.collect())
    }

    fn id_text(ids: &[PeerId]) -> String {
        let ids: Vec<String> = ids.iter().map(|id| id.0.to_string()).collect();
        ids.join(",")
    }

    // Spec 016, critère 18 : à 2, à 3 et à 8, le dernier joueur sur une autre arène. Refus partout avant
    // le premier pas, avec les noms des joueurs et des deux arènes.
    #[test]
    fn two_arenas_never_enter_a_steam_room() {
        const FIX: &str = "Choisis la même arène sur tous les PC, puis relance la partie.";
        for players in [2, 3, 8] {
            let (ids, steams) = udp_linked(players);
            let last = players - 1;
            let mut hosts: Vec<Host> = (0..players).map(|_| Host::default()).collect();
            for (slot, steam) in steams.into_iter().enumerate() {
                let arena = i64::from(slot == last);
                let texts = [&id_text(&ids), "", ""];
                let started = read_and_start(&mut hosts[slot], texts, arena, || Ok(steam)).unwrap();
                assert_eq!(started.arena.map(i64::from), Some(arena));
            }
            until_stopped(&mut hosts);
            for (slot, host) in hosts.iter().enumerate() {
                let text = host.failure().unwrap();
                if slot == last {
                    // Il s'arrête dès le premier refus reçu : un ou plusieurs noms, jamais le sien.
                    let who = text
                        .strip_prefix("Partie en ligne refusée : ")
                        .and_then(|text| {
                            text.strip_suffix(&format!(
                                " sur l'arène plate, tu joues sur Le Toit suspendu. {FIX}"
                            ))
                        })
                        .unwrap_or_else(|| panic!("{text}"));
                    let names = who
                        .strip_suffix(" joue")
                        .or_else(|| who.strip_suffix(" jouent"))
                        .unwrap_or_else(|| panic!("{text}"));
                    let names: Vec<&str> =
                        names.split(", ").flat_map(|n| n.split(" et ")).collect();
                    assert_eq!(names.len() > 1, who.ends_with(" jouent"), "{text}");
                    assert!(names.is_sorted(), "{text}");
                    for name in names {
                        let others = 1..players;
                        assert!(
                            others.into_iter().any(|n| name == format!("J{n}")),
                            "{text}"
                        );
                    }
                } else {
                    assert_eq!(
                        text,
                        format!(
                            "Partie en ligne refusée : J{players} joue sur Le Toit suspendu, tu \
                             joues sur l'arène plate. {FIX}"
                        )
                    );
                }
                assert_eq!(sb_sim::MiniGame::step(host.game().unwrap()), 0);
                assert_eq!(host.online_confirmed_steps(), 0);
                assert!(host.online_refused());
            }
        }
    }

    /// La machine `me` d'un `FakeRelay`.
    struct QueuedSteam {
        relay: Rc<FakeRelay>,
        me: usize,
    }

    impl RoomSide for QueuedSteam {
        fn local_id(&self) -> PeerId {
            self.relay.id(self.me)
        }

        fn session(
            &self,
            game: Game,
            pairing: &RoomPairing,
            card: MatchCard,
            meeting: Meeting,
        ) -> Result<Session<Game>, String> {
            let socket = self.relay.open(self.me);
            let slot = pairing.local_slot;
            card_session(game, slot, &pairing.peers, socket, card, meeting)
        }
    }

    // Spec 016, critère 18 : comme `a_duel_starts_again_after_a_refusal`, à 3 : J1 s'était trompé
    // d'arène. `order` : qui relance le premier, le deuxième, le dernier.
    #[test]
    fn a_room_starts_again_after_a_refusal() {
        for order in [[0, 1, 2], [2, 1, 0]] {
            let ids: Vec<PeerId> = (1..=3).map(id).collect();
            let relay = Rc::new(FakeRelay::new(&ids));
            let mut hosts: Vec<Host> = (0..3).map(|_| Host::default()).collect();
            let launch = |hosts: &mut [Host], me: usize, arena: i64| {
                let steam = QueuedSteam {
                    relay: relay.clone(),
                    me,
                };
                hosts[me] = Host::default();
                let texts = [&id_text(&ids), "", ""];
                read_and_start(&mut hosts[me], texts, arena, || Ok(steam)).unwrap();
            };
            for me in 0..3 {
                launch(&mut hosts, me, i64::from(me != 0));
            }
            let refused = |hosts: &[Host]| hosts.iter().filter(|h| h.online_refused()).count();
            relay.run(&mut hosts, &[0], |_| {
                relay.waiting(1) > 0 && relay.waiting(2) > 0
            });
            relay.run(&mut hosts, &[1, 2], |hosts| refused(hosts) == 2);
            relay.run(&mut hosts, &[0], |hosts| refused(hosts) == 3);
            // Plus que ce qu'un seul appel lit.
            for me in [1, 2] {
                assert!(relay.waiting(me) > 0, "the cards of the refused game");
                relay.repeat_last(me, 200);
            }

            for (rank, &me) in order.iter().enumerate() {
                launch(&mut hosts, me, 1);
                if let Some(&next) = order.get(rank + 1) {
                    let before = relay.waiting(next);
                    let done = |_: &[Host]| relay.waiting(next) > before + 1;
                    relay.run(&mut hosts, &order[..=rank], done);
                }
            }
            relay.run(&mut hosts, &[0, 1, 2], |hosts| {
                hosts
                    .iter()
                    .all(|h| h.failure().is_some() || h.online_confirmed_steps() > 60)
            });
            for host in &hosts {
                assert_eq!(host.failure(), None, "{order:?}");
                assert_eq!(host.arena_number(), LastStandArenaId::HangingRoof as u8);
            }
        }
    }

    // Spec 008, critère 31 bis, et spec 016 : la revanche à 3 par Steam (`play_a_rematch`).
    #[test]
    fn a_room_rematch_keeps_the_arena_despite_the_old_cards() {
        let _place = crate::host::place_for_tests();
        let ids: Vec<PeerId> = (1..=3).map(id).collect();
        let relay = Rc::new(FakeRelay::new(&ids));
        let mut hosts: Vec<Host> = (0..3).map(|_| Host::default()).collect();
        let roof = LastStandArenaId::HangingRoof as u8;
        let launch = |host: &mut Host, me: usize, arena: u8| {
            let steam = QueuedSteam {
                relay: relay.clone(),
                me,
            };
            let texts = [&id_text(&ids), "", ""];
            read_and_start(host, texts, i64::from(arena), || Ok(steam)).map(|_| ())
        };
        let seed = RoomPairing::new(ids[0], &ids).unwrap().seed;
        relay.play_a_rematch(&mut hosts, launch, [roof, 0], seed);
    }

    // Spec 016, critère 18 : trois machines sur la même arène, cartes comprises. Mêmes pas
    // confirmés, et chaque replay nomme l'arène et se rejoue à l'identique.
    #[test]
    fn three_machines_on_the_same_arena_play_it_and_record_it() {
        for arena in LastStandArenaId::ALL {
            let setup = GameSetup::LastStand { arena };
            let (ids, steams) = udp_linked(3);
            let mut loops: Vec<OnlineLoop<Game>> = steams
                .iter()
                .map(|steam| {
                    let (mut online, _) = launch_steam(steam, &ids, setup).unwrap();
                    online.keep_confirmed(true);
                    online
                })
                .collect();
            let start = std::time::Instant::now();
            while loops.iter().any(|online| online.confirmed_step() < 300) {
                for (slot, online) in loops.iter_mut().enumerate() {
                    let input = || {
                        let mut input = sb_sim::StepInput::default();
                        input.direction.horizontal =
                            [sb_sim::Horizontal::Right, sb_sim::Horizontal::Left][slot % 2];
                        input
                    };
                    online.run_frame(1.0 / 60.0, input).unwrap();
                    assert!(!online.status().is_final(), "{:?}", online.status());
                }
                assert!(start.elapsed().as_secs() < 30, "stuck on {arena:?}");
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            let confirmed: Vec<_> = loops.iter_mut().map(OnlineLoop::take_confirmed).collect();
            for (online, own) in loops.iter().zip(&confirmed) {
                assert_eq!(own[..300], confirmed[0][..300], "{arena:?}");
                let game = online.game().and_then(Game::as_last_stand).unwrap();
                assert_eq!(game.arena_id(), arena);
                let bytes = online.recording().unwrap().replay().unwrap().to_bytes();
                let run = sb_replay::verify_replay(&bytes, sb_replay::Limits::UNLIMITED).unwrap();
                assert_eq!(run.header.game, setup);
                assert_eq!(run.steps as usize, own.len());
                assert_eq!(run.final_state, own.last().unwrap().checksum);
            }
        }
    }

    // Spec 016, critère 18 : un numéro que le jeu n'a pas, ou une arène demandée au bac à sable, est
    // refusé avant Steam ; la partie locale continue.
    #[test]
    fn an_unknown_arena_is_refused_before_steam() {
        assert_eq!(room_setup("", 0), room_game(""));
        assert_eq!(room_setup("sandbox", 0), room_game("sandbox"));
        assert_eq!(
            room_setup("", 1),
            Ok(GameSetup::LastStand {
                arena: LastStandArenaId::HangingRoof
            })
        );
        let mut host = Host::default();
        assert!(host.start(crate::host::Start::sabre()));
        let epoch = host.epoch();
        let ids = id_text(&[id(1), id(2)]);
        let cases = [2, 15, 16, 256, -1, i64::MAX, i64::MIN]
            .map(|arena| ("", arena, "à Last Stand"))
            .into_iter()
            .chain([("sandbox", 1, "au bac à sable")]);
        for (game, arena, place) in cases {
            for ids in ["", &ids] {
                let error = read_and_start::<UdpSteam>(&mut host, [ids, "", game], arena, || {
                    panic!("Steam is not opened for arena {arena}")
                })
                .unwrap_err();
                assert_eq!(
                    error,
                    format!(
                        "cette arène n'existe pas {place}. Choisis une autre arène, puis relance \
                         la partie."
                    )
                );
            }
        }
        // Le vrai lancement, avec ou sans la feature `steam` : refusé pour l'arène, sans ouvrir Steam.
        let error = start_steam(&mut host, &ids, "", "", 2).unwrap_err();
        assert!(
            error.starts_with("cette arène n'existe pas à Last Stand."),
            "{error}"
        );
        assert!(!host.is_online() && host.lp().is_some());
        assert_eq!(host.epoch(), epoch);
    }

    // Même adresse, même jeu, mais une liste de 2 joueurs contre une de 3 : le nombre est dit.
    #[test]
    fn two_machines_with_two_lists_both_refuse_clearly() {
        let mut hosts = two_started(3, |hosts, addrs| {
            start_udp(&mut hosts[0], "0", &addrs[0], &list(&addrs[..2]), "")?;
            start_udp(&mut hosts[1], "1", &addrs[1], &list(addrs), "")?;
            Ok(())
        });
        until_stopped(&mut hosts);
        for host in &hosts {
            let text = host.failure().unwrap();
            assert!(
                text.contains("2 joueurs") && text.contains("3 joueurs"),
                "{text}"
            );
        }
    }
}
