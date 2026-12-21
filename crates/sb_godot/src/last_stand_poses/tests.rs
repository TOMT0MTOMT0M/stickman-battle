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

/// Every state that replaces the kit pose.
fn states() -> Vec<ContenderView> {
    use ContenderAction as A;
    let mut out = Vec::new();
    for strike in STRIKES {
        for action in [A::Preparation, A::Charging, A::Active, A::Recovery] {
            out.push(contender(action, strike));
        }
    }
    out
}

fn drawn(c: &ContenderView, v: &PlayerView) -> (Skeleton, Option<Fist>) {
    let a = skeleton::anim_of(v, STEP);
    compose(Kit::default(), None, &a, v, c, STEP)
}

#[test]
fn each_state_of_the_view_has_its_pose() {
    use ContenderAction as A;
    let n = Strike::Normal;
    for (action, expected) in [
        (A::Neutral, Shown::Kit),
        (A::Preparation, Shown::Preparation(n)),
        (A::Charging, Shown::Charging(n)),
        (A::Active, Shown::Active(n)),
        (A::Recovery, Shown::Recovery(n)),
    ] {
        assert_eq!(shown(&contender(action, n)), expected);
    }
}

#[test]
fn the_poses_differ_from_each_other() {
    let v = view(Pose::Idle, Facing::Right);
    let mut seen: Vec<(Skeleton, String)> = Vec::new();
    for c in states() {
        let sk = drawn(&c, &v).0;
        let name = format!("{:?}", shown(&c));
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
    for c in states() {
        for pose in [Pose::Idle, Pose::Run, Pose::Fall, Pose::Slide] {
            for facing in [Facing::Left, Facing::Right] {
                let v = view(pose, facing);
                let what = format!("{:?} {pose:?} {facing:?}", shown(&c));
                let height = anim_kit::box_height(pose);
                let (sk, fist) = drawn(&c, &v);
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

#[test]
fn the_standing_and_air_poses_need_no_clamp() {
    // The box guard is only a safety net: the poses fit by themselves (the slide keeps its own).
    for c in states() {
        for pose in [Pose::Idle, Pose::Fall] {
            let v = view(pose, Facing::Right);
            let a = skeleton::anim_of(&v, STEP);
            let (sk, _) = compose_raw(Kit::default(), None, &a, &v, &c, STEP);
            let what = format!("{:?} {pose:?}", shown(&c));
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
        let (sk, fist) = drawn(&c, &v);
        let fist = fist.expect("a fist");
        assert_eq!(fist.at, sk.arms[1][2]);
        assert!(sign * fist.at.x > 13.0, "{facing:?}: {fist:?}");
        let prep = drawn(&contender(ContenderAction::Preparation, Strike::Normal), &v).0;
        assert!(sign * prep.arms[1][2].x < -8.0, "arm cocked behind");
    }
}

#[test]
fn the_three_strikes_go_up_forward_and_down() {
    let v = view(Pose::Fall, Facing::Right);
    let at = |strike| {
        drawn(&contender(ContenderAction::Active, strike), &v)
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
        drawn(&c, &v)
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
