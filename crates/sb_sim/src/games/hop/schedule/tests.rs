//! Tests du tirage de Hop (spec 017, critères 1, 2, 17 et 21).
//!
//! Les vérificateurs (`check_passes`, `check_angles`) relisent une partie enregistrée. Ils sont
//! écrits depuis les tableaux de la spec, avec leurs nombres en clair : ils n'appellent rien du
//! tirage et ne lisent pas `tuning.rs`. Un réglage changé doit donc être changé ici aussi.

extern crate std;

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use super::*;

const SEEDS: u64 = 1_000;
const STEPS: u32 = 12_000;

/// A pass as it was played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seen {
    step: u32,
    beam: Beam,
    path: Path,
}

impl Seen {
    fn tricked(self) -> bool {
        self.path == Path::Feint || self.path == Path::Return
    }
}

/// A rule broken, and the step where it is.
type Fault = (&'static str, u32);

struct Trace {
    versus: bool,
    passes: Vec<Seen>,
    /// Indexed by beam, then by step. `None` = not in play.
    angles: [Vec<Option<i32>>; 2],
}

fn start(seed: u64, versus: bool) -> (Schedule, Rng) {
    let mut rng = Rng::from_seed(seed);
    let schedule = Schedule::new(versus, &mut rng);
    (schedule, rng)
}

fn record_passes(seed: u64, versus: bool) -> Vec<Seen> {
    let (mut schedule, mut rng) = start(seed, versus);
    let mut passes = Vec::new();
    for step in 1..=STEPS {
        let path = schedule.queue[0].path;
        if let Some(beam) = schedule.advance(step, &mut rng) {
            passes.push(Seen { step, beam, path });
        }
    }
    passes
}

fn record(seed: u64, versus: bool) -> Trace {
    let (mut schedule, mut rng) = start(seed, versus);
    let mut passes = Vec::new();
    let mut angles = [vec![None], vec![None]];
    for step in 1..=STEPS {
        let path = schedule.queue[0].path;
        if let Some(beam) = schedule.advance(step, &mut rng) {
            passes.push(Seen { step, beam, path });
        }
        angles[0].push(schedule.angle(Beam::Low, step));
        angles[1].push(schedule.angle(Beam::High, step));
    }
    Trace {
        versus,
        passes,
        angles,
    }
}

// Le vérificateur des écarts, depuis le tableau « Écarts minimaux entre passages ».

/// Each line of the table that applies to the pass `i`, with the first step it allows.
fn minimums(versus: bool, passes: &[Seen], i: usize) -> Vec<Fault> {
    let (before, now) = (passes[i - 1], passes[i]);
    let sudden = versus && before.step >= 7_200;
    let mut rules = Vec::new();
    let (name, normal, in_sudden_death) = match (before.beam, now.beam) {
        (Beam::Low, Beam::High) => ("low then high", 20, 12),
        (Beam::High, Beam::Low) => ("high then low", 16, 8),
        (Beam::Low, Beam::Low) => ("low then low", 52, 50),
        (Beam::High, Beam::High) => ("high then high", 24, 24),
    };
    rules.push((
        name,
        before.step + if sudden { in_sudden_death } else { normal },
    ));
    if now.beam == Beam::Low {
        if i >= 2 && before.beam == Beam::High && passes[i - 2].beam == Beam::Low {
            rules.push(("two lows around a high", passes[i - 2].step + 24));
        }
        return rules;
    }
    let last_high = passes[..i].iter().rposition(|p| p.beam == Beam::High);
    let lows = last_high.map_or(0, |h| h + 1)..i;
    if let Some(h) = last_high
        && !lows.is_empty()
    {
        let k = u32::try_from(lows.len()).unwrap();
        rules.push(("two highs around lows", passes[h].step + 46 * k + 16));
    }
    for j in lows.clone() {
        if passes[j].tricked() {
            let m = u32::try_from(i - j).unwrap();
            rules.push(("tricked low", passes[j].step + 46 * m));
        }
    }
    if now.tricked() && !lows.is_empty() {
        rules.push(("tricked high", before.step + 46));
    }
    rules
}

/// Target gap after a pass at step `from`, as a fraction.
fn target(versus: bool, from: u32) -> (u32, u32) {
    if versus && from >= 7_200 {
        (40 * 1_800 - 10 * (from - 7_200).min(1_800), 1_800)
    } else {
        (96 * 5_400 - 56 * from.min(5_400), 5_400)
    }
}

/// Every rule of the draw: gaps, thresholds, passes in a row, pace.
fn check_passes(versus: bool, passes: &[Seen]) -> Vec<Fault> {
    let mut faults = Vec::new();
    let first = Seen {
        step: 240,
        beam: Beam::Low,
        path: Path::Entry,
    };
    if passes.first() != Some(&first) {
        faults.push(("first pass", 240));
    }
    let first_high = passes.iter().position(|p| p.beam == Beam::High);
    if first_high != passes.iter().position(|p| p.step >= 720) {
        faults.push(("first high", 720));
    }
    for i in 1..passes.len() {
        let (before, now) = (passes[i - 1], passes[i]);
        let mut check = |ok: bool, rule: &'static str| {
            if !ok {
                faults.push((rule, now.step));
            }
        };
        check(before.step < now.step, "order");
        let rules = minimums(versus, passes, i);
        for &(rule, earliest) in &rules {
            check(now.step >= earliest, rule);
        }
        let earliest = rules.iter().map(|&(_, step)| step).max().unwrap();

        let crossing = before.beam != now.beam;
        let gap = now.step.saturating_sub(before.step);
        // 15 % either way, with one step for each of the two divisions.
        let (up, down) = target(versus, before.step);
        let shortest = (85 * up / (100 * down)).saturating_sub(1);
        let longest = 115 * up / (100 * down) + 2;
        let tight = crossing && before.step >= 2_700 && now.step == earliest;
        check(tight || !crossing || gap >= 32, "loose crossing");
        check(tight || gap >= shortest, "too soon for the pace");
        check(
            now.step <= earliest || gap <= longest || (crossing && gap == 32),
            "too late for the pace",
        );

        if first_high.is_some_and(|h| i >= h + 2) {
            check(
                passes[i - 2].beam != before.beam || crossing,
                "three in a row",
            );
        }
        let previous = passes[..i].iter().rev().find(|p| p.beam == now.beam);
        check(
            previous.is_none() == (now.path == Path::Entry),
            "entry at the first pass only",
        );
        if let Some(previous) = previous {
            let length = now.step.saturating_sub(previous.step);
            check(length >= 24, "notice between two passes of a beam");
            check(!now.tricked() || length >= 72, "short trick");
        }
        check(
            now.path != Path::Return || before.step >= 1_200,
            "early return",
        );
        check(
            now.path != Path::Feint || before.step >= 1_800,
            "early feint",
        );
    }
    faults
}

