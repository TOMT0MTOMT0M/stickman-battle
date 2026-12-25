//! Tests de la tâche 2 de la spec 013 : `is_active` de Last Stand (choix 1). Faux dès la fin du
//! pas de l'élimination, pour tous dès la fin de la manche, et jamais vrai de nouveau ; vrai pour
//! un joueur projeté, accroché ou en parade ratée, dont les entrées compteront de nouveau. Un
//! emplacement inactif : ses entrées ne changent plus rien.

use super::ledge::drop_to;
use super::strikes::{duel, play, strike, view};
use super::*;

const COUNTS: [usize; 4] = [2, 3, 5, 8];

fn active(game: &LastStand) -> Vec<bool> {
    (0..game.player_count())
        .map(|slot| game.is_active(slot))
        .collect()
}

/// Everything pressed at once, the side changing at each step.
fn wild(step: u32) -> StepInput {
    StepInput {
        direction: Direction {
            horizontal: if step.is_multiple_of(2) { L } else { R },
            vertical: Vertical::Up,
        },
        jump: PRESS,
        action: PRESS,
        defense: PRESS,
        parry: PRESS,
    }
}

/// Action held, without a new press: a charge goes on.
fn held() -> StepInput {
    StepInput {
        action: HOLD,
        ..idle()
    }
}

/// Plays `steps` steps on copies of `game` that differ only by the inputs of `slots`, all
/// inactive: empty, everything pressed, Action held. The states stay equal at each step.
fn assert_inputs_ignored(game: &LastStand, slots: &[usize], steps: u32) {
    let (mut quiet, mut noisy, mut holding) = (game.clone(), game.clone(), game.clone());
    let all = |input: StepInput| slots.iter().map(|&s| (s, input)).collect::<Vec<_>>();
    for step in 0..steps {
        play(&mut quiet, &[]);
        play(&mut noisy, &all(wild(step)));
        play(&mut holding, &all(held()));
        assert_eq!(noisy.checksum(), quiet.checksum(), "{step} steps after");
        assert_eq!(holding.checksum(), quiet.checksum(), "{step} steps after");
        assert_eq!(noisy, quiet, "{step} steps after");
        assert_eq!(holding, quiet, "{step} steps after");
        assert!(slots.iter().all(|&slot| !quiet.is_active(slot)));
    }
}

/// Steps after which the checksum first depends on the input of `slot`, active all along: a jump
/// pressed again at each step against the empty input. Panics if it never does within 120 steps.
fn steps_until_inputs_count(game: &LastStand, slot: usize) -> u32 {
    let (mut pressed, mut quiet) = (game.clone(), game.clone());
    for steps in 1..=120 {
        assert!(quiet.is_active(slot), "slot {slot}, after {steps} steps");
        play(&mut pressed, &[(slot, with_jump(R, PRESS))]);
        play(&mut quiet, &[]);
        if pressed.checksum() != quiet.checksum() {
            return steps;
        }
    }
    panic!("the inputs of slot {slot} never count");
}

// Les joueurs tombent un par un : chacun est actif à la fin du pas qui précède son élimination,
// inactif dès la fin de ce pas ; les autres restent actifs tant que la manche continue. Au
// dernier, la manche finit et le vainqueur devient inactif au même pas. Rien ne revient.
#[test]
fn inactive_from_the_end_of_the_step_of_the_elimination() {
    for players in COUNTS {
        let mut game = steady(players, 11);
        let mut expected = vec![true; players];
        assert_eq!(active(&game), expected, "{players} players, before step 1");
        for slot in 0..players - 1 {
            // One step above the line, then under it at the next one.
            above_the_line(&mut game, slot, FIRST_FALL + 1);
            play(&mut game, &[]);
            assert_eq!(active(&game), expected, "{players} players, slot {slot}");
            play(&mut game, &[]);
            assert_eq!(view(&game, slot).eliminated_at, game.step());
            expected[slot] = false;
            if slot + 2 == players {
                assert_eq!(game.round_view().over_at, game.step());
                assert_eq!(view(&game, players - 1).eliminated_at, 0, "the winner");
                expected[players - 1] = false;
            }
            assert_eq!(active(&game), expected, "{players} players, slot {slot}");
            for _ in 0..20 {
                play(&mut game, &[]);
                assert_eq!(active(&game), expected, "{players} players, slot {slot}");
            }
        }
        assert_eq!(expected, vec![false; players]);
    }
}

