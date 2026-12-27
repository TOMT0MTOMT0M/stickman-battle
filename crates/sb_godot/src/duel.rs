//! Lancement d'un duel en UDP depuis les arguments de la ligne de commande (spec 003, critère
//! 45, tâche 12b). Godot lit `--duel=udp --slot=<0|1> --local=<adresse:port> --peer=<adresse:port>`
//! et passe les textes tels quels : tout ce qui décide (validité, graine, réglages, jeu) est
//! ici, et rien n'est modifié tant que tout n'est pas valide (pas de duel à moitié lancé).
//!
//! Les deux bouts doivent avoir les mêmes réglages de session et la même graine (GGRS ne le
//! vérifie pas) : ils sont écrits ici, dans le pont, pas dans les arguments. Ils doivent aussi
//! avoir la même version du jeu : chaque socket exige la carte de la partie (`match_card`), et deux
//! machines qui diffèrent sont refusées des deux côtés avant le premier pas (critère 58).

use std::net::SocketAddr;

use sb_net::transport::card::{CardSocket, MatchCard};
use sb_net::transport::udp::UdpPeerSocket;
use sb_net::{DuelSession, DuelSettings, PeerId};
use sb_replay::{DEFAULT_CHECKPOINT_INTERVAL, Game, GameSetup, Header};
use sb_sim::{SIM_VERSION, Sabre, SabreArenaId};

use crate::host::{Host, Shown, internal_refusal, note_detail};
use crate::match_end::end_step;
use crate::online_loop::{OnlineLoop, Relaunch};
use crate::online_texts::unknown_arena_text;
use crate::recording::Recording;
use crate::smoothing::Track;
use crate::view::vec_to_px;

/// Graine du duel en ligne : fixe, la même aux deux bouts (H, critère 45). Le Sabre n'a pas de
/// hasard de jeu à ce stade ; quand il en aura, la graine devra être échangée ou dérivée.
pub const DUEL_SEED: u64 = 0x5ab2_e003;

/// Réglages de session des deux bouts : ceux de l'ADR 0010, sans variante.
pub fn duel_settings() -> DuelSettings {
    DuelSettings::default()
}

/// En-tête du Sabre à 2 joueurs d'un duel en ligne sur `arena`, avec la graine `seed` : le même
/// pour l'UDP (toujours l'arène plate) et Steam (ADR 0012, point 4). Le replay porte cet en-tête,
/// donc l'arène.
pub fn sabre_header(seed: u64, arena: SabreArenaId) -> Header {
    Header {
        game: GameSetup::Sabre { arena },
        players: Sabre::PLAYERS as u8,
        seed,
        checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
    }
}

/// Ce que toutes les machines d'une partie doivent avoir en commun, d'après son en-tête : la carte
/// d'un duel comme celle d'un groupe (`room.rs`), en UDP comme par Steam.
///
/// L'arène est dans l'octet du jeu (`card_game`), que `sb_net` compare sans l'interpréter.
pub fn match_card(header: &Header) -> MatchCard {
    MatchCard {
        game: card_game(header.game),
        sim_version: SIM_VERSION,
        players: header.players,
        seed: header.seed,
    }
}

/// Première rencontre, ou revanche entre les mêmes joueurs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meeting {
    /// Une autre carte arrête la session avec son texte (critère 58).
    First,
    /// Les cartes viennent d'être comparées. Une machine en retard montre encore celle du match
    /// d'avant : le socket la jette, la session attend (`host/rematch.rs`).
    Rematch,
}

/// Part du numéro de l'arène dans l'octet du jeu d'une carte (spec 016, ADR 0025, point 5) : 16
/// numéros de jeu, puis 16 numéros d'arène. L'arène 15 est réservée à « Au hasard ».
const CARD_ARENA: u8 = 16;

/// L'octet du jeu d'une carte : numéro du jeu + 16 × numéro de l'arène. L'arène plate est 0 :
/// l'octet est alors le numéro du jeu, comme avant les arènes. Le numéro du jeu d'un replay, lui,
/// ne porte jamais l'arène. Seul lecteur : `split_card_game`.
fn card_game(game: GameSetup) -> u8 {
    let arena = match game {
        GameSetup::Sabre { arena } => arena as u8,
        GameSetup::LastStand { arena } => arena as u8,
        // Aucun choix d'arène en ligne pour ces jeux.
        GameSetup::Sandbox { .. } | GameSetup::Parkour { .. } | GameSetup::Hop => 0,
    };
    game.game_id() + CARD_ARENA * arena
}

