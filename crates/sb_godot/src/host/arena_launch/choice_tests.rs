//! Le choix de l'arène en local et « Au hasard » (spec 016, critère 19).

use sb_replay::Header;
use sb_sim::{Direction, Horizontal, MiniGame, StepInput, Vertical};

use super::*;

const STEP: f64 = 1.0 / 60.0;

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("sb_godot-choice-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Le joueur 1 va et vient, saute et frappe.
fn input_at(step: u32) -> StepInput {
    let press = |every| sb_sim::Button {
        held: step.is_multiple_of(every),
        pressed: step.is_multiple_of(every),
    };
    StepInput {
        direction: Direction {
            horizontal: if (step / 40).is_multiple_of(2) {
                Horizontal::Right
            } else {
                Horizontal::Left
            },
            vertical: Vertical::None,
        },
        jump: press(25),
        action: press(31),
        ..StepInput::default()
    }
}

/// Joue `steps` pas et rend la somme de contrôle après chacun.
fn play(host: &mut Host, steps: u32) -> Vec<u64> {
    (0..steps)
        .map(|step| {
            host.update(STEP, || input_at(step)).unwrap();
            host.game().unwrap().checksum()
        })
        .collect()
}

fn replay_bytes(host: &Host) -> Vec<u8> {
    host.recording().unwrap().replay().unwrap().to_bytes()
}

fn header(host: &Host) -> Header {
    *host.recording().unwrap().replay().unwrap().header()
}

/// Une graine qui tire `setup` au hasard.
fn seed_of(setup: sb_replay::GameSetup) -> u64 {
    (0..)
        .find(|&seed| arena_choice::resolve(setup.game_id(), RANDOM, seed) == Some(setup))
        .unwrap()
}

// La même graine sur la même arène choisie à la main donne la même partie, pas à pas, et le même
// fichier de replay à l'octet près.
#[test]
fn a_random_game_is_the_game_of_its_arena_and_seed() {
    for setup in GAMES.into_iter().flat_map(arena_choice::arenas) {
        for seed in (0..200)
            .filter(|&seed| arena_choice::resolve(setup.game_id(), RANDOM, seed) == Some(setup))
            .take(3)
        {
            let mut drawn = Host::default();
            drawn
                .start_local_seeded(setup.game_id(), RANDOM, 3, seed)
                .unwrap();
            let by_hand = Start {
                seed,
                game: setup,
                ..if setup.game_id() == LAST_STAND_GAME_ID {
                    Start::last_stand(3)
                } else {
                    Start::sabre()
                }
            };
            let mut picked = Host::default();
            assert!(picked.start(by_hand));
            assert_eq!(
                play(&mut drawn, 700),
                play(&mut picked, 700),
                "{setup:?}, seed {seed}"
            );
            assert_eq!(replay_bytes(&drawn), replay_bytes(&picked));
        }
    }
}

// Le choix d'un nom ne change pas la graine fixe du jeu local, et l'arène plate choisie est la
// partie de F4 et de F8, texte compris.
#[test]
fn a_chosen_arena_keeps_the_fixed_seed_and_flat_is_the_usual_game() {
    let mut usual = Host::default();
    let mut chosen = Host::default();
    let text = usual.toggle_sabre().unwrap();
    assert_eq!(chosen.start_local(SABRE_GAME_ID, FLAT, 0), Ok(text));
    assert_eq!(play(&mut chosen, 300), play(&mut usual, 300));
    let text = usual.toggle_last_stand(5).unwrap();
    assert_eq!(chosen.start_local(LAST_STAND_GAME_ID, FLAT, 5), Ok(text));
    assert_eq!(play(&mut chosen, 300), play(&mut usual, 300));
    for setup in GAMES.into_iter().flat_map(arena_choice::arenas) {
        let name = arena_choice::name(setup).unwrap();
        chosen.start_local(setup.game_id(), name, 2).unwrap();
        assert_eq!(header(&chosen).seed, 1, "{name}");
        assert_eq!(header(&chosen).game, setup);
        assert_eq!(chosen.shown_arena(), Some(name));
        assert_eq!(chosen.arena_choice(), Some(name));
    }
}

// Le replay ne connaît que l'arène jouée : il se rejoue dessus, et le choix revient après lui.
#[test]
fn a_random_game_is_recorded_on_its_arena_and_played_back_there() {
    for setup in GAMES.into_iter().flat_map(arena_choice::arenas) {
        let name = arena_choice::name(setup);
        let dir = temp_dir(&format!("replay-{}-{}", setup.game_id(), name.unwrap()));
        let mut host = Host::default();
        let seed = seed_of(setup);
        host.start_local_seeded(setup.game_id(), RANDOM, 4, seed)
            .unwrap();
        assert_eq!(host.arena_choice(), Some(RANDOM));
        assert_eq!(host.shown_arena(), name);
        play(&mut host, 200);
        assert_eq!((header(&host).game, header(&host).seed), (setup, seed));
        let saved = crate::recording::save(host.recording().unwrap(), &dir, 1000).unwrap();
        let bytes = std::fs::read(saved.path).unwrap();
        let report = sb_replay::check_replay_bytes("random", &bytes);
        assert_eq!(report.status, sb_replay::CheckStatus::Identical);

        // Une autre arène est affichée avant la relecture.
        let other = Host::default();
        for mut host in [host, other] {
            let local = host.arena_choice();
            if local.is_none() {
                assert!(host.start(Start::sandbox(1, 1, sb_sim::ArenaId::TestArena)));
            }
            host.begin_playback(&dir).unwrap();
            assert_eq!(host.shown_arena(), name);
            assert_eq!(host.arena_choice(), name, "a replay is never at random");
            let refusal = host.start_local(SABRE_GAME_ID, FLAT, 2).unwrap_err();
            assert!(refusal.contains("relecture"), "{refusal}");
            assert!(host.end_playback());
            // La partie d'après la relecture est la dernière lancée, avec son choix.
            assert_eq!(host.arena_choice(), local);
            if local.is_some() {
                assert_eq!(host.shown_arena(), name);
                assert_eq!(header(&host).seed, seed);
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// La revanche des menus : une partie neuve sur un pont neuf, avec le choix de la partie finie.
fn rematch(over: &Host) -> Host {
    let mut next = Host::default();
    next.start_local(
        over.game_id().unwrap(),
        over.arena_choice().unwrap(),
        crate::host::Shown::player_count(over.game().unwrap()) as i64,
    )
    .unwrap();
    next
}

#[test]
fn a_rematch_keeps_a_chosen_arena_and_draws_a_random_one_again() {
    for game in GAMES {
        let players = if game == SABRE_GAME_ID { 2 } else { 6 };
        for name in arena_choice::names(game) {
            let mut host = Host::default();
            host.start_local(game, name, players).unwrap();
            for _ in 0..5 {
                host = rematch(&host);
                assert_eq!(host.shown_arena(), Some(name));
                assert_eq!(host.arena_choice(), Some(name));
                assert_eq!(i64::from(header(&host).players), players);
            }
        }
        let mut host = Host::default();
        host.start_local(game, RANDOM, players).unwrap();
        let mut seeds = std::collections::BTreeSet::from([header(&host).seed]);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..200 {
            host = rematch(&host);
            assert_eq!(host.arena_choice(), Some(RANDOM));
            assert_eq!(i64::from(header(&host).players), players);
            assert!(seeds.insert(header(&host).seed), "a new seed each time");
            seen.insert(host.shown_arena().unwrap());
        }
        assert_eq!(seen.len(), arena_choice::names(game).len(), "{seen:?}");
    }
}

#[test]
fn an_unknown_name_is_refused_with_the_names_and_starts_nothing() {
    let mut host = Host::default();
    host.start_local(LAST_STAND_GAME_ID, "hanging_roof", 3)
        .unwrap();
    let epoch = host.epoch();
    for (game, name) in [
        (SABRE_GAME_ID, "hanging_roof"),
        (LAST_STAND_GAME_ID, "ledges"),
        (SABRE_GAME_ID, ""),
        (SABRE_GAME_ID, "Ledges"),
        (LAST_STAND_GAME_ID, "Random"),
        (LAST_STAND_GAME_ID, "moon"),
    ] {
        let refusal = host.start_local(game, name, 3).unwrap_err();
        assert!(refusal.contains("arène inconnue"), "{refusal}");
        for possible in arena_choice::names(game).into_iter().chain([RANDOM]) {
            assert!(refusal.contains(possible), "{possible}: {refusal}");
        }
    }
    for players in [-1, 0, 1, 9, i64::MAX] {
        for name in [FLAT, "hanging_roof", RANDOM] {
            let refusal = host
                .start_local(LAST_STAND_GAME_ID, name, players)
                .unwrap_err();
            assert!(refusal.contains("de 2 à 8 joueurs"), "{refusal}");
        }
    }
    for game in [sb_replay::SANDBOX_GAME_ID, sb_replay::PARKOUR_GAME_ID] {
        let refusal = host.start_local(game, RANDOM, 3).unwrap_err();
        assert!(refusal.contains("Aucune arène"), "{refusal}");
    }
    assert_eq!(host.epoch(), epoch);
    assert_eq!(host.arena_choice(), Some("hanging_roof"));
}

#[test]
fn nothing_starts_after_a_panic_of_the_simulation() {
    let mut host = Host::default();
    host.start_local(SABRE_GAME_ID, RANDOM, 2).unwrap();
    let _ = host.lp_mut().unwrap().session.advance(&[]);
    let refusal = host.start_local(SABRE_GAME_ID, RANDOM, 2).unwrap_err();
    assert!(refusal.contains("relance le jeu"), "{refusal}");
    assert_eq!((host.shown_arena(), host.arena_choice()), (None, None));
}

// `--arena=random` : le Sabre, ou Last Stand avec `--last-stand-players`.
#[test]
fn the_argument_draws_an_arena_of_the_asked_game() {
    let mut host = Host::default();
    for (last_stand, game, players) in [(false, SABRE_GAME_ID, 2), (true, LAST_STAND_GAME_ID, 5)] {
        let message = host.start_arena(RANDOM, 5, false, last_stand).unwrap();
        assert!(message.contains("au hasard"), "{message}");
        assert_eq!(host.game_id(), Some(game));
        assert_eq!(header(&host).players, players);
        assert_eq!(host.arena_choice(), Some(RANDOM));
    }
    let epoch = host.epoch();
    let online = host.start_arena(RANDOM, 5, true, false).unwrap_err();
    assert!(online.contains("jeu local"), "{online}");
    let players = host.start_arena(RANDOM, 9, false, true).unwrap_err();
    assert!(players.contains("de 2 à 8 joueurs"), "{players}");
    let unknown = host.start_arena("moon", 5, false, false).unwrap_err();
    assert!(unknown.contains(RANDOM), "{unknown}");
    assert_eq!(host.epoch(), epoch);
}

#[test]
fn the_text_names_the_drawn_arena() {
    let text = |game, choice, seed| local_start(game, choice, 3, seed).unwrap().1;
    let seed = |game, rank: usize| seed_of(arena_choice::arenas(game)[rank]);
    assert_eq!(
        text(SABRE_GAME_ID, RANDOM, seed(SABRE_GAME_ID, 1)),
        "Sabre local sur Les Corniches (au hasard) : le joueur 1 est aux commandes, le joueur 2 \
         reste immobile."
    );
    assert_eq!(
        text(LAST_STAND_GAME_ID, RANDOM, seed(LAST_STAND_GAME_ID, 0)),
        "Last Stand local sur l'arène plate (au hasard) à 3 joueurs : le joueur 1 est aux \
         commandes, les autres restent immobiles."
    );
}