// Le vérificateur des angles, sur la suite des angles vus pas à pas.

/// Shortest way from an angle to another one, signed.
fn shortest(from: i32, to: i32) -> i32 {
    (to - from + 2_048).rem_euclid(4_096) - 2_048
}

fn check_angles(trace: &Trace) -> Vec<Fault> {
    let mut faults = Vec::new();
    for beam in [Beam::Low, Beam::High] {
        let angles = &trace.angles[beam.index()];
        let passes: Vec<Seen> = trace
            .passes
            .iter()
            .copied()
            .filter(|p| p.beam == beam)
            .collect();
        let entry = passes[0].step - 120;
        let mut due = passes.iter().map(|p| p.step).peekable();
        for step in 1..=STEPS {
            let now = angles[usize::try_from(step).unwrap()];
            if now.is_some() != (step >= entry) {
                faults.push(("in play from the entry on", step));
            }
            let pass = due.next_if_eq(&step).is_some();
            let Some(now) = now else { continue };
            if !(0..4_096).contains(&now) {
                faults.push(("angle within a turn", step));
            }
            if (now % 2_048 == 0) != pass {
                faults.push(("in the plane at its passes only", step));
            }
            let Some(before) = angles[usize::try_from(step - 1).unwrap()] else {
                if now != 1_024 {
                    faults.push(("entry from a quarter turn", step));
                }
                continue;
            };
            if shortest(before, now).abs() >= 1_024 {
                faults.push(("less than a quarter turn per step", step));
            }
        }
        for (i, pass) in passes.iter().enumerate() {
            let end = usize::try_from(pass.step).unwrap();
            let at = |step: usize| angles[step].unwrap_or(-1);
            // Notice: a straight line over the last 24 steps, give or take one unit.
            // Summed step by step: a path of 24 steps is a whole half turn.
            let mut ways = [0; 25];
            for j in 1..=24 {
                ways[j] = ways[j - 1] + shortest(at(end - j), at(end - j + 1));
            }
            let whole = ways[24];
            let straight = (0..)
                .zip(ways)
                .all(|(j, way)| (24 * way - j * whole).abs() <= 24);
            if whole == 0 || !straight {
                faults.push(("no change in the notice", pass.step));
            }
            // The beam goes through the plane, it never bounces on it.
            if pass.step < STEPS && at(end - 1) / 2_048 == at(end + 1) / 2_048 {
                faults.push(("through the plane", pass.step));
            }
            // The path seen is the one announced.
            let Some(previous) = i.checked_sub(1).map(|p| passes[p].step) else {
                continue;
            };
            let begin = usize::try_from(previous).unwrap();
            let length = i32::try_from(pass.step - previous).unwrap();
            let way = |t: i32| shortest(at(begin), at(begin + usize::try_from(t).unwrap())).abs();
            let seen = match pass.path {
                Path::Entry => false,
                Path::Return => {
                    at(begin) == at(end)
                        && (0..=length)
                            .all(|t| (way(t) * length - 2_048 * t.min(length - t)).abs() < length)
                }
                Path::Steady => {
                    at(begin) != at(end)
                        && (0..length).all(|t| (way(t) * length - 2_048 * t).abs() < length)
                }
                // 80 % of the way to the notice, in half of its time.
                Path::Feint => {
                    let half = (length - 24) / 2;
                    let expected = 2_048 * (length - 24) * 80 / 100;
                    // An odd length has its corner between two steps, the fastest one at most.
                    let corner = if length % 2 == 0 { 0 } else { 2_048 };
                    at(begin) != at(end) && (way(half) * length - expected).abs() <= length + corner
                }
            };
            if !seen {
                faults.push(("path as announced", pass.step));
            }
        }
    }
    faults
}

