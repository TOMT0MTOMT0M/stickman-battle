//! Tests de la tâche 5 de la spec 005 (critères 14 à 16) et de ses cas limites : après une touche
//! qui ne finit pas la manche, plus de replacement ni de neutre ; arrêt sur image de 4 pas, puis
//! combat aussitôt ; le joueur touché est invincible 30 pas. Les tests de fin de manche (critère
//! 18, dernière touche d'une manche, mort subite, deux touches au même pas) sont dans `rounds`.
//!
//! Numéros de pas de la convention : touche au pas 100, arrêt sur image aux pas 101 à 104, combat
//! au pas 105 ; le joueur touché est invincible aux pas 105 à 134 (`invincible_left` vaut 30 après
//! les pas 100 à 104, 1 après le pas 133, 0 après le pas 134) ; un coup le touche de nouveau au pas
//! 135. Depuis la spec 009 (critère 3), il perd son invincibilité au pas où il attaque.

use super::*;

/// The horizontal direction from the attacker `a` towards the defender, at the start.
fn towards_defender(a: usize) -> Horizontal {
    if a == 0 { R } else { L }
}

fn invincible(game: &Sabre, slot: usize) -> u8 {
    game.fighter_view(slot).invincible_left
}

// ---------------------------------------------------------------------------------------------
// Critère 14 : après une touche qui ne finit pas la manche, aucun joueur n'est déplacé : positions,
// vitesses et sens gardés, et le corps entier (recharges, dash en cours) ; le temps mort d'un dash
// en cours est gardé aussi (H). Le neutre de 24 pas disparaît.

