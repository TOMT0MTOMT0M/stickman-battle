//! Hop de bout en bout, par l'interface publique seule (spec 017, critères 8, 9, 10 et 24) : tout
//! motif se passe, la suite des passages ne dépend pas des joueurs, et des manches entières
//! donnent des sommes figées. Le pilote et les manches écrites sont dans `hop/pilot.rs`.
//!
//! Une mort du pilote n'est pas à corriger dans les règles pour faire passer le test : le message
//! d'échec donne la graine, les passages et les sauts, à comparer au tableau des écarts.

#[path = "hop/pilot.rs"]
mod pilot;

use std::collections::{BTreeMap, VecDeque};

use pilot::{
    Fault, HELD, HELD_FLIGHT, Next, Pilot, ROUNDS, Round, Style, TAPPED, TAPPED_FLIGHT, read_queue,
    round_inputs,
};
use sb_sim::{
    Beam, BeamView, Hop, Horizontal, MiniGame, PlayerState, SIM_VERSION, StepInput, UNITS_PER_PIXEL,
};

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
    /// Tricked, and ahead of the steady speed at first: a feint.
    feint: bool,
}

/// Reads the passes in the views, step after step.
#[derive(Default)]
struct Watch {
    /// By beam, low then high: start of the path under way, signed way covered since, tricked.
    paths: [Option<(u32, i32, bool, bool)>; 2],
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
            let (start, way, tricked, feint) = path.get_or_insert((step, 0, false, false));
            if view.last_pass == step {
                self.passes.push(Pass {
                    step,
                    beam,
                    start: *start,
                    tricked: *tricked,
                    feint: *feint,
                });
                *path = Some((step, 0, false, false));
                continue;
            }
            *way += view.angle - view.prev_angle;
            // The entry is always steady. Two units: one rounding on each side.
            if view.last_pass != 0 {
                let steady = 2_048 * (step - *start) / (view.next_pass - *start);
                if way.unsigned_abs().abs_diff(steady) > 2 {
                    *feint |= !*tricked && way.unsigned_abs() > steady;
                    *tricked = true;
                }
            }
        }
    }
}

