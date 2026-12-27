//! Les arènes que le pont propose, par nom, et le tirage « Au hasard » (spec 016, critère 19).
//!
//! [`arenas`] est la seule liste : les noms, les refus et le tirage en viennent, et elle vient
//! des énumérations de `sb_sim`. Une arène ajoutée là-bas ne compile pas ici sans son nom.
//!
//! « Au hasard » se décide AVANT la partie : le jeu, son en-tête et son replay ne reçoivent que
//! l'arène tirée. Le tirage est une fonction de la graine, à part de celui de la partie, qui n'est
//! ni lu ni décalé.

use sb_replay::{Game, GameSetup, LAST_STAND_GAME_ID, SABRE_GAME_ID};
use sb_sim::{LastStandArenaId, SabreArenaId};

/// Le choix « Au hasard » : un choix, jamais le nom d'une arène.
pub const RANDOM: &str = "random";

/// L'arène plate, dans les deux jeux.
pub const FLAT: &str = "flat";

/// Les arènes du jeu `game`, dans l'ordre de leurs numéros, la plate d'abord. Vide pour un jeu
/// où l'on ne choisit pas d'arène.
pub fn arenas(game: u8) -> Vec<GameSetup> {
    match game {
        SABRE_GAME_ID => SabreArenaId::ALL
            .map(|arena| GameSetup::Sabre { arena })
            .to_vec(),
        LAST_STAND_GAME_ID => LastStandArenaId::ALL
            .map(|arena| GameSetup::LastStand { arena })
            .to_vec(),
        _ => Vec::new(),
    }
}

/// Le nom d'une arène, le même en local, en ligne et dans les réglages. `None` pour un jeu où l'on
/// ne choisit pas d'arène.
pub fn name(setup: GameSetup) -> Option<&'static str> {
    match setup {
        GameSetup::Sabre { arena } => Some(match arena {
            SabreArenaId::Flat => FLAT,
            SabreArenaId::Ledges => "ledges",
        }),
        GameSetup::LastStand { arena } => Some(match arena {
            LastStandArenaId::Flat => FLAT,
            LastStandArenaId::HangingRoof => "hanging_roof",
        }),
        GameSetup::Sandbox { .. } | GameSetup::Parkour { .. } => None,
    }
}

/// Numéro de l'arène, celui de la carte de partie et de l'en-tête du replay.
pub fn number(setup: GameSetup) -> u8 {
    match setup {
        GameSetup::Sabre { arena } => arena as u8,
        GameSetup::LastStand { arena } => arena as u8,
        GameSetup::Sandbox { .. } | GameSetup::Parkour { .. } => 0,
    }
}

/// L'arène de `game`, une partie en cours ou relue. `None` là où l'on ne choisit pas d'arène.
pub fn played(game: &Game) -> Option<GameSetup> {
    match game {
        Game::Sabre(sabre) => Some(GameSetup::Sabre {
            arena: sabre.arena_id(),
        }),
        Game::LastStand(last_stand) => Some(GameSetup::LastStand {
            arena: last_stand.arena_id(),
        }),
        Game::Sandbox(_) | Game::Parkour(_) => None,
    }
}

/// Les noms des arènes du jeu `game`, dans l'ordre de [`arenas`], sans « Au hasard ».
pub fn names(game: u8) -> Vec<&'static str> {
    arenas(game).into_iter().filter_map(name).collect()
}

/// L'arène du jeu `game` que `choice` désigne : la sienne pour un nom, celle que `seed` tire pour
/// [`RANDOM`]. `None` : aucune arène de ce nom dans ce jeu.
pub fn resolve(game: u8, choice: &str, seed: u64) -> Option<GameSetup> {
    let arenas = arenas(game);
    if choice == RANDOM {
        return arenas.get(draw(seed, arenas.len())).copied();
    }
    arenas
        .into_iter()
        .find(|&setup| name(setup) == Some(choice))
}

/// Sépare ce tirage de celui de la partie, qui part de la même graine : sans lui, l'arène serait
/// liée aux places de départ. (« arene016 » en ASCII.)
const SALT: u64 = 0x6172_656e_6530_3136;

/// Un rang dans `[0, count[`, à parts égales, d'après `seed` seulement : le mélange de SplitMix64
/// (ADR 0002), puis ses 32 bits hauts ramenés à `count`. 0 pour une liste vide.
fn draw(seed: u64, count: usize) -> usize {
    let mut z = (seed ^ SALT).wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    let high = (z ^ (z >> 31)) >> 32;
    ((high * count as u64) >> 32) as usize
}