// Tous éliminés au même pas : la manche finit sans joueur en jeu, tous inactifs.
#[test]
fn everyone_falling_together_is_inactive() {
    for players in COUNTS {
        let mut game = steady(players, 12);
        for slot in 0..players {
            above_the_line(&mut game, slot, FIRST_FALL);
        }
        play(&mut game, &[]);
        assert_eq!(game.round_view().over_at, 1);
        assert_eq!(active(&game), vec![false; players]);
    }
}

// Deux chutes au même pas dans une manche qui continue : les deux inactifs dès la fin de ce pas,
// les autres actifs, et les entrées des deux sans effet.
#[test]
fn two_players_falling_together_are_inactive_and_the_round_goes_on() {
    for players in [5, 8] {
        let mut game = steady(players, 17);
        for slot in [1, 3] {
            above_the_line(&mut game, slot, FIRST_FALL);
        }
        play(&mut game, &[]);
        assert_eq!(game.round_view().over_at, 0);
        for slot in 0..players {
            let out = slot == 1 || slot == 3;
            assert_eq!(view(&game, slot).eliminated_at, u32::from(out));
            assert_eq!(game.is_active(slot), !out, "{players} players, slot {slot}");
        }
        assert_inputs_ignored(&game, &[1, 3], 120);
    }
}

// Le vainqueur charge encore au pas de fin : tenir, relâcher ou presser de nouveau Action après
// la fin ne change rien. Témoin : sans la fin, relâcher au même pas change la partie.
#[test]
fn the_charge_of_the_winner_stops_counting_at_the_end() {
    let mut game = steady(2, 18);
    play(&mut game, &[(1, strike(Vertical::None))]);
    while view(&game, 1).action != ContenderAction::Charging {
        play(&mut game, &[(1, held())]);
    }
    let mut going_on = game.clone();
    above_the_line(&mut game, 0, FIRST_FALL);
    play(&mut game, &[(1, held())]);
    assert_eq!(game.round_view().over_at, game.step());
    assert_eq!(view(&game, 1).eliminated_at, 0, "the winner");
    assert_eq!(view(&game, 1).action, ContenderAction::Charging);
    assert_eq!(active(&game), [false; 2]);
    assert_inputs_ignored(&game, &[1], 120);
    assert_inputs_ignored(&game, &[0, 1], 120);

    play(&mut going_on, &[(1, held())]);
    assert_eq!(active(&going_on), [true; 2]);
    let mut released = going_on.clone();
    play(&mut going_on, &[(1, held())]);
    play(&mut released, &[]);
    assert_ne!(released.checksum(), going_on.checksum());
}

// Projeté (perte de contrôle, critère 12 de la spec 006) : ses entrées sont ignorées un moment,
// il reste actif, et elles comptent de nouveau.
#[test]
fn a_knocked_player_stays_active() {
    let mut game = duel(3, 13);
    game.place(1, super::strikes::at(50, 0));
    play(&mut game, &[(0, strike(Vertical::None))]);
    while view(&game, 1).hit_at == 0 {
        play(&mut game, &[]);
    }
    assert_eq!(view(&game, 1).knocked_left, 18);
    assert!(steps_until_inputs_count(&game, 1) > 1, "ignored at first");
    while view(&game, 1).knocked_left > 0 {
        assert_eq!(active(&game), [true; 3]);
        play(&mut game, &[]);
    }
    assert_eq!(active(&game), [true; 3]);
}

// Accroché au rebord (critère 18 de la spec 006) : seul le saut agit, il reste actif.
#[test]
fn a_hanging_player_stays_active() {
    let mut game = steady(3, 14);
    drop_to(&mut game, LedgeSide::Left, px(10), 0);
    play(&mut game, &[]);
    assert_eq!(view(&game, 0).ledge_side, LedgeSide::Left);
    assert_eq!(steps_until_inputs_count(&game, 0), 1, "the jump climbs");
    while view(&game, 0).ledge_since != 0 {
        assert_eq!(active(&game), [true; 3]);
        play(&mut game, &[]);
    }
    assert_eq!(active(&game), [true; 3], "it lets go and falls");
}

// Parade ratée (critère 15 de la spec 006) : immobile, il reste actif, et ses entrées comptent
// de nouveau.
#[test]
fn a_player_in_a_missed_parry_stays_active() {
    let mut game = steady(3, 15);
    let parry = StepInput {
        parry: PRESS,
        ..idle()
    };
    play(&mut game, &[(0, parry)]);
    while view(&game, 0).action == ContenderAction::Parry {
        assert_eq!(active(&game), [true; 3]);
        play(&mut game, &[]);
    }
    assert_eq!(view(&game, 0).action, ContenderAction::ParryMissed);
    assert!(steps_until_inputs_count(&game, 0) > 1, "ignored at first");
    while view(&game, 0).action == ContenderAction::ParryMissed {
        assert_eq!(active(&game), [true; 3]);
        play(&mut game, &[]);
    }
    assert_eq!(active(&game), [true; 3]);
}

