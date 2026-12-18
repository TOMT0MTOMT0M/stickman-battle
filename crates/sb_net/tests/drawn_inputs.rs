//! Le générateur d'« entrées tirées » des tests de `sb_net` (spec 002, vocabulaire) tient ce
//! qu'il promet : reproductible, différent par joueur, touches tenues, entrées valides.

mod common;

use common::{DRAWN_SEED, DRAWN_STEPS, Draw, drawn_inputs};
use sb_sim::{MAX_PLAYERS, StepInput};

#[test]
fn the_draw_matches_the_reference_values() {
    let mut draw = Draw(0);
    assert_eq!(draw.next_u64(), 0xe220_a839_7b1d_cdaf);
    let mut draw = Draw(1_234_567);
    assert_eq!(draw.next_u64(), 6_457_827_717_110_365_317);
}

#[test]
fn drawn_inputs_are_reproducible_and_valid() {
    let inputs = drawn_inputs(DRAWN_SEED, MAX_PLAYERS, DRAWN_STEPS);
    assert_eq!(inputs.len(), DRAWN_STEPS);
    assert!(inputs.iter().all(|step| step.len() == MAX_PLAYERS));
    assert_eq!(inputs, drawn_inputs(DRAWN_SEED, MAX_PLAYERS, DRAWN_STEPS));
    assert_ne!(
        inputs,
        drawn_inputs(DRAWN_SEED + 1, MAX_PLAYERS, DRAWN_STEPS)
    );
    for input in inputs.iter().flatten() {
        assert_eq!(StepInput::from_bits(input.to_bits()), Some(*input));
    }
}

#[test]
fn every_player_gets_their_own_inputs() {
    let inputs = drawn_inputs(DRAWN_SEED, MAX_PLAYERS, DRAWN_STEPS);
    for a in 0..MAX_PLAYERS {
        for b in a + 1..MAX_PLAYERS {
            let same = inputs.iter().filter(|step| step[a] == step[b]).count();
            assert!(
                same < DRAWN_STEPS / 2,
                "players {a} and {b}: {same} same steps"
            );
        }
    }
}

#[test]
fn keys_are_held_over_several_steps_and_every_button_is_pressed() {
    let inputs = drawn_inputs(DRAWN_SEED, MAX_PLAYERS, DRAWN_STEPS);
    for slot in 0..MAX_PLAYERS {
        let player: Vec<StepInput> = inputs.iter().map(|step| step[slot]).collect();
        let held = player.iter().filter(|i| i.jump.held).count();
        let held_on = player
            .windows(2)
            .filter(|w| w[0].jump.held && w[1].jump.held);
        assert!(
            held_on.count() > held / 2,
            "player {slot}: jump held over steps"
        );
        let kept = player
            .windows(2)
            .filter(|w| w[0].direction == w[1].direction);
        assert!(
            kept.count() > DRAWN_STEPS * 9 / 10,
            "player {slot}: directions kept"
        );
        for pressed in [
            |i: &StepInput| i.jump.pressed,
            |i: &StepInput| i.action.pressed,
            |i: &StepInput| i.defense.pressed,
            |i: &StepInput| i.parry.pressed,
        ] {
            let count = player.iter().filter(|i| pressed(i)).count();
            assert!(
                count > 0 && count < DRAWN_STEPS / 4,
                "player {slot}: {count}"
            );
        }
    }
}
