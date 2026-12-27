//! La partie locale affichée est-elle finie pour de bon (spec 008, critère 31) ? Lecture seule de
//! l'état de la simulation : Godot ne fait que demander, pour ouvrir son écran de résultat.

use sb_replay::Game;
use sb_sim::MatchPhase;

use crate::host::Host;

/// Vrai quand le match entier du Sabre (et pas une manche) ou la manche unique du Last Stand est
/// terminé, hors ligne. Faux en ligne, pendant une relecture, après une panique, au bac à sable et
/// sans partie.
pub fn match_over(host: &Host) -> bool {
    if host.is_online() || host.is_replaying() || host.failure().is_some() {
        return false;
    }
    if let Some(sabre) = host.sabre() {
        return sabre.match_view().phase == MatchPhase::Over;
    }
    host.last_stand()
        .is_some_and(|last_stand| last_stand.round_view().over_at != 0)
}

/// Le pas où le match affiché s'est terminé (match entier au Sabre, manche au Last Stand), `None`
/// tant qu'il se joue et au bac à sable. En ligne, il n'est sûr qu'une fois ce pas confirmé.
pub fn end_step(game: &Game) -> Option<u32> {
    if let Some(sabre) = game.as_sabre() {
        let view = sabre.match_view();
        return (view.phase == MatchPhase::Over).then_some(view.phase_since);
    }
    let over_at = game.as_last_stand()?.round_view().over_at;
    (over_at != 0).then_some(over_at)
}

#[cfg(test)]
mod tests {
    use sb_sim::{ArenaId, Button, Direction, Horizontal, StepInput, Vertical};

    use super::*;
    use crate::host::{Shown, Start};
    use crate::recording::save;

    const STEP: f64 = 1.0 / 60.0;

    /// Un pas : direction `towards` (-1, 0, 1) et appui sur l'action si `strike`.
    fn step(host: &mut Host, towards: i32, strike: bool) {
        let horizontal = match towards {
            -1 => Horizontal::Left,
            1 => Horizontal::Right,
            _ => Horizontal::None,
        };
        host.update(STEP, || StepInput {
            direction: Direction {
                horizontal,
                vertical: Vertical::None,
            },
            action: Button {
                held: strike,
                pressed: strike,
            },
            ..StepInput::default()
        })
        .unwrap();
    }

    /// Joue le Sabre local jusqu'à la fin du match : le joueur 1 va au contact et frappe, le
    /// joueur 2 reste immobile. Rend le nombre de manches vues avant la fin.
    fn finish_sabre(host: &mut Host) -> u8 {
        let mut rounds_seen = 0;
        for i in 0..20_000_u32 {
            let game = host.game().unwrap();
            let gap = game.view(1).pos.x - game.view(0).pos.x;
            let towards = if gap.abs() > 60 * 256 {
                gap.signum()
            } else {
                0
            };
            step(host, towards, towards == 0 && i.is_multiple_of(30));
            let view = host.sabre().unwrap().match_view();
            if view.phase == MatchPhase::Over {
                return rounds_seen;
            }
            assert!(!match_over(host), "a round is not the match");
            rounds_seen = rounds_seen.max(view.round);
        }
        panic!("the sabre match did not end");
    }

    #[test]
    fn nothing_to_end_without_a_game_or_in_the_sandbox() {
        let mut host = Host::default();
        assert!(!match_over(&host));
        assert!(host.start(Start::sandbox(1, 3, ArenaId::TestArena)));
        step(&mut host, 0, false);
        assert!(!match_over(&host));
    }

    #[test]
    fn the_sabre_is_over_at_the_end_of_the_match_not_of_a_round() {
        let mut host = Host::default();
        host.toggle_sabre().unwrap();
        assert!(!match_over(&host));
        assert!(finish_sabre(&mut host) >= 2, "several rounds were played");
        assert!(match_over(&host));
    }

    #[test]
    fn a_playback_is_never_over_even_when_it_shows_the_end() {
        let dir = std::env::temp_dir().join(format!("sb_godot-match_end-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut host = Host::default();
        host.toggle_last_stand(2).unwrap();
        for _ in 0..3_000 {
            step(&mut host, -1, false);
            if match_over(&host) {
                break;
            }
        }
        assert!(match_over(&host));
        // Quelques pas de plus : la relecture montre la fin avant de s'arrêter d'elle-même.
        for _ in 0..120 {
            step(&mut host, 0, false);
        }
        save(host.lp().unwrap().recording().unwrap(), &dir, 1000).unwrap();
        host.begin_playback(&dir).unwrap();
        let mut end_shown = false;
        for _ in 0..4_000 {
            if !host.is_replaying() {
                break;
            }
            assert!(!match_over(&host), "nothing is over during a playback");
            end_shown |= host
                .last_stand()
                .is_some_and(|last_stand| last_stand.round_view().over_at != 0);
            step(&mut host, 0, false);
        }
        assert!(end_shown, "the playback reached the end of the match");
        assert!(!host.is_replaying(), "the playback stopped by itself");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn last_stand_is_over_once_one_player_is_left() {
        let mut host = Host::default();
        host.toggle_last_stand(2).unwrap();
        assert!(!match_over(&host));
        for _ in 0..3_000 {
            step(&mut host, -1, false);
            if match_over(&host) {
                break;
            }
        }
        assert!(match_over(&host), "player 1 walked off the stage");
        // F8 again: back to the sandbox, nothing is over any more.
        host.toggle_last_stand(2).unwrap();
        assert!(!match_over(&host));
    }
}
