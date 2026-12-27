//! Partie locale sur l'arène choisie, ou « Au hasard » (spec 016, tâche 3b, critère 19).
//!
//! Deux entrées : [`Host::start_local`] pour les menus (le jeu et le choix), et
//! [`Host::start_arena`] pour `--arena=<nom>`, où le nom dit aussi le jeu. Tout est décidé ici :
//! Godot passe les textes et affiche la réponse. Un refus ne touche pas la partie affichée.

use std::hash::{BuildHasher, Hasher};

use sb_replay::{LAST_STAND_GAME_ID, SABRE_GAME_ID};
use sb_sim::LastStand;

use super::{Host, STOPPED, Start};
use crate::arena_choice::{self, FLAT, RANDOM};
use crate::online_texts::{arena_name as arena_title, game_title, playing};

/// Les jeux où l'on choisit une arène, dans l'ordre des refus de `--arena`.
const GAMES: [u8; 2] = [SABRE_GAME_ID, LAST_STAND_GAME_ID];

/// Une graine neuve pour un tirage « Au hasard ». Elle vient du système, donc du pont : la
/// simulation n'a que la graine qu'on lui donne, et le replay la garde.
fn fresh_seed() -> u64 {
    std::hash::RandomState::new().build_hasher().finish()
}

/// Les noms que `--arena` accepte, rappelés par chaque refus. L'arène plate n'y est pas : c'est
/// celle du jeu sans `--arena`.
fn argument_names() -> String {
    let mut names = Vec::new();
    for game in GAMES {
        for setup in arena_choice::arenas(game) {
            match arena_choice::name(setup) {
                Some(name) if name != FLAT => names.push(format!(
                    "{name} ({}, {})",
                    arena_title(game, arena_choice::number(setup)),
                    game_title(game)
                )),
                _ => {}
            }
        }
    }
    format!(
        "Noms possibles : {}, {RANDOM} (au hasard, Sabre ; Last Stand avec --last-stand-players).",
        names.join(", ")
    )
}

/// La partie locale du jeu `game` sur l'arène que désigne `choice`, et le texte à afficher.
/// `players` n'est lu que pour Last Stand. `seed` ne sert que pour « Au hasard » : elle tire
/// l'arène, puis devient la graine de la partie. Une arène choisie garde la graine fixe du jeu
/// local.
fn local_start(game: u8, choice: &str, players: i64, seed: u64) -> Result<(Start, String), String> {
    let Some(setup) = arena_choice::resolve(game, choice, seed) else {
        let names = arena_choice::names(game);
        if names.is_empty() {
            return Err(format!("Aucune arène à choisir {}.", playing(game)));
        }
        return Err(format!(
            "« {choice} » : arène inconnue {}. Noms possibles : {}, {RANDOM}.",
            playing(game),
            names.join(", ")
        ));
    };
    let mut start = if game == LAST_STAND_GAME_ID {
        let range = LastStand::MIN_PLAYERS..=LastStand::MAX_PLAYERS;
        let count = usize::try_from(players)
            .ok()
            .filter(|count| range.contains(count));
        let Some(count) = count else {
            return Err(format!(
                "le Last Stand se joue de {} à {} joueurs, pas {players}.",
                range.start(),
                range.end()
            ));
        };
        Start::last_stand(count)
    } else {
        Start::sabre()
    };
    start.game = setup;
    if choice == RANDOM {
        start.random_arena = true;
        start.seed = seed;
    }
    Ok((start, launch_text(&start)))
}

/// Le texte d'un lancement : le jeu, l'arène si ce n'est pas la plate choisie, et qui joue.
fn launch_text(start: &Start) -> String {
    let game = start.game.game_id();
    let number = arena_choice::number(start.game);
    let arena = match (number, start.random_arena) {
        (0, false) => String::new(),
        (_, false) => format!(" sur {}", arena_title(game, number)),
        (_, true) => format!(" sur {} (au hasard)", arena_title(game, number)),
    };
    if game == LAST_STAND_GAME_ID {
        format!(
            "Last Stand local{arena} à {} joueurs : le joueur 1 est aux commandes, les autres \
             restent immobiles.",
            start.players
        )
    } else {
        format!("Sabre local{arena} : le joueur 1 est aux commandes, le joueur 2 reste immobile.")
    }
}