#[cfg(test)]
mod tests {
    use sb_sim::MiniGame;

    use super::*;

    const GAMES: [u8; 2] = [SABRE_GAME_ID, LAST_STAND_GAME_ID];

    /// Mille graines d'une même allure : qui se suivent, ou très écartées.
    fn seeds(step: u64) -> impl Iterator<Item = u64> {
        (0..1000_u64).map(move |i| i.wrapping_mul(step))
    }

    /// `hits` sur 1 000 est-il à 5 points près d'une part sur `count` ?
    fn fair(hits: usize, count: usize) -> bool {
        (hits * count).abs_diff(1000) <= 50 * count
    }

    #[test]
    fn every_arena_has_one_name_and_its_number() {
        for game in GAMES {
            let arenas = arenas(game);
            let names = names(game);
            assert_eq!(names.len(), arenas.len());
            assert_eq!(names[0], FLAT);
            for (rank, &setup) in arenas.iter().enumerate() {
                assert_eq!(setup.game_id(), game);
                // Le rang est le numéro : Godot en dépend (`arena_number.gd`).
                assert_eq!(usize::from(number(setup)), rank);
                assert_eq!(resolve(game, names[rank], 7), Some(setup));
                assert!(!names[..rank].contains(&names[rank]), "{names:?}");
                assert_ne!(names[rank], RANDOM);
            }
        }
        assert_eq!(names(SABRE_GAME_ID), ["flat", "ledges"]);
        assert_eq!(names(LAST_STAND_GAME_ID), ["flat", "hanging_roof"]);
        for game in [sb_replay::SANDBOX_GAME_ID, sb_replay::PARKOUR_GAME_ID, 200] {
            assert!(names(game).is_empty());
            assert_eq!(resolve(game, RANDOM, 7), None);
            assert_eq!(resolve(game, FLAT, 7), None);
        }
    }

    // Critère 19 : 1 000 graines, chaque arène à 5 points près de sa part, plate comprise.
    #[test]
    fn a_thousand_seeds_give_each_arena_its_share() {
        for game in GAMES {
            let arenas = arenas(game);
            for step in [1, 2, 1 << 32, 0x9e37_79b9_7f4a_7c15] {
                let drawn: Vec<_> = seeds(step)
                    .map(|seed| resolve(game, RANDOM, seed).unwrap())
                    .collect();
                for arena in &arenas {
                    let hits = drawn.iter().filter(|&d| d == arena).count();
                    assert!(fair(hits, arenas.len()), "{arena:?}, step {step}: {hits}");
                }
            }
        }
    }

    // Les parts restent égales quand la liste s'allonge, jusqu'aux 15 arènes de l'ADR 0025.
    #[test]
    fn the_shares_stay_even_up_to_fifteen_arenas() {
        for count in 1..=15 {
            let mut hits = vec![0; count];
            for seed in seeds(1) {
                hits[draw(seed, count)] += 1;
            }
            assert!(hits.iter().all(|&h| fair(h, count)), "{count}: {hits:?}");
        }
        assert_eq!(draw(1, 0), 0);
        assert_eq!(draw(u64::MAX, 1), 0);
    }

    #[test]
    fn the_same_seed_draws_the_same_arena() {
        for game in GAMES {
            for seed in seeds(3) {
                assert_eq!(resolve(game, RANDOM, seed), resolve(game, RANDOM, seed));
            }
        }
    }

    // L'arène tirée ne dit rien du tirage de la partie : sur chaque arène, le joueur 1 part à
    // gauche une fois sur deux.
    #[test]
    fn the_arena_says_nothing_of_the_starting_places() {
        for arena in arenas(LAST_STAND_GAME_ID) {
            let left: Vec<bool> = seeds(1)
                .filter(|&seed| resolve(LAST_STAND_GAME_ID, RANDOM, seed) == Some(arena))
                .map(|seed| {
                    let game = sb_sim::LastStand::new(2, seed);
                    assert_eq!(game.step(), 0);
                    game.player_view(0).pos.x < game.player_view(1).pos.x
                })
                .collect();
            let share = left.iter().filter(|&&l| l).count() * 100 / left.len();
            assert!((42..=58).contains(&share), "{arena:?}: {share} %");
        }
    }
}