// Critères 1, 2, 17 et 21 : 1 000 graines, 12 000 pas. Un test par mode, pour qu'ils tournent de
// front.

fn check_all_seeds(versus: bool) {
    let mut passes = 0;
    for seed in 0..SEEDS {
        let trace = record(seed, versus);
        let faults = check_passes(trace.versus, &trace.passes);
        assert!(faults.is_empty(), "seed {seed}: {faults:?}");
        let faults = check_angles(&trace);
        assert!(faults.is_empty(), "seed {seed}: {faults:?}");
        passes += trace.passes.len();
    }
    std::println!("versus {versus}: {passes} passes checked");
}

#[test]
fn every_rule_holds_on_every_seed_in_solo() {
    check_all_seeds(false);
}

#[test]
fn every_rule_holds_on_every_seed_in_versus() {
    check_all_seeds(true);
}

// Les vérificateurs mordent.

const LOW: Beam = Beam::Low;
const HIGH: Beam = Beam::High;

fn seen(passes: &[(u32, Beam, Path)]) -> Vec<Seen> {
    passes
        .iter()
        .map(|&(step, beam, path)| Seen { step, beam, path })
        .collect()
}

/// Lines of the table that `passes` breaks, the last pass only.
fn broken(versus: bool, passes: &[Seen]) -> BTreeSet<&'static str> {
    let last = passes.len() - 1;
    minimums(versus, passes, last)
        .into_iter()
        .filter(|&(_, earliest)| passes[last].step < earliest)
        .map(|(rule, _)| rule)
        .collect()
}

/// Every line of the table, in both columns, at its exact limit: right there, wrong one step
/// earlier. Steps after the first pass of each line.
#[test]
fn each_line_of_the_table_bites_at_one_step() {
    use Path::{Feint, Return, Steady};
    type Line = (
        &'static str,
        &'static [(u32, Beam, Path)],
        (Beam, Path),
        u32,
        u32,
    );
    let lines: [Line; 11] = [
        ("low then high", &[(0, LOW, Steady)], (HIGH, Steady), 20, 12),
        ("high then low", &[(0, HIGH, Steady)], (LOW, Steady), 16, 8),
        ("low then low", &[(0, LOW, Steady)], (LOW, Steady), 52, 50),
        (
            "high then high",
            &[(0, HIGH, Steady)],
            (HIGH, Steady),
            24,
            24,
        ),
        (
            "two lows around a high",
            &[(0, LOW, Steady), (6, HIGH, Steady)],
            (LOW, Steady),
            24,
            24,
        ),
        (
            "two highs around lows",
            &[(0, HIGH, Steady), (16, LOW, Steady)],
            (HIGH, Steady),
            62,
            62,
        ),
        (
            "two highs around lows",
            &[(0, HIGH, Steady), (16, LOW, Steady), (68, LOW, Steady)],
            (HIGH, Steady),
            108,
            108,
        ),
        (
            "tricked low",
            &[(0, HIGH, Steady), (40, LOW, Return)],
            (HIGH, Steady),
            86,
            86,
        ),
        (
            "tricked low",
            &[(0, HIGH, Steady), (40, LOW, Feint), (92, LOW, Steady)],
            (HIGH, Steady),
            132,
            132,
        ),
        (
            "tricked low",
            &[(0, HIGH, Steady), (40, LOW, Steady), (92, LOW, Feint)],
            (HIGH, Steady),
            138,
            138,
        ),
        (
            "tricked high",
            &[(0, HIGH, Steady), (40, LOW, Steady)],
            (HIGH, Return),
            86,
            86,
        ),
    ];
    for (rule, before, (beam, path), normal, sudden) in lines {
        for (versus, from, limit) in [(false, 8_000, normal), (true, 8_000, sudden)] {
            let mut passes = seen(before);
            passes.push(Seen {
                step: limit,
                beam,
                path,
            });
            for pass in &mut passes {
                pass.step += from;
            }
            assert!(
                !broken(versus, &passes).contains(rule),
                "{rule}: allowed at {limit}"
            );
            passes.last_mut().unwrap().step -= 1;
            assert!(
                broken(versus, &passes).contains(rule),
                "{rule}: {limit} is the limit"
            );
        }
    }
    // The column is read at the pass before, and solo has only one.
    let across = seen(&[(7_199, LOW, Steady), (7_211, HIGH, Steady)]);
    assert!(broken(true, &across).contains("low then high"));
    let after = seen(&[(7_200, LOW, Steady), (7_212, HIGH, Steady)]);
    assert!(broken(true, &after).is_empty());
    assert!(broken(false, &after).contains("low then high"));
}

