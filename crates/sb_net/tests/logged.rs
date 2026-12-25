//! L'enveloppe `Logged` des tests de session (`common/duel.rs`) transmet `bot_input` et
//! `is_active` au jeu enveloppé (spec 013, tâche 2). Sans cela, elle prendrait les valeurs par
//! défaut du contrat, sans erreur : le bot ne jouerait rien et aucun éliminé ne serait reconnu.

mod common;

use common::duel::Logged;
use sb_sim::{Button, Direction, Horizontal, MiniGame, StepInput, Vertical};

const PLAYERS: usize = 3;

/// A fake game whose two answers are never the default ones, and depend on the slot and on the
/// step: slot `s` is out from the end of step `s + 1`, and its bot holds another input at each
/// step.
#[derive(Clone, Debug)]
struct Talkative {
    step: u32,
}

impl MiniGame for Talkative {
    fn advance(&mut self, inputs: &[StepInput]) {
        assert_eq!(inputs.len(), PLAYERS);
        self.step += 1;
    }

    fn step(&self) -> u32 {
        self.step
    }

    fn checksum(&self) -> u64 {
        u64::from(self.step)
    }

    fn ranking(&self) -> Vec<u8> {
        Vec::new()
    }

    fn bot_input(&self, slot: usize) -> StepInput {
        StepInput {
            direction: Direction {
                horizontal: [Horizontal::None, Horizontal::Left, Horizontal::Right][slot],
                vertical: Vertical::Up,
            },
            jump: Button {
                pressed: self.step.is_multiple_of(2),
                held: true,
            },
            ..StepInput::default()
        }
    }

    fn is_active(&self, slot: usize) -> bool {
        self.step as usize <= slot
    }
}

#[test]
fn logged_forwards_the_bot_and_the_activity_of_its_game() {
    let (mut logged, _log) = Logged::new(Talkative { step: 0 });
    let mut bare = Talkative { step: 0 };
    for step in 0..=PLAYERS {
        for slot in 0..PLAYERS {
            assert_ne!(bare.bot_input(slot), StepInput::default());
            assert_eq!(
                logged.bot_input(slot),
                bare.bot_input(slot),
                "bot of slot {slot} after step {step}"
            );
            assert_eq!(
                logged.is_active(slot),
                slot >= step,
                "slot {slot} after step {step}"
            );
        }
        logged.advance(&[StepInput::default(); PLAYERS]);
        bare.advance(&[StepInput::default(); PLAYERS]);
    }
}
