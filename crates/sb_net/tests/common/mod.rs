//! Outils partagés des tests d'intégration de `sb_net` (spec 002) : le générateur
//! d'« entrées tirées ». Graine fixe, entrées différentes pour chaque joueur, touches tenues
//! sur plusieurs pas, uniquement des entrées valides. Loi de `long_inputs` dans
//! `crates/sb_sim/tests/determinism.rs`, plus un tirage pour la parade (ADR 0013 : la suite
//! des tirages n'est donc plus la même), réécrite ici car les tirages de `sb_sim::Rng` sont
//! privés et `sb_sim` ne change pas. Aussi : la construction à la main des requêtes de GGRS, la
//! conduite d'une session de test de synchronisation (`sync`) et celle de deux sessions pair à
//! pair reliées en mémoire (`duel`, spec 003), et celle de N sessions sur un maillage en mémoire
//! (`group`, spec 006). Le socket UDP gardé d'une session à la suivante (`held`). Les manches
//! de Last Stand et la lecture de leurs événements (`last_stand`,
//! spec 006, tâches 21 et 23).

// Chaque fichier de test n'utilise qu'une partie de ce module.
#![allow(dead_code)]

pub mod duel;
pub mod group;
pub mod held;
pub mod last_stand;
pub mod sync;

use ggrs::{Frame, GameStateCell, GgrsRequest, InputStatus};
use sb_net::{NetInput, Request};
use sb_sim::{
    Button, ContenderAction, Direction, Horizontal, LastStand, MiniGame, StepInput, Vertical,
};

/// Seed of the drawn inputs, unless a test needs another one.
pub const DRAWN_SEED: u64 = 2026;

/// Steps of a long drawn run: one minute of play.
pub const DRAWN_STEPS: usize = 3600;

/// Test-only draw, fixed seed: SplitMix64, as in the tests of `sb_sim`.
pub struct Draw(pub u64);

impl Draw {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Integer in `[0, n[`, from the high 32 bits of one draw (ADR 0002).
    pub fn below(&mut self, n: u32) -> u32 {
        u32::try_from(((self.next_u64() >> 32) * u64::from(n)) >> 32).unwrap()
    }
}

/// Next input of a player who keeps a direction for a while, holds jump, and taps the buttons
/// now and then. Which poses they reach is checked in `sync_test.rs`.
pub fn draw_input(draw: &mut Draw, last: StepInput) -> StepInput {
    let mut input = last;
    input.jump.pressed = false;
    input.action.pressed = false;
    input.defense.pressed = false;
    input.parry.pressed = false;
    if draw.below(20) == 0 {
        input.direction.horizontal = [
            Horizontal::None,
            Horizontal::Left,
            Horizontal::Right,
            Horizontal::Right,
        ][draw.below(4) as usize];
    }
    if draw.below(40) == 0 {
        input.direction.vertical =
            [Vertical::None, Vertical::Up, Vertical::Down][draw.below(3) as usize];
    }
    if draw.below(8) == 0 {
        let down = !input.jump.held;
        input.jump = Button {
            pressed: down || draw.below(4) == 0,
            held: down,
        };
    }
    if draw.below(30) == 0 {
        input.jump.pressed = true;
    }
    input.action.pressed = draw.below(50) == 0;
    input.defense.pressed = draw.below(60) == 0;
    // Parry (ADR 0013): carried like the other buttons; the sabre reads it since spec 005, task 3.
    if draw.below(45) == 0 {
        let down = !input.parry.held;
        input.parry = Button {
            pressed: down,
            held: down,
        };
    }
    input
}

/// Drawn inputs: `inputs[i][slot]` is the input of player `slot` for step `i + 1`. One draw
/// for all players, slot after slot, so that every player gets their own inputs.
pub fn drawn_inputs(seed: u64, players: usize, steps: usize) -> Vec<Vec<StepInput>> {
    let mut draw = Draw(seed);
    let mut last = vec![StepInput::default(); players];
    (0..steps)
        .map(|_| {
            for input in &mut last {
                *input = draw_input(&mut draw, *input);
            }
            last.clone()
        })
        .collect()
}

