//! Vérifications à la main du transport Steam (spec 003, critère 56 ; ADR 0012). Aucune n'est
//! lancée par `cargo test` ni par la CI : chacune est `#[ignore]` et demande Steam, un compte
//! connecté, parfois deux PC. Aucune tâche ne les déclare vérifiées : seul Tom (puis Tom et
//! Hugo) les passe et note le résultat.
//!
//! Une vérification à la fois, toujours avec son filtre : lancées ensemble, elles initialiseraient
//! Steam plusieurs fois dans le même processus et la première à finir le fermerait sous les
//! autres. Le refus de la demande de session d'un tiers n'a pas de vérification ici (il faudrait
//! un troisième compte).
//!
//! Compilées seulement avec la feature `steam`. Identifiant d'application : 480 (Spacewar),
//! sans fichier `steam_appid.txt`. Aucun identifiant de joueur n'est écrit ici : celui du pair
//! vient de la variable d'environnement `SB_STEAM_PEER` (duel), la liste du groupe de
//! `SB_STEAM_IDS` (groupe de 2 à 8, spec 006).
//!
//! La bibliothèque Steam (`steam_api64.dll`, `libsteam_api.so`) est trouvée par `cargo test`
//! dans le dossier de build de `steamworks-sys` : aucune copie à faire pour ces tests.

#![cfg(feature = "steam")]

mod common;

use std::time::{Duration, Instant};

use common::sync::{delayed, straight_sums};
use common::{DRAWN_SEED, drawn_inputs};
use sb_net::transport::pairing::{RoomPairing, parse_id_list};
use sb_net::transport::steam::{SteamClient, SteamError, SteamPairing};
use sb_net::{DuelSession, DuelSettings, INPUT_DELAY, MAX_PREDICTION, PeerId, SessionStatus};
use sb_sim::{ArenaId, Sabre, Sandbox};

/// Confirmed steps checked by the duel between two PCs: 10 seconds of play.
const CHECKED_STEPS: usize = 600;

/// Real time after which the duel between two PCs is declared stuck: the handshake through the
/// relay can take several seconds.
const DEADLINE: Duration = Duration::from_secs(120);

const FRAME: Duration = Duration::from_micros(16_667);

/// Time each PC goes on exchanging after its last checked step, so that the other one gets
/// its last inputs too.
const LINGER: Duration = Duration::from_secs(5);

/// À la main, Steam lancé et connecté (critère 56) : Steam s'initialise sous l'identifiant 480
/// et donne l'identifiant Steam 64 bits du joueur, à donner à l'autre joueur.
///
/// ```text
/// cargo test -p sb_net --features steam --test steam_by_hand -- --ignored --nocapture a_la_main_steam_lance_donne_l_identifiant_du_joueur
/// ```
#[test]
#[ignore = "à la main : Steam lancé et connecté"]
fn a_la_main_steam_lance_donne_l_identifiant_du_joueur() {
    let steam = SteamClient::init().unwrap_or_else(|error| panic!("{error}"));
    let local = steam.local_id();
    assert_ne!(local, PeerId(0));
    println!(
        "Steam initialized for app 480; local Steam identifier: {}",
        local.0
    );
}

/// À la main, Steam fermé (critère 54, cas limite « Steam non lancé ») : l'initialisation rend
/// une erreur lisible, sans panique. Fermer Steam d'abord (y compris dans la zone de
/// notification) ; sinon le test échoue en le disant.
///
/// ```text
/// cargo test -p sb_net --features steam --test steam_by_hand -- --ignored --nocapture a_la_main_steam_ferme_rend_une_erreur_lisible
/// ```
#[test]
#[ignore = "à la main : Steam fermé"]
fn a_la_main_steam_ferme_rend_une_erreur_lisible() {
    match SteamClient::init() {
        Ok(steam) => panic!(
            "Steam is running (local identifier {}): close it, then run this test again",
            steam.local_id().0
        ),
        Err(error) => {
            println!("{error}");
            assert!(
                matches!(error, SteamError::NotRunning(_)),
                "expected NotRunning, got {error:?}"
            );
            assert!(error.to_string().starts_with("Steam is not running"));
        }
    }
}