#[test]
#[should_panic(expected = "index out of bounds")]
fn is_active_past_the_players_panics() {
    let _ = LastStand::new(3, 1).is_active(3);
}

// La fin de la manche ne cache pas un emplacement faux.
#[test]
#[should_panic(expected = "index out of bounds")]
fn is_active_past_the_players_panics_after_the_end_too() {
    let mut game = steady(2, 1);
    above_the_line(&mut game, 0, FIRST_FALL);
    play(&mut game, &[]);
    assert_eq!(game.round_view().over_at, 1);
    let _ = game.is_active(2);
}

/// Steps played after the end of a drawn round.
const AFTER_THE_END: u32 = 120;

// « Inactif = entrées sans effet » : une manche tirée, jouée jusqu'à la fin et 120 pas après.
// À chaque pas, quatre parties ne diffèrent que par les entrées des emplacements inactifs :
// tirées, vides, toutes les touches à la fois, Action tenue sans nouvel appui. Même somme et même état à chaque pas.
#[test]
fn the_inputs_of_an_inactive_slot_change_nothing() {
    for players in COUNTS {
        let mut game = LastStand::new(players, 5);
        let mut rng = Rng::from_seed(77 + u64::try_from(players).unwrap());
        let mut last = vec![idle(); players];
        let (mut quiet, mut noisy, mut holding) = (game.clone(), game.clone(), game.clone());
        let mut left = AFTER_THE_END;
        // Inputs replaced by another one, during the round and after it.
        let (mut replaced_in_play, mut replaced_after) = (0, 0);
        while left > 0 {
            assert!(game.step() < 20_000, "{players} players: the round ends");
            let before = active(&game);
            let over = game.round_view().over_at != 0;
            drawn_run(&mut game, &mut rng, &mut last, 1);
            let with = |other: StepInput| -> Vec<StepInput> {
                let one = |(&input, &active)| if active { input } else { other };
                last.iter().zip(&before).map(one).collect()
            };
            let (empty, pressed) = (with(idle()), with(wild(game.step())));
            quiet.advance(&empty);
            noisy.advance(&pressed);
            holding.advance(&with(held()));
            let replaced = last.iter().zip(&empty).filter(|(a, b)| a != b).count();
            if over {
                replaced_after += replaced;
                left -= 1;
            } else {
                replaced_in_play += replaced;
            }

            let step = game.step();
            assert_eq!(quiet.checksum(), game.checksum(), "{players}, step {step}");
            assert_eq!(noisy.checksum(), game.checksum(), "{players}, step {step}");
            assert_eq!(
                holding.checksum(),
                game.checksum(),
                "{players}, step {step}"
            );
            assert_eq!(quiet, game, "{players}, step {step}");
            assert_eq!(noisy, game, "{players}, step {step}");
            assert_eq!(holding, game, "{players}, step {step}");
            for (slot, (now, before)) in active(&game).into_iter().zip(before).enumerate() {
                assert!(before || !now, "slot {slot} active again at step {step}");
                let out = view(&game, slot).eliminated_at != 0;
                assert_eq!(
                    now,
                    !out && game.ranking().is_empty(),
                    "slot {slot}, {step}"
                );
            }
        }
        std::println!(
            "{players} players: over at step {}, inputs replaced: {replaced_in_play} in play, \
             {replaced_after} after",
            game.round_view().over_at
        );
        // With 2 players, the first elimination ends the round.
        assert_eq!(replaced_in_play > 0, players > 2, "{players} players");
        assert!(replaced_after > 0, "{players} players");
    }
}

// Témoin : les entrées d'un emplacement actif finissent par compter, pour chacun, même quand
// d'autres sont déjà éliminés. Sans lui, un jeu sourd à toute entrée passerait le test du dessus.
#[test]
fn the_inputs_of_an_active_slot_end_up_counting() {
    for players in COUNTS {
        let mut game = steady(players, 16);
        for slot in 0..players {
            assert_eq!(steps_until_inputs_count(&game, slot), 1, "slot {slot}");
        }
        if players > 2 {
            above_the_line(&mut game, 0, FIRST_FALL);
            play(&mut game, &[]);
            assert!(!game.is_active(0));
            for slot in 1..players {
                assert_eq!(steps_until_inputs_count(&game, slot), 1, "slot {slot}");
            }
        }
    }
}
