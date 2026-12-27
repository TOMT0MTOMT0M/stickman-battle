//! Hop de bout en bout, par l'interface publique seule (spec 017, critères 8, 9, 10 et 24) : tout
//! motif se passe, la suite des passages ne dépend pas des joueurs, et des manches entières
//! donnent des sommes figées. Le pilote et les manches écrites sont dans `hop/pilot.rs`.
//!
//! Une mort du pilote n'est pas à corriger dans les règles pour faire passer le test : le message
//! d'échec donne la graine, les passages et les sauts, à comparer au tableau des écarts.

#[path = "hop/pilot.rs"]
mod pilot;

use pilot::{HELD, HELD_FLIGHT, Next, Pilot, Style, TAPPED, TAPPED_FLIGHT, read_queue};
use sb_sim::{Beam, Hop, MiniGame, UNITS_PER_PIXEL};

/// Safety end of a versus round.
const VERSUS_STEPS: u32 = 10_800;
/// Length of the solo runs of criterion 8.
const SOLO_STEPS: u32 = 18_000;

/// `full` seeds in release, `debug` of them in debug, much slower.
fn seeds(full: u64, debug: u64) -> std::ops::Range<u64> {
    0..if cfg!(debug_assertions) { debug } else { full }
}

/// A pass as the views show it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pass {
    step: u32,
    beam: Beam,
    /// Start of the path that leads to it: the previous pass of the beam, or its entry.
    start: u32,
    /// The beam did not get there at a steady speed: feint or return.
    tricked: bool,
}

/// Reads the passes in the views, step after step.
#[derive(Default)]
struct Watch {
    /// By beam, low then high: start of the path under way, signed way covered since, tricked.
    paths: [Option<(u32, i32, bool)>; 2],
    passes: Vec<Pass>,
}

impl Watch {
    /// To call after each `advance`.
    fn look(&mut self, game: &Hop) {
        let step = game.step();
        for (path, beam) in self.paths.iter_mut().zip([Beam::Low, Beam::High]) {
            let Some(view) = game.beam_view(beam) else {
                continue;
            };
            let (start, way, tricked) = path.get_or_insert((step, 0, false));
            if view.last_pass == step {
                self.passes.push(Pass {
                    step,
                    beam,
                    start: *start,
                    tricked: *tricked,
                });
                *path = Some((step, 0, false));
                continue;
            }
            *way += view.angle - view.prev_angle;
            // The entry is always steady. Two units: one rounding on each side.
            if view.last_pass != 0 {
                let steady = 2_048 * (step - *start) / (view.next_pass - *start);
                *tricked |= way.unsigned_abs().abs_diff(steady) > 2;
            }
        }
    }
}

/// What a player who reads the beams knows of the passes: a pass `after` steps after the start
/// of its path, a tricked one `after` steps after the start of the notice (24 steps).
struct Reader<'a> {
    passes: &'a [Pass],
    /// First pass still to come.
    from: usize,
    after: u32,
}

impl Reader<'_> {
    /// At the end of `step`, low then high.
    fn next(&mut self, step: u32) -> [Next; 2] {
        while self.passes.get(self.from).is_some_and(|p| p.step <= step) {
            self.from += 1;
        }
        [Beam::Low, Beam::High].map(|beam| {
            let coming = &self.passes[self.from..];
            match coming.iter().find(|pass| pass.beam == beam) {
                Some(pass) if step < pass.start => Next::Absent,
                Some(pass) => {
                    let readable = if pass.tricked {
                        pass.step - 24
                    } else {
                        pass.start
                    };
                    if step >= readable + self.after {
                        Next::At(pass.step)
                    } else {
                        Next::Unread
                    }
                }
                None => Next::Unread,
            }
        })
    }
}