/// Real rounds: each pass that stands on a minimum is moved one step earlier, and the check names
/// that rule. The rules listed are the ones the draw really comes to touch.
#[test]
fn a_real_pass_moved_by_one_step_is_caught() {
    let mut touched = BTreeMap::new();
    for versus in [false, true] {
        for seed in 0..50 {
            let mut passes = record_passes(seed, versus);
            for i in 1..passes.len() {
                let limits = minimums(versus, &passes, i);
                for (rule, earliest) in limits {
                    if earliest != passes[i].step {
                        continue;
                    }
                    passes[i].step -= 1;
                    let faults = check_passes(versus, &passes);
                    assert!(
                        faults.contains(&(rule, earliest - 1)),
                        "seed {seed}, step {earliest}: {rule} missed"
                    );
                    passes[i].step += 1;
                    *touched.entry(rule).or_insert(0) += 1;
                }
            }
        }
    }
    std::println!("passes standing on a minimum: {touched:?}");
    let rules: Vec<&str> = touched.keys().copied().collect();
    assert_eq!(
        rules,
        [
            "high then low",
            "low then high",
            "low then low",
            "tricked high",
            "tricked low",
            "two highs around lows",
            "two lows around a high",
        ]
    );
}

/// The other rules of `check_passes`, each broken by hand in a real round.
#[test]
fn the_other_rules_of_the_draw_bite() {
    let round = record_passes(3, true);
    assert!(check_passes(true, &round).is_empty());
    let caught = |change: &dyn Fn(&mut Vec<Seen>), rule: &str| {
        let mut passes = round.clone();
        change(&mut passes);
        let faults = check_passes(true, &passes);
        assert!(
            faults.iter().any(|&(name, _)| name == rule),
            "{rule} missed: {faults:?}"
        );
    };
    let high = round.iter().position(|p| p.beam == HIGH).unwrap();
    caught(&|p| p[0].step += 1, "first pass");
    caught(&|p| p[high].beam = LOW, "first high");
    caught(&|p| p[high - 1].beam = HIGH, "first high");
    caught(&|p| p[2].step = p[1].step + 60, "too soon for the pace");
    caught(&|p| p[2].step = p[1].step + 120, "too late for the pace");
    caught(&|p| p[2].path = Path::Return, "early return");
    caught(&|p| p[2].path = Path::Feint, "early feint");
    caught(
        &|p| p[high].path = Path::Steady,
        "entry at the first pass only",
    );
    // Right from the first high, and just after it.
    for (from, beam) in [(high, HIGH), (high + 1, LOW)] {
        caught(
            &|p| {
                for pass in &mut p[from..from + 3] {
                    pass.beam = beam;
                }
            },
            "three in a row",
        );
    }
    let crossing = (high..round.len())
        .find(|&i| round[i].step > 1_800 && round[i].beam != round[i - 1].beam)
        .unwrap();
    caught(
        &|p| p[crossing].step = p[crossing - 1].step + 31,
        "loose crossing",
    );
    let short = (high + 1..round.len())
        .find(|&i| {
            let previous = round[..i].iter().rev().find(|p| p.beam == round[i].beam);
            previous.is_some_and(|p| round[i].step - p.step < 72)
        })
        .unwrap();
    caught(&|p| p[short].path = Path::Feint, "short trick");
}