/// What the pilot of criterion 24 knows of the passes: a pass `after` steps after the start of
/// its path, a tricked one `after` steps after the start of the notice (24 steps).
///
/// It knows more than a player sees: from the start of a tricked path, it knows that the path is
/// tricked, so it holds no date at all where a player would hold a wrong one. A feint of 100 steps
/// starts like a steady path of 62. `Eyes` is the one that can be fooled.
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
// la fin de sûreté, en saut tenu et en saut tapé, partout sur la piste et collé à chaque bord.
#[test]
fn the_pilot_that_reads_the_queue_survives_every_versus_round() {
    let [left, right] = [Horizontal::Left, Horizontal::Right];
    let styles = [
        HELD,
        TAPPED,
        Style {
            against: left,
            ..HELD
        },
        Style {
            against: right,
            ..TAPPED
        },
    ];
    let failures: Vec<String> = seeds(1_000, 60)
        .filter_map(|seed| survive(seed, &styles, VERSUS_STEPS, None).err())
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
// passage piégé 15 pas après le début du préavis. Il agit au plus tôt au pas suivant. Les suites
// lues contiennent des passages piégés des deux lasers, sinon le test ne dirait rien d'eux.
#[test]
fn the_pilot_that_reads_the_beams_survives() {
    let styles = [HELD, TAPPED];
    let mut tricked = [0, 0];
    let mut failures = Vec::new();
    for seed in seeds(250, 30) {
        let read = survive(seed, &styles, VERSUS_STEPS, None).and_then(|passes| {
            for (count, beam) in tricked.iter_mut().zip([Beam::Low, Beam::High]) {
                *count += passes
                    .iter()
                    .filter(|pass| pass.tricked && pass.beam == beam)
                    .count();
            }
            survive(seed, &styles, VERSUS_STEPS, Some((&passes, 15)))
        });
        failures.extend(read.err());
    }
    no_failure(&failures);
    println!("tricked passes read, low and high: {tricked:?}");
    assert!(tricked.iter().all(|&count| count > 100), "{tricked:?}");
}

// Témoin du critère 24 : le retard de lecture compte vraiment. Sur la même graine, 16 pas passent
// en saut tenu et 19 en saut tapé, un pas de plus tue.
#[test]
fn reading_one_step_too_late_kills() {
    let passes = survive(0, &[HELD, TAPPED], VERSUS_STEPS, None).unwrap();
    for (style, after) in [(HELD, 16), (TAPPED, 19)] {
        let read = |after| survive(0, &[style; 2], VERSUS_STEPS, Some((&passes, after)));
        no_failure(&Vec::from_iter(read(after).err()));
        let late = read(after + 1).expect_err("one step more has to kill");
        assert!(late.starts_with("out"), "{late}");
    }
}

// La marge du tableau « Le calcul », jouée pour de bon en saut tenu : on peut perdre 8 pas sur
// chaque saut, 5 en mort subite, et pas un de plus.
#[test]
fn every_jump_can_be_late_by_the_margin_of_the_table() {
    let alone = |late| [Style { late, ..HELD }];
    let two = |late| [Style { late, ..HELD }; 2];
    let failures: Vec<String> = seeds(1_000, 40)
        .flat_map(|seed| {
            // Alone, no sudden death.
            [
                survive(seed, &two(5), VERSUS_STEPS, None).err(),
                survive(seed, &alone(8), VERSUS_STEPS, None).err(),
            ]
        })
        .flatten()
        .collect();
    no_failure(&failures);
    assert!(survive(0, &two(6), VERSUS_STEPS, None).is_err());
    assert!(survive(0, &alone(9), VERSUS_STEPS, None).is_err());
}

// ---------------------------------------------------------------------------------------------
// The player who can be fooled: a measure, not a criterion.

/// Steps a player takes to read a new speed.
const READING_STEPS: u32 = 15;

/// What a player sees of one beam.
#[derive(Clone, Copy)]
struct Sight {
    /// Step at which the speed of the moment started, and the signed way covered since.
    since: u32,
    way: i32,
    /// The date of the next pass, as the last speed read gives it.
    believed: Option<u32>,
}

/// Reads the angles of the beams, nothing else: no date, no path. A pass, a new speed or a new
/// direction takes `READING_STEPS` steps to be read. After a pass, the player has no date until
/// then; on the way, it keeps the wrong one.
#[derive(Clone, Default)]
struct Eyes {
    sights: [Option<Sight>; 2],
}

impl Eyes {
    /// To call after each `advance`.
    fn look(&mut self, game: &Hop) {
        let step = game.step();
        for (sight, beam) in self.sights.iter_mut().zip([Beam::Low, Beam::High]) {
            let Some(view) = game.beam_view(beam) else {
                continue;
            };
            // From 0 in the plane to 2 047 just before it.
            let from_plane = view.angle.rem_euclid(2_048);
            let Some(seen) = sight.as_mut().filter(|_| from_plane != 0) else {
                *sight = Some(Sight {
                    since: step,
                    way: 0,
                    believed: None,
                });
                continue;
            };
            let covered = view.angle - view.prev_angle;
            let before = i32::try_from(step - 1 - seen.since).unwrap();
            // More than the rounding of a steady speed.
            if before > 0 && (covered * before - seen.way).abs() >= 2 * before {
                seen.since = step - 1;
                seen.way = covered;
            } else {
                seen.way += covered;
            }
            let steps = step - seen.since;
            if steps >= READING_STEPS && seen.way != 0 {
                let left = if seen.way > 0 {
                    2_048 - from_plane
                } else {
                    from_plane
                };
                let (left, way) = (left.unsigned_abs(), seen.way.unsigned_abs());
                seen.believed = Some(step + (left * steps + way / 2) / way);
            }
        }
    }

    /// Low then high, as `read_queue`.
    fn next(&self) -> [Next; 2] {
        self.sights.map(|sight| match sight {
            None => Next::Absent,
            Some(Sight { believed: None, .. }) => Next::Unread,
            Some(Sight {
                believed: Some(date),
                ..
            }) => Next::At(date),
        })
    }

    /// By beam, believed date minus true date when it is wrong. One step is a rounding.
    fn errors(&self, game: &Hop) -> [Option<i64>; 2] {
        let truth = read_queue(game);
        [0, 1].map(|beam| match (self.next()[beam], truth[beam]) {
            (Next::At(believed), Next::At(real)) if believed.abs_diff(real) > 1 => {
                Some(i64::from(believed) - i64::from(real))
            }
            _ => None,
        })
    }
}

/// Slot 0 believes its eyes. Slot 1 reads the queue: it keeps the round going.
#[derive(Clone)]
struct Fooled {
    game: Hop,
    eyes: Eyes,
    pilot: Pilot,
    guide: Pilot,
}

impl Fooled {
    fn new(seed: u64, style: Style) -> Self {
        Self {
            game: Hop::new(2, seed),
            eyes: Eyes::default(),
            pilot: Pilot::new(seed * 8, style),
            guide: Pilot::new(seed * 8 + 1, TAPPED),
        }
    }

    fn advance(&mut self, next: [Next; 2]) {
        let inputs = [
            self.pilot.input_knowing(&self.game, 0, next),
            self.guide.input(&self.game, 1),
        ];
        self.game.advance(&inputs);
        self.eyes.look(&self.game);
    }

    fn out_at(&self) -> u32 {
        self.game.hopper_view(0).eliminated_at
    }

    /// The dates in mind cannot both be true for a player who jumps now or later: low first, and
    /// even the shortest jump lands after the high pass.
    fn dates_clash(&self) -> bool {
        matches!(self.eyes.next(), [Next::At(low), Next::At(high)]
            if low < high && self.game.step() + 1 + flight(self.pilot.style) > high)
    }

    /// What slot 0 acts on. When its dates clash, a player who `doubts` waits for the last moment.
    fn mind(&self, doubts: bool) -> [Next; 2] {
        let next = self.eyes.next();
        if doubts && self.dates_clash() {
            [next[0], Next::Unread]
        } else {
            next
        }
    }

    fn errors(&self) -> [Option<i64>; 2] {
        self.eyes.errors(&self.game)
    }

    /// Whether slot 0 can still live up to `step`, from now on with the whole truth and the
    /// shortest jumps.
    fn can_be_saved(&self, seed: u64, step: u32) -> bool {
        let mut saved = self.clone();
        saved.pilot = Pilot::new(seed, TAPPED);
        while saved.game.step() < step && saved.out_at() == 0 {
            let next = read_queue(&saved.game);
            saved.advance(next);
        }
        saved.out_at() == 0
    }

    /// The last step for a jump that lasts `flight` steps, as far as the dates in mind tell:
    /// before the low pass, and landed at the high one if it comes after. When no jump fits any
    /// more, the high date is left aside. `None` without a date for the low pass.
    fn last_chance(&self, flight: u32) -> Option<u32> {
        let step = self.game.step() + 1;
        match self.eyes.next() {
            [Next::At(low), Next::At(high)] if low < high && step + flight <= high => {
                Some((low - 1).min(high - flight))
            }
            [Next::At(low), _] => Some(low - 1),
            _ => None,
        }
    }

    /// Whether slot 0, still fooled, lives by waiting `wait` steps before its next jump, of
    /// `style`, but never past the last chance that its dates give. Judged at the pass that
    /// killed it, `out_at`: another feint after it is another story.
    fn waiting_saves(&self, style: Style, wait: u32, out_at: u32, horizon: u32) -> bool {
        let mut run = self.clone();
        run.pilot = Pilot::new(0, style);
        let until = run.game.step() + wait;
        let mut waits = true;
        while run.game.step() < out_at {
            let step = run.game.step() + 1;
            let mut next = run.mind(true);
            let last = run.last_chance(flight(style));
            waits &= step <= until && last.is_none_or(|last| step < last);
            if waits {
                next[0] = Next::Unread;
            }
            run.advance(next);
        }
        run.can_be_saved(0, horizon)
    }
}

fn flight(style: Style) -> u32 {
    if style.held {
        HELD_FLIGHT
    } else {
        TAPPED_FLIGHT
    }
}

/// How a fooled player dies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Death {
    /// When it saw the truth, another gesture still saved it.
    Avoidable,
    /// Too late when it saw the truth, but its dates clashed: no jump was good for both, a sign
    /// that one was false. Waiting saved it.
    Clash,
    /// Too late when it saw the truth, its dates went together, and it jumped as soon as it could.
    /// The same jump later, still good for these dates, left the time to see the truth.
    TooSoon,
    /// The same, but only a tapped jump was still possible that late: certain for a held one.
    TooSoonAndTooLong,
    /// Too late when it saw the truth, and every jump good for its dates kills.
    Certain,
}