/// L'inverse de `card_game`, pour tout octet : (numéro du jeu, numéro de l'arène). L'octet vient
/// de l'autre machine : les deux numéros peuvent être inconnus ici.
pub fn split_card_game(byte: u8) -> (u8, u8) {
    (byte % CARD_ARENA, byte / CARD_ARENA)
}

/// L'arène de numéro `number` du jeu `game`, lue par `from_number`, ou le refus à afficher.
pub fn read_arena<A>(
    number: i64,
    game: u8,
    from_number: impl FnOnce(u8) -> Option<A>,
) -> Result<A, String> {
    u8::try_from(number)
        .ok()
        .and_then(from_number)
        .ok_or_else(|| {
            note_detail(format!("game {game} has no arena {number}"));
            unknown_arena_text(game)
        })
}

/// Lectures de `discard_waiting` : 64 messages chacune au plus, soit plus d'une minute de cartes
/// de sept machines qui attendent.
const DISCARD_READS: usize = 64;

/// Jette ce qui attend déjà sur `socket`, avant sa carte : Steam peut garder les messages d'une
/// partie refusée, et une vieille carte ferait refuser la bonne partie. Rien n'est perdu d'une
/// machine lancée avant celle-ci : elle renvoie sa poignée de main, carte comprise, jusqu'à la
/// réponse. Une revanche passe aussi par ici : de la nouvelle partie, il ne peut attendre que des
/// demandes de poignée de main, puisque personne n'y entre en jeu avant nos réponses.
pub fn discard_waiting(socket: &mut impl CardSocket) {
    for _ in 0..DISCARD_READS {
        socket.receive_all_messages();
    }
}

/// La session d'un duel sur `socket`, UDP ou Steam : elle ne joue qu'avec une machine qui a la même
/// `card`, et s'arrête sur `NetError::OtherMatch` devant une autre (critère 58), sauf en revanche.
pub fn card_session(
    game: Game,
    local_slot: usize,
    peer: (usize, PeerId),
    mut socket: impl CardSocket,
    card: MatchCard,
    meeting: Meeting,
) -> Result<DuelSession<Game>, String> {
    discard_waiting(&mut socket);
    let check = socket.require_card(card);
    let mut session = DuelSession::new(
        game,
        Sabre::PLAYERS,
        local_slot,
        &[peer],
        socket,
        duel_settings(),
    )
    .map_err(internal_refusal)?;
    if meeting == Meeting::First {
        session.watch_match(check);
    }
    Ok(session)
}

/// Arguments d'un duel en UDP, lus et vérifiés.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UdpArgs {
    pub slot: usize,
    pub local: SocketAddr,
    pub peer: SocketAddr,
}

impl UdpArgs {
    /// Lit les trois textes. Chaque refus dit quel argument est en cause.
    pub fn parse(slot: &str, local: &str, peer: &str) -> Result<Self, String> {
        let slot = match slot.trim() {
            "0" => 0,
            "1" => 1,
            "" => return Err("il manque ton emplacement : 0 ou 1".to_owned()),
            other => return Err(format!("emplacement « {other} » : 0 ou 1 est attendu")),
        };
        let local = address("ton adresse", local)?;
        let peer = address("l'adresse de l'adversaire", peer)?;
        if local.is_ipv4() != peer.is_ipv4() {
            return Err(format!(
                "ton adresse ({local}) et celle de l'adversaire ({peer}) ne sont pas de la même \
                 famille (IPv4 ou IPv6)"
            ));
        }
        if local == peer {
            return Err(format!(
                "ton adresse et celle de l'adversaire sont la même ({local}) : chaque joueur a \
                 la sienne"
            ));
        }
        Ok(Self { slot, local, peer })
    }
}

