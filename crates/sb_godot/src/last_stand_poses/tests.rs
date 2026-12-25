use super::*;
use crate::anim_kit::ARM_OVERSHOOT;
use crate::last_stand_script::{HELD, PRESS, Script, input, melee};
use crate::skeleton::{HEIGHT, STROKE};
use sb_sim::{LastStand, StepInput, Vec2};

const STRIKES: [Strike; 3] = [Strike::Normal, Strike::Up, Strike::Down];
const STEP: u32 = 120;

fn view(pose: Pose, facing: Facing) -> PlayerView {
    let mut v = LastStand::new(2, 1).player_view(0);
    v.pose = pose;
    v.facing = facing;
    v.pose_since = 0;
    v.landed_at = 0;
    v.vel = Vec2 { x: 0, y: 0 };
    v
}

fn contender(action: ContenderAction, strike: Strike) -> ContenderView {
    let mut c = LastStand::new(2, 1).contender_view(0);
    c.action = action;
    c.strike = strike;
    c.action_since = 100;
    c.held_steps = 36;
    c
}

/// Every state that replaces the kit pose, with a velocity for the knocked ones.
fn states() -> Vec<(ContenderView, Vec2)> {
    use ContenderAction as A;
    let still = Vec2 { x: 0, y: 0 };
    let mut out = Vec::new();
    for strike in STRIKES {
        for action in [A::Preparation, A::Charging, A::Active, A::Recovery] {
            out.push((contender(action, strike), still));
        }
    }
    for action in [A::Parry, A::ParryMissed] {
        out.push((contender(action, Strike::Normal), still));
    }
    for vel in [
        Vec2 { x: 900, y: -300 },
        Vec2 { x: -900, y: -300 },
        Vec2 { x: 0, y: 800 },
    ] {
        let mut c = contender(A::Neutral, Strike::Normal);
        c.knocked_left = 18;
        out.push((c, vel));
    }
    for side in [LedgeSide::Left, LedgeSide::Right] {
        let mut c = contender(A::Neutral, Strike::Normal);
        c.ledge_side = side;
        out.push((c, still));
    }
    for (side, strike) in [
        (LedgeSide::Left, Strike::Normal),
        (LedgeSide::Right, Strike::Down),
    ] {
        let mut c = contender(A::Active, strike);
        c.ledge_side = side;
        out.push((c, still));
    }
    for side in [LedgeSide::Left, LedgeSide::Right] {
        let mut c = contender(A::Parry, Strike::Normal);
        c.ledge_side = side;
        out.push((c, still));
    }
    out
}

fn drawn(c: &ContenderView, v: &PlayerView, ledge_y: f64) -> (Skeleton, Option<Fist>) {
    let a = skeleton::anim_of(v, STEP);
    compose(Kit::default(), None, &a, v, c, STEP, ledge_y, false)
}

#[test]
fn each_state_of_the_view_has_its_pose() {
    use ContenderAction as A;
    let v = view(Pose::Idle, Facing::Right);
    let n = Strike::Normal;
    for (action, expected) in [
        (A::Neutral, Shown::Kit),
        (A::Preparation, Shown::Preparation(n)),
        (A::Charging, Shown::Charging(n)),
        (A::Active, Shown::Active(n)),
        (A::Recovery, Shown::Recovery(n)),
        (A::Parry, Shown::Parry),
        (A::ParryMissed, Shown::ParryMissed),
    ] {
        assert_eq!(shown(&contender(action, n), &v, STEP, false), expected);
    }
    // Knocked goes before the action, the ledge before both...
    let mut c = contender(A::Recovery, Strike::Up);
    c.knocked_left = 1;
    assert_eq!(shown(&c, &v, STEP, false), Shown::Stunned);
    c.action = ContenderAction::Active;
    // ... except a strike that can still touch.
    assert_eq!(shown(&c, &v, STEP, false), Shown::Active(Strike::Up));
    c.ledge_side = LedgeSide::Right;
    assert_eq!(
        shown(&c, &v, STEP, false),
        Shown::HangStrike(LedgeSide::Right, Strike::Up)
    );
    c.action = ContenderAction::Recovery;
    assert_eq!(shown(&c, &v, STEP, false), Shown::Hang(LedgeSide::Right));
    c.ledge_side = LedgeSide::None;
    assert_eq!(shown(&c, &v, STEP, false), Shown::Stunned);
}

#[test]
fn the_poses_differ_from_each_other() {
    let v = view(Pose::Idle, Facing::Right);
    let mut seen: Vec<(Skeleton, String)> = Vec::new();
    for (c, vel) in states() {
        if c.ledge_side == LedgeSide::Right || vel.x > 0 {
            continue;
        }
        let mut v = v;
        v.vel = vel;
        let sk = drawn(&c, &v, -90.0).0;
        let name = format!("{:?}", shown(&c, &v, STEP, false));
        for (other, other_name) in &seen {
            let gap = sk
                .points()
                .iter()
                .zip(other.points())
                .map(|(a, b)| (a.x - b.x).hypot(a.y - b.y))
                .fold(0.0, f64::max);
            assert!(gap > 6.0, "{name} looks like {other_name}: {gap}");
        }
        seen.push((sk, name));
    }
}