/// Request to save the game of frame `frame` into `cell`.
pub fn save<G: MiniGame + 'static>(cell: &GameStateCell<G>, frame: Frame) -> Request<G> {
    GgrsRequest::SaveGameState {
        cell: cell.clone(),
        frame,
    }
}

/// Drawn inputs for `game` (Last Stand of `players` players, never advanced), played along
/// here: every player walks to the nearest one, stays off the edges, then strikes, charges or
/// parries at random. Played with an input delay, the game drifts from the one played here but
/// keeps the fights; what they reach depends on the seed: each test that plays one checks it
/// (`last_stand::fight_events`).
pub fn drawn_fight(
    seed: u64,
    mut game: LastStand,
    players: usize,
    steps: usize,
) -> Vec<Vec<StepInput>> {
    let mut draw = Draw(seed ^ 0x57a4_d000);
    let mut held = vec![0u32; players];
    let mut parry = vec![0u32; players];
    (0..steps)
        .map(|_| {
            let platform = game.platform_view();
            let x: Vec<i32> = (0..players).map(|s| game.player_view(s).pos.x).collect();
            let inputs: Vec<StepInput> = (0..players)
                .map(|slot| {
                    let nearest = (0..players)
                        .filter(|&s| s != slot && game.contender_view(s).eliminated_at == 0)
                        .map(|s| x[s] - x[slot])
                        .min_by_key(|gap| gap.abs())
                        .unwrap_or(0);
                    let toward = |gap: i32| {
                        if gap > 0 {
                            Horizontal::Right
                        } else {
                            Horizontal::Left
                        }
                    };
                    let margin = 120 * 256;
                    let horizontal = if x[slot] < platform.left + margin {
                        Horizontal::Right
                    } else if x[slot] > platform.right - margin {
                        Horizontal::Left
                    } else if nearest.abs() > 60 * 256 || draw.below(3) == 0 {
                        toward(nearest)
                    } else {
                        Horizontal::None
                    };
                    let vertical = match draw.below(6) {
                        0 => Vertical::Up,
                        1 => Vertical::Down,
                        _ => Vertical::None,
                    };
                    let odds = if nearest.abs() < 80 * 256 { 10 } else { 150 };
                    let strike = held[slot] == 0 && draw.below(odds) == 0;
                    if strike {
                        held[slot] = if draw.below(3) == 0 {
                            20 + draw.below(30)
                        } else {
                            2
                        };
                    }
                    // Une parade en réponse à un coup qui se prépare tout près, ou dans le vide.
                    let threat = (0..players).any(|s| {
                        s != slot
                            && (x[s] - x[slot]).abs() < 90 * 256
                            && game.contender_view(s).action == ContenderAction::Preparation
                    });
                    let odds = if threat { 3 } else { 150 };
                    let parries = parry[slot] == 0 && draw.below(odds) == 0;
                    if parries {
                        parry[slot] = 3;
                    }
                    let input = StepInput {
                        direction: Direction {
                            horizontal,
                            vertical,
                        },
                        jump: Button {
                            pressed: draw.below(90) == 0,
                            held: draw.below(2) == 0,
                        },
                        action: Button {
                            pressed: strike,
                            held: held[slot] > 0,
                        },
                        defense: Button {
                            pressed: draw.below(120) == 0,
                            held: false,
                        },
                        parry: Button {
                            pressed: parries,
                            held: parry[slot] > 0,
                        },
                    };
                    held[slot] = held[slot].saturating_sub(1);
                    parry[slot] = parry[slot].saturating_sub(1);
                    input
                })
                .collect();
            game.advance(&inputs);
            inputs
        })
        .collect()
}

/// Request to load the game of frame `frame` from `cell`.
pub fn load<G: MiniGame + 'static>(cell: &GameStateCell<G>, frame: Frame) -> Request<G> {
    GgrsRequest::LoadGameState {
        cell: cell.clone(),
        frame,
    }
}

/// Request to advance one step with `inputs`, all confirmed.
pub fn advance<G: MiniGame + 'static>(inputs: &[StepInput]) -> Request<G> {
    GgrsRequest::AdvanceFrame {
        inputs: inputs
            .iter()
            .map(|&input| (NetInput::from(input), InputStatus::Confirmed))
            .collect(),
    }
}