/// Une adresse `ip:port` avec un port fixe : le port 0 (choisi par le système) ne pourrait pas
/// être donné à l'autre bout.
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
    // Spec 003, critère 45 et ADR 0010 point 4 : l'UDP sert aux deux fenêtres d'un PC, jamais
    // hors de la boucle locale. Cela ferme aussi une adresse locale 0.0.0.0.
    if !address.ip().is_loopback() {
        return Err(format!(
            "{name} « {text} » : seule la boucle locale (127.0.0.1 ou [::1]) est acceptée ici. \
             Entre deux PC, choisis « SABRE, duel à 2 » dans « JOUER EN LIGNE »."
        ));
    }
    Ok(address)
}

/// Le Sabre à 2 joueurs sous une session UDP, prêt à être confié à l'hôte. Le socket est lié ici :
/// un port pris donne une erreur et rien n'est gardé. La poignée de main commence au premier
/// appel de la boucle.
pub fn launch_udp(args: UdpArgs, arena: SabreArenaId) -> Result<OnlineLoop<Game>, String> {
    let first = launch_udp_with(args, arena, DUEL_SEED, Meeting::First, match_card)?;
    Ok(
        first.with_relaunch(Relaunch::new(DUEL_SEED, end_step, move |seed| {
            launch_udp_with(args, arena, seed, Meeting::Rematch, match_card)
        })),
    )
}

/// Un match de `launch_udp`, avec la carte que rend `card` : le jeu n'y passe que `match_card`. Les
/// tests y donnent celle d'une autre version ; privée, donc rien ne la règle dans le jeu livré.
fn launch_udp_with(
    args: UdpArgs,
    arena: SabreArenaId,
    seed: u64,
    meeting: Meeting,
    card: impl FnOnce(&Header) -> MatchCard,
) -> Result<OnlineLoop<Game>, String> {
    let header = sabre_header(seed, arena);
    let game = Game::from_header(&header).map_err(internal_refusal)?;
    let mut socket = UdpPeerSocket::bind(args.local).map_err(|error| {
        note_detail(format!("cannot bind {}: {error}", args.local));
        format!(
            "impossible d'utiliser l'adresse {} : le port est déjà pris, ou l'adresse n'est pas \
             sur ce PC. Change-la, puis relance.",
            args.local
        )
    })?;
    let remote_slot = 1 - args.slot;
    let peer = PeerId(remote_slot as u64);
    socket.add_peer(peer, args.peer).map_err(internal_refusal)?;
    let session = card_session(
        game,
        args.slot,
        (remote_slot, peer),
        socket,
        card(&header),
        meeting,
    )?;
    // L'enregistrement part avec la session, au pas 0 : il reçoit les pas confirmés dès le pas 1
    // (tâche 13), même celui d'avant une panique ou une erreur.
    let recording = Recording::new(header).map_err(internal_refusal)?;
    Ok(OnlineLoop::new(session)
        .with_duel_texts()
        .with_recording(recording)
        .with_smoothing(game_tracks))
}

/// Tout le lancement : lit les arguments, lie le socket, crée la session, puis seulement
/// confie le duel à l'hôte. Le message rendu est celui à afficher, succès ou refus ; en cas de
/// refus l'hôte n'a pas bougé (la partie locale continue) et aucun socket ne reste ouvert.
pub fn start_udp(host: &mut Host, slot: &str, local: &str, peer: &str) -> Result<String, String> {
    let args = UdpArgs::parse(slot, local, peer)?;
    if let Some(refusal) = host.online_refusal() {
        return Err(refusal);
    }
    let online = launch_udp(args, SabreArenaId::Flat)?;
    host.start_online(online)?;
    Ok(format!(
        "Duel en ligne (UDP) : emplacement {}, {} vers {}. Synchronisation en cours.",
        args.slot, args.local, args.peer
    ))
}

