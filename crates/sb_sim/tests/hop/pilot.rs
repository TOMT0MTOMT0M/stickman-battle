//! Manches entières de Hop pour les tests (spec 017, tâches 3 et 8) : un pilote qui joue juste en
//! lisant les vues, et des manches écrites où chacun tombe à un moment choisi.
//!
//! Un seul fichier pour plusieurs crates, comme `last_stand/round.rs` : `sb_sim` (critères 8, 9,
//! 10 et 24, manches figées, `tests/hop.rs`) et `sb_net` (test de synchronisation), qui l'inclut
//! par `#[path]`. Il ne passe que par l'interface publique de `sb_sim`. Il ne contient aucune
//! règle : il lit les vues et choisit des touches.
//!
//! **Pilote** (`Pilot`). Il ne connaît que le prochain passage de chaque laser (`Next`). Il saute
//! le laser bas dès que le saut le permet, jamais avant un laser haut qui passe d'abord : sauter
//! au plus tôt, c'est aussi retomber au plus tôt, ce qui laisse le plus de place à la suite. S'il
//! survit, la suite se passe : jamais de faux succès. S'il meurt, elle est sans doute
//! infranchissable, sans que ce soit sûr : il ignore qu'un saut tenu peut partir 3 pas plus tôt
//! (L − 42), donc une fausse alerte est possible. S'il ne sait pas encore quand passe le laser
//! haut, il attend le dernier moment. Il tient Bas au passage du laser haut. Le reste est tiré au
//! hasard et ne doit rien changer : la marche, surtout près des bords de la piste, le moment où il
//! se baisse, et l'appui en l'air juste avant l'atterrissage, que le kit garde en mémoire, pour
//! deux sauts qui s'enchaînent.
//!
//! **Manche écrite** (`Round`). Chaque joueur a au plus une faute (`Fault`), à partir d'un pas
//! donné : il tombe au premier passage qu'elle ne franchit pas. Un éliminé continue d'appuyer au
//! hasard : ses entrées circulent, la simulation doit les ignorer.
//!
//! Les valeurs figées (`FROZEN_HOP_RUN`) dépendent de ce fichier : le changer oblige à les
//! recopier, sans monter `SIM_VERSION`.

// Each test crate uses its own part of this file.
#![allow(dead_code)]

use sb_sim::{Beam, Button, Hop, Horizontal, MiniGame, StepInput, UNITS_PER_PIXEL, Vertical};

/// Earliest jump over a low pass at step L: L − 39 (spec 017, « Le calcul »), tapped or held.
pub const EARLIEST_JUMP: u32 = 39;

/// Steps from the start of a jump to the landing (spec 017, table « Saut »), tapped then held.
pub const TAPPED_FLIGHT: u32 = 42;
pub const HELD_FLIGHT: u32 = 45;

/// Steps during which a held jump keeps the button: past the top, let go before the landing.
const HOLD_STEPS: u32 = 38;

/// A press in the air comes at most this many steps before the jump it asks for: the memory of
/// the kit.
const EARLY_STEPS: u32 = 6;

/// Room to the end of the track under which the pilot stays around that end for a while.
const NEAR_END: i32 = 250 * UNITS_PER_PIXEL;

/// Test-only draw, fixed seed: SplitMix64, as in the other tests of the workspace.
#[derive(Clone)]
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

    /// True one time in `n`.
    fn one_in(&mut self, n: u32) -> bool {
        self.below(n) == 0
    }
}

// ---------------------------------------------------------------------------------------------
// The pilot.

/// What a pilot knows of the next pass of a beam.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// The beam is not in play: no pass for a long time.
    Absent,
    /// It will pass, the pilot does not know when.
    Unread,
    /// It passes at this step.
    At(u32),
}

/// The next pass of the low beam, then of the high one, as the views give them.
pub fn read_queue(game: &Hop) -> [Next; 2] {
    [Beam::Low, Beam::High].map(|beam| match game.beam_view(beam) {
        None => Next::Absent,
        Some(view) if view.next_pass == 0 => Next::Unread,
        Some(view) => Next::At(view.next_pass),
    })
}

/// How a pilot jumps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    /// The button is held through the jump: 3 steps longer in the air.
    pub held: bool,
    /// Steps lost on each jump, from the first step at which it was possible.
    pub late: u32,
    /// The end of the track the player pushes against from start to end. `None`: it strolls.
    pub against: Horizontal,
    /// Trial: the earliest jump over a low pass, in steps before it.
    pub reach: u32,
}

/// The button let go at once, no time lost.
pub const TAPPED: Style = Style {
    held: false,
    late: 0,
    against: Horizontal::None,
    reach: EARLIEST_JUMP,
};
/// The button held, no time lost: the longest jump, so the hardest.
pub const HELD: Style = Style {
    held: true,
    late: 0,
    against: Horizontal::None,
    reach: EARLIEST_JUMP,
};