/// À la main, deux PC avec Steam lancé et deux comptes différents (critères 54 et 56) : un
/// Sabre sous `DuelSession` par le relais Steam, jusqu'à `CHECKED_STEPS` pas confirmés. Chaque
/// PC joue les entrées tirées de son emplacement ; comme les deux PC connaissent la table
/// entière, chacun vérifie seul que ses pas confirmés ont les entrées attendues et les sommes
/// d'une partie jouée d'une traite. Les deux affichent la somme du dernier pas vérifié : elle
/// doit être la même sur les deux PC.
///
/// Sur chaque PC, avec l'identifiant Steam de l'autre (donné par le test précédent) :
///
/// ```text
/// SB_STEAM_PEER=<identifiant Steam 64 bits de l'autre PC> cargo test -p sb_net --features steam --release --test steam_by_hand -- --ignored --nocapture a_la_main_duel_steam_entre_deux_pc
/// ```
///
/// Sous PowerShell : `$env:SB_STEAM_PEER="<identifiant>"; cargo test ...` (même suite).
#[test]
#[ignore = "à la main : deux PC, Steam lancé sur chacun, SB_STEAM_PEER"]
fn a_la_main_duel_steam_entre_deux_pc() {
    let peer = std::env::var("SB_STEAM_PEER")
        .ok()
        .and_then(|text| text.trim().parse::<u64>().ok())
        .map(PeerId)
        .expect("SB_STEAM_PEER: the 64-bit Steam identifier of the other PC");
    let steam = SteamClient::init().unwrap_or_else(|error| panic!("{error}"));
    let local = steam.local_id();
    let pairing = SteamPairing::new(local, peer).expect("the peer is not the local player");
    println!(
        "local {} in slot {}, peer {} in slot {}, seed {:#x}",
        local.0, pairing.local_slot, peer.0, pairing.peer.0, pairing.seed
    );

    let steps = CHECKED_STEPS + MAX_PREDICTION + INPUT_DELAY + 1;
    let inputs = drawn_inputs(DRAWN_SEED, 2, steps);
    let expected = delayed(&inputs, INPUT_DELAY);
    let sums = straight_sums(&mut Sabre::new(2, pairing.seed), &expected);
    let socket = steam.socket(peer).unwrap_or_else(|error| panic!("{error}"));
    let mut session = DuelSession::new(
        Sabre::new(2, pairing.seed),
        2,
        pairing.local_slot,
        &[pairing.peer],
        socket,
        DuelSettings::default(),
    )
    .unwrap_or_else(|error| panic!("{error:?}"));

    let start = Instant::now();
    let mut taken = 0;
    let mut confirmed = Vec::new();
    let mut replayed = 0;
    while confirmed.len() < CHECKED_STEPS {
        assert!(
            start.elapsed() < DEADLINE,
            "stuck after {:?}: {:?}, {} confirmed steps",
            start.elapsed(),
            session.status(),
            confirmed.len()
        );
        match session.status() {
            SessionStatus::Disconnected { .. }
            | SessionStatus::Desynchronized
            | SessionStatus::Failed => panic!("the duel stopped: {:?}", session.status()),
            _ => {}
        }
        std::thread::sleep(FRAME * (1 + session.skip_frames()));
        let input = inputs[taken.min(inputs.len() - 1)][pairing.local_slot];
        let advance = session
            .advance(input)
            .unwrap_or_else(|error| panic!("{error:?}"));
        taken += usize::from(advance.input_taken);
        replayed += advance.replayed;
        confirmed.extend(session.take_confirmed());
    }
    // L'autre PC peut attendre encore les dernières entrées d'ici : la session continue
    // d'échanger un moment avant de fermer.
    let linger = Instant::now();
    while linger.elapsed() < LINGER {
        session.poll();
        std::thread::sleep(FRAME);
    }

    for (index, step) in confirmed.iter().take(CHECKED_STEPS).enumerate() {
        assert_eq!(step.step as usize, index + 1);
        assert_eq!(step.inputs, expected[index], "inputs of step {}", step.step);
        assert_eq!(step.checksum, sums[index], "checksum of step {}", step.step);
    }
    println!(
        "{CHECKED_STEPS} confirmed steps in {:?}, {replayed} steps replayed, ping {:?} ms; \
         checksum of step {CHECKED_STEPS}: {:#018x} (the same on both PCs)",
        start.elapsed(),
        session.ping_ms(),
        sums[CHECKED_STEPS - 1]
    );
}