/// The angles: a pass moved by one step, a beam that shifts by two units in the notice, one that
/// touches the plane, one that jumps, and a wrong path.
#[test]
fn the_check_of_the_angles_bites() {
    let mut trace = record(3, true);
    assert!(check_angles(&trace).is_empty());
    let caught = |trace: &Trace, rule: &str| {
        let faults = check_angles(trace);
        assert!(
            faults.iter().any(|&(name, _)| name == rule),
            "{rule} missed: {faults:?}"
        );
    };
    let i = trace.passes.iter().position(|p| p.step > 6_000).unwrap();
    for moved in [-1, 1] {
        let kept = trace.passes[i].step;
        trace.passes[i].step = kept.checked_add_signed(moved).unwrap();
        caught(&trace, "in the plane at its passes only");
        trace.passes[i].step = kept;
    }
    let pass = trace.passes[i];
    let end = usize::try_from(pass.step).unwrap();
    let beam = pass.beam.index();
    let mut with_angle = |step: usize, angle: i32, rule: &str| {
        let kept = trace.angles[beam][step];
        trace.angles[beam][step] = Some(angle);
        caught(&trace, rule);
        trace.angles[beam][step] = kept;
        kept.unwrap()
    };
    let at = with_angle(end - 10, 0, "in the plane at its passes only");
    with_angle(end - 10, at + 2, "no change in the notice");
    with_angle(end - 10, at - 2, "no change in the notice");
    with_angle(
        end - 10,
        (at + 1_024) % 4_096,
        "less than a quarter turn per step",
    );
    with_angle(end + 1, same_side(at), "through the plane");
    for path in [Path::Steady, Path::Feint, Path::Return] {
        let j = trace
            .passes
            .iter()
            .position(|p| p.path != path && p.path != Path::Entry)
            .unwrap();
        let kept = trace.passes[j].path;
        trace.passes[j].path = path;
        caught(&trace, "path as announced");
        trace.passes[j].path = kept;
    }
    trace.angles[0][119] = Some(1_020);
    caught(&trace, "in play from the entry on");
}

/// An angle on the same side of the plane as `angle`, away from it.
fn same_side(angle: i32) -> i32 {
    angle / 2_048 * 2_048 + 1_024
}

// Le trajet, point par point.

#[test]
fn ways_of_each_path() {
    // Entry: a quarter turn in 120 steps, from a quarter turn.
    assert_eq!(Path::Entry.way(0, 120), 1_024);
    assert_eq!(Path::Entry.way(60, 120), 1_536);
    assert_eq!(Path::Entry.way(119, 120), 2_039);
    // Steady over 64 steps: 32 units per step.
    for t in 0..64 {
        assert_eq!(Path::Steady.way(t, 64), 32 * i32::try_from(t).unwrap());
    }
    // Return over 128: 90° halfway, then back.
    assert_eq!(Path::Return.way(63, 128), 1_008);
    assert_eq!(Path::Return.way(64, 128), 1_024);
    assert_eq!(Path::Return.way(65, 128), 1_008);
    assert_eq!(Path::Return.way(127, 128), 16);
    // Feint over 128: A = 2 048 × 104 / 128 = 1 664 at step 104, and 80 % of it at step 52, which
    // is 1 331 and 1/5.
    assert_eq!(Path::Feint.way(0, 128), 0);
    assert_eq!(Path::Feint.way(26, 128), 665);
    assert_eq!(Path::Feint.way(52, 128), 1_331);
    assert_eq!(Path::Feint.way(78, 128), 1_497);
    assert_eq!(Path::Feint.way(103, 128), 1_657);
    for t in 104..128 {
        assert_eq!(Path::Feint.way(t, 128), Path::Steady.way(t, 128));
    }
}

/// Any length a path may have: a feint never goes back nor through the plane, and slows down once.
#[test]
fn a_feint_only_goes_forward() {
    for length in 72..=400 {
        let ways: Vec<i32> = (0..length).map(|t| Path::Feint.way(t, length)).collect();
        assert!(ways.is_sorted(), "length {length}");
        assert!(
            ways[1] > 0 && ways[ways.len() - 1] < 2_048,
            "length {length}"
        );
    }
}

// Le tirage.

/// A trick needs 72 steps before the high pass is put off, not after.
#[test]
fn a_high_is_put_off_only_if_it_had_the_room_for_a_trick() {
    let rolls = Rolls {
        beam: 0,
        gap_percent: 100,
        tight: 99,
        path: 0,
    };
    for (low, step, path) in [
        (10_031, 10_071, Path::Steady),
        (10_032, 10_078, Path::Return),
    ] {
        let mut spacing = Spacing {
            drawn: [low, 10_000],
            last: LOW,
            in_a_row: 1,
            high_not_before: 0,
            low_not_before: 0,
            feints: [0; 2],
        };
        let pass = spacing.draw_pass(false, rolls);
        assert_eq!((pass.beam, pass.step, pass.path), (HIGH, step, path));
    }
}