impl Host {
    /// Nom de l'arène de la partie affichée, relecture comprise : celle qui se joue, jamais « Au
    /// hasard ». `None` au bac à sable, au Parkour et sans partie.
    pub fn shown_arena(&self) -> Option<&'static str> {
        arena_choice::name(arena_choice::played(self.game()?)?)
    }

    /// Comme [`Host::shown_arena`], mais `None` aussi sur une arène plate (relevé en ligne).
    pub(super) fn arena_name(&self) -> Option<&'static str> {
        self.shown_arena().filter(|&name| name != FLAT)
    }

    /// Le CHOIX qui a lancé la partie affichée, à redonner à [`Host::start_local`] pour la
    /// revanche : [`RANDOM`] si l'arène a été tirée, sinon son nom. En ligne et en relecture,
    /// l'arène qui se joue.
    pub fn arena_choice(&self) -> Option<&'static str> {
        let shown = self.shown_arena()?;
        let local = self.replay.is_none() && self.online.is_none();
        let random = local && self.last_start.is_some_and(|start| start.random_arena);
        Some(if random { RANDOM } else { shown })
    }

    /// Partie locale neuve du jeu `game` (numéro d'en-tête : Sabre ou Last Stand) sur l'arène
    /// `choice` : un nom de `arena_choice::names`, ou [`RANDOM`], qui tire une graine neuve à
    /// chaque appel. `Ok` : le texte à afficher.
    pub fn start_local(&mut self, game: u8, choice: &str, players: i64) -> Result<String, String> {
        self.start_local_seeded(game, choice, players, fresh_seed())
    }

    /// [`Host::start_local`] avec sa graine, qui ne sert que pour [`RANDOM`].
    fn start_local_seeded(
        &mut self,
        game: u8,
        choice: &str,
        players: i64,
        seed: u64,
    ) -> Result<String, String> {
        if self.online_active() {
            return Err("Une partie en ligne est déjà en cours.".to_owned());
        }
        if self.is_stopped() {
            return Err(STOPPED.to_owned());
        }
        if self.replay.is_some() {
            return Err("Pas de nouvelle partie pendant une relecture : F6 d'abord.".to_owned());
        }
        let (start, message) = local_start(game, choice, players, seed)?;
        if self.start(start) {
            Ok(message)
        } else {
            Err("La partie n'a pas pu démarrer.".to_owned())
        }
    }

    /// `--arena=<nom>` : une arène nouvelle, dont le nom dit le jeu, ou [`RANDOM`]. `random` n'est
    /// d'aucun jeu : c'est Last Stand si `last_stand_asked` (`--last-stand-players` est là aussi),
    /// sinon le Sabre. `players` : le nombre de joueurs de Last Stand. `online_asked` : un
    /// `--duel` ou un `--room` est aussi sur la ligne de commande, ce qui est refusé.
    pub fn start_arena(
        &mut self,
        name: &str,
        players: i64,
        online_asked: bool,
        last_stand_asked: bool,
    ) -> Result<String, String> {
        if online_asked {
            return Err(
                "--arena est réservé au jeu local : retire --arena, ou --duel et --room."
                    .to_owned(),
            );
        }
        let game = match name {
            "" => return Err(format!("--arena sans nom. {}", argument_names())),
            FLAT => {
                return Err(format!(
                    "--arena=flat : rien à choisir, l'arène plate est celle du jeu sans --arena. {}",
                    argument_names()
                ));
            }
            RANDOM if last_stand_asked => LAST_STAND_GAME_ID,
            RANDOM => SABRE_GAME_ID,
            _ => GAMES
                .into_iter()
                .find(|&game| arena_choice::names(game).contains(&name))
                .ok_or_else(|| format!("--arena={name} : arène inconnue. {}", argument_names()))?,
        };
        self.start_local(game, name, players)
            .map_err(|refusal| format!("--arena={name} : {refusal}"))
    }
}

#[cfg(test)]
mod choice_tests;

#[cfg(test)]
mod tests {
    use sb_sim::SabreArenaId;

