//! Tests de la tâche 6 de la spec 009 (critère 11, Hugo, 20/12, série 2, n° 7) : la parade ratée
//! est immobile, comme à Last Stand. Parade pressée au pas 100 : fenêtre aux pas 100 à 106,
//! parade ratée aux pas 107 à 124, neutre au pas 125. Pendant les 18 pas, le kit reçoit l'entrée
//! vide : ni course, ni saut, ni dash, ni retournement ; (P, question 6 pour Hugo) en l'air, le
//! joueur tombe tout droit sans contrôle, comme l'étourdi. Attaque et parade restent refusées
//! (`the_missed_parry_window_ends_at_step_124`, dans `tests.rs`).

use super::*;

/// A fighting game where slot `s` stands in the middle of the floor alone in reach of nothing,
/// pressed the parry at step 100 and ran towards `h` through its window; the game after step
/// 106 (the last step of the window).
fn missed_from_106(s: usize, h: Horizontal) -> Sabre {
    let mut game = fighting_at(100);
    game.advance(&pair(s, parry_going(h, HIGH), idle()));
    hold_until(&mut game, 107, pair(s, go(h, HIGH), idle()));
    assert_eq!(action_of(&game, s), (FighterAction::Parry, 100));
    game
}

// Au sol : il courait pendant la fenêtre ; au pas 107, sa vitesse horizontale passe à 0 et sa
// position ne bouge plus jusqu'au pas 124, quoi qu'il tienne (direction, Bas, Saut pressé ou
// tenu, tout à la fois) ; la partie est celle où il ne presse rien, pas après pas.
#[test]
fn a_missed_parry_is_immobile_on_the_ground() {
    for s in 0..2 {
        for h in [R, L] {
            let start = missed_from_106(s, h);
            let ran = body(&start, s).clone();
            assert!(ran.on_ground && ran.vel.x != 0, "{s} {h:?}: it runs");
            for (k, escape) in escapes(h).into_iter().enumerate() {
                let mut game = start.clone();
                let mut still = start.clone();
                for t in 107..=124 {
                    game.advance(&pair(s, escape, idle()));
                    still.advance(&[idle(); 2]);
                    assert_eq!(game, still, "{s} {h:?} {k} step {t}");
                    let p = body(&game, s);
                    assert_eq!(p.pos, ran.pos, "{s} {h:?} {k} step {t}: never moves");
                    assert_eq!(p.vel, Vec2::default(), "{s} {h:?} {k} step {t}");
                    assert_eq!(p.facing, ran.facing);
                    assert!(p.on_ground);
                    assert_eq!(action_of(&game, s), (FighterAction::ParryMissed, 107));
                }
                let p = body(&game, s);
                assert_eq!(
                    (p.dash_early_at, p.dash_cooldown),
                    (0, 0),
                    "{s} {k}: no dash"
                );
            }
        }
    }
}

// En l'air (P, question 6) : au moment où la fenêtre se ferme, il est en l'air, 30 px au-dessus du
// sol, et court vers `h` avec un saut gardé en mémoire. Au pas 107, sa vitesse horizontale passe à 0 ; x ne
// bouge plus, il tombe jusqu'au sol (la gravité continue) sans jamais remonter et sans le saut
// gardé en mémoire (il aurait donné un double saut), quoi qu'il tienne.
#[test]
fn a_missed_parry_in_the_air_falls_straight_without_control() {
    for s in 0..2 {
        for h in [R, L] {
            for (k, escape) in escapes(h).into_iter().enumerate() {
                let mut game = fighting_at(100);
                game.advance(&pair(s, parry(HIGH), idle()));
                hold_until(&mut game, 107, [idle(); 2]);
                game.place(
                    s,
                    Vec2 {
                        x: MID,
                        y: FLOOR - 30 * PX,
                    },
                );
                let p = game.player_mut(s);
                p.vel.x = if h == R { RUN_SPEED } else { -RUN_SPEED };
                p.buffer_left = 6;
                let mut still = game.clone();
                let mut y = body(&game, s).pos.y;
                for t in 107..=124 {
                    game.advance(&pair(s, escape, idle()));
                    still.advance(&[idle(); 2]);
                    assert_eq!(game, still, "{s} {h:?} {k} step {t}");
                    let p = body(&game, s);
                    assert_eq!((p.pos.x, p.vel.x), (MID, 0), "{s} {h:?} {k} step {t}");
                    assert!(p.pos.y >= y, "{s} {h:?} {k} step {t}: never up");
                    y = p.pos.y;
                    assert_eq!(action_of(&game, s), (FighterAction::ParryMissed, 107));
                }
                let p = body(&game, s);
                assert!(p.on_ground, "{s} {h:?} {k}: it fell to the floor");
                assert_eq!(p.pos.y, FLOOR);
            }
        }
    }
}