/// The smallest gaps that the draw almost never plays, in both columns: after a pass at step
/// 10 000, with nothing else to wait for.
#[test]
fn the_rare_smallest_gaps_are_those_of_the_table() {
    for (last, other, beam, normal, sudden) in [
        (LOW, 9_000, HIGH, 20, 12),
        (HIGH, 9_000, HIGH, 24, 24),
        (HIGH, 9_000, LOW, 16, 8),
        (LOW, 9_000, LOW, 52, 50),
    ] {
        let mut drawn = [other; 2];
        drawn[last.index()] = 10_000;
        let spacing = Spacing {
            drawn,
            last,
            in_a_row: 1,
            high_not_before: 0,
            low_not_before: 0,
            feints: [0; 2],
        };
        for (sudden_death, gap) in [(false, normal), (true, sudden)] {
            assert_eq!(
                spacing.earliest(beam, sudden_death),
                10_000 + gap,
                "{last:?} then {beam:?}, sudden death {sudden_death}"
            );
        }
    }
}

/// Each novelty is allowed from its threshold on, that step included, read at the pass before.
#[test]
fn each_threshold_counts_from_its_own_step() {
    let after_a_low_at = |from: u32, tight: u32, path: u32| {
        let mut spacing = Spacing {
            drawn: [from, from - 60],
            last: LOW,
            in_a_row: 1,
            high_not_before: 0,
            low_not_before: 0,
            feints: [0; 2],
        };
        let rolls = Rolls {
            beam: 0,
            gap_percent: 100,
            tight,
            path,
        };
        let pass = spacing.draw_pass(false, rolls);
        assert_eq!(pass.beam, HIGH);
        (pass.step - from, pass.path)
    };
    assert_eq!(after_a_low_at(1_199, 99, 0).1, Path::Steady);
    assert_eq!(after_a_low_at(1_200, 99, 0).1, Path::Return);
    assert_eq!(after_a_low_at(1_799, 99, 15).1, Path::Steady);
    assert_eq!(after_a_low_at(1_800, 99, 15).1, Path::Feint);
    // Target gap at these steps: 96 - 56 / 2 = 68 (69 one step before, rounded down).
    assert_eq!(after_a_low_at(2_699, 0, 99), (69, Path::Steady));
    assert_eq!(after_a_low_at(2_700, 0, 99), (20, Path::Steady));
}

#[test]
#[should_panic(expected = "was skipped")]
fn skipping_a_pass_panics() {
    let (mut schedule, mut rng) = start(0, true);
    schedule.advance(241, &mut rng);
}

/// Four draws per pass, whatever happens: the draw of the round after n passes is known.
#[test]
fn a_pass_always_costs_four_draws() {
    for versus in [false, true] {
        let (mut schedule, mut rng) = start(11, versus);
        let mut expected = Rng::from_seed(11);
        for _ in 0..4 * 4 {
            expected.next_u64();
        }
        assert_eq!(rng, expected);
        for step in 1..=STEPS {
            if schedule.advance(step, &mut rng).is_some() {
                for _ in 0..4 {
                    expected.next_u64();
                }
            }
            assert_eq!(rng, expected, "step {step}");
        }
    }
}

/// Solo and versus share the same passes until the first gap of the sudden death.
#[test]
fn solo_and_versus_only_differ_from_the_sudden_death_on() {
    for seed in 0..50 {
        let (solo, versus) = (record_passes(seed, false), record_passes(seed, true));
        let same = solo.iter().take_while(|p| p.step < 7_200).count() + 1;
        assert_eq!(solo[..same], versus[..same], "seed {seed}");
        assert_ne!(solo, versus, "seed {seed}");
    }
}

fn checksum(schedule: &Schedule, rng: &Rng) -> u64 {
    let mut sum = Checksum::new();
    schedule.write_to(&mut sum);
    rng.write_to(&mut sum);
    sum.finish()
}

/// Same seed, same states; a copy taken anywhere goes on alike, as a rollback asks.
#[test]
fn same_seed_same_sums_and_a_copy_goes_on_alike() {
    let (mut a, mut rng_a) = start(7, true);
    let (mut b, mut rng_b) = start(7, true);
    let mut saved = (a.clone(), rng_a.clone());
    let mut since = Vec::new();
    for step in 1..=STEPS {
        a.advance(step, &mut rng_a);
        b.advance(step, &mut rng_b);
        assert_eq!(checksum(&a, &rng_a), checksum(&b, &rng_b), "step {step}");
        since.push(checksum(&a, &rng_a));
        if step % 8 == 0 {
            let (mut copy, mut rng) = saved;
            for (back, &expected) in (step - 7..=step).zip(&since) {
                copy.advance(back, &mut rng);
                assert_eq!(checksum(&copy, &rng), expected, "step {back}");
                for beam in [LOW, HIGH] {
                    if back == step {
                        assert_eq!(copy.angle(beam, back), a.angle(beam, back));
                    }
                }
            }
            saved = (a.clone(), rng_a.clone());
            since.clear();
        }
    }
    let (other, rng) = start(8, true);
    let (same, rng_same) = start(7, true);
    assert_ne!(checksum(&other, &rng), checksum(&same, &rng_same));
}