struct Case {
    out_at: u32,
    death: Death,
    /// The beam that kills, then the wrong dates in mind when it chose to jump.
    kind: (&'static str, &'static str),
    /// For the deaths that waiting avoids: steps to wait at least, and steps left after that
    /// before the last chance.
    wait: Option<(u32, u32)>,
    /// The whole story.
    story: String,
}

/// The first death of a fooled player, if any, and the number of passes it had a wrong date for.
fn fool(seed: u64, style: Style, doubts: bool, from: u32) -> (Option<Case>, u32) {
    /// Longer than the longest chain that leads to a death.
    const BACK: usize = 240;
    let mut run = Fooled::new(seed, style);
    let mut history: VecDeque<Fooled> = VecDeque::new();
    let mut watch = Watch::default();
    let mut wrong = [false; 2];
    let mut lies = 0;
    while run.game.step() < VERSUS_STEPS && run.out_at() == 0 {
        if history.len() == BACK {
            history.pop_front();
        }
        history.push_back(run.clone());
        let next = if run.game.step() < from {
            read_queue(&run.game)
        } else {
            run.mind(doubts)
        };
        run.advance(next);
        watch.look(&run.game);
        for (beam, error) in run.errors().iter().enumerate() {
            wrong[beam] |= error.is_some() && run.game.step() >= from;
        }
        if let Some(&pass) = watch.passes.last().filter(|p| p.step == run.game.step()) {
            lies += u32::from(std::mem::take(&mut wrong[pass.beam as usize]));
            check_the_eyes(&history, pass);
        }
    }
    let out_at = run.out_at();
    if out_at == 0 {
        return (None, lies);
    }

    // The last state that could be saved, then the one where the last jump was chosen, if it is
    // already in the air there.
    let horizon = (out_at + 150).min(VERSUS_STEPS);
    let last = history
        .iter()
        .rposition(|state| state.can_be_saved(seed, horizon))
        .expect("no way out over 240 steps: a pattern that cannot be passed");
    let chosen = history
        .iter()
        .rposition(|state| state.pilot.jump_at != run.pilot.jump_at)
        .expect("a jump within 240 steps")
        .min(last);
    let choice = &history[chosen];
    let wait_with = |style| {
        let wait = (1..=80).find(|&wait| choice.waiting_saves(style, wait, out_at, horizon))?;
        let last = choice.last_chance(flight(style)).unwrap_or(0);
        Some((wait, last.saturating_sub(choice.game.step() + 1 + wait)))
    };
    let own = wait_with(Style { late: 0, ..style });
    let wait = own.or_else(|| wait_with(TAPPED));
    let death = if history[last].errors() == [None, None] {
        Death::Avoidable
    } else if wait.is_none() {
        Death::Certain
    } else if choice.dates_clash() {
        Death::Clash
    } else if own.is_none() {
        Death::TooSoonAndTooLong
    } else {
        Death::TooSoon
    };

    // The passes around, up to the next ones, played by the guide alone.
    let mut after = run.clone();
    while after.game.step() < out_at + 24 && after.game.round_view().over_at == 0 {
        let next = read_queue(&after.game);
        after.advance(next);
        watch.look(&after.game);
    }
    let name = |beam| if beam == Beam::Low { "low" } else { "high" };
    let around: Vec<String> = watch
        .passes
        .iter()
        .filter(|pass| pass.step + 130 > out_at)
        .map(|pass| {
            let trick = if pass.tricked { " tricked" } else { "" };
            format!(
                "{} {}{trick} (from {})",
                name(pass.beam),
                pass.step,
                pass.start
            )
        })
        .collect();
    let killer = watch.passes.iter().find(|p| p.step == out_at).unwrap().beam;
    let belief = match choice.errors().map(|error| error.map(i64::signum)) {
        [None, None] => "no wrong date",
        [Some(1), None] => "low believed too late",
        [Some(_), None] => "low believed too soon",
        [None, Some(1)] => "high believed too late",
        [None, Some(_)] => "high believed too soon",
        [Some(_), Some(_)] => "both dates wrong",
    };
    let story = format!(
        "seed {seed}, out at step {out_at} by the {}, last jump {}, last saving input {}, believes \
         [low, high] = {:?} instead of {:?}, (saving wait, steps left) {wait:?} ; {}",
        name(killer),
        run.pilot.jump_at,
        history[last].game.step() + 1,
        choice.eyes.next(),
        read_queue(&choice.game),
        around.join(", "),
    );
    let case = Case {
        out_at,
        death,
        kind: (name(killer), belief),
        wait,
        story,
    };
    (Some(case), lies)
}

