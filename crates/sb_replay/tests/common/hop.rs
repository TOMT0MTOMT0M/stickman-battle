//! Parties entières de Hop pour les tests (spec 017, tâche 4) : un pilote par joueur, qui lit le
//! prochain passage de chaque laser dans les vues, saute le bas, se baisse sous le haut et se
//! promène au hasard d'une graine. À son pas d'arrêt, il lâche tout et tombe au passage suivant.
//! Aucune règle ici : les vues, puis des touches. Les replays figés de Hop en dépendent : changer ce
//! fichier oblige à les réenregistrer, sans monter `SIM_VERSION`.

use sb_sim::{Beam, Button, Hop, Horizontal, MiniGame, StepInput, Vertical};

/// A jump pressed this many steps before a low pass is just high enough at it (spec 017, « Le
/// calcul »): the earliest one, so the player is back on the ground 7 steps after the pass.
const JUMP_BEFORE: u32 = 39;

/// Steps before a high pass at which the pilot crouches, if it stands on the ground.
const CROUCH_BEFORE: u32 = 20;

/// Fewest steps between passes of the two beams, except for a tight crossing (spec 017,
/// « Réglages »).
const LOOSE_CROSSING: u32 = 32;

/// Test-only draw, fixed seed: SplitMix64, as in the other tests of the workspace.
struct Draw(u64);

impl Draw {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Integer in `[0, n[`, from the high 32 bits of one draw (ADR 0002).
    fn below(&mut self, n: u32) -> u32 {
        u32::try_from(((self.next_u64() >> 32) * u64::from(n)) >> 32).unwrap()
    }
}

struct Pilot {
    draw: Draw,
    /// No input any more from this step on.
    stops_at: u32,
    way: Horizontal,
    /// Step at which the pilot chooses another way.
    turns_at: u32,
    /// Jump is held up to this step.
    holds_until: u32,
}

impl Pilot {
    fn new(seed: u64, stops_at: u32) -> Self {
        Pilot {
            draw: Draw(seed),
            stops_at,
            way: Horizontal::None,
            turns_at: 0,
            holds_until: 0,
        }
    }

    /// The input of `slot` for the next step of `game`.
    fn input(&mut self, game: &Hop, slot: usize) -> StepInput {
        let step = game.step() + 1;
        if step >= self.stops_at {
            return StepInput::default();
        }
        if step >= self.turns_at {
            self.way = [Horizontal::None, Horizontal::Left, Horizontal::Right]
                [self.draw.below(3) as usize];
            self.turns_at = step + 20 + self.draw.below(80);
        }
        let mut input = StepInput::default();
        input.direction.horizontal = self.way;

        // 0: not known, further than the other one.
        let next = |beam| {
            let pass = game.beam_view(beam).map_or(0, |view| view.next_pass);
            if pass == 0 { u32::MAX } else { pass }
        };
        let (low, high) = (next(Beam::Low), next(Beam::High));
        let grounded = game.player_view(slot).pos.y == game.arena().solids[0].min.y;
        if high < low {
            if high <= step + CROUCH_BEFORE {
                input.direction.vertical = Vertical::Down;
            }
        } else if grounded && low <= step + JUMP_BEFORE {
            // A short jump, or one held for up to 30 steps.
            self.holds_until = step + self.draw.below(30);
            input.jump = Button {
                pressed: true,
                held: true,
            };
        } else if step <= self.holds_until {
            input.jump.held = true;
        }
        input
    }
}

/// A round played by one pilot per player: its inputs, up to `after_over` steps after the end, and
/// the game after them. `stops_at[slot]`: the step from which the pilot of the slot lets go.
/// Panics if the round is longer than `max_steps`.
pub fn round(
    seed: u64,
    pilot_seed: u64,
    stops_at: &[u32],
    after_over: u32,
    max_steps: u32,
) -> (Vec<Vec<StepInput>>, Hop) {
    let mut game = Hop::new(stops_at.len(), seed);
    let mut pilots: Vec<Pilot> = (pilot_seed..)
        .zip(stops_at)
        .map(|(seed, &stops_at)| Pilot::new(seed, stops_at))
        .collect();
    let mut rounds = Vec::new();
    loop {
        let over_at = game.round_view().over_at;
        if over_at != 0 && game.step() >= over_at + after_over {
            return (rounds, game);
        }
        assert!(game.step() < max_steps, "the round of the pilots is stuck");
        let inputs: Vec<StepInput> = pilots
            .iter_mut()
            .enumerate()
            .map(|(slot, pilot)| pilot.input(&game, slot))
            .collect();
        game.advance(&inputs);
        rounds.push(inputs);
    }
}

/// What a round of Hop goes through, read in the views, step by step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub low_passes: u32,
    pub high_passes: u32,
    /// Ways to a pass, by either beam, on which it slows down a lot.
    pub feints: u32,
    /// Ways to a pass, by either beam, on which it changes direction.
    pub returns: u32,
    /// Passes of one beam close behind the other.
    pub tight_crossings: u32,
}

/// The way of a beam since its last pass: the moves of each step.
#[derive(Clone, Copy, Debug, Default)]
struct Way {
    backward: bool,
    forward: bool,
    slowest: i32,
    fastest: i32,
}

#[derive(Default)]
pub struct Watcher {
    pub seen: Seen,
    ways: [Way; 2],
}

impl Watcher {
    /// Reads `game` after a step.
    pub fn watch(&mut self, game: &Hop) {
        if ![0, game.step()].contains(&game.round_view().over_at) {
            return;
        }
        for (way, beam) in self.ways.iter_mut().zip([Beam::Low, Beam::High]) {
            let Some(view) = game.beam_view(beam) else {
                continue;
            };
            let covered = view.angle - view.prev_angle;
            // Still for the first step in play.
            if covered != 0 {
                way.backward |= covered < 0;
                way.forward |= covered > 0;
                let speed = covered.abs();
                way.slowest = if way.fastest == 0 {
                    speed
                } else {
                    way.slowest.min(speed)
                };
                way.fastest = way.fastest.max(speed);
            }
            if view.last_pass != game.step() {
                continue;
            }
            let other = match beam {
                Beam::Low => Beam::High,
                Beam::High => Beam::Low,
            };
            let crossed = game.beam_view(other).map_or(0, |view| view.last_pass);
            if crossed != 0 && game.step() - crossed < LOOSE_CROSSING {
                self.seen.tight_crossings += 1;
            }
            match beam {
                Beam::Low => self.seen.low_passes += 1,
                Beam::High => self.seen.high_passes += 1,
            }
            if way.backward && way.forward {
                self.seen.returns += 1;
            } else if way.fastest >= 2 * way.slowest + 2 {
                self.seen.feints += 1;
            }
            *way = Way::default();
        }
    }
}