/// The memory of the gaps is part of the sum, field by field.
#[test]
fn the_sum_covers_the_memory_of_the_gaps() {
    let (schedule, rng) = start(5, true);
    let whole = checksum(&schedule, &rng);
    let changes: [fn(&mut Schedule); 9] = [
        |s| s.versus = false,
        |s| s.beams[1].last_pass += 1,
        |s| s.queue[3].step += 1,
        |s| s.queue[0].path = Path::Steady,
        |s| s.spacing.drawn[0] += 1,
        |s| s.spacing.drawn[1] += 1,
        |s| s.spacing.last = s.spacing.last.other(),
        |s| s.spacing.in_a_row += 1,
        |s| s.spacing.high_not_before += 1,
    ];
    for (i, change) in changes.iter().enumerate() {
        let mut changed = schedule.clone();
        change(&mut changed);
        assert_ne!(checksum(&changed, &rng), whole, "change {i}");
    }
}

#[test]
fn the_state_stays_small() {
    let size = size_of::<Schedule>();
    std::println!("Schedule: {size} bytes");
    assert!(size <= 128, "{size} bytes");
}

/// The next pass of each beam is the one that comes.
#[test]
fn the_next_pass_is_always_known() {
    for seed in 0..50 {
        let (mut schedule, mut rng) = start(seed, true);
        let mut announced = [schedule.next_pass(LOW), schedule.next_pass(HIGH)];
        for step in 1..=STEPS {
            let beam = schedule.advance(step, &mut rng);
            for each in [LOW, HIGH] {
                let i = each.index();
                if beam == Some(each) {
                    assert_eq!(announced[i], step, "seed {seed}");
                    assert_eq!(schedule.last_pass(each), step);
                } else {
                    let next = schedule.next_pass(each);
                    assert!(announced[i] == 0 || announced[i] == next, "seed {seed}");
                }
                announced[i] = schedule.next_pass(each);
                let in_play = schedule.angle(each, step).is_some();
                assert!(!in_play || announced[i] > step, "seed {seed}, step {step}");
            }
        }
    }
}

// La répartition réellement obtenue.

#[derive(Default)]
struct Shares {
    passes: u32,
    gaps: u32,
    highs: u32,
    /// Indexed by beam: passes, paths that allow a trick, returns, feints.
    paths: [[u32; 4]; 2],
    /// Indexed by the beam that comes: crossings, those drawn as tight, those really at the
    /// smallest gap of their pair, those under 32 steps.
    crossings: [[u32; 4]; 2],
}

/// Tenths of a percent.
fn per_mille(part: u32, whole: u32) -> u32 {
    (1_000 * part + whole / 2) / whole
}

fn percent(part: u32, whole: u32) -> std::string::String {
    let share = per_mille(part, whole);
    std::format!("{},{} %", share / 10, share % 10)
}

/// Passes whose previous pass is in `from..to`. Also checks, from step 2 700 on, that the
/// crossings drawn as tight (25 %) are really played at the smallest gap allowed, and the others
/// at 32 steps at least.
fn shares(versus: bool, from: u32, to: u32) -> Shares {
    let mut all = Shares::default();
    for seed in 0..SEEDS {
        let passes = record_passes(seed, versus);
        // The draws of the round, read again from the seed: the third of each pass is the crossing.
        let mut rng = Rng::from_seed(seed);
        let tight: Vec<bool> = passes
            .iter()
            .map(|_| [(); 4].map(|()| rng.below(100))[2] < 25)
            .collect();
        for i in 1..passes.len() {
            let (before, now) = (passes[i - 1], passes[i]);
            if !(from..to).contains(&before.step) {
                continue;
            }
            let gap = now.step - before.step;
            all.passes += 1;
            all.gaps += gap;
            all.highs += u32::from(now.beam == HIGH);
            let previous = passes[..i].iter().rev().find(|p| p.beam == now.beam);
            let room = previous.is_some_and(|p| now.step - p.step >= 72);
            let path = &mut all.paths[now.beam.index()];
            path[0] += 1;
            // A pass put off had the room before, or it would have no trick.
            path[1] += u32::from(room);
            path[2] += u32::from(now.path == Path::Return);
            path[3] += u32::from(now.path == Path::Feint);
            if now.beam != before.beam {
                let rules = minimums(versus, &passes, i);
                let pair = rules[0].1 - before.step;
                if before.step >= 2_700 {
                    let step = now.step;
                    if tight[i] {
                        let earliest = rules.iter().map(|&(_, step)| step).max().unwrap();
                        assert_eq!(step, earliest, "seed {seed}: tight, at step {step}");
                    } else {
                        assert!(gap >= 32, "seed {seed}: not tight, {gap} at step {step}");
                    }
                }
                let crossing = &mut all.crossings[now.beam.index()];
                crossing[0] += 1;
                crossing[1] += u32::from(tight[i]);
                crossing[2] += u32::from(gap == pair);
                crossing[3] += u32::from(gap < 32);
            }
        }
    }
    all
}