#[test]
fn every_pose_holds_in_the_strict_box_in_both_directions() {
    for (c, vel) in states() {
        for pose in [Pose::Idle, Pose::Run, Pose::Fall, Pose::Slide] {
            for facing in [Facing::Left, Facing::Right] {
                for ledge_y in [-80.0, -101.0, -144.0] {
                    let mut v = view(pose, facing);
                    v.vel = vel;
                    let a = skeleton::anim_of(&v, STEP);
                    let what = format!(
                        "{:?} {pose:?} {facing:?} {ledge_y}",
                        shown(&c, &v, STEP, false)
                    );
                    let height = anim_kit::box_height(pose);
                    let (sk, fist) =
                        compose(Kit::default(), None, &a, &v, &c, STEP, ledge_y, false);
                    assert!(sk.body_inside_box(height), "{what}: {sk:?}");
                    let half = BOX_WIDTH / 2.0 + ARM_OVERSHOOT + 1e-6;
                    for q in sk.arms.iter().flatten() {
                        assert!(q.x.abs() <= half, "{what}: arm {q:?}");
                        assert!(q.y >= -height - ARM_OVERSHOOT - 1e-6, "{what}: arm {q:?}");
                    }
                    if let Some(f) = fist {
                        assert!(f.at.x.abs() + f.radius <= half + 0.5, "{what}: {f:?}");
                        if height == HEIGHT {
                            assert!(
                                f.at.y - f.radius >= -height - ARM_OVERSHOOT,
                                "{what}: {f:?}"
                            );
                            assert!(f.at.y + f.radius <= STROKE, "{what}: {f:?}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_standing_and_air_poses_need_no_clamp() {
    // The box guard is only a safety net: the poses fit by themselves (the slide keeps its own).
    for (c, vel) in states() {
        for pose in [Pose::Idle, Pose::Fall] {
            let mut v = view(pose, Facing::Right);
            v.vel = vel;
            let a = skeleton::anim_of(&v, STEP);
            let (sk, _) = compose_raw(Kit::default(), None, &a, &v, &c, STEP, -90.0, false);
            let what = format!("{:?} {pose:?}", shown(&c, &v, STEP, false));
            assert!(sk.body_inside_box(HEIGHT), "{what}: {sk:?}");
            for q in sk.arms.iter().flatten() {
                assert!(q.x.abs() <= 20.0 + 1e-6 && q.y >= -102.0, "{what}: {q:?}");
            }
        }
    }
}

#[test]
fn a_strike_points_where_the_player_faces() {
    for facing in [Facing::Left, Facing::Right] {
        let sign = if facing == Facing::Right { 1.0 } else { -1.0 };
        let v = view(Pose::Idle, facing);
        let c = contender(ContenderAction::Active, Strike::Normal);
        let (sk, fist) = drawn(&c, &v, 0.0);
        let fist = fist.expect("a fist");
        assert_eq!(fist.at, sk.arms[1][2]);
        assert!(sign * fist.at.x > 13.0, "{facing:?}: {fist:?}");
        let prep = drawn(
            &contender(ContenderAction::Preparation, Strike::Normal),
            &v,
            0.0,
        )
        .0;
        assert!(sign * prep.arms[1][2].x < -8.0, "arm cocked behind");
    }
}

#[test]
fn the_three_strikes_go_up_forward_and_down() {
    let v = view(Pose::Fall, Facing::Right);
    let at = |strike| {
        drawn(&contender(ContenderAction::Active, strike), &v, 0.0)
            .1
            .expect("a fist")
            .at
    };
    assert!(at(Strike::Up).y < -92.0);
    assert!((-80.0..-55.0).contains(&at(Strike::Normal).y));
    assert!(at(Strike::Down).y > -10.0);
}

#[test]
fn the_charge_shows_the_power_rising() {
    let v = view(Pose::Idle, Facing::Right);
    let at = |held: u32| {
        let mut c = contender(ContenderAction::Charging, Strike::Normal);
        c.held_steps = held;
        drawn(&c, &v, 0.0)
    };
    let (low, low_fist) = at(6);
    let (mid, mid_fist) = at(21);
    let (full, full_fist) = at(36);
    let radius = |f: Option<Fist>| f.expect("a fist").radius;
    assert!(radius(low_fist) < radius(mid_fist));
    assert!(radius(mid_fist) < radius(full_fist));
    assert_eq!(radius(at(150).1), radius(full_fist), "held at the maximum");
    // Crouched, deeper as it rises, the fist behind.
    assert!(low.torso[0].y > -36.0);
    assert!(full.torso[0].y > mid.torso[0].y);
    assert!(mid.torso[0].y > low.torso[0].y);
    assert!(full.arms[1][2].x < -10.0);
}

#[test]
fn a_knocked_player_keeps_its_facing_and_trails_its_limbs() {
    let mut c = contender(ContenderAction::Neutral, Strike::Normal);
    c.knocked_left = 10;
    for facing in [Facing::Left, Facing::Right] {
        let ahead = if facing == Facing::Right { 1.0 } else { -1.0 };
        for x in [-900, 0, 900] {
            let mut v = view(Pose::Fall, facing);
            v.vel = Vec2 { x, y: -300 };
            let a = skeleton::anim_of(&v, STEP);
            let state = shown(&c, &v, STEP, false);
            assert_eq!(drawn_right(state, &v, &a), facing == Facing::Right);
            if x != 0 {
                let travel = f64::from(x.signum());
                let sk = drawn(&c, &v, 0.0).0;
                assert!(travel * sk.head.x > 0.0, "head trailing the hit: {sk:?}");
                assert!(travel * sk.arms[1][2].x < 0.0, "arms left behind: {sk:?}");
                let expected = if travel == ahead {
                    Knock::Forward
                } else {
                    Knock::Backward
                };
                assert_eq!(state, Shown::Knocked(expected));
            }
        }
    }
}

#[test]
fn a_player_knocked_backward_lets_its_arms_trail_below_the_shoulders() {
    let mut c = contender(ContenderAction::Neutral, Strike::Normal);
    c.knocked_left = 10;
    for facing in [Facing::Left, Facing::Right] {
        let ahead = if facing == Facing::Right { 1.0 } else { -1.0 };
        let mut v = view(Pose::Fall, facing);
        v.vel = Vec2 {
            x: if facing == Facing::Right { -900 } else { 900 },
            y: -300,
        };
        assert_eq!(shown(&c, &v, STEP, false), Shown::Knocked(Knock::Backward));
        let sk = drawn(&c, &v, 0.0).0;
        for [shoulder, elbow, hand] in sk.arms {
            // Never a guard: nothing in front of the face.
            assert!(hand.y > shoulder.y + 6.0, "{facing:?}: hand {hand:?}");
            assert!(elbow.y > shoulder.y - 1.0, "{facing:?}: elbow {elbow:?}");
            // Relaxed arms: a soft elbow may shorten the bones a little, never stretch them.
            for (from, to) in [(shoulder, elbow), (elbow, hand)] {
                let bone = (to.x - from.x).hypot(to.y - from.y) / (skeleton::ARM_LENGTH / 2.0);
                assert!((0.75..=1.0 + 1e-6).contains(&bone), "{facing:?}: {bone}");
            }
        }
        // Spread open: the near hand ahead of the shoulder, the far one behind.
        let shoulder = sk.torso[1];
        assert!(ahead * (sk.arms[1][2].x - shoulder.x) > 12.0, "{sk:?}");
        assert!(ahead * (sk.arms[0][2].x - shoulder.x) < -8.0, "{sk:?}");
    }
}

#[test]
fn a_hanging_player_holds_the_ledge_on_the_right_side() {
    for (side, sign) in [(LedgeSide::Left, 1.0), (LedgeSide::Right, -1.0)] {
        let mut c = contender(ContenderAction::Neutral, Strike::Normal);
        c.ledge_side = side;
        // The facing of the view is not needed: the side says it.
        let v = view(Pose::Fall, Facing::Right);
        for ledge_y in [-80.0, -90.0, -101.0] {
            let sk = drawn(&c, &v, ledge_y).0;
            let hand = sk.arms[1][2];
            assert!(
                (hand.x - sign * 15.0).abs() < 1.0,
                "{side:?} {ledge_y}: {hand:?}"
            );
            assert!(
                (hand.y - ledge_y).abs() < 2.5,
                "{side:?} {ledge_y}: {hand:?}"
            );
            let other = sk.arms[0][2];
            assert!(other.y > sk.arms[0][0].y, "one hand only: {other:?}");
        }
        // Higher than the box allows: the hand goes as high as it can.
        let hand = drawn(&c, &v, -144.0).0.arms[1][2];
        assert!(hand.y < -92.0 && hand.y >= -102.0, "{hand:?}");
    }
}

fn frame() -> PxRect {
    PxRect {
        pos: p(0.0, 0.0),
        size: p(1676.0, 943.0),
    }
}

#[test]
fn the_burst_follows_the_state_under_rollback() {
    let mut c = contender(ContenderAction::Neutral, Strike::Normal);
    let v = view(Pose::Fall, Facing::Right);
    c.eliminated_at = 200;
    let at = |c: &ContenderView, step| burst(c, &v, step, 0.0, frame());
    // Same state, same picture: nothing is remembered.
    let first = at(&c, 210).expect("bursting");
    assert_eq!(at(&c, 210), Some(first.clone()));
    assert_ne!(at(&c, 211), Some(first.clone()));
    // Over after 500 ms, never played again afterwards.
    assert_eq!(at(&c, 200 + BURST_STEPS), None);
    assert_eq!(at(&c, 5000), None);
    // A rollback that cancels the elimination removes it at once.
    let mut back = c;
    back.eliminated_at = 0;
    assert_eq!(at(&back, 210), None);
    // A rollback to a step before the elimination too.
    assert_eq!(at(&c, 199), None);
    // Confirmed two steps later: it goes on from that age, it does not start again.
    let mut moved = c;
    moved.eliminated_at = 202;
    assert_eq!(at(&moved, 212), Some(first));
}

#[test]
fn the_burst_shows_in_the_margin_even_from_far_outside() {
    let mut c = contender(ContenderAction::Neutral, Strike::Normal);
    c.eliminated_at = 100;
    for x in [-3000, 40, 800, 5000] {
        let mut v = view(Pose::Fall, Facing::Right);
        v.pos = Vec2 {
            x: x * sb_sim::UNITS_PER_PIXEL,
            y: 1100 * sb_sim::UNITS_PER_PIXEL,
        };
        let b = burst(&c, &v, 110, 0.0, frame()).expect("bursting");
        assert_eq!(
            b.lines.len(),
            10,
            "neck, torso, two arms and two legs in two"
        );
        assert!((0.0..1676.0).contains(&b.head.x), "{x}: {:?}", b.head);
        assert!((600.0..943.0).contains(&b.head.y), "{x}: {:?}", b.head);
        assert_eq!(b.alpha, 1.0);
        let alpha = |step| burst(&c, &v, step, 0.0, frame()).expect("fading").alpha;
        // Full until step 18 of the burst, then fading to nothing at step 30.
        assert_eq!(alpha(118), 1.0);
        assert!((alpha(124) - 0.5).abs() < 1e-9, "{}", alpha(124));
        assert!(alpha(129) > 0.0 && alpha(129) < 0.1, "{}", alpha(129));
    }
}

// ------------------------------------------------ with the real simulation

fn action(h: i32, v: i32, held: bool) -> StepInput {
    let mut i = input(h, v);
    i.action = if held { HELD } else { PRESS };
    i
}

fn parry() -> StepInput {
    let mut i = input(0, 0);
    i.parry = PRESS;
    i
}

/// What is shown for `slot` at each frame from `from`.
fn timeline(s: &Script, slot: usize, from: usize) -> Vec<Shown> {
    s.frames[from..]
        .iter()
        .map(|f| {
            let (v, c) = &f.players[slot];
            shown(c, v, f.step, f.over)
        })
        .collect()
}

/// `expected` as runs: `(state, number of steps)`.
fn runs(timeline: &[Shown]) -> Vec<(Shown, usize)> {
    let mut out: Vec<(Shown, usize)> = Vec::new();
    for &state in timeline {
        match out.last_mut() {
            Some((last, n)) if *last == state => *n += 1,
            _ => out.push((state, 1)),
        }
    }
    out
}

fn skeleton_at(s: &Script, slot: usize, frame: usize) -> (Skeleton, Option<Fist>) {
    let f = &s.frames[frame];
    let (v, c) = &f.players[slot];
    let a = skeleton::anim_of(v, f.step);
    let ledge_y = units_to_px(f.platform.top) - units_to_px(v.pos.y);
    compose(Kit::default(), None, &a, v, c, f.step, ledge_y, f.over)
}

/// Two players in contact, facing each other, at rest: `(left, right)`.
fn duel() -> (Script, usize, usize) {
    let mut s = Script::new(2, 1);
    let order = s.left_to_right();
    let (a, b) = (order[0], order[1]);
    s.step(&[(b, input(-1, 0))]);
    s.walk_to(a, s.x(b) - 70.0);
    s.wait(30);
    (s, a, b)
}

#[test]
fn a_tap_shows_preparation_strike_and_recovery_for_their_steps() {
    let mut s = Script::new(2, 1);
    s.wait(5);
    let from = s.frames.len();
    s.step(&[(0, action(0, 0, false))]);
    s.wait(25);
    let n = Strike::Normal;
    assert_eq!(
        runs(&timeline(&s, 0, from)),
        [
            (Shown::Preparation(n), 6),
            (Shown::Active(n), 4),
            (Shown::Recovery(n), 12),
            (Shown::Kit, 4),
        ]
    );
    // The preparation settles in over 3 steps.
    let back = |i| skeleton_at(&s, 0, from + i).0.arms[1][2].x.abs();
    assert!(
        back(0) < back(1) && back(1) < back(2),
        "{} {}",
        back(0),
        back(1)
    );
    assert!((back(2) - back(5)).abs() < 1e-9);
}

#[test]
fn a_held_action_charges_then_trembles_at_full_power() {
    let mut s = Script::new(2, 1);
    s.wait(5);
    let from = s.frames.len();
    s.step(&[(0, action(0, 0, false))]);
    for _ in 0..49 {
        s.step(&[(0, action(0, 0, true))]);
    }
    s.step(&[]);
    let n = Strike::Normal;
    assert_eq!(
        runs(&timeline(&s, 0, from)),
        [
            (Shown::Preparation(n), 6),
            (Shown::Charging(n), 44),
            (Shown::Active(n), 1),
        ]
    );
    let hip = |i: usize| skeleton_at(&s, 0, from + i).0.torso[0].x;
    // Rising for 30 steps: the body sinks and the hip goes back, without trembling.
    for i in 6..34 {
        assert!(
            hip(i + 1).abs() > hip(i).abs(),
            "{i}: {} {}",
            hip(i),
            hip(i + 1)
        );
    }
    // Full from the 36th held step: one side then the other every 2 steps.
    let swings: Vec<bool> = (36..48).map(|i| hip(i) > hip(i + 2)).collect();
    assert!(swings.contains(&true) && swings.contains(&false));
    for i in 36..46 {
        assert!(
            ((hip(i) - hip(i + 2)).abs() - 2.0 * TREMBLE).abs() < 1e-9,
            "{i}"
        );
    }
}

#[test]
fn a_parry_in_contact_is_seen_and_the_parried_strike_too() {
    let (mut s, a, b) = duel();
    let from = s.frames.len();
    s.step(&[(a, action(0, 0, false))]);
    s.wait(5);
    s.step(&[(b, parry())]);
    s.wait(30);
    // The view is already back to neutral at the step of the parry.
    let hit = from + 6;
    assert_eq!(s.frames[hit].players[b].1.action, ContenderAction::Neutral);
    assert_eq!(
        runs(&timeline(&s, b, hit))[0],
        (Shown::Parry, PARRY_HOLD as usize)
    );
    // The parried attacker is sent back, but its 4 active steps are still drawn.
    let n = Strike::Normal;
    let attacker = runs(&timeline(&s, a, hit));
    assert_eq!(attacker[0], (Shown::Active(n), 4));
    assert!(matches!(attacker[1].0, Shown::Knocked(_) | Shown::Stunned));
    for i in 0..4 {
        assert!(skeleton_at(&s, a, hit + i).1.is_some(), "disc at {i}");
    }
}

#[test]
fn a_parry_in_the_air_of_nothing_is_missed_for_its_steps() {
    let mut s = Script::new(2, 1);
    s.wait(5);
    let from = s.frames.len();
    s.step(&[(0, parry())]);
    s.wait(34);
    assert_eq!(
        runs(&timeline(&s, 0, from)),
        [
            (Shown::Parry, 14),
            (Shown::ParryMissed, 18),
            (Shown::Kit, 3)
        ]
    );
}

/// The loss of control of `slot` from `hit`: its states, and the facing, which never flips.
fn loss_of_control(s: &Script, slot: usize, hit: usize) -> Vec<(Shown, usize)> {
    let states = timeline(s, slot, hit);
    let lost: Vec<Shown> = states
        .into_iter()
        .take_while(|s| matches!(s, Shown::Knocked(_) | Shown::Stunned))
        .collect();
    let facing = s.frames[hit].players[slot].0.facing;
    for (i, &state) in lost.iter().enumerate() {
        let (v, _) = &s.frames[hit + i].players[slot];
        let a = skeleton::anim_of(v, s.frames[hit + i].step);
        assert_eq!(drawn_right(state, v, &a), facing == Facing::Right, "{i}");
    }
    runs(&lost)
}

#[test]
fn a_normal_strike_sends_back_in_the_air_then_stuns_on_the_ground() {
    let (mut s, a, b) = duel();
    let from = s.frames.len();
    s.step(&[(a, action(0, 0, false))]);
    s.wait(80);
    let hit = from + 6;
    assert_eq!(s.frames[hit].players[b].1.knocked_left, 18);
    let lost = loss_of_control(&s, b, hit);
    assert_eq!(lost[0].0, Shown::Knocked(Knock::Backward), "{lost:?}");
    assert_eq!(lost.iter().map(|r| r.1).sum::<usize>(), 18, "{lost:?}");
    assert_eq!(lost.last().expect("lost").0, Shown::Stunned, "{lost:?}");
}

#[test]
fn a_strike_in_the_back_sends_the_chest_first() {
    let (mut s, a, b) = duel();
    // `b` turns its back to `a`.
    s.step(&[(b, input(1, 0))]);
    s.wait(30);
    let from = s.frames.len();
    s.step(&[(a, action(0, 0, false))]);
    s.wait(80);
    let lost = loss_of_control(&s, b, from + 6);
    assert_eq!(lost[0].0, Shown::Knocked(Knock::Forward), "{lost:?}");
}

#[test]
fn a_stunned_player_sliding_off_the_edge_flies_again() {
    // How far from the edge the target must stand to land just short of it.
    let found = (60..260).step_by(5).any(|short| {
        let mut s = Script::new(2, 1);
        let order = s.left_to_right();
        let (a, b) = (order[0], order[1]);
        let edge = units_to_px(s.game.platform_view().right);
        s.walk_to(b, edge - f64::from(short));
        s.wait(30);
        s.walk_to(a, s.x(b) - 70.0);
        s.wait(30);
        let from = s.frames.len();
        s.step(&[(a, action(0, 0, false))]);
        s.wait(60);
        let Some(hit) =
            (from..s.frames.len()).find(|&i| s.frames[i].players[b].1.knocked_left == 18)
        else {
            return false;
        };
        let lost = loss_of_control(&s, b, hit);
        lost.windows(2)
            .any(|w| w[0].0 == Shown::Stunned && matches!(w[1].0, Shown::Knocked(_)))
    });
    assert!(found);
}

/// `a` jumps over `b` and strikes down on its way down; `b` may jump just before the hit.
fn stomp(target_jumps: bool) -> (Script, usize, usize) {
    let (mut s, a, b) = duel();
    let from = s.frames.len();
    for i in 0..45 {
        let mut mine = input(if s.x(b) - s.x(a) > 30.0 { 1 } else { 0 }, 0);
        mine.jump = if i == 0 { PRESS } else { HELD };
        if i == 30 {
            mine.direction = input(0, 1).direction;
            mine.action = PRESS;
        }
        let mut theirs = input(0, 0);
        if target_jumps && i == 34 {
            theirs.jump = PRESS;
        }
        s.step(&[(a, mine), (b, theirs)]);
    }
    s.wait(40);
    let hit = from
        + s.frames[from..]
            .iter()
            .position(|f| f.players[b].1.hit_at == f.step)
            .expect("the strike down hits");
    (s, b, hit)
}

#[test]
fn a_strike_down_on_a_standing_player_stuns_it_on_the_ground() {
    let (s, b, hit) = stomp(false);
    assert!(s.frames[hit].players[b].0.vel.y > 0);
    // Never drawn with the feet in the air, for the whole loss of control.
    assert_eq!(loss_of_control(&s, b, hit), [(Shown::Stunned, 18)]);
    for i in 0..18 {
        let sk = skeleton_at(&s, b, hit + i).0;
        let low = sk.legs.iter().map(|l| l[2].y).fold(f64::MIN, f64::max);
        assert!(low > -4.0, "{i}: feet at {low}");
    }
}

#[test]
fn a_knocked_down_player_is_stunned_once_it_lands() {
    let (s, b, hit) = stomp(true);
    let lost = loss_of_control(&s, b, hit);
    assert_eq!(lost[0].0, Shown::Knocked(Knock::Downward), "{lost:?}");
    assert_eq!(lost.last().expect("lost").0, Shown::Stunned, "{lost:?}");
    assert_eq!(lost.len(), 2, "{lost:?}");
}

#[test]
fn the_kick_down_stays_a_kick_on_a_running_player() {
    let mut v = view(Pose::Run, Facing::Right);
    v.vel = Vec2 { x: 900, y: 0 };
    let c = contender(ContenderAction::Active, Strike::Down);
    let (running, fist) = drawn(&c, &v, 0.0);
    let (standing, _) = drawn(&c, &view(Pose::Idle, Facing::Right), 0.0);
    assert_eq!(running.legs[1][2], standing.legs[1][2]);
    assert_eq!(fist.expect("a disc").at, running.legs[1][2]);
}

#[test]
fn a_strike_down_landing_in_a_run_stays_a_kick() {
    let mut s = Script::new(2, 1);
    let a = s.left_to_right()[0];
    s.wait(5);
    for i in 0..60 {
        let mut mine = input(1, 0);
        mine.jump = if i == 0 { PRESS } else { HELD };
        if i == 38 {
            mine.direction = input(1, 1).direction;
            mine.action = PRESS;
        }
        s.step(&[(a, mine)]);
    }
    let running: Vec<usize> = (0..s.frames.len())
        .filter(|&i| {
            let (v, c) = &s.frames[i].players[a];
            v.pose == Pose::Run
                && shown(c, v, s.frames[i].step, false) == Shown::Active(Strike::Down)
        })
        .collect();
    assert!(!running.is_empty());
    for i in running {
        let (sk, fist) = skeleton_at(&s, a, i);
        assert_eq!(fist.expect("a disc").at, sk.legs[1][2]);
        // Same kicking leg as standing, not the run cycle.
        let c = contender(ContenderAction::Active, Strike::Down);
        let facing = s.frames[i].players[a].0.facing;
        let standing = drawn(&c, &view(Pose::Idle, facing), 0.0).0;
        let (got, want) = (sk.legs[1][2], standing.legs[1][2]);
        assert!(
            (got.x - want.x).hypot(got.y - want.y) < 3.0,
            "{got:?} {want:?}"
        );
    }
}

#[test]
fn a_parry_of_a_running_player_is_held_by_the_arms() {
    let (mut s, a, b) = duel();
    let from = s.frames.len();
    for i in 0..20 {
        let mut mine = input(0, 0);
        if i == 0 {
            mine.action = PRESS;
        }
        let mut theirs = input(-1, 0);
        if i == 3 {
            theirs.parry = PRESS;
        }
        s.step(&[(a, mine), (b, theirs)]);
    }
    let hit = from + 6;
    assert_eq!(s.frames[hit].players[b].1.parried_at, s.frames[hit].step);
    assert_eq!(s.frames[hit].players[b].0.pose, Pose::Run);
    let states = timeline(&s, b, from + 3);
    // 3 steps of the window, 8 steps held over the run, then the run alone.
    assert_eq!(
        runs(&states),
        [
            (Shown::Parry, 3),
            (Shown::ParryOnTheMove, 8),
            (Shown::Kit, 6)
        ]
    );
}

/// `a` walks off the left edge and comes back to the ledge, `b` standing near that edge.
/// `presses`: at which frames `a` and `b` press what. Returns the frame of the grab.
fn grab(presses: &[(usize, bool, StepInput)]) -> (Script, usize, usize, usize) {
    let mut s = Script::new(2, 1);
    let order = s.left_to_right();
    let (a, b) = (order[0], order[1]);
    let edge = units_to_px(s.game.platform_view().left);
    s.walk_to(b, edge + 45.0);
    s.wait(30);
    s.walk_to(a, edge - 30.0);
    let mut back = false;
    let mut grabbed = None;
    for _ in 0..90 {
        back |= s.game.player_view(a).pos.y > s.game.platform_view().top;
        let h = if !back {
            0
        } else if s.x(a) > edge - 22.0 {
            -1
        } else {
            1
        };
        let mut mine = input(h, 0);
        let mut theirs = input(0, 0);
        for &(frame, of_a, pressed) in presses {
            if frame == s.frames.len() {
                let i = if of_a { &mut mine } else { &mut theirs };
                i.action = pressed.action;
                i.parry = pressed.parry;
            }
        }
        s.step(&[(a, mine), (b, theirs)]);
        if s.game.contender_view(a).ledge_side != LedgeSide::None {
            grabbed = Some(s.frames.len() - 1);
            break;
        }
    }
    let at = grabbed.expect("a grab");
    assert_eq!(s.frames[at].players[a].1.ledge_side, LedgeSide::Left);
    (s, a, b, at)
}

#[test]
fn a_hanging_player_is_drawn_on_the_ledge_and_its_live_strike_is_seen() {
    let (mut s, a, _, at) = grab(&[]);
    s.wait(5);
    assert_eq!(
        runs(&timeline(&s, a, at)),
        [(Shown::Hang(LedgeSide::Left), 6)]
    );
    // Pressed just before the grab: the 4 active steps are drawn while hanging.
    let (mut s, a, _, again) = grab(&[(at - 7, true, action(0, 0, false))]);
    assert_eq!(again, at);
    s.wait(12);
    let n = Strike::Normal;
    let states = runs(&timeline(&s, a, at));
    let live = Shown::HangStrike(LedgeSide::Left, n);
    let found = states.iter().find(|r| r.0 == live).expect("strike drawn");
    assert!((1..=4).contains(&found.1), "{states:?}");
    assert_eq!(
        states.last().expect("states").0,
        Shown::Hang(LedgeSide::Left)
    );
}

#[test]
fn a_hanging_player_is_drawn_parrying_while_its_window_is_open() {
    let at = grab(&[]).3;
    // Parry pressed just before the grab, nobody strikes: the rest of the window is drawn.
    let (mut s, a, _, again) = grab(&[(at - 2, true, parry())]);
    assert_eq!(again, at);
    s.wait(19);
    let guard = Shown::HangParry(LedgeSide::Left);
    let hang = Shown::Hang(LedgeSide::Left);
    assert_eq!(runs(&timeline(&s, a, at)), [(guard, 12), (hang, 8)]);
    // The neighbour strikes: parried while hanging, the guard stays 8 steps after the parry.
    let (mut s, a, b, _) = grab(&[
        (at - 4, false, action(0, 0, false)),
        (at - 2, true, parry()),
    ]);
    s.wait(12);
    let hit = at + 2;
    assert_eq!(s.frames[hit].players[a].1.parried_at, s.frames[hit].step);
    assert_eq!(runs(&timeline(&s, a, at)), [(guard, 10), (hang, 3)]);
    assert!(s.frames[hit].players[b].1.knocked_left > 0);
}

#[test]
fn a_fallen_player_bursts_and_the_end_of_the_round_stops_the_poses() {
    let mut s = Script::new(2, 1);
    let order = s.left_to_right();
    let (a, b) = (order[0], order[1]);
    s.wait(5);
    // `b` charges and keeps charging while `a` walks off the platform for good.
    s.step(&[(b, action(0, 0, false))]);
    for _ in 0..300 {
        s.step(&[(a, input(-1, 0)), (b, action(0, 0, true))]);
        if s.frames.last().expect("a frame").over {
            break;
        }
    }
    let out = s.frames.len() - 1;
    assert!(s.frames[out].over, "the round ends");
    let (v, c) = s.frames[out].players[a];
    assert_eq!(c.eliminated_at, s.frames[out].step);
    assert!(burst(&c, &v, c.eliminated_at, 0.0, frame()).is_some());
    assert!(burst(&c, &v, c.eliminated_at + BURST_STEPS, 0.0, frame()).is_none());
    // The winner was charging: its pose is frozen by the simulation, not by the drawing.
    assert_eq!(s.frames[out].players[b].1.action, ContenderAction::Charging);
    assert_eq!(
        timeline(&s, b, out - 1),
        [Shown::Charging(Strike::Normal), Shown::Kit]
    );
    for _ in 0..8 {
        s.step(&[(b, action(0, 0, true))]);
    }
    assert!(timeline(&s, b, out).iter().all(|&x| x == Shown::Kit));
    assert!(skeleton_at(&s, b, out).1.is_none());
}

#[test]
fn the_scripted_melee_shows_the_parry_and_both_knockbacks() {
    let s = melee();
    let seen: Vec<Shown> = (0..3).flat_map(|i| timeline(&s, i, 0)).collect();
    for expected in [
        Shown::Parry,
        Shown::Active(Strike::Normal),
        Shown::Active(Strike::Down),
        Shown::Knocked(Knock::Backward),
        Shown::Stunned,
    ] {
        assert!(seen.contains(&expected), "{expected:?}");
    }
    // Three impacts: the parry, the normal strike and the strike down.
    let impacts = s
        .frames
        .iter()
        .filter(|f| f.players.iter().any(|(_, c)| c.hit_at == f.step))
        .count();
    assert_eq!(impacts, 3);
}

/// Every movement of Last Stand that keeps its legs after a successful parry.
const MOVING: [Pose; 7] = [
    Pose::Run,
    Pose::Jump,
    Pose::DoubleJump,
    Pose::Fall,
    Pose::Slide,
    Pose::WallSlide,
    Pose::WallJump,
];

fn just_parried(ago: u32) -> ContenderView {
    let mut c = contender(ContenderAction::Neutral, Strike::Normal);
    c.parried_at = STEP - ago;
    c.action_since = c.parried_at + 1;
    c
}

#[test]
fn a_successful_parry_on_the_move_changes_the_arms_only() {
    let calm = contender(ContenderAction::Neutral, Strike::Normal);
    for pose in MOVING {
        for facing in [Facing::Right, Facing::Left] {
            let mut v = view(pose, facing);
            v.pose_since = STEP - 5;
            let c = just_parried(0);
            assert_eq!(shown(&c, &v, STEP, false), Shown::ParryOnTheMove);
            let (with, fist) = drawn(&c, &v, 0.0);
            let without = drawn(&calm, &v, 0.0).0;
            assert_eq!(fist, None);
            assert_eq!(with.legs, without.legs, "{pose:?} {facing:?}");
            assert_eq!(with.torso, without.torso, "{pose:?} {facing:?}");
            assert_eq!(with.neck, without.neck, "{pose:?} {facing:?}");
            assert_eq!(with.head, without.head, "{pose:?} {facing:?}");
            // One hand stays on the wall; every other arm guards in front, above the hip.
            let guarding: &[usize] = if pose == Pose::WallSlide {
                assert_eq!(with.arms[0], without.arms[1]);
                // The guarding forearm stands up and stays clear of the wall.
                let [_, elbow, hand] = with.arms[1];
                assert!(hand.y < elbow.y);
                let clear = BOX_WIDTH / 2.0 - STROKE / 2.0;
                assert!(
                    elbow.x.abs() <= clear && hand.x.abs() <= clear,
                    "{facing:?}"
                );
                &[1]
            } else {
                &[0, 1]
            };
            let side = if facing == Facing::Right { 1.0 } else { -1.0 };
            for &k in guarding {
                assert_ne!(with.arms[k], without.arms[k], "{pose:?} {facing:?}");
                let [shoulder, _, hand] = with.arms[k];
                assert!(side * (hand.x - shoulder.x) > 0.0, "{pose:?} {facing:?}");
                assert!(hand.y < with.torso[0].y, "{pose:?} {facing:?}");
            }
            assert!(with.body_inside_box(anim_kit::box_height(pose)));
        }
    }
}

#[test]
fn a_successful_parry_is_held_as_long_on_the_move_as_standing() {
    for (pose, held) in [
        (Pose::Idle, Shown::Parry),
        (Pose::Run, Shown::ParryOnTheMove),
    ] {
        let v = view(pose, Facing::Right);
        for ago in 0..PARRY_HOLD {
            assert_eq!(shown(&just_parried(ago), &v, STEP, false), held);
        }
        assert_eq!(
            shown(&just_parried(PARRY_HOLD), &v, STEP, false),
            Shown::Kit
        );
        // Anything else to show wins, and the end of the round drops the guard.
        assert_eq!(shown(&just_parried(0), &v, STEP, true), Shown::Kit);
        let mut c = just_parried(0);
        c.knocked_left = 1;
        assert_eq!(shown(&c, &v, STEP, false), Shown::Stunned);
    }
}

#[test]
fn a_successful_parry_on_the_ledge_keeps_one_hand_on_it() {
    for side in [LedgeSide::Left, LedgeSide::Right] {
        let v = view(Pose::Fall, Facing::Right);
        let mut c = just_parried(0);
        c.ledge_side = side;
        assert_eq!(shown(&c, &v, STEP, false), Shown::HangParry(side));
        let guard = drawn(&c, &v, -86.0).0;
        c.parried_at = 0;
        let hang = drawn(&c, &v, -86.0).0;
        assert_eq!(guard.arms[0][2], hang.arms[1][2], "{side:?}");
        assert_eq!(guard.legs, hang.legs, "{side:?}");
        assert_eq!(guard.torso, hang.torso, "{side:?}");
    }
}

#[test]
fn a_neutral_that_does_not_follow_the_parry_shows_no_guard() {
    // Parry, then an action cancelled by the simulation (a strike held at the grab of the ledge):
    // back to neutral within the 8 steps, without the guard.
    let mut c = just_parried(5);
    c.action_since = STEP;
    for pose in [Pose::Idle, Pose::Run, Pose::Fall] {
        assert_eq!(
            shown(&c, &view(pose, Facing::Right), STEP, false),
            Shown::Kit
        );
    }
    c.ledge_side = LedgeSide::Left;
    let v = view(Pose::Fall, Facing::Right);
    assert_eq!(shown(&c, &v, STEP, false), Shown::Hang(LedgeSide::Left));
}

#[test]
fn a_strike_or_a_charge_after_a_parry_replaces_the_guard() {
    for tap in [true, false] {
        let (mut s, a, b) = duel();
        let from = s.frames.len();
        for i in 0..30 {
            let mut mine = input(0, 0);
            if i == 0 {
                mine.action = PRESS;
            }
            let mut theirs = input(-1, 0);
            if i == 3 {
                theirs.parry = PRESS;
            }
            // The parrier strikes two steps after its parry, a tap or a held charge.
            if i == 8 {
                theirs.action = PRESS;
            }
            if i > 8 && !tap {
                theirs.action = HELD;
            }
            s.step(&[(a, mine), (b, theirs)]);
        }
        let hit = from + 6;
        assert_eq!(s.frames[hit].players[b].1.parried_at, s.frames[hit].step);
        let states = timeline(&s, b, hit);
        assert_eq!(states[0], Shown::ParryOnTheMove, "{states:?}");
        assert_eq!(states[1], Shown::ParryOnTheMove, "{states:?}");
        assert!(
            states[2..]
                .iter()
                .all(|&x| !matches!(x, Shown::Parry | Shown::ParryOnTheMove)),
            "{states:?}"
        );
        let n = Strike::Normal;
        assert_eq!(states[2], Shown::Preparation(n), "{states:?}");
        assert_eq!(states.contains(&Shown::Charging(n)), !tap, "{states:?}");
    }
}

#[test]
fn the_guard_follows_a_grab_and_a_let_go_of_the_ledge() {
    let ages = [0, 1, 2, 3, 4, 5, 6, 7];
    let v = view(Pose::Fall, Facing::Right);
    for ago in ages {
        let mut c = just_parried(ago);
        for (side, expected) in [
            (LedgeSide::None, Shown::ParryOnTheMove),
            (LedgeSide::Left, Shown::HangParry(LedgeSide::Left)),
            (LedgeSide::None, Shown::ParryOnTheMove),
        ] {
            c.ledge_side = side;
            assert_eq!(shown(&c, &v, STEP, false), expected, "{ago}");
        }
    }
}

#[test]
fn a_climb_from_the_ledge_takes_the_guard_along() {
    let at = grab(&[]).3;
    // Parried while hanging (at + 2), then Jump: the rest of the 8 steps is held in the air.
    let (mut s, a, _, _) = grab(&[
        (at - 4, false, action(0, 0, false)),
        (at - 2, true, parry()),
    ]);
    s.wait(3);
    let mut climb = input(0, 0);
    climb.jump = PRESS;
    s.step(&[(a, climb)]);
    s.wait(8);
    assert_eq!(
        runs(&timeline(&s, a, at)),
        [
            (Shown::HangParry(LedgeSide::Left), 4),
            (Shown::ParryOnTheMove, 6),
            (Shown::Kit, 3)
        ]
    );
}

#[test]
fn a_guard_on_a_wall_jump_or_a_slide_against_the_facing_faces_the_attacker() {
    let calm = contender(ContenderAction::Neutral, Strike::Normal);
    for pose in [Pose::WallJump, Pose::Slide] {
        for facing in [Facing::Right, Facing::Left] {
            let side = if facing == Facing::Right { 1.0 } else { -1.0 };
            let mut v = view(pose, facing);
            v.pose_since = STEP - 3;
            v.vel.x = if facing == Facing::Right { -900 } else { 900 };
            assert_ne!(skeleton::anim_of(&v, STEP).right, facing == Facing::Right);
            let with = drawn(&just_parried(0), &v, 0.0).0;
            let without = drawn(&calm, &v, 0.0).0;
            assert_eq!(with.legs, without.legs, "{pose:?} {facing:?}");
            assert_eq!(with.torso, without.torso, "{pose:?} {facing:?}");
            assert_eq!(with.head, without.head, "{pose:?} {facing:?}");
            for [shoulder, _, hand] in with.arms {
                assert!(side * (hand.x - shoulder.x) > 0.0, "{pose:?} {facing:?}");
            }
        }
    }
}

#[test]
fn the_fall_guard_is_low_and_the_ledge_guard_stays_under_the_head_top() {
    for facing in [Facing::Right, Facing::Left] {
        let v = view(Pose::Fall, facing);
        let sk = drawn(&just_parried(0), &v, 0.0).0;
        for [shoulder, elbow, hand] in sk.arms {
            assert!(elbow.y > shoulder.y, "{facing:?}");
            // At the chin: the raised hands of the standing guard go 13 px above the shoulder.
            assert!(
                hand.y <= shoulder.y && hand.y > shoulder.y - 8.0,
                "{facing:?}"
            );
        }
    }
    for side in [LedgeSide::Left, LedgeSide::Right] {
        let mut c = just_parried(0);
        c.ledge_side = side;
        let sk = drawn(&c, &view(Pose::Fall, Facing::Right), -86.0).0;
        let [_, elbow, hand] = sk.arms[1];
        assert!(hand.y < elbow.y, "{side:?}");
        assert!(hand.y > sk.head.y - skeleton::HEAD_RADIUS, "{side:?}");
    }
}