    use super::*;

    #[test]
    fn each_name_starts_its_game_on_its_arena() {
        let mut host = Host::default();
        assert!(host.start_arena("ledges", 8, false, false).is_ok());
        assert_eq!(host.game_id(), Some(sb_replay::SABRE_GAME_ID));
        assert_eq!(
            host.sabre().unwrap().inner_solids(),
            SabreArenaId::Ledges.data().inner
        );
        for players in [2, 8] {
            assert!(
                host.start_arena("hanging_roof", players, false, false)
                    .is_ok()
            );
            let last_stand = host.last_stand().unwrap();
            assert_eq!(last_stand.player_count(), players as usize);
            assert!(last_stand.upper_floor_view(0).is_some());
        }
    }

    // Le numéro est celui de la partie affichée : pendant une relecture, celui de la partie relue.
    #[test]
    fn the_arena_number_is_the_one_of_the_shown_game() {
        let mut host = Host::default();
        assert_eq!(host.arena_number(), 0, "no game");
        assert!(host.start(Start::sandbox(1, 1, sb_sim::ArenaId::TestTrack)));
        assert_eq!(host.arena_number(), 0, "the sandbox");
        for start in [Start::sabre(), Start::last_stand(2)] {
            assert!(host.start(start));
            assert_eq!(host.arena_number(), 0, "{start:?}");
        }
        assert!(host.start_arena("hanging_roof", 2, false, false).is_ok());
        assert_eq!(host.arena_number(), 1);
        assert!(host.start_arena("ledges", 8, false, false).is_ok());
        assert_eq!(host.arena_number(), 1);

        let dir =
            std::env::temp_dir().join(format!("sb_godot-arena-number-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for _ in 0..30 {
            host.update(1.0 / 60.0, sb_sim::StepInput::default).unwrap();
        }
        let recording = host.lp.as_ref().unwrap().recording().unwrap();
        crate::recording::save(recording, &dir, 1000).unwrap();
        assert!(host.start(Start::sabre()));
        assert_eq!(host.arena_number(), 0);
        host.begin_playback(&dir).unwrap();
        assert!(host.is_replaying());
        assert_eq!(host.arena_number(), 1, "the replayed game");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_arena_is_named_only_when_it_is_not_flat() {
        let mut host = Host::default();
        assert_eq!(host.arena_name(), None);
        for start in [Start::sabre(), Start::last_stand(2)] {
            assert!(host.start(start));
            assert_eq!(host.arena_name(), None, "{start:?}");
        }
        // Le nom rendu est celui que `--arena` accepte.
        for name in ["ledges", "hanging_roof"] {
            assert!(host.start_arena(name, 2, false, false).is_ok());
            assert_eq!(host.arena_name(), Some(name));
        }
    }

    // Chaque refus dit pourquoi et laisse la partie affichée en place.
    #[test]
    fn a_refused_arena_says_why_and_starts_nothing() {
        let mut host = Host::default();
        assert!(host.start_arena("ledges", 8, false, false).is_ok());
        let epoch = host.epoch();
        for (name, players, online, expected) in [
            ("", 8, false, "sans nom"),
            ("Ledges", 8, false, "arène inconnue"),
            ("roof", 8, false, "arène inconnue"),
            ("flat", 8, false, "rien à choisir"),
            ("hanging_roof", 1, false, "de 2 à 8 joueurs"),
            ("hanging_roof", 9, false, "de 2 à 8 joueurs"),
            ("hanging_roof", -1, false, "de 2 à 8 joueurs"),
            ("ledges", 8, true, "jeu local"),
        ] {
            let message = host.start_arena(name, players, online, false).unwrap_err();
            assert!(message.contains(expected), "{name}: {message}");
        }
        for name in ["", "nothing", "flat"] {
            let message = host.start_arena(name, 8, false, false).unwrap_err();
            assert!(message.contains("ledges"), "{message}");
            assert!(message.contains("hanging_roof"), "{message}");
        }
        assert_eq!(host.epoch(), epoch);
        assert_eq!(host.game_id(), Some(sb_replay::SABRE_GAME_ID));
    }
}