/// À la main, de 2 à 8 PC avec Steam lancé, un compte différent sur chacun (spec 006, tâche 9 ;
/// critère 39) : le bac à sable à N joueurs sous une session, par un seul socket Steam vers les
/// N − 1 autres (`SteamClient::room_socket`), jusqu'à `CHECKED_STEPS` pas confirmés. Même
/// contrôle que le duel ci-dessus : chaque PC vérifie seul ses pas confirmés, et tous affichent
/// la même somme du dernier pas vérifié. Réglages du duel (`DuelSettings::default()`) : une
/// déconnexion arrête le test.
///
/// Sur chaque PC, **la même liste** des identifiants Steam de tous les joueurs, le sien compris,
/// séparés par des virgules, dans n'importe quel ordre :
///
/// ```text
/// SB_STEAM_IDS=<id1>,<id2>,<id3> cargo test -p sb_net --features steam --release --test steam_by_hand -- --ignored --nocapture a_la_main_groupe_steam_entre_n_pc
/// ```
#[test]
#[ignore = "à la main : 2 à 8 PC, Steam lancé sur chacun, SB_STEAM_IDS"]
fn a_la_main_groupe_steam_entre_n_pc() {
    let ids = std::env::var("SB_STEAM_IDS")
        .expect("SB_STEAM_IDS: the 64-bit Steam identifiers of every player, separated by commas");
    let ids = parse_id_list(&ids).unwrap_or_else(|error| panic!("SB_STEAM_IDS: {error}"));
    let steam = SteamClient::init().unwrap_or_else(|error| panic!("{error}"));
    let local = steam.local_id();
    let room = RoomPairing::new(local, &ids).unwrap_or_else(|error| panic!("{error}"));
    let players = room.players();
    println!(
        "local {} in slot {} of {players}, seed {:#x}",
        local.0, room.local_slot, room.seed
    );

    let steps = CHECKED_STEPS + MAX_PREDICTION + INPUT_DELAY + 1;
    let inputs = drawn_inputs(DRAWN_SEED, players, steps);
    let expected = delayed(&inputs, INPUT_DELAY);
    let game = || Sandbox::new(players, room.seed, ArenaId::TestArena);
    let sums = straight_sums(&mut game(), &expected);
    let socket = steam
        .room_socket(&room)
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(socket.peers().len(), players - 1);
    let mut session = DuelSession::new(
        game(),
        players,
        room.local_slot,
        &room.peers,
        socket,
        DuelSettings::default(),
    )
    .unwrap_or_else(|error| panic!("{error:?}"));

    let start = Instant::now();
    let mut taken = 0;
    let mut confirmed = Vec::new();
    let mut replayed = 0;
    while confirmed.len() < CHECKED_STEPS {
        assert!(
            start.elapsed() < DEADLINE,
            "stuck after {:?}: {:?}, {} confirmed steps",
            start.elapsed(),
            session.status(),
            confirmed.len()
        );
        match session.status() {
            SessionStatus::Disconnected { .. }
            | SessionStatus::Desynchronized
            | SessionStatus::Failed => panic!("the group stopped: {:?}", session.status()),
            _ => {}
        }
        std::thread::sleep(FRAME * (1 + session.skip_frames()));
        let input = inputs[taken.min(inputs.len() - 1)][room.local_slot];
        let advance = session
            .advance(input)
            .unwrap_or_else(|error| panic!("{error:?}"));
        taken += usize::from(advance.input_taken);
        replayed += advance.replayed;
        confirmed.extend(session.take_confirmed());
    }
    let linger = Instant::now();
    while linger.elapsed() < LINGER {
        session.poll();
        std::thread::sleep(FRAME);
    }

    for (index, step) in confirmed.iter().take(CHECKED_STEPS).enumerate() {
        assert_eq!(step.step as usize, index + 1);
        assert_eq!(step.inputs, expected[index], "inputs of step {}", step.step);
        assert_eq!(step.checksum, sums[index], "checksum of step {}", step.step);
    }
    println!(
        "{CHECKED_STEPS} confirmed steps in {:?}, {replayed} steps replayed, ping {:?} ms; \
         checksum of step {CHECKED_STEPS}: {:#018x} (the same on every PC)",
        start.elapsed(),
        session.ping_ms(),
        sums[CHECKED_STEPS - 1]
    );
}