/// Plays one slot (module doc).
#[derive(Clone)]
pub struct Pilot {
    pub style: Style,
    draw: Draw,
    walk: Horizontal,
    /// Last step of this walk.
    walk_until: u32,
    /// Down is held from this many steps before a high pass, that one included: 1 or more.
    crouch: u32,
    /// Steps between the press of a chained jump, still in the air, and its start. 0 = pressed
    /// on the ground.
    early: u32,
    /// Step at which the last jump asked for has to leave the ground, 0 = none yet.
    pub jump_at: u32,
    /// First step at which the jump to come was possible.
    possible_since: Option<u32>,
}

impl Pilot {
    pub fn new(seed: u64, style: Style) -> Self {
        Pilot {
            style,
            draw: Draw(seed),
            walk: Horizontal::None,
            walk_until: 0,
            crouch: 1,
            early: 0,
            jump_at: 0,
            possible_since: None,
        }
    }

    /// The input of `slot` at the next step of `game`, from the passes of the views.
    pub fn input(&mut self, game: &Hop, slot: usize) -> StepInput {
        self.input_knowing(game, slot, read_queue(game))
    }

    /// The same, from what the pilot is told of the next passes (`read_queue` order).
    pub fn input_knowing(&mut self, game: &Hop, slot: usize, next: [Next; 2]) -> StepInput {
        let step = game.step() + 1;
        if step > self.walk_until {
            self.stroll(game, slot, step);
        }
        let mut input = StepInput::default();
        input.direction.horizontal = self.walk;
        if let Next::At(high) = next[1]
            && high < step + self.crouch
        {
            input.direction.vertical = Vertical::Down;
        }

        let grounded = game.player_view(slot).pos.y == game.arena().spawn.y;
        if self.jump_at == step {
            // Asked for in the air: not a second press, that would hide a press lost by the kit.
        } else if grounded && may_jump(step, next, self.style.reach) {
            let since = *self.possible_since.get_or_insert(step);
            if step >= since + self.style.late {
                self.possible_since = None;
                self.jump_at = step;
                input.jump = PRESSED;
            }
        } else {
            self.possible_since = None;
            let flight = if self.style.held {
                HELD_FLIGHT
            } else {
                TAPPED_FLIGHT
            };
            // The kit remembers the press: the jump leaves at the step after the landing.
            let chained = self.jump_at + flight + 1;
            if !grounded
                && self.style.late == 0
                && self.early > 0
                && step + self.early == chained
                && may_jump(chained, next, self.style.reach)
            {
                self.jump_at = chained;
                input.jump = PRESSED;
            }
        }
        if self.style.held && self.jump_at != 0 && step < self.jump_at + HOLD_STEPS {
            input.jump.held = true;
        }
        input
    }
}

impl Pilot {
    /// Draws the next walk, and how the pilot crouches and chains its jumps during it.
    fn stroll(&mut self, game: &Hop, slot: usize, step: u32) {
        self.crouch = 1 + self.draw.below(60);
        self.early = self.draw.below(EARLY_STEPS + 1);
        if self.style.against != Horizontal::None {
            self.walk = self.style.against;
            self.walk_until = step + 30;
            return;
        }
        let x = game.player_view(slot).pos.x;
        let track = game.arena().solids[0];
        let (left, right) = (x - track.min.x, track.max.x - x);
        let (outward, inward) = if left < right {
            (Horizontal::Left, Horizontal::Right)
        } else {
            (Horizontal::Right, Horizontal::Left)
        };
        let steps = if left.min(right) < NEAR_END && !self.draw.one_in(8) {
            // Stays there, in and out, to reach the end of the track in the air, at full speed.
            self.walk = if self.walk == outward {
                inward
            } else {
                outward
            };
            5 + self.draw.below(35)
        } else {
            self.walk = [Horizontal::None, Horizontal::Left, Horizontal::Right]
                [self.draw.below(3) as usize];
            self.draw.below(100)
        };
        self.walk_until = step + steps;
    }
}

/// Whether a jump leaving the ground at `step` is the one for the low pass to come.
fn may_jump(step: u32, [low, high]: [Next; 2], reach: u32) -> bool {
    let Next::At(low) = low else {
        return false;
    };
    // Already there, or still too far.
    if step >= low || step + reach < low {
        return false;
    }
    match high {
        Next::Absent => true,
        // Low first: now, to land as soon as possible. High first: after it.
        Next::At(high) => high > low,
        // The last moment: a high pass before this low one would be known by then.
        Next::Unread => step + 1 == low,
    }
}

const PRESSED: Button = Button {
    pressed: true,
    held: true,
};

