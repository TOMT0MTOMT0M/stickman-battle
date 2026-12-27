//! `--arena=<nom>` (spec 016, tâche 3a) : lance en local une arène nouvelle, pour l'essayer avant
//! les menus. Provisoire : le choix dans les menus est la tâche 3b.
//!
//! Le nom dit le jeu et l'arène. Tout est décidé ici : `main.gd` ne fait que lire l'argument et
//! afficher la réponse. Un refus ne touche pas la partie affichée.

use sb_replay::{Game, GameSetup};
use sb_sim::{LastStand, LastStandArenaId, SabreArenaId};

use super::{Host, Start};

/// Les noms acceptés, rappelés par chaque refus.
const NAMES: &str =
    "Noms possibles : ledges (Les Corniches, Sabre), hanging_roof (Le Toit suspendu, Last Stand).";

/// La partie que nomme `name`, et le texte à afficher. `players` : nombre de joueurs du Last
/// Stand local (`--last-stand-players`) ; il n'est lu que pour une arène de Last Stand.
fn arena_start(name: &str, players: i64) -> Result<(Start, String), String> {
    match name {
        "ledges" => {
            let start = Start {
                game: GameSetup::Sabre {
                    arena: SabreArenaId::Ledges,
                },
                ..Start::sabre()
            };
            let message = "Sabre local sur Les Corniches : le joueur 1 est aux commandes, le \
                           joueur 2 reste immobile.";
            Ok((start, message.to_owned()))
        }
        "hanging_roof" => {
            let range = LastStand::MIN_PLAYERS..=LastStand::MAX_PLAYERS;
            let Some(count) = usize::try_from(players)
                .ok()
                .filter(|count| range.contains(count))
            else {
                return Err(format!(
                    "--arena=hanging_roof : le Last Stand se joue de {} à {} joueurs \
                     (--last-stand-players).",
                    range.start(),
                    range.end()
                ));
            };
            let start = Start {
                game: GameSetup::LastStand {
                    arena: LastStandArenaId::HangingRoof,
                },
                ..Start::last_stand(count)
            };
            let message = format!(
                "Last Stand local sur Le Toit suspendu à {count} joueurs : le joueur 1 est aux \
                 commandes, les autres restent immobiles."
            );
            Ok((start, message))
        }
        "flat" => Err(format!(
            "--arena=flat : rien à choisir, l'arène plate est celle du jeu sans --arena. {NAMES}"
        )),
        "" => Err(format!("--arena sans nom. {NAMES}")),
        _ => Err(format!("--arena={name} : arène inconnue. {NAMES}")),
    }
}

impl Host {
    /// Nom de l'arène de la partie affichée ; `None` sur une arène plate, au bac à sable et sans
    /// partie. C'est celui de `--arena`, qui n'accepte pas encore `dojo` ni `bleachers` : leur dessin et
    /// leurs menus viennent dans un autre lot (spec 016).
    pub(super) fn arena_name(&self) -> Option<&'static str> {
        match self.game()? {
            Game::Sabre(sabre) => match sabre.arena_id() {
                SabreArenaId::Flat => None,
                SabreArenaId::Ledges => Some("ledges"),
                SabreArenaId::Dojo => Some("dojo"),
            },
            Game::LastStand(last_stand) => match last_stand.arena_id() {
                LastStandArenaId::Flat => None,
                LastStandArenaId::HangingRoof => Some("hanging_roof"),
                LastStandArenaId::Bleachers => Some("bleachers"),
            },
            _ => None,
        }
    }

    /// Partie locale neuve sur l'arène `name`. `online_asked` : un `--duel` ou un `--room` est
    /// aussi sur la ligne de commande, ce qui est refusé. `Ok` : le texte à afficher.
    pub fn start_arena(
        &mut self,
        name: &str,
        players: i64,
        online_asked: bool,
    ) -> Result<String, String> {
        if online_asked {
            return Err(
                "--arena est réservé au jeu local : retire --arena, ou --duel et --room."
                    .to_owned(),
            );
        }
        let (start, message) = arena_start(name, players)?;
        if self.start(start) {
            Ok(message)
        } else {
            Err(format!("--arena={name} : la partie n'a pas pu démarrer."))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_name_starts_its_game_on_its_arena() {
        let mut host = Host::default();
        assert!(host.start_arena("ledges", 8, false).is_ok());
        assert_eq!(host.game_id(), Some(sb_replay::SABRE_GAME_ID));
        assert_eq!(
            host.sabre().unwrap().inner_solids(),
            SabreArenaId::Ledges.data().inner
        );
        for players in [2, 8] {
            assert!(host.start_arena("hanging_roof", players, false).is_ok());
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
        assert!(host.start_arena("hanging_roof", 2, false).is_ok());
        assert_eq!(host.arena_number(), 1);
        assert!(host.start_arena("ledges", 8, false).is_ok());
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
            assert!(host.start_arena(name, 2, false).is_ok());
            assert_eq!(host.arena_name(), Some(name));
        }
    }

    // Chaque refus dit pourquoi et laisse la partie affichée en place.
    #[test]
    fn a_refused_arena_says_why_and_starts_nothing() {
        let mut host = Host::default();
        assert!(host.start_arena("ledges", 8, false).is_ok());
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
            let message = host.start_arena(name, players, online).unwrap_err();
            assert!(message.contains(expected), "{name}: {message}");
        }
        for name in ["", "nothing", "flat"] {
            let message = host.start_arena(name, 8, false).unwrap_err();
            assert!(message.contains("ledges"), "{message}");
            assert!(message.contains("hanging_roof"), "{message}");
        }
        assert_eq!(host.epoch(), epoch);
        assert_eq!(host.game_id(), Some(sb_replay::SABRE_GAME_ID));
    }
}
