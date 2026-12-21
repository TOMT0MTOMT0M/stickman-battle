use super::*;
use crate::anim_kit::ARM_OVERSHOOT;
use crate::skeleton::{HEIGHT, STROKE};
use sb_sim::{LastStand, Vec2};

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
    out
}

fn drawn(c: &ContenderView, v: &PlayerView, ledge_y: f64) -> (Skeleton, Option<Fist>) {
    let a = skeleton::anim_of(v, STEP);
    compose(Kit::default(), None, &a, v, c, STEP, ledge_y)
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
        assert_eq!(shown(&contender(action, n), &v), expected);
    }
    // Knocked goes before the action, the ledge before both.
    let mut c = contender(A::Active, Strike::Up);
    c.knocked_left = 1;
    assert_eq!(
        shown(&c, &v),
        Shown::Knocked {
            straight_down: false
        }
    );
    c.ledge_side = LedgeSide::Right;
    assert_eq!(shown(&c, &v), Shown::Hang(LedgeSide::Right));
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
        let name = format!("{:?}", shown(&c, &v));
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
                    let what = format!("{:?} {pose:?} {facing:?} {ledge_y}", shown(&c, &v));
                    let height = anim_kit::box_height(pose);
                    let (sk, fist) = compose(Kit::default(), None, &a, &v, &c, STEP, ledge_y);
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
            let (sk, _) = compose_raw(Kit::default(), None, &a, &v, &c, STEP, -90.0);
            let what = format!("{:?} {pose:?}", shown(&c, &v));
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
fn a_knocked_player_leads_with_its_back() {
    let mut c = contender(ContenderAction::Neutral, Strike::Normal);
    c.knocked_left = 10;
    for x in [-900, 900] {
        // The facing of the view does not matter: the velocity does.
        for facing in [Facing::Left, Facing::Right] {
            let mut v = view(Pose::Fall, facing);
            v.vel = Vec2 { x, y: -300 };
            let sk = drawn(&c, &v, 0.0).0;
            let travel = f64::from(x.signum());
            assert!(travel * sk.head.x > 0.0, "head trailing the hit: {sk:?}");
            assert!(travel * sk.arms[1][2].x < 0.0, "arms left behind: {sk:?}");
        }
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
        assert!(burst(&c, &v, 128, 0.0, frame()).expect("fading").alpha < 0.3 + 0.7);
    }
}