// Fin de la parade ratée, à sa dernière image et à la suivante, pour le déplacement (Action et
// parade : `the_missed_parry_window_ends_at_step_124`). Course, saut et dash pressés au pas 124 ne
// font rien, et le saut n'est pas gardé en mémoire pour le pas 125 ; pressés au pas 125, ils
// partent.
#[test]
fn moves_come_back_at_step_125() {
    for s in 0..2 {
        let h = if s == 0 { R } else { L };
        let run = go(h, HIGH);
        let jump = with_jump(N, PRESS);
        let dash = defense(h, Vertical::None);
        for (t, accepted) in [(124, false), (125, true)] {
            for (k, input) in [run, jump, dash].into_iter().enumerate() {
                let mut game = fighting_at(100);
                game.advance(&pair(s, parry(HIGH), idle()));
                idle_until(&mut game, t);
                let before = body(&game, s).pos;
                game.advance(&pair(s, input, idle()));
                let p = body(&game, s).clone();
                let moved = match k {
                    0 => p.vel.x != 0,
                    1 => p.vel.y < 0,
                    _ => p.pose == Pose::Dash,
                };
                assert_eq!(moved, accepted, "{s} {k} step {t}: {p:?}");
                assert_eq!(p.pos != before, accepted, "{s} {k} step {t}");
                if !accepted {
                    // Nothing kept for the next step: the jump pressed at 124 is lost.
                    game.advance(&[idle(); 2]);
                    let p = body(&game, s);
                    assert_eq!((p.pos, p.vel), (before, Vec2::default()), "{s} {k}");
                    assert_eq!(action_of(&game, s), (FighterAction::Neutral, 125));
                }
            }
        }
    }
}

// Un dash lancé dans la fenêtre (pas 104, dash jusqu'au pas 112 sinon) s'arrête net au premier pas
// de la parade ratée (107), sans temps mort après lui ; le joueur ne bouge plus jusqu'au pas 124.
#[test]
fn a_dash_in_the_window_stops_dead_at_the_missed_parry() {
    for s in 0..2 {
        let h = if s == 0 { R } else { L };
        let mut game = fighting_at(100);
        game.advance(&pair(s, parry(HIGH), idle()));
        script(
            &mut game,
            107,
            [idle(); 2],
            &[(104, pair(s, defense(h, Vertical::None), idle()))],
        );
        assert_eq!(body(&game, s).pose, Pose::Dash, "{s}: dashing at 106");
        game.advance(&[idle(); 2]);
        let p = body(&game, s).clone();
        assert_eq!((p.dash_left, p.vel), (0, Vec2::default()), "{s}");
        assert_ne!(p.pose, Pose::Dash);
        assert_eq!(game.fighter_view(s).dash_rest_left, 0, "{s}: no rest");
        for t in 108..=124 {
            game.advance(&pair(s, wild(h), idle()));
            assert_eq!(body(&game, s).pos, p.pos, "{s} step {t}");
        }
    }
}

/// Inputs at step `t` of a scripted duel through a missed parry, from `duel(a, 95, NEAR)`: the
/// defender parries at step 95 too early and misses (window 95 to 101, missed parry 102 to 119),
/// then tries to run, jump, dash, attack and parry away; the attack of `a` pressed at step 100 touches it at
/// step 109, in the middle of its missed parry.
fn missed_inputs(a: usize, t: u32) -> [StepInput; 2] {
    let away = if a == 0 { R } else { L };
    match t {
        95 => pair(a, idle(), parry(HIGH)),
        100 => pair(a, attack(), idle()),
        102..=108 => pair(a, idle(), wild(away)),
        _ => [idle(); 2],
    }
}

/// Plays the steps `from..=to` of `missed_inputs`; checksum after each step.
fn play_missed(game: &mut Sabre, a: usize, from: u32, to: u32) -> Vec<u64> {
    assert_eq!(game.step() + 1, from);
    (from..=to)
        .map(|t| {
            game.advance(&missed_inputs(a, t));
            game.checksum()
        })
        .collect()
}

// Déterminisme (spec 009, tâche 6) : même graine et mêmes entrées, deux exécutions donnent les mêmes
// sommes pas après pas, à travers une parade ratée immobile qui finit touchée. Rollback juste avant
// le premier pas de la parade ratée (après le pas 101, dernier pas de la fenêtre) et au milieu
// (après le pas 104) : sauvegarde, autre branche de 20 pas, restauration, reprise à l'identique.
#[test]
fn a_missed_parry_is_deterministic_and_survives_a_rollback() {
    for a in 0..2 {
        let d = 1 - a;
        let mut first = duel(a, 95, NEAR);
        let sums = play_missed(&mut first, a, 95, 130);
        let mut second = duel(a, 95, NEAR);
        assert_eq!(play_missed(&mut second, a, 95, 130), sums, "{a}");
        assert_eq!(first, second);
        // The defender missed its parry, stayed in reach and was touched at step 109.
        assert_eq!(signals(&first, d), (109, 0, 0, 2), "{a}");

        for (saved_after, action) in [
            (101, (FighterAction::Parry, 95)),
            (104, (FighterAction::ParryMissed, 102)),
        ] {
            let mut game = duel(a, 95, NEAR);
            play_missed(&mut game, a, 95, saved_after);
            assert_eq!(action_of(&game, d), action, "{a} {saved_after}");
            let saved = game.clone();
            for _ in 0..20 {
                game.advance(&[wild(R), wild(L)]);
            }
            game = saved;
            let rest = play_missed(&mut game, a, saved_after + 1, 130);
            let skip = usize::try_from(saved_after - 94).unwrap();
            assert_eq!(rest, sums[skip..], "{a} saved after {saved_after}");
            assert_eq!(game, first);
        }
    }
}