/// A round where one pilot per style plays from the queue, or from `reading` when given. Every
/// one has to be alive at `steps`, and every jump has to leave the ground at the step meant.
/// Returns the passes; the error tells what went wrong.
fn survive(
    seed: u64,
    styles: &[Style],
    steps: u32,
    reading: Option<(&[Pass], u32)>,
) -> Result<Vec<Pass>, String> {
    let mut game = Hop::new(styles.len(), seed);
    let mut pilots: Vec<Pilot> = styles
        .iter()
        .zip(0..)
        .map(|(&style, slot)| Pilot::new(seed * 8 + slot, style))
        .collect();
    let mut jumps: Vec<Vec<u32>> = vec![Vec::new(); styles.len()];
    let mut reader = reading.map(|(passes, after)| Reader {
        passes,
        from: 0,
        after,
    });
    let mut watch = Watch::default();
    let mut inputs = Vec::new();
    while game.step() < steps {
        let next = match &mut reader {
            Some(reader) => reader.next(game.step()),
            None => read_queue(&game),
        };
        inputs.clear();
        for (slot, pilot) in pilots.iter_mut().enumerate() {
            inputs.push(pilot.input_knowing(&game, slot, next));
        }
        game.advance(&inputs);
        watch.look(&game);
        for (slot, pilot) in pilots.iter().enumerate() {
            let body = game.player_view(slot);
            let jumps = &mut jumps[slot];
            let mut wrong = None;
            if pilot.jump_at == game.step() {
                jumps.push(pilot.jump_at);
                if body.pos.y == game.arena().spawn.y {
                    wrong = Some("jump lost");
                }
            }
            if game.hopper_view(slot).eliminated_at != 0 {
                wrong = Some("out");
            }
            if let Some(wrong) = wrong {
                return Err(format!(
                    "{wrong} at step {}: seed {seed}, slot {slot} of {} ({:?}, reads after {:?}), \
                     x = {} px\nlast passes: {:?}\nlast jumps: {:?}\nnext: {:?}",
                    game.step(),
                    styles.len(),
                    styles[slot],
                    reading.map(|(_, after)| after),
                    body.pos.x / UNITS_PER_PIXEL,
                    &watch.passes[watch.passes.len().saturating_sub(6)..],
                    &jumps[jumps.len().saturating_sub(4)..],
                    read_queue(&game),
                ));
            }
        }
    }
    Ok(watch.passes)
}

/// Fails with the number of rounds lost and the first ones.
fn no_failure(failures: &[String]) {
    assert!(
        failures.is_empty(),
        "{} rounds failed. Do not change a gap nor a rule to hide them. The first ones:\n{}",
        failures.len(),
        failures[..failures.len().min(5)].join("\n\n")
    );
}

// Les deux gestes du pilote sont ceux du tableau « Saut » : de retour au sol 42 pas après le
// départ en saut tapé, 45 en saut tenu. Sans cela, les critères 8 et 24 ne prouveraient pas le
// pire cas.
#[test]
fn the_two_jumps_of_the_pilot_are_those_of_the_table() {
    let mut game = Hop::new(2, 1);
    let mut pilots = [Pilot::new(1, TAPPED), Pilot::new(2, HELD)];
    let mut landings = [0, 0];
    let mut left_at = [0, 0];
    while game.step() < 7_000 {
        let inputs = [0, 1].map(|slot| pilots[slot].input(&game, slot));
        game.advance(&inputs);
        for (slot, flight) in [(0, TAPPED_FLIGHT), (1, HELD_FLIGHT)] {
            if game.player_view(slot).landed_at == game.step() {
                assert_eq!(game.step() - left_at[slot], flight, "slot {slot}");
                landings[slot] += 1;
            }
            if pilots[slot].jump_at == game.step() {
                left_at[slot] = game.step();
            }
        }
    }
    assert!(landings.iter().all(|&count| count > 50), "{landings:?}");
}

// Critère 8, versus : le pilote qui ne lit que le prochain passage de chaque laser tient jusqu'à
// la fin de sûreté, en saut tenu et en saut tapé.
#[test]
fn the_pilot_that_reads_the_queue_survives_every_versus_round() {
    let failures: Vec<String> = seeds(1_000, 60)
        .filter_map(|seed| survive(seed, &[HELD, TAPPED], VERSUS_STEPS, None).err())
        .collect();
    no_failure(&failures);
}

// Critère 8, solo : 5 minutes, en saut tenu, le plus long.
#[test]
fn the_pilot_that_reads_the_queue_survives_every_solo_run() {
    let failures: Vec<String> = seeds(1_000, 60)
        .filter_map(|seed| survive(seed, &[HELD], SOLO_STEPS, None).err())
        .collect();
    no_failure(&failures);
}

// Critère 24 : le pilote « qui lit » connaît un passage 15 pas après le début de son trajet, un
// passage piégé 15 pas après le début du préavis. Il agit au plus tôt au pas suivant.
#[test]
fn the_pilot_that_reads_the_beams_survives() {
    let failures: Vec<String> = seeds(250, 30)
        .filter_map(|seed| {
            let styles = [HELD, TAPPED];
            survive(seed, &styles, VERSUS_STEPS, None)
                .and_then(|passes| survive(seed, &styles, VERSUS_STEPS, Some((&passes, 15))))
                .err()
        })
        .collect();
    no_failure(&failures);
}