// ---------------------------------------------------------------------------------------------
// The written rounds.

/// The mistake that takes a player out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Lets go of everything: falls at the next pass, low or high, unless already in the air.
    Stands,
    /// Keeps Down: falls at the next low pass.
    Crouches,
}

/// A round played by pilots, each one until its fault.
#[derive(Clone, Copy, Debug)]
pub struct Round {
    pub players: usize,
    pub game_seed: u64,
    /// Slot, first step of its fault, fault. The slots without one play to the end.
    pub faults: &'static [(usize, u32, Fault)],
}

/// Whole rounds, one per number of players: single falls, falls together, sudden death, closing.
/// What each one goes through is checked by `the_frozen_rounds_go_through_every_rule`
/// (`tests/hop.rs`). The seeds of 5 and 8 players are chosen for it: the last player standing at 5
/// falls during the closing, and the last two at 8 fall together.
pub const ROUNDS: [Round; 4] = [
    Round {
        players: 1,
        game_seed: 0,
        faults: &[(0, 9_000, Fault::Stands)],
    },
    Round {
        players: 2,
        game_seed: 1,
        faults: &[(1, 7_600, Fault::Stands)],
    },
    Round {
        players: 5,
        game_seed: 20,
        faults: &[
            (1, 2_900, Fault::Stands),
            (3, 2_900, Fault::Stands),
            (0, 1_300, Fault::Crouches),
            // A high pass takes slot 4, a low one 30 steps later at most takes slot 2.
            (4, 7_400, Fault::Stands),
            (2, 7_400, Fault::Crouches),
        ],
    },
    Round {
        players: 8,
        game_seed: 2,
        faults: &[
            (5, 300, Fault::Crouches),
            (0, 1_500, Fault::Crouches),
            (1, 3_600, Fault::Stands),
            (3, 3_600, Fault::Stands),
            (6, 3_600, Fault::Stands),
            (2, 6_000, Fault::Stands),
            (4, 8_200, Fault::Stands),
            (7, 8_200, Fault::Crouches),
        ],
    },
];

/// The inputs of `round`, played with an input delay of `delay` steps: the round receives nothing
/// during the first `delay` steps, then `inputs[i]` at step `i + 1 + delay`. So a session under
/// GGRS with this delay plays the very round drawn here. 0 for the inputs of each step in order.
///
/// Drawn until `after_over` steps after the end of the round, `max_steps` at most. Also returns
/// the step at which the round ended, 0 if it did not.
pub fn round_inputs(
    round: &Round,
    delay: u32,
    after_over: u32,
    max_steps: u32,
) -> (Vec<Vec<StepInput>>, u32) {
    let mut pilots: Vec<Pilot> = (0..round.players)
        .map(|slot| {
            let style = if slot % 2 == 0 { HELD } else { TAPPED };
            Pilot::new(round.game_seed + slot as u64, style)
        })
        .collect();
    let mut noise = Draw(!round.game_seed);
    let mut game = Hop::new(round.players, round.game_seed);
    let mut inputs = Vec::new();
    while game.step() < max_steps {
        let over_at = game.round_view().over_at;
        if over_at != 0 && game.step() >= over_at + after_over {
            break;
        }
        if game.step() < delay {
            game.advance(&vec![StepInput::default(); round.players]);
            continue;
        }
        let step: Vec<StepInput> = pilots
            .iter_mut()
            .enumerate()
            .map(|(slot, pilot)| {
                if !game.is_active(slot) {
                    return any_input(&mut noise);
                }
                let input = pilot.input(&game, slot);
                let fault = round
                    .faults
                    .iter()
                    .find(|&&(who, from, _)| who == slot && game.step() + 1 >= from);
                match fault {
                    None => input,
                    Some((_, _, Fault::Stands)) => StepInput::default(),
                    Some((_, _, Fault::Crouches)) => {
                        let mut down = StepInput::default();
                        down.direction.vertical = Vertical::Down;
                        down
                    }
                }
            })
            .collect();
        game.advance(&step);
        inputs.push(step);
    }
    (inputs, game.round_view().over_at)
}

/// Any buttons and directions.
fn any_input(draw: &mut Draw) -> StepInput {
    let mut input = StepInput::default();
    input.direction.horizontal =
        [Horizontal::None, Horizontal::Left, Horizontal::Right][draw.below(3) as usize];
    input.direction.vertical =
        [Vertical::None, Vertical::Up, Vertical::Down][draw.below(3) as usize];
    for button in [
        &mut input.jump,
        &mut input.action,
        &mut input.defense,
        &mut input.parry,
    ] {
        *button = Button {
            pressed: draw.one_in(4),
            held: draw.one_in(2),
        };
    }
    input
}