/// The eyes read well what is not a feint: 39 steps before a pass at a steady speed, when a jump
/// becomes possible, the date is the true one if there was time to read it. And 9 steps before
/// any pass, 15 after the start of the notice, it is the true one to one step.
fn check_the_eyes(history: &VecDeque<Fooled>, pass: Pass) {
    let date_at = |step: u32| {
        let state = history.iter().rfind(|state| state.game.step() == step)?;
        match state.eyes.next()[pass.beam as usize] {
            Next::At(date) => Some(date),
            _ => None,
        }
    };
    if !pass.tricked && pass.step - pass.start >= 39 + READING_STEPS {
        assert_eq!(date_at(pass.step - 39), Some(pass.step), "{pass:?}");
    }
    let date = date_at(pass.step - 9).expect("read by then");
    assert!(date.abs_diff(pass.step) <= 1, "{pass:?}: {date}");
}

// Une mesure, pas un critère (spec 017, critère 24) : un joueur qui croit ses yeux. Il lit la
// vitesse du moment en 15 pas, en déduit la date du passage, et garde cette date 15 pas après un
// changement de vitesse ou de sens. Il saute dès qu'il peut ; « prudent », il attend le dernier
// moment quand ses deux dates se contredisent. Le test affiche où il meurt, et si un autre geste
// le sauvait.
//
// Le mécanisme : pendant la partie lente d'une feinte, la vitesse annonce le passage 36 pas trop
// tard, quelle que soit la longueur du trajet. La vraie date T se lit à T − 9, donc on agit au plus
// tôt à T − 8. Pour un laser haut, un saut tenu calé sur la fausse date part au plus tard à T − 9.
#[test]
fn deaths_of_a_player_who_believes_its_eyes() {
    for (doubts, from) in [(false, 0), (true, 0), (true, 7_200)] {
        for style in [HELD, TAPPED] {
            let seeds = seeds(250, 10);
            let count = seeds.end;
            let mut cases = Vec::new();
            let mut lies = 0;
            for seed in seeds {
                let (case, told) = fool(seed, style, doubts, from);
                lies += told;
                cases.extend(case);
            }
            println!(
                "\n== {}, {}, believes its eyes from step {from}: {} deaths over {count} seeds, \
                 {lies} passes with a wrong date",
                if style.held { "held" } else { "tapped" },
                if doubts { "careful" } else { "naive" },
                cases.len(),
            );
            let mut by_step: BTreeMap<u32, u32> = BTreeMap::new();
            let mut by_kind: BTreeMap<_, Vec<&Case>> = BTreeMap::new();
            for case in &cases {
                *by_step.entry(case.out_at / 600 * 600).or_default() += 1;
                let kind = (case.death, case.kind);
                by_kind.entry(kind).or_default().push(case);
            }
            println!("deaths by slice of 600 steps: {by_step:?}");
            for ((death, (killer, belief)), cases) in &by_kind {
                let waits = cases.iter().filter_map(|case| case.wait);
                let range = |of: fn((u32, u32)) -> u32| {
                    let steps = || waits.clone().map(of);
                    (steps().min(), steps().max())
                };
                println!(
                    "-- {death:?}, by the {killer}, {belief}: {}; saving wait {:?}, steps left {:?}",
                    cases.len(),
                    range(|(wait, _)| wait),
                    range(|(_, left)| left),
                );
                for case in cases.iter().take(2) {
                    println!("   {}", case.story);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// TRIAL ONLY: every death of the 250 rounds, the player being put back on its feet each time.

struct Fall {
    out_at: u32,
    /// No jump of its kind, good for the dates it believed, saved it.
    stuck: bool,
    /// Neither did a tapped one.
    stuck_tapped: bool,
    wait: Option<u32>,
    /// Steps left after that wait, before the last chance.
    left: u32,
    story: String,
}

/// Every state from `from` to `out_at`, waiting `wait` steps before the next jump.
fn replay(from: &Fooled, style: Style, wait: u32, out_at: u32) -> Vec<Fooled> {
    let mut run = from.clone();
    run.pilot = Pilot::new(0, style);
    run.pilot.jump_at = from.pilot.jump_at;
    let until = run.game.step() + wait;
    let mut waits = true;
    let mut states = Vec::new();
    while run.game.step() < out_at {
        let step = run.game.step() + 1;
        let mut next = run.mind(true);
        // In the air, no jump is chosen yet: the last chance is judged on the ground.
        let grounded = run.game.player_view(0).pos.y == run.game.arena().spawn.y;
        let last = run.last_chance(flight(style)).filter(|_| grounded);
        waits &= step <= until && last.is_none_or(|last| step < last);
        if waits {
            next[0] = Next::Unread;
        }
        run.advance(next);
        states.push(run.clone());
    }
    states
}

fn falls(seed: u64, style: Style, doubts: bool, passes: &[Pass]) -> (Vec<Fall>, [u32; 2]) {
    let mut run = Fooled::new(seed, style);
    let mut history: Vec<Fooled> = Vec::new();
    let mut falls = Vec::new();
    let mut wrong = [false; 2];
    let mut lies = [0; 2];
    while run.game.step() < VERSUS_STEPS {
        history.push(run.clone());
        let next = run.mind(doubts);
        run.advance(next);
        let step = run.game.step();
        for (beam, error) in run.errors().iter().enumerate() {
            wrong[beam] |= error.is_some();
        }
        if let Ok(at) = passes.binary_search_by_key(&step, |pass| pass.step)
            && std::mem::take(&mut wrong[passes[at].beam as usize])
        {
            lies[usize::from(step >= 7_200)] += 1;
        }
        let out_at = run.out_at();
        if out_at == 0 {
            continue;
        }
        let horizon = (out_at + 150).min(VERSUS_STEPS);
        let last = history
            .iter()
            .rposition(|state| state.can_be_saved(seed, horizon))
            .expect("a pattern that cannot be passed");
        let chosen = history
            .iter()
            .rposition(|state| state.pilot.jump_at != run.pilot.jump_at)
            .unwrap_or(last)
            .min(last);
        let choice = &history[chosen];
        let save = |style: Style| {
            (1..=80).find_map(|wait| {
                let states = replay(choice, style, wait, out_at);
                let saved = states.last().unwrap();
                (saved.out_at() == 0 && saved.can_be_saved(seed, horizon)).then_some((wait, states))
            })
        };
        let own = save(Style { late: 0, ..style });
        let stuck = own.is_none();
        let saved = own.or_else(|| save(TAPPED));
        let around: Vec<String> = passes
            .iter()
            .filter(|pass| pass.step + 130 > out_at && pass.step < out_at + 80)
            .map(|pass| {
                let name = if pass.beam == Beam::Low {
                    "bas"
                } else {
                    "haut"
                };
                let trick = match (pass.feint, pass.tricked) {
                    (true, _) => " feinté",
                    (_, true) => " demi-tour",
                    _ => "",
                };
                format!("{name} {}{trick} (depuis {})", pass.step, pass.start)
            })
            .collect();
        let left = saved.as_ref().map_or(0, |(wait, _)| {
            let last = choice.last_chance(flight(style)).unwrap_or(0);
            last.saturating_sub(choice.game.step() + 1 + wait)
        });
        falls.push(Fall {
            out_at,
            left,
            stuck,
            stuck_tapped: saved.is_none(),
            wait: saved.as_ref().map(|(wait, _)| *wait),
            story: format!(
                "graine {seed}, mort {out_at}, saut {}, dernier geste qui sauve {}, croit {:?} au lieu de {:?} ; {}",
                run.pilot.jump_at,
                history[last].game.step() + 1,
                choice.eyes.next(),
                read_queue(&choice.game),
                around.join(", ")
            ),
        });
        // Back on its feet, and fooled again after the pass that killed it.
        let (from, states) = match saved {
            Some((_, states)) => (chosen, states),
            None => {
                let mut truth = history[last].clone();
                truth.pilot = Pilot::new(seed, TAPPED);
                let mut states = Vec::new();
                while truth.game.step() < out_at {
                    let next = read_queue(&truth.game);
                    truth.advance(next);
                    states.push(truth.clone());
                }
                (last, states)
            }
        };
        history.truncate(from + 1);
        history.extend(states);
        run = history.pop().unwrap();
        let jump_at = run.pilot.jump_at;
        run.pilot = Pilot::new(seed * 8 + u64::from(out_at), style);
        run.pilot.jump_at = jump_at;
        assert_eq!((run.out_at(), run.game.step()), (0, out_at));
        if history.len() > 2_000 {
            history.drain(..1_000);
        }
    }
    (falls, lies)
}

#[test]
fn trial_of_the_remedies() {
    let all: Vec<Vec<Pass>> = (0..250)
        .map(|seed| survive(seed, &[HELD, TAPPED], VERSUS_STEPS, None).unwrap())
        .collect();
    for (name, from, to) in [("plafond", 5_400, 7_200), ("mort subite", 7_200, 10_800)] {
        let minutes = 250 * (to - from) / 3_600;
        let inside = all
            .iter()
            .flatten()
            .filter(|p| (from..to).contains(&p.step));
        let count = |what: fn(&Pass) -> bool| {
            let tenths = 10 * inside.clone().filter(|pass| what(pass)).count() / minutes as usize;
            format!("{},{}", tenths / 10, tenths % 10)
        };
        let total = inside.clone().count();
        let gap = 10 * 250 * (to - from) as usize / total;
        println!(
            "PACE {name}: passages/min {}, écart moyen {},{}, bas feintés/min {}, hauts feintés/min {}, demi-tours bas {}, hauts {}",
            count(|_| true),
            gap / 10,
            gap % 10,
            count(|p| p.feint && p.beam == Beam::Low),
            count(|p| p.feint && p.beam == Beam::High),
            count(|p| p.tricked && !p.feint && p.beam == Beam::Low),
            count(|p| p.tricked && !p.feint && p.beam == Beam::High),
        );
    }
    for style in [Style { reach: 42, ..HELD }, TAPPED] {
        for doubts in [false, true] {
            let mut every = Vec::new();
            let mut lies = [0; 2];
            let mut rounds = 0;
            for (seed, passes) in (0..).zip(&all) {
                let (falls, told) = falls(seed, style, doubts, passes);
                lies = [lies[0] + told[0], lies[1] + told[1]];
                rounds += u32::from(!falls.is_empty());
                every.extend(falls);
            }
            println!(
                "== {} {}: {rounds} manches avec au moins une mort",
                if style.held { "tenu" } else { "tapé" },
                if doubts { "prudent" } else { "naïf" },
            );
            for (name, sudden) in [("avant 7200", false), ("mort subite", true)] {
                let part: Vec<&Fall> = every
                    .iter()
                    .filter(|f| (f.out_at >= 7_200) == sudden)
                    .collect();
                let stuck = part.iter().filter(|fall| fall.stuck).count();
                let both = part.iter().filter(|fall| fall.stuck_tapped).count();
                let mut waits: Vec<u32> = part
                    .iter()
                    .filter(|f| !f.stuck)
                    .filter_map(|f| f.wait)
                    .collect();
                waits.sort_unstable();
                let tight = part.iter().filter(|f| !f.stuck && f.left <= 2).count();
                let at = |percent: usize| waits.get((waits.len().max(1) - 1) * percent / 100);
                println!(
                    "  {name}: mal datés {}, morts {}, SANS ISSUE {stuck} (dont même en tapant {both}), évitables {} (dont {tight} à 3 pas de choix ou moins), attente min {:?} méd {:?} p90 {:?} max {:?}",
                    lies[usize::from(sudden)],
                    part.len(),
                    part.len() - stuck,
                    at(0),
                    at(50),
                    at(90),
                    at(100)
                );
                for fall in part.iter().filter(|fall| fall.stuck).take(4) {
                    println!("     {}", fall.story);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Criteria 9 and 10.

/// The beams after each step of `round`, up to its end, and the round over.
fn beams(round: &Round) -> (Vec<[Option<BeamView>; 2]>, Hop) {
    let (inputs, over_at) = round_inputs(round, 0, 0, VERSUS_STEPS);
    assert_eq!(inputs.len(), over_at as usize, "{round:?}");
    let mut game = Hop::new(round.players, round.game_seed);
    let beams = inputs
        .iter()
        .map(|step| {
            game.advance(step);
            [Beam::Low, Beam::High].map(|beam| game.beam_view(beam))
        })
        .collect();
    (beams, game)
}

// Critère 9 : à 2 ou 8 joueurs, tous debout, six tombés en route ou tous tombés au premier
// passage, les lasers sont les mêmes à chaque pas : passages, trajets et angles.
#[test]
fn the_passes_do_not_depend_on_the_players() {
    const SIX_OUT: &[(usize, u32, Fault)] = &[
        (0, 1, Fault::Crouches),
        (2, 700, Fault::Stands),
        (3, 700, Fault::Stands),
        (4, 2_500, Fault::Crouches),
        (6, 5_000, Fault::Stands),
        (7, 7_300, Fault::Stands),
    ];
    const ALL_OUT: &[(usize, u32, Fault)] = &[(0, 1, Fault::Stands), (1, 1, Fault::Stands)];
    for game_seed in seeds(100, 10) {
        let play = |players, faults| {
            beams(&Round {
                players,
                game_seed,
                faults,
            })
        };
        // The slots out before the safety end.
        let out = |game: &Hop| -> Vec<usize> {
            (0..game.player_count())
                .filter(|&slot| game.hopper_view(slot).eliminated_at != 0)
                .collect()
        };
        let (two, end) = play(2, &[]);
        assert_eq!(two.len(), VERSUS_STEPS as usize);
        assert!(out(&end).is_empty(), "seed {game_seed}");
        let (eight, end) = play(8, &[]);
        assert!(eight == two, "seed {game_seed}: 8 players");
        assert!(out(&end).is_empty(), "seed {game_seed}");
        let (six_out, end) = play(8, SIX_OUT);
        assert!(six_out == two, "seed {game_seed}: 6 out of 8");
        assert_eq!(out(&end), [0, 2, 3, 4, 6, 7], "seed {game_seed}");
        // The closing goes on without anybody.
        let (nobody, end) = play(2, ALL_OUT);
        assert_eq!(nobody.len(), 270, "seed {game_seed}");
        assert!(nobody == two[..270], "seed {game_seed}: nobody left");
        assert_eq!(out(&end), [0, 1], "seed {game_seed}");
    }
}

// Critère 10 : la taille de l'état à 8 joueurs, vue de dehors. Un joueur, c'est son corps, le pas
// de son élimination et sa place ; `hop/tests.rs` mesure la valeur exacte.
#[test]
fn the_state_fits_in_4096_bytes() {
    let size = size_of::<Hop>() + 8 * (size_of::<PlayerState>() + 8);
    println!("Hop at 8 players: {size} bytes at most");
    assert!(size <= 4_096, "state is {size} bytes");
}

// ---------------------------------------------------------------------------------------------
// The frozen rounds.

/// Steps played after the end of the round, where only the step goes on.
const AFTER_OVER: u32 = 60;

/// A round longer than this is stuck.
const MAX_STEPS: u32 = 12_000;

/// Frozen values of the rounds of `ROUNDS` (`hop/pilot.rs`), for `SIM_VERSION` 12: number of
/// players, step at which the round ends, checksum of the state after the last step
/// (`AFTER_OVER` steps later), and `digest` of the checksums, one per step. The same on Windows
/// and Linux, in debug and in release (spec 017, criterion 10).
///
/// After a change of the rules or of the settings of Hop (bump `SIM_VERSION`, ADR 0002 and ADR
/// 0026), the failure message of `whole_rounds_are_deterministic_and_frozen` prints the new values
/// to copy here.
const FROZEN_HOP_RUN: [(usize, u32, u64, u64); 4] = [
    (1, 9021, 0x690d_1050_29b5_f1cc, 0xd20c_ff49_2db7_9c7d),
    (2, 7640, 0x0ee5_5ac4_fd53_856a, 0xbbb4_21a7_0663_ab3e),
    (5, 7463, 0x4f15_bbe9_70b0_6bf4, 0x7f1d_8de4_4778_e651),
    (8, 8278, 0x5697_97d2_d25c_cbe0, 0x1f0a_cb32_657c_390c),
];

/// Plays `inputs` from the step of `game` to `last` included; checksum after each step.
fn play(game: &mut Hop, inputs: &[Vec<StepInput>], last: usize) -> Vec<u64> {
    let mut sums = Vec::new();
    while (game.step() as usize) < last {
        game.advance(&inputs[game.step() as usize]);
        sums.push(game.checksum());
    }
    sums
}

/// FNV-1a 64 of the checksums of a run, little-endian bytes, one after the other (as in
/// `determinism.rs`).
fn digest(sums: &[u64]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in sums.iter().flat_map(|sum| sum.to_le_bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

// Critère 10 : une manche entière à 1, 2, 5 et 8 joueurs. Le pilote, relancé, tire les mêmes
// entrées ; ces entrées, passées par le format compact (`to_bits`, `from_bits`), donnent deux
// fois les mêmes sommes à chaque pas et le même état ; rollback : une partie sauvegardée au
// milieu joue 120 pas d'une autre branche (tout le monde lâche tout), est écrasée par la
// sauvegarde et reprend à l'identique. Enfin le pas de la fin, la somme du dernier état et
// l'empreinte des sommes sont figés.
#[test]
fn whole_rounds_are_deterministic_and_frozen() {
    let mut actual = Vec::new();
    for round in &ROUNDS {
        let players = round.players;
        let draw = || round_inputs(round, 0, AFTER_OVER, MAX_STEPS);
        let (inputs, over_at) = draw();
        assert!(over_at != 0, "{players} players: the round never ends");
        assert!(draw() == (inputs.clone(), over_at), "{players} players");
        let inputs: Vec<Vec<StepInput>> = inputs
            .iter()
            .map(|step| {
                step.iter()
                    .map(|input| StepInput::from_bits(input.to_bits()).unwrap())
                    .collect()
            })
            .collect();
        let steps = inputs.len();
        assert_eq!(steps, (over_at + AFTER_OVER) as usize, "{players} players");

        let mut end = Hop::new(players, round.game_seed);
        let sums = play(&mut end, &inputs, steps);
        let mut again = Hop::new(players, round.game_seed);
        assert!(play(&mut again, &inputs, steps) == sums, "{players}");
        assert_eq!(again, end, "{players} players");
        assert_eq!(end.round_view().over_at, over_at, "{players} players");

        let middle = over_at as usize / 2;
        let mut live = Hop::new(players, round.game_seed);
        let head = play(&mut live, &inputs, middle);
        assert!(head == sums[..middle], "{players} players");
        let saved = live.clone();
        let nothing = vec![vec![StepInput::default(); players]; middle + 120];
        let branch = play(&mut live, &nothing, middle + 120);
        assert_ne!(branch, sums[middle..middle + 120], "{players} players");
        live.clone_from(&saved);
        let tail = play(&mut live, &inputs, steps);
        assert!(tail == sums[middle..], "{players} players");
        assert_eq!(live, end, "{players} players");

        actual.push((players, over_at, end.checksum(), digest(&sums)));
    }

    assert_eq!(
        SIM_VERSION, 12,
        "new simulation version: freeze the new values below"
    );
    let new_values: String = actual
        .iter()
        .map(|(players, over_at, state, digest)| {
            format!("    ({players}, {over_at}, 0x{state:016x}, 0x{digest:016x}),\n")
        })
        .collect();
    assert_eq!(
        actual, FROZEN_HOP_RUN,
        "the frozen rounds of Hop changed. These sums also depend on the test harness \
         (hop/pilot.rs, ROUNDS, AFTER_OVER): if only the harness changed, copy the new sums \
         without bumping SIM_VERSION. If the simulation changed on purpose (SIM_VERSION bumped), \
         copy into FROZEN_HOP_RUN:\n{new_values}"
    );
}

// Les manches figées ne sont pas à vide. Seul : la course finit à la chute, sans mort subite, bien
// après le plafond. À 2 : un gagnant debout. À 5 : deux tombent ensemble, et le dernier debout
// tombe pendant la clôture sans perdre sa place. À 8 : trois tombent ensemble, puis les deux
// derniers, tous deux premiers. En versus, toutes finissent en mort subite, 30 pas après la
// décision.
#[test]
fn the_frozen_rounds_go_through_every_rule() {
    let expected: [&[u8]; 4] = [&[1], &[1, 2], &[5, 3, 1, 3, 2], &[7, 4, 3, 4, 1, 8, 4, 1]];
    for (round, places) in ROUNDS.iter().zip(expected) {
        let players = round.players;
        let (inputs, over_at) = round_inputs(round, 0, AFTER_OVER, MAX_STEPS);
        let mut game = Hop::new(players, round.game_seed);
        for step in &inputs {
            game.advance(step);
            assert_eq!(game.ranking().is_empty(), game.step() < over_at);
        }
        let view = game.round_view();
        assert_eq!(game.ranking(), places, "{players} players");
        assert_eq!(view.sudden_death, players > 1, "{players} players");
        assert!(over_at > 7_200, "{players} players: {view:?}");
        let closing = if players == 1 { 0 } else { 30 };
        assert_eq!(over_at, view.decided_at + closing, "{players} players");
        let last_out = (0..players)
            .map(|slot| game.hopper_view(slot).eliminated_at)
            .max();
        let in_the_closing = view.decided_at + 1..=over_at;
        assert_eq!(
            in_the_closing.contains(&last_out.unwrap()),
            players == 5,
            "{players} players: {last_out:?}, {view:?}"
        );
        assert_eq!(view.survivors, u8::from(players == 2), "{players} players");
    }
}

// Avec un délai d'entrée, comme dans une session de `sb_net`, la même manche : seuls les premiers
// pas, où rien ne passe encore, reçoivent des entrées vides.
#[test]
fn an_input_delay_only_empties_the_first_steps() {
    for round in &ROUNDS {
        let (inputs, over_at) = round_inputs(round, 2, 0, MAX_STEPS);
        assert_eq!(inputs.len(), over_at as usize - 2);
        let mut game = Hop::new(round.players, round.game_seed);
        for _ in 0..2 {
            game.advance(&vec![StepInput::default(); round.players]);
        }
        for step in &inputs {
            game.advance(step);
        }
        assert_eq!(game.round_view().over_at, over_at);
        let (_, without) = round_inputs(round, 0, 0, MAX_STEPS);
        assert_eq!(over_at, without, "{} players", round.players);
    }
}