// L'attaquant court vers le défenseur pendant son attaque (pressée au pas 91, 100 px d'écart) : il
// a encore sa vitesse au pas 100, quand le coup touche. Pendant l'arrêt sur image, les corps ne
// bougent pas (`prev_pos = pos`) ; au pas 105, le kit repart de ces corps, comme s'il n'y avait pas
// eu de pause.
#[test]
fn nobody_is_moved_after_a_touch() {
    for a in 0..2 {
        let d = 1 - a;
        let run = go(towards_defender(a), Vertical::None);
        let mut game = duel(a, 91, 100 * PX);
        game.advance(&pair(a, with_action(run), idle()));
        hold_until(&mut game, 101, pair(a, run, idle()));
        assert_eq!(game.fighter_view(d).hit_at, 100, "{a}");
        let at_touch = [body(&game, 0).clone(), body(&game, 1).clone()];
        assert_ne!(at_touch[a].vel.x, 0, "{a}: the attacker runs");
        // A rest after a dash in progress is kept too (H).
        game.fighters[d].dash_rest_left = 3;

        for t in 101..=104 {
            game.advance(&[wild(R), wild(L)]);
            for (slot, at) in at_touch.iter().enumerate() {
                let expected = PlayerState {
                    prev_pos: at.pos,
                    ..at.clone()
                };
                assert_eq!(body(&game, slot), &expected, "{a} step {t} slot {slot}");
            }
            assert_eq!(game.fighter_view(d).dash_rest_left, 3);
        }

        // Step 105: the kit moves on from the bodies of the touch.
        game.advance(&pair(a, run, idle()));
        assert_eq!(game.match_view().phase, MatchPhase::Fighting);
        for (slot, at) in at_touch.iter().enumerate() {
            let mut expected = at.clone();
            let input = if slot == a { run } else { idle() };
            // The defender rests: the kit gets the empty input (criterion 8 of spec 003).
            move_player(&mut expected, &input, 105, &flat_obstacles(), SABRE_TUNING);
            assert_eq!(body(&game, slot), &expected, "{a} slot {slot}");
            assert_eq!(body(&game, slot).facing, at.facing);
        }
        assert_ne!(
            body(&game, a).pos,
            at_touch[a].pos,
            "{a}: the attacker runs on"
        );
        assert_eq!(game.fighter_view(d).dash_rest_left, 2);
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 15 : arrêt sur image de 4 pas (P), puis combat aussitôt ; les actions en cours sont
// annulées, comme aujourd'hui (H : toutes, pas seulement les attaques : parade ratée et étourdi
// compris).

#[test]
fn the_fight_resumes_right_after_the_hit_stop_and_actions_are_cancelled() {
    for a in 0..2 {
        let d = 1 - a;
        for action in [
            FighterAction::Preparation,
            FighterAction::ParryMissed,
            FighterAction::Stunned,
        ] {
            // The attack pressed at step 91 touches at step 100; the defender is in `action`
            // from step 95 to step 200.
            let mut game = duel(a, 91, NEAR);
            game.advance(&pair(a, attack(), idle()));
            hold_until(&mut game, 100, [idle(); 2]);
            let f = &mut game.fighters[d];
            (f.action, f.action_since, f.action_end) = (action, 95, 200);
            game.advance(&[idle(); 2]);
            assert_eq!(game.fighter_view(d).hit_at, 100, "{a} {action:?}");
            for slot in 0..2 {
                assert_eq!(action_of(&game, slot), (FighterAction::Neutral, 100));
            }
            let m = game.match_view();
            assert_eq!((m.phase, m.phase_since), (MatchPhase::HitStop, 101));
            pause_of_4(&mut game);
            // Step 105: fighting, both can act at once.
            game.advance(&[attack(), attack()]);
            let m = game.match_view();
            assert_eq!((m.phase, m.phase_since), (MatchPhase::Fighting, 105));
            for slot in 0..2 {
                assert_eq!(action_of(&game, slot), (FighterAction::Preparation, 105));
            }
        }
    }
}

/// Steps 101 to 104: the hit stop ignores the inputs.
fn pause_of_4(game: &mut Sabre) {
    assert_eq!(game.step() + 1, 101);
    for t in 101..=104 {
        let mut quiet = game.clone();
        quiet.advance(&[idle(); 2]);
        game.advance(&[wild(R), wild(L)]);
        assert_eq!(*game, quiet, "step {t}");
        assert_eq!(game.match_view().phase, MatchPhase::HitStop);
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 16 : le joueur touché est invincible 30 pas à la reprise, aux pas 105 à 134.

// Le compte, lu dans la vue (pas de combat d'invincibilité à venir) : 30 après le pas de la touche
// et pendant l'arrêt sur image, 29 après le pas 105, 1 après le pas 133, 0 après le pas 134 ;
// l'attaquant n'est jamais invincible.
#[test]
fn the_touched_one_is_invincible_at_steps_105_to_134() {
    for a in 0..2 {
        let d = 1 - a;
        let mut game = touch_at_100(a);
        assert_eq!((invincible(&game, d), invincible(&game, a)), (30, 0));
        for _ in 101..=104 {
            game.advance(&[idle(); 2]);
            assert_eq!(invincible(&game, d), 30);
        }
        for t in 105..=135 {
            game.advance(&[idle(); 2]);
            let left = 134u32.saturating_sub(t);
            assert_eq!(
                invincible(&game, d),
                u8::try_from(left).unwrap(),
                "{a} step {t}"
            );
            assert_eq!(invincible(&game, a), 0);
        }
    }
}

// Coup actif aux pas 132 à 134 (attaque pressée au pas 123) : aucun effet, ni touche ni recul ;
// l'attaque continue jusqu'à sa récupération (pas 135 à 149), qui ne donne plus de contact. Le
// défenseur est celui d'une partie où l'attaquant n'a rien fait.
#[test]
fn a_hit_on_the_last_invincible_steps_does_nothing() {
    for a in 0..2 {
        let d = 1 - a;
        let mut game = touch_at_100(a);
        hold_until(&mut game, 123, [idle(); 2]);
        let mut twin = game.clone();
        game.advance(&pair(a, attack(), idle()));
        hold_until(&mut game, 136, [idle(); 2]);
        hold_until(&mut twin, 136, [idle(); 2]);
        assert_eq!(
            game.fighters[d], twin.fighters[d],
            "{a}: nothing happened to it"
        );
        assert_eq!(action_of(&game, a), (FighterAction::Recovery, 135));
        assert!(!game.fighters[a].attack_landed, "{a}: no contact given");
        assert_eq!(game.match_view().phase, MatchPhase::Fighting);
        assert_eq!(signals(&game, d), (100, 0, 0, 2));
    }
}

// Coup actif aux pas 133 à 135 (attaque pressée au pas 124) : rien aux pas 133 et 134, la touche au
// pas 135, premier pas sans invincibilité.
#[test]
fn a_hit_touches_again_from_step_135() {
    for a in 0..2 {
        let d = 1 - a;
        let mut game = touch_at_100(a);
        hold_until(&mut game, 124, [idle(); 2]);
        game.advance(&pair(a, attack(), idle()));
        hold_until(&mut game, 135, [idle(); 2]);
        assert_eq!(action_of(&game, a), (FighterAction::Active, 133));
        assert_eq!(
            signals(&game, d),
            (100, 0, 0, 2),
            "{a}: nothing at 133 and 134"
        );
        game.advance(&[idle(); 2]);
        assert_eq!(signals(&game, d), (135, 0, 0, 1), "{a}");
        let m = game.match_view();
        assert_eq!((m.phase, m.phase_since), (MatchPhase::HitStop, 136));
    }
}

// Spec 009, critère 3 (réponse 90) : l'invincible se déplace et pare sans perdre son
// invincibilité ; elle baisse comme sans rien faire (20 pas à venir après le pas 114, 13 après le pas 121). Il attaque
// au pas 105 : son invincibilité tombe à 0 dès ce pas, et sa touche au pas 114 compte (cas limite
// de la spec 005). L'autre est alors invincible aux pas 119 à 148.
#[test]
fn the_invincible_one_keeps_it_moving_and_parrying_and_loses_it_attacking() {
    for a in 0..2 {
        let d = 1 - a;
        let towards = towards_attacker(a);
        // It moves: runs and jumps from step 105 to step 114.
        let mut moving = touch_at_100(a);
        hold_until(&mut moving, 105, [idle(); 2]);
        let before = body(&moving, d).pos;
        moving.advance(&pair(d, with_jump(towards, PRESS), idle()));
        hold_until(&mut moving, 115, pair(d, with_jump(towards, HOLD), idle()));
        assert_ne!(body(&moving, d).pos, before, "{a}");
        assert_eq!(invincible(&moving, d), 20, "{a}: kept while moving");
        // It parries at step 105: kept, through the window and the missed parry.
        let mut parrying = touch_at_100(a);
        hold_until(&mut parrying, 105, [idle(); 2]);
        parrying.advance(&pair(d, parry(Vertical::None), idle()));
        assert_eq!(action_of(&parrying, d), (FighterAction::Parry, 105));
        assert_eq!(invincible(&parrying, d), 29, "{a}: kept while parrying");
        hold_until(&mut parrying, 122, [idle(); 2]);
        assert_eq!(action_of(&parrying, d), (FighterAction::ParryMissed, 119));
        assert_eq!(invincible(&parrying, d), 13, "{a}");

        // It attacks at step 105: invincibility at 0 from this step; touch at step 114.
        let mut game = touch_at_100(a);
        hold_until(&mut game, 105, [idle(); 2]);
        assert_eq!(invincible(&game, d), 30);
        game.advance(&pair(d, attack(), idle()));
        assert_eq!(action_of(&game, d), (FighterAction::Preparation, 105));
        assert_eq!(
            invincible(&game, d),
            0,
            "{a}: lost at the step the attack starts"
        );
        hold_until(&mut game, 115, [idle(); 2]);
        assert_eq!(signals(&game, a), (114, 0, 0, 2), "{a}: the touch counts");
        assert_eq!((invincible(&game, d), invincible(&game, a)), (0, 30));
        for _ in 115..=118 {
            game.advance(&[idle(); 2]);
            assert_eq!((invincible(&game, d), invincible(&game, a)), (0, 30));
        }
        game.advance(&[idle(); 2]);
        assert_eq!(game.match_view().phase, MatchPhase::Fighting);
        assert_eq!((invincible(&game, d), invincible(&game, a)), (0, 29));
        hold_until(&mut game, 148, [idle(); 2]);
        assert_eq!(invincible(&game, a), 1, "{a}: step 148 is its last one");
        game.advance(&[idle(); 2]);
        assert_eq!(invincible(&game, a), 0);
    }
}

// Spec 009, critère 3 : l'attaque fait perdre l'invincibilité au pas même où elle part. Coup de
// l'attaquant actif aux pas 114 à 116 (pressé au pas 105) ; le touché, encore invincible, presse
// Action au pas 114 (sa préparation commence) : le coup le touche au pas 114. Sans son attaque, le
// même coup ne fait rien. Échange des emplacements.
#[test]
fn a_hit_touches_the_invincible_one_at_the_step_its_attack_starts() {
    for a in 0..2 {
        let d = 1 - a;
        for attacks in [true, false] {
            let mut start = touch_at_100(a);
            hold_until(&mut start, 105, [idle(); 2]);
            let at_114 = if attacks {
                pair(a, idle(), attack())
            } else {
                [idle(); 2]
            };
            let game = assert_swap(
                &start,
                115,
                [idle(); 2],
                &[(105, pair(a, attack(), idle())), (114, at_114)],
            );
            if attacks {
                assert_eq!(signals(&game, d), (114, 0, 0, 1), "{a}");
                assert_eq!(game.match_view().phase, MatchPhase::HitStop);
            } else {
                assert_eq!(signals(&game, d), (100, 0, 0, 2), "{a}");
                assert_eq!(invincible(&game, d), 20);
                assert_eq!(game.match_view().phase, MatchPhase::Fighting);
            }
        }
    }
}

// (H) Un coup sur un invincible ne donne aucun contact, même dans sa fenêtre de parade : rien
// n'est paré, l'attaquant n'est pas étourdi, la fenêtre se ferme en parade ratée. Coup actif aux
// pas 114 à 116 (attaque pressée au pas 105), parade pressée au pas 112, fenêtre aux pas 112 à 125,
// parade ratée au pas 126.
#[test]
fn a_parry_parries_nothing_while_invincible() {
    for a in 0..2 {
        let d = 1 - a;
        let mut game = touch_at_100(a);
        hold_until(&mut game, 105, [idle(); 2]);
        game.advance(&pair(a, attack(), idle()));
        hold_until(&mut game, 112, [idle(); 2]);
        game.advance(&pair(d, parry(Vertical::None), idle()));
        hold_until(&mut game, 127, [idle(); 2]);
        assert_eq!(signals(&game, d), (100, 0, 0, 2), "{a}");
        assert_eq!(action_of(&game, a), (FighterAction::Recovery, 117));
        assert_eq!(action_of(&game, d), (FighterAction::ParryMissed, 126));
    }
}

// Attaques pressées au même pas 105, dont celle de l'invincible : son invincibilité tombe à 0
// (spec 009, critère 3), et les deux coups font un choc ordinaire au pas 114 (critère 23 de la
// spec 003). Un invincible n'a jamais de coup vivant : son attaque y a mis fin.
#[test]
fn the_hit_of_the_invincible_one_clashes_as_any_other() {
    for a in 0..2 {
        let mut game = touch_at_100(a);
        hold_until(&mut game, 105, [idle(); 2]);
        game.advance(&[attack(), attack()]);
        assert_eq!(invincible(&game, 1 - a), 0, "{a}");
        hold_until(&mut game, 115, [idle(); 2]);
        for slot in 0..2 {
            assert_eq!(game.fighter_view(slot).clashed_at, 114, "{a} slot {slot}");
            assert_eq!(
                game.fighter_view(slot).hit_at,
                if slot == a { 0 } else { 100 }
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Déterminisme et rollback : l'invincibilité fait partie de l'état.

/// Inputs drawn from `seed` for both fighters, close to each other: attacks and parries pressed
/// often, so that touches, hit stops and invincibilities follow one another.
fn close_fight(seed: u64, steps: u32) -> Vec<[StepInput; 2]> {
    let mut rng = Rng::from_seed(seed);
    (0..steps)
        .map(|_| {
            core::array::from_fn(|_| {
                let mut input = idle();
                match rng.below(12) {
                    0 => input.action = PRESS,
                    1 => input.parry = PRESS,
                    2 => input.direction.horizontal = L,
                    3 => input.direction.horizontal = R,
                    _ => {}
                }
                input
            })
        })
        .collect()
}

/// Plays `inputs` from a duel at step 91 (slot 0 close to slot 1); checksum after each step.
fn play(inputs: &[[StepInput; 2]]) -> (Sabre, Vec<u64>) {
    let mut game = duel(0, 91, NEAR);
    let sums = inputs
        .iter()
        .map(|step| {
            game.advance(step);
            game.checksum()
        })
        .collect();
    (game, sums)
}

// Même graine, mêmes entrées : deux exécutions donnent les mêmes sommes, pas après pas, à travers
// des touches et des invincibilités (le test le vérifie dans les vues). Tirage 6 depuis la spec
// 009, tâche 6 : avec la parade ratée immobile, le tirage 5 ne donnait plus que 55 pas
// d'invincibilité (60 au moins demandés).
#[test]
fn touches_and_invincibility_are_deterministic() {
    let inputs = close_fight(6, 1500);
    let (game, sums) = play(&inputs);
    let (again, sums_again) = play(&inputs);
    assert_eq!(sums, sums_again);
    assert_eq!(game, again);

    let mut game = duel(0, 91, NEAR);
    let (mut touches, mut invincible_steps) = (0, 0);
    for step in &inputs {
        game.advance(step);
        for slot in 0..2 {
            let v = game.fighter_view(slot);
            touches += u32::from(v.hit_at == game.step());
            invincible_steps += u32::from(v.invincible_left > 0);
        }
    }
    assert!(
        touches >= 3 && invincible_steps >= 60,
        "{touches} {invincible_steps}"
    );
}

// Cas limite : un rollback qui annule une touche annule l'invincibilité avec elle. La partie
// sauvegardée après le pas 97 joue la touche du pas 100 et son invincibilité, puis est écrasée par
// la sauvegarde et joue une autre branche, où le coup est paré : elle est celle d'une partie qui
// n'a joué que cette branche.
#[test]
fn a_rollback_that_cancels_a_touch_cancels_the_invincibility() {
    for a in 0..2 {
        let d = 1 - a;
        let mut game = duel(a, 91, NEAR);
        game.advance(&pair(a, attack(), idle()));
        hold_until(&mut game, 98, [idle(); 2]);
        let save = game.clone();
        let mut only_branch = game.clone();
        hold_until(&mut game, 120, [idle(); 2]);
        assert_eq!(invincible(&game, d), 15, "{a}");
        // The other branch: the defender parries at step 98, the hit of step 100 is parried.
        game.clone_from(&save);
        for g in [&mut game, &mut only_branch] {
            g.advance(&pair(d, parry(Vertical::None), idle()));
            hold_until(g, 140, [idle(); 2]);
        }
        assert_eq!(game, only_branch);
        assert_eq!(game.checksum(), only_branch.checksum());
        assert_eq!(signals(&game, d), (0, 100, 0, 3), "{a}");
        assert_eq!(invincible(&game, d), 0);
    }
}
