//! Entrées envoyées par GGRS (ADR 0007, pièces 1 et 2) : le format compact de l'ADR 0006
//! (section 2) dans un type sérialisable, et le prédicteur qui n'invente aucun appui.

use sb_sim::StepInput;
use serde::{Deserialize, Serialize};

/// One player's input for one step, in the compact format of `StepInput::to_bits`: the only
/// game data GGRS sends over the network. `NetInput::default()` is 0, nothing touched, which
/// GGRS also uses for a player without input.
///
/// Any `u16` can arrive from another machine: bits refused by `StepInput::from_bits` read as
/// the empty input. Every machine receives the same bits and applies the same rule, so they
/// stay in sync, and a bad packet never stops the game of the others.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NetInput(pub u16);

impl From<StepInput> for NetInput {
    fn from(input: StepInput) -> Self {
        NetInput(input.to_bits())
    }
}

impl From<NetInput> for StepInput {
    /// Invalid bits (an axis at 3, a bit 12 to 15 set) give `StepInput::default()`.
    fn from(input: NetInput) -> Self {
        StepInput::from_bits(input.0).unwrap_or_default()
    }
}

/// The four `pressed` bits of the compact format: `jump`, `action`, `defense`, `parry`
/// (ADR 0013).
const PRESSED_BITS: u16 = 1 << 4 | 1 << 6 | 1 << 8 | 1 << 10;

/// Predicts the input of a player whose input has not arrived: the last one, with the four
/// `pressed` bits cleared. Directions and `held` buttons are kept, so a held jump keeps its
/// height, but no jump, dash, action or parry is ever invented (ADR 0006, ADR 0007).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeldPredictor;