/// Où sont les joueurs du jeu affiché, pour le lissage (affichage seulement).
pub fn game_tracks(game: &Game) -> Vec<Track> {
    (0..game.player_count())
        .map(|slot| {
            let v = game.view(slot);
            Track {
                prev: vec_to_px(v.prev_pos),
                pos: vec_to_px(v.pos),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use sb_sim::{Horizontal, LastStandArenaId, MiniGame, StepInput};

    use super::*;

    const LOCAL: &str = "127.0.0.1:47001";
    const PEER: &str = "127.0.0.1:47002";

    fn refused(slot: &str, local: &str, peer: &str) -> String {
        UdpArgs::parse(slot, local, peer).expect_err("these arguments are invalid")
    }

    #[test]
    fn valid_arguments_are_read() {
        let args = UdpArgs::parse("1", LOCAL, PEER).unwrap();
        assert_eq!(args.slot, 1);
        assert_eq!(args.local, LOCAL.parse().unwrap());
        assert_eq!(args.peer, PEER.parse().unwrap());
        assert!(UdpArgs::parse("0", "[::1]:47001", "[::1]:47002").is_ok());
    }

    #[test]
    fn a_missing_or_invalid_argument_names_itself() {
        assert!(refused("", LOCAL, PEER).contains("ton emplacement"));
        assert!(refused("2", LOCAL, PEER).contains("« 2 »"));
        assert!(refused("-1", LOCAL, PEER).contains("emplacement « -1 »"));
        assert!(refused("a", LOCAL, PEER).contains("emplacement « a »"));
        assert!(refused("0", "", PEER).contains("ton adresse"));
        assert!(refused("0", "localhost", PEER).contains("ton adresse « localhost »"));
        assert!(refused("0", "127.0.0.1", PEER).contains("ton adresse"));
        assert!(refused("0", "127.0.0.1:99999", PEER).contains("ton adresse"));
        assert!(refused("0", LOCAL, "").contains("de l'adversaire"));
        assert!(refused("0", LOCAL, "nope:1").contains("de l'adversaire « nope:1 »"));
    }

    #[test]
    fn port_zero_and_mixed_families_and_the_same_address_are_refused() {
        assert!(refused("0", "127.0.0.1:0", PEER).contains("port"));
        assert!(refused("0", LOCAL, "127.0.0.1:0").contains("port"));
        assert!(refused("0", LOCAL, "[::1]:47002").contains("famille"));
        assert!(refused("0", "[::1]:47001", PEER).contains("famille"));
        assert!(refused("0", LOCAL, LOCAL).contains("sont la même"));
    }

    #[test]
    fn addresses_off_the_loopback_are_refused() {
        assert!(refused("0", "0.0.0.0:47001", PEER).contains("ton adresse « 0.0.0.0:47001 »"));
        assert!(
            refused("0", "192.168.1.5:47001", PEER)
                .contains("« SABRE, duel à 2 » dans « JOUER EN LIGNE »")
        );
        assert!(
            refused("0", LOCAL, "192.168.1.6:47002")
                .contains("de l'adversaire « 192.168.1.6:47002 »")
        );
        assert!(
            refused("0", LOCAL, "10.0.0.2:47002")
                .contains("« SABRE, duel à 2 » dans « JOUER EN LIGNE »")
        );
        assert!(refused("0", "[::]:47001", "[::1]:47002").contains("ton adresse"));
        assert!(refused("0", "[::1]:47001", "[fe80::1]:47002").contains("de l'adversaire"));
        assert!(UdpArgs::parse("0", "127.0.0.2:47001", "127.1.2.3:47002").is_ok());
    }

    #[test]
    fn a_taken_port_is_an_error_not_a_panic() {
        let taken = UdpPeerSocket::bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let local = taken.local_addr().unwrap();
        let args = UdpArgs {
            slot: 0,
            local,
            peer: free_addr().parse().unwrap(),
        };
        let error = launch_udp(args, SabreArenaId::Flat).expect_err("the port is taken");
        assert!(error.contains("déjà pris"), "{error}");
        assert!(error.contains(&local.to_string()), "{error}");
    }

    /// Une adresse de la boucle locale libre au moment de l'appel, donnée par le système.
    fn free_addr() -> String {
        let socket = UdpPeerSocket::bind("127.0.0.1:0".parse().unwrap()).unwrap();
        socket.local_addr().unwrap().to_string()
    }

    #[test]
    fn a_refused_launch_leaves_the_local_game_and_no_socket() {
        let mut host = Host::default();
        assert!(host.start(crate::host::Start::sabre()));
        let taken = UdpPeerSocket::bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let local = taken.local_addr().unwrap().to_string();
        let (mine, peer) = (free_addr(), free_addr());
        let epoch = host.epoch();
        for (slot, local, peer) in [
            ("2", mine.as_str(), peer.as_str()),
            ("0", "x", peer.as_str()),
            ("0", mine.as_str(), "[::1]:1"),
            ("0", "192.168.1.5:47001", peer.as_str()),
            ("0", local.as_str(), peer.as_str()),
        ] {
            assert!(start_udp(&mut host, slot, local, peer).is_err());
            assert!(!host.is_online());
            assert!(host.lp().is_some());
            assert_eq!(host.epoch(), epoch);
        }
        // Le port refusé est libre dès que le refus est rendu : rien n'est resté lié.
        drop(taken);
        let message = start_udp(&mut host, "0", &local, &peer).unwrap();
        assert!(message.contains("emplacement 0"), "{message}");
        assert!(host.is_online() && host.lp().is_none());
        // Pas de second duel pendant le premier, et pas de socket lié pour rien.
        let error = start_udp(&mut host, "1", &mine, &peer).unwrap_err();
        assert!(error.contains("déjà"), "{error}");
        assert!(UdpPeerSocket::bind(mine.parse().unwrap()).is_ok());
    }

    #[test]
    fn a_valid_launch_gives_a_synchronizing_sabre_in_the_asked_slot() {
        for slot in [0, 1] {
            let args = UdpArgs {
                slot,
                local: free_addr().parse().unwrap(),
                peer: free_addr().parse().unwrap(),
            };
            let online = launch_udp(args, SabreArenaId::Flat).unwrap();
            assert_eq!(online.local_slot(), Some(slot));
            assert!(online.game().and_then(Game::as_sabre).is_some());
        }
    }

    /// Deux duels en UDP reliés, chacun avec la carte de `cards`. Un port sondé peut être repris par
    /// un autre test avant d'être lié : cinq essais.
    fn two_duels(cards: [fn(&Header) -> MatchCard; 2]) -> [OnlineLoop<Game>; 2] {
        let mut last = String::new();
        for _ in 0..5 {
            let probes =
                [0, 1].map(|_| UdpPeerSocket::bind("127.0.0.1:0".parse().unwrap()).unwrap());
            let addresses = probes.each_ref().map(|socket| socket.local_addr().unwrap());
            drop(probes);
            let launch = |slot: usize| {
                let args = UdpArgs {
                    slot,
                    local: addresses[slot],
                    peer: addresses[1 - slot],
                };
                launch_udp_with(
                    args,
                    SabreArenaId::Flat,
                    DUEL_SEED,
                    Meeting::First,
                    cards[slot],
                )
            };
            match (launch(0), launch(1)) {
                (Ok(a), Ok(b)) => {
                    return [a, b].map(|mut online| {
                        online.keep_confirmed(true);
                        online
                    });
                }
                (Err(error), _) | (_, Err(error)) => last = error,
            }
        }
        panic!("{last}");
    }

    /// Conduit les deux duels jusqu'à `done`.
    fn run_until(loops: &mut [OnlineLoop<Game>; 2], done: impl Fn(&[OnlineLoop<Game>; 2]) -> bool) {
        let start = std::time::Instant::now();
        while !done(loops) {
            for (slot, online) in loops.iter_mut().enumerate() {
                online.run_frame(1.0 / 60.0, || walk(slot)).unwrap();
            }
            assert!(
                start.elapsed().as_secs() < 30,
                "stuck: {:?}",
                loops.each_ref().map(OnlineLoop::status)
            );
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    fn walk(slot: usize) -> StepInput {
        let mut input = StepInput::default();
        input.direction.horizontal = [Horizontal::Right, Horizontal::Left][slot];
        input
    }

    fn step(online: &OnlineLoop<Game>) -> u32 {
        online.game().map_or(0, MiniGame::step)
    }

    // Critère 58 : avec la même version, le duel démarre et les sommes sont égales.
    #[test]
    fn the_same_version_plays_the_same_udp_duel() {
        let mut loops = two_duels([match_card; 2]);
        run_until(&mut loops, |loops| {
            assert!(!loops.iter().any(OnlineLoop::refused));
            loops
                .iter()
                .all(|online| online.confirmed_step() >= 200 || online.status().is_final())
        });
        let confirmed = loops.each_mut().map(OnlineLoop::take_confirmed);
        let common = confirmed[0].len().min(confirmed[1].len());
        assert!(common >= 200, "only {common} common confirmed steps");
        assert_eq!(confirmed[0][..common], confirmed[1][..common]);
    }

    const EVERY_GAME: [(GameSetup, (u8, u8)); 7] = [
        (
            GameSetup::Sandbox {
                arena: sb_sim::ArenaId::TestArena,
            },
            (0, 0),
        ),
        (
            GameSetup::Sabre {
                arena: SabreArenaId::Flat,
            },
            (1, 0),
        ),
        (
            GameSetup::Sabre {
                arena: SabreArenaId::Ledges,
            },
            (1, 1),
        ),
        (
            GameSetup::LastStand {
                arena: LastStandArenaId::Flat,
            },
            (2, 0),
        ),
        (
            GameSetup::LastStand {
                arena: LastStandArenaId::HangingRoof,
            },
            (2, 1),
        ),
        (
            GameSetup::Parkour {
                course: sb_sim::CourseId::Test,
            },
            (3, 0),
        ),
        (GameSetup::Hop, (4, 0)),
    ];

    // Spec 016, critère 18 : l'octet du jeu d'une carte, dans les deux sens.
    #[test]
    fn the_card_byte_holds_the_game_and_the_arena() {
        let mut seen = Vec::new();
        for (game, (id, arena)) in EVERY_GAME {
            let byte = card_game(game);
            assert_eq!(byte, id + 16 * arena, "{game:?}");
            assert_eq!(split_card_game(byte), (id, arena), "{game:?}");
            assert_eq!(game.game_id(), id, "the game number of a replay: {game:?}");
            assert!(!seen.contains(&byte), "{game:?}");
            seen.push(byte);
        }
        for arena in SabreArenaId::ALL {
            let byte = card_game(GameSetup::Sabre { arena });
            assert_eq!(split_card_game(byte), (1, arena as u8));
            assert!((arena as u8) < 15, "15 is kept for a random arena");
        }
        for arena in LastStandArenaId::ALL {
            let byte = card_game(GameSetup::LastStand { arena });
            assert_eq!(split_card_game(byte), (2, arena as u8));
            assert!((arena as u8) < 15, "15 is kept for a random arena");
        }
        // Tout octet reçu se lit, sans panique.
        for byte in 0..=u8::MAX {
            let (game, arena) = split_card_game(byte);
            assert_eq!(game + 16 * arena, byte);
        }
    }

    // Une carte plate a les octets d'avant les arènes : le numéro du jeu, et rien d'autre ne change.
    #[test]
    fn a_flat_card_is_the_card_of_before() {
        for (game, (id, arena)) in EVERY_GAME {
            let header = Header {
                game,
                players: 2,
                seed: 77,
                checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
            };
            let before = MatchCard {
                game: id,
                sim_version: SIM_VERSION,
                players: 2,
                seed: 77,
            };
            assert_eq!(match_card(&header) == before, arena == 0, "{game:?}");
        }
    }

    /// La carte d'un jeu d'une version des règles en arrière.
    fn older(header: &Header) -> MatchCard {
        MatchCard {
            sim_version: SIM_VERSION - 1,
            ..match_card(header)
        }
    }

    // Critère 58 : refus des deux côtés avant le premier pas, chacun avec les deux versions.
    #[test]
    fn two_versions_never_enter_a_udp_duel() {
        let mut loops = two_duels([match_card, older]);
        run_until(&mut loops, |loops| {
            loops
                .iter()
                .all(|online| online.status().is_final() || step(online) >= 60)
        });
        assert_eq!(
            loops.each_ref().map(step),
            [0, 0],
            "steps played by two versions of the game: {:?}",
            loops.each_ref().map(OnlineLoop::status)
        );
        assert_eq!(loops.each_ref().map(OnlineLoop::refused), [true; 2]);
        let text = |there: u32, here: u32| {
            format!(
                "Duel refusé : ton adversaire a les règles {there}, toi les {here}. \
                 Mets le jeu à jour sur les deux PC, puis relance le duel."
            )
        };
        assert_eq!(
            loops
                .each_ref()
                .map(|online| online.failure().map(str::to_owned)),
            [
                Some(text(SIM_VERSION - 1, SIM_VERSION)),
                Some(text(SIM_VERSION, SIM_VERSION - 1)),
            ]
        );
    }
}
