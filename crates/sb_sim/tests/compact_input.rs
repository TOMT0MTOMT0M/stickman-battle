//! Format compact des entrées (ADR 0006 section 2) : `StepInput::to_bits` et `from_bits`.
//! Bits 0-1 : horizontal ; 2-3 : vertical ; 4 : `jump.pressed` ; 5 : `jump.held` ; 6-7 :
//! `action` ; 8-9 : `defense` ; 10-11 : `parry` (ADR 0013), dans le même ordre ; bits 12 à 15
//! à 0.

use sb_sim::{Button, Direction, Horizontal, StepInput, Vertical};

const HORIZONTALS: [Horizontal; 3] = [Horizontal::None, Horizontal::Left, Horizontal::Right];
const VERTICALS: [Vertical; 3] = [Vertical::None, Vertical::Up, Vertical::Down];

fn button(bits: u8) -> Button {
    Button {
        pressed: bits & 1 != 0,
        held: bits & 2 != 0,
    }
}

/// Every value a `StepInput` can take: 3 × 3 × 4 × 4 × 4 × 4 = 2 304.
fn every_input() -> Vec<StepInput> {
    let mut all = Vec::new();
    for horizontal in HORIZONTALS {
        for vertical in VERTICALS {
            for buttons in 0..=u8::MAX {
                all.push(StepInput {
                    direction: Direction {
                        horizontal,
                        vertical,
                    },
                    jump: button(buttons),
                    action: button(buttons >> 2),
                    defense: button(buttons >> 4),
                    parry: button(buttons >> 6),
                });
            }
        }
    }
    all
}

// Bits figés, écrits à la main d'après l'ADR 0006 : changer le format casse les replays, les
// fantômes et le réseau.
#[test]
fn bits_are_frozen() {
    let none = Button::default();
    let pressed = Button {
        pressed: true,
        held: false,
    };
    let held = Button {
        pressed: false,
        held: true,
    };
    let both = Button {
        pressed: true,
        held: true,
    };
    let input = |horizontal, vertical, jump, action, defense| StepInput {
        direction: Direction {
            horizontal,
            vertical,
        },
        jump,
        action,
        defense,
        parry: none,
    };
    let with_parry = |input: StepInput, parry| StepInput { parry, ..input };
    use Horizontal as H;
    use Vertical as V;
    let cases = [
        (StepInput::default(), 0b00_00_00_00_00),
        (input(H::Left, V::None, none, none, none), 0b00_00_00_00_01),
        (input(H::Right, V::None, none, none, none), 0b00_00_00_00_10),
        (input(H::None, V::Up, none, none, none), 0b00_00_00_01_00),
        (input(H::None, V::Down, none, none, none), 0b00_00_00_10_00),
        (
            input(H::None, V::None, pressed, none, none),
            0b00_00_01_00_00,
        ),
        (input(H::None, V::None, held, none, none), 0b00_00_10_00_00),
        (
            input(H::None, V::None, none, pressed, none),
            0b00_01_00_00_00,
        ),
        (input(H::None, V::None, none, held, none), 0b00_10_00_00_00),
        (
            input(H::None, V::None, none, none, pressed),
            0b01_00_00_00_00,
        ),
        (input(H::None, V::None, none, none, held), 0b10_00_00_00_00),
        (
            input(H::Right, V::Down, both, held, pressed),
            0b01_10_11_10_10,
        ),
        (input(H::Left, V::Up, held, both, both), 0x3e5),
        (input(H::Right, V::Down, both, both, both), 0x3fa),
        // Parry (ADR 0013): bit 10 `pressed`, bit 11 `held`.
        (
            with_parry(StepInput::default(), pressed),
            0b01_00_00_00_00_00,
        ),
        (with_parry(StepInput::default(), held), 0b10_00_00_00_00_00),
        (with_parry(StepInput::default(), both), 0b11_00_00_00_00_00),
        (
            with_parry(input(H::Left, V::Up, held, both, both), pressed),
            0x7e5,
        ),
        (
            with_parry(input(H::Right, V::Down, both, both, both), both),
            0xffa,
        ),
        (
            with_parry(input(H::None, V::None, none, none, pressed), held),
            0b10_01_00_00_00_00,
        ),
    ];
    for (input, bits) in cases {
        assert_eq!(input.to_bits(), bits, "{input:?}");
        assert_eq!(StepInput::from_bits(bits), Some(input), "{bits:#06x}");
    }
}

#[test]
fn every_valid_input_round_trips() {
    let all = every_input();
    assert_eq!(all.len(), 2304);
    let mut bits: Vec<u16> = all.iter().map(|input| input.to_bits()).collect();
    for (input, &b) in all.iter().zip(&bits) {
        assert!(b < 1 << 12, "{input:?} uses a bit above 11: {b:#06x}");
        assert_eq!(StepInput::from_bits(b), Some(*input), "{b:#06x}");
    }
    // Two different inputs never share their bits.
    bits.sort_unstable();
    bits.dedup();
    assert_eq!(bits.len(), 2304);
}

// Sur les 65 536 valeurs d'un `u16`, exactement les 2 304 valides sont acceptées : aucune avec
// un axe à 3 ou un bit de 12 à 15, et l'aller-retour redonne la même valeur.
#[test]
fn every_invalid_value_is_rejected() {
    let mut accepted = 0;
    for bits in 0..=u16::MAX {
        let axis_at_3 = bits & 0b11 == 0b11 || (bits >> 2) & 0b11 == 0b11;
        let high_bit = bits >> 12 != 0;
        match StepInput::from_bits(bits) {
            Some(input) => {
                assert!(!axis_at_3 && !high_bit, "{bits:#06x} accepted");
                assert_eq!(input.to_bits(), bits);
                accepted += 1;
            }
            None => assert!(axis_at_3 || high_bit, "{bits:#06x} rejected"),
        }
    }
    assert_eq!(accepted, 2304);
}

// Une entrée écrite avant la parade (ADR 0013) a ses bits 10 et 11 à 0 : les 576 valeurs que
// l'ancien format acceptait se relisent toutes, parade relâchée, et se réécrivent à l'identique.
// Les replays figés, le replay de référence et le réseau en dépendent.
#[test]
fn every_old_input_reads_with_the_parry_released() {
    let mut old = 0;
    for bits in 0..1_u16 << 10 {
        let axis_at_3 = bits & 0b11 == 0b11 || (bits >> 2) & 0b11 == 0b11;
        if axis_at_3 {
            assert_eq!(StepInput::from_bits(bits), None, "{bits:#06x}");
            continue;
        }
        let input = StepInput::from_bits(bits).expect("an old input is still valid");
        assert_eq!(input.parry, Button::default(), "{bits:#06x}");
        assert_eq!(input.to_bits(), bits);
        old += 1;
    }
    assert_eq!(old, 576);
}

// Chaque état du bouton de parade fait l'aller-retour, quelles que soient les autres entrées,
// et ne touche à aucun autre champ.
#[test]
fn the_parry_round_trips_in_every_state() {
    for input in every_input() {
        for parry in 0..4_u8 {
            let with = StepInput {
                parry: button(parry),
                ..input
            };
            let bits = with.to_bits();
            assert_eq!(bits >> 10, u16::from(parry), "{with:?}");
            assert_eq!(
                bits & 0x3ff,
                StepInput {
                    parry: Button::default(),
                    ..input
                }
                .to_bits()
            );
            assert_eq!(StepInput::from_bits(bits), Some(with));
        }
    }
}