impl ggrs::InputPredictor<NetInput> for HeldPredictor {
    fn predict(previous: NetInput) -> NetInput {
        NetInput(previous.0 & !PRESSED_BITS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ggrs::InputPredictor;
    use sb_sim::{Button, Direction, Horizontal, Vertical};

    const BUTTONS: [Button; 4] = [
        Button {
            pressed: false,
            held: false,
        },
        Button {
            pressed: false,
            held: true,
        },
        Button {
            pressed: true,
            held: false,
        },
        Button {
            pressed: true,
            held: true,
        },
    ];

    /// The 2 304 valid inputs: 3 × 3 directions, 4 states for each of the 4 buttons.
    fn all_valid_inputs() -> Vec<StepInput> {
        let mut inputs = Vec::new();
        for horizontal in [Horizontal::None, Horizontal::Left, Horizontal::Right] {
            for vertical in [Vertical::None, Vertical::Up, Vertical::Down] {
                for jump in BUTTONS {
                    for action in BUTTONS {
                        for defense in BUTTONS {
                            for parry in BUTTONS {
                                inputs.push(StepInput {
                                    direction: Direction {
                                        horizontal,
                                        vertical,
                                    },
                                    jump,
                                    action,
                                    defense,
                                    parry,
                                });
                            }
                        }
                    }
                }
            }
        }
        inputs
    }

    // Critère 4 : aller-retour des 2 304 entrées valides (parade comprise, ADR 0013), et entrée
    // par défaut.
    #[test]
    fn every_valid_input_round_trips() {
        let inputs = all_valid_inputs();
        assert_eq!(inputs.len(), 2304);
        let mut all_bits: Vec<u16> = Vec::new();
        for input in inputs {
            let net = NetInput::from(input);
            assert_eq!(net.0, input.to_bits());
            assert_eq!(StepInput::from(net), input, "{net:?}");
            all_bits.push(net.0);
        }
        all_bits.sort_unstable();
        all_bits.dedup();
        assert_eq!(all_bits.len(), 2304, "two inputs share the same bits");
    }

    #[test]
    fn the_default_input_is_the_empty_input() {
        assert_eq!(NetInput::default(), NetInput(0));
        assert_eq!(StepInput::from(NetInput::default()), StepInput::default());
        assert_eq!(NetInput::from(StepInput::default()), NetInput::default());
    }

    // Critère 4 : `serde`, avec `bincode`, le format dans lequel `ggrs` 0.13.0 envoie les
    // entrées. `ggrs` suppose une taille fixe, celle de l'entrée par défaut : 2 octets.
    #[test]
    fn serde_round_trips_with_the_format_of_ggrs() {
        let default_size = bincode::serialized_size(&NetInput::default()).unwrap();
        assert_eq!(default_size, 2);
        let invalid = [NetInput(0b11), NetInput(1 << 12), NetInput(u16::MAX)];
        for net in all_valid_inputs()
            .into_iter()
            .map(NetInput::from)
            .chain(invalid)
        {
            let bytes = bincode::serialize(&net).unwrap();
            assert_eq!(bytes.len() as u64, default_size, "{net:?}");
            let back: NetInput = bincode::deserialize(&bytes).unwrap();
            assert_eq!(back, net);
        }
    }

    // Critère 5 : bits invalides, entrée vide, sans panique. Toutes les valeurs d'un `u16`.
    #[test]
    fn invalid_bits_give_the_empty_input() {
        for bits in [0b11, 0b11 << 2, 0b11 | 1 << 5] {
            assert_eq!(
                StepInput::from(NetInput(bits)),
                StepInput::default(),
                "{bits:#b}"
            );
        }
        for bit in 12..16 {
            let bits = 1 << bit | 0b10;
            assert_eq!(
                StepInput::from(NetInput(bits)),
                StepInput::default(),
                "{bits:#b}"
            );
        }
        let mut valid = 0;
        for bits in 0..=u16::MAX {
            let input = StepInput::from(NetInput(bits));
            match StepInput::from_bits(bits) {
                Some(read) => {
                    valid += 1;
                    assert_eq!(input, read);
                }
                None => assert_eq!(input, StepInput::default(), "{bits:#b}"),
            }
        }
        assert_eq!(valid, 2304);
    }

    // ADR 0013 : une entrée envoyée par une version d'avant la parade (bits 10 et 11 à 0) se
    // lit parade relâchée ; une parade envoyée se lit telle quelle.
    #[test]
    fn the_parry_bits_are_read() {
        let old = NetInput(0b11_10_10_01);
        assert_eq!(StepInput::from(old).parry, Button::default());
        for (bits, parry) in [
            (1 << 10, (true, false)),
            (2 << 10, (false, true)),
            (3 << 10, (true, true)),
        ] {
            let read = StepInput::from(NetInput(bits));
            assert_eq!((read.parry.pressed, read.parry.held), parry, "{bits:#b}");
            assert_eq!(
                StepInput {
                    parry: Button::default(),
                    ..read
                },
                StepInput::default()
            );
        }
    }

    // Critère 6 : directions et `held` gardés, `pressed` à faux, prédiction idempotente.
    #[test]
    fn the_prediction_keeps_held_and_clears_pressed() {
        for input in all_valid_inputs() {
            let predicted = StepInput::from(HeldPredictor::predict(NetInput::from(input)));
            assert_eq!(predicted.direction, input.direction);
            for (got, was) in [
                (predicted.jump, input.jump),
                (predicted.action, input.action),
                (predicted.defense, input.defense),
                (predicted.parry, input.parry),
            ] {
                assert_eq!(
                    got,
                    Button {
                        pressed: false,
                        held: was.held,
                    },
                    "{input:?}"
                );
            }
            let once = HeldPredictor::predict(NetInput::from(input));
            assert_eq!(HeldPredictor::predict(once), once, "{input:?}");
        }
    }

    // Cas limite : appui court (`pressed` sans `held`), prédit : rien n'est inventé.
    #[test]
    fn a_short_press_predicts_nothing() {
        let tap = Button {
            pressed: true,
            held: false,
        };
        let input = StepInput {
            jump: tap,
            action: tap,
            defense: tap,
            parry: tap,
            ..StepInput::default()
        };
        let predicted = HeldPredictor::predict(NetInput::from(input));
        assert_eq!(predicted, NetInput::default());
    }
}