fn show(name: &str, all: &Shares) {
    let tenths = (10 * all.gaps + all.passes / 2) / all.passes;
    std::println!(
        "{name}: {} passes, mean gap {},{} steps, highs {}",
        all.passes,
        tenths / 10,
        tenths % 10,
        percent(all.highs, all.passes)
    );
    let [low, high] = all.paths;
    let both = [0, 1, 2, 3].map(|i| low[i] + high[i]);
    for (beam, [passes, room, returns, feints]) in [("low", low), ("high", high), ("both", both)] {
        std::println!(
            "  {beam}: allow a trick {}; returns {} of all, {} of the allowed; feints {} and {}",
            percent(room, passes),
            percent(returns, passes),
            percent(returns, room),
            percent(feints, passes),
            percent(feints, room),
        );
    }
    let [to_low, to_high] = all.crossings;
    let both = [0, 1, 2, 3].map(|i| to_low[i] + to_high[i]);
    for (name, [crossings, drawn, at_pair_gap, under_loose]) in [
        ("high then low", to_low),
        ("low then high", to_high),
        ("both", both),
    ] {
        std::println!(
            "  crossings, {name}: {} of the passes; drawn tight {}, at the gap of the pair {}, \
             under 32 steps {}",
            percent(crossings, all.passes),
            percent(drawn, crossings),
            percent(at_pair_gap, crossings),
            percent(under_loose, crossings),
        );
    }
}

/// Shares really obtained, to read with `--nocapture`. The bounds are wide: they only say that
/// the draw follows the settings of the spec.
#[test]
fn shares_obtained() {
    show("solo 2700-5400", &shares(false, 2_700, 5_400));
    let plateau = shares(false, 5_400, STEPS);
    show("solo plateau 5400-12000", &plateau);
    show("versus plateau 5400-7200", &shares(true, 5_400, 7_200));
    let sudden = shares(true, 7_200, 10_800);
    show("versus sudden death 7200-10800", &sudden);
    show(
        "versus end of the ramp 9000-10800",
        &shares(true, 9_000, 10_800),
    );
    for all in [&plateau, &sudden] {
        assert!((480..=520).contains(&per_mille(all.highs, all.passes)));
        let [to_low, to_high] = all.crossings;
        let tight = per_mille(to_low[1] + to_high[1], to_low[0] + to_high[0]);
        assert!((240..=260).contains(&tight));
        let [low, high] = all.paths;
        let room = low[1] + high[1];
        assert!((140..=160).contains(&per_mille(low[2] + high[2], room)));
        assert!((190..=210).contains(&per_mille(low[3] + high[3], room)));
    }
    assert!((39..=42).contains(&(plateau.gaps / plateau.passes)));
    assert!((35..=38).contains(&(sudden.gaps / sudden.passes)));
}

/// Each novelty starts right at its threshold, not later: among 1 000 seeds, one shows up within
/// a few passes. That none comes earlier is a rule of `check_passes`.
#[test]
fn novelties_start_at_their_threshold() {
    let (mut returns, mut feints, mut tight) = (u32::MAX, u32::MAX, u32::MAX);
    let (mut high_min, mut high_max) = (u32::MAX, 0);
    for seed in 0..SEEDS {
        let passes = record_passes(seed, false);
        let high = passes.iter().find(|p| p.beam == HIGH).unwrap().step;
        high_min = high_min.min(high);
        high_max = high_max.max(high);
        for pair in passes.windows(2) {
            let from = pair[0].step;
            match pair[1].path {
                Path::Return => returns = returns.min(from),
                Path::Feint => feints = feints.min(from),
                Path::Entry | Path::Steady => {}
            }
            if pair[0].beam != pair[1].beam && pair[1].step - from < 32 {
                tight = tight.min(from);
            }
        }
    }
    std::println!(
        "first high from {high_min} to {high_max}; first return after {returns}, first feint after \
         {feints}, first tight crossing after {tight}"
    );
    assert!((1_200..1_210).contains(&returns));
    assert!((1_800..1_810).contains(&feints));
    assert!((2_700..2_710).contains(&tight));
    assert_eq!(high_min, 720);
}
