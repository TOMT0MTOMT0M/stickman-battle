//! Maths entières de la simulation (ADR 0002) : accélérations par pas, approche d'une
//! vitesse cible, pourcentages et intégration d'un axe avec reste.
//!
//! Positions en unités (1 px = 256 unités), vitesses en unités par seconde.

use crate::{STEPS_PER_SECOND, UNITS_PER_PIXEL};

/// Divisor of the axis integration: 60 steps, times 2 for the average of `v0` and `v1`.
const INTEGRATION_DIVISOR: i32 = 2 * STEPS_PER_SECOND;

/// Speed change per step, in units per second, for an acceleration in px/s².
/// Always positive: the caller applies the sign. Rounded to the nearest (ADR 0002).
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "first accelerations arrive at task 5")
)]
pub(crate) const fn accel_per_step(px_per_s2: i32) -> i32 {
    assert!(px_per_s2 >= 0, "an acceleration constant is positive");
    (px_per_s2 * UNITS_PER_PIXEL + STEPS_PER_SECOND / 2).div_euclid(STEPS_PER_SECOND)
}

/// Moves `v` towards `target` by `delta` (>= 0), stopping exactly on `target`.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "run and air control arrive at task 5")
)]
pub(crate) fn approach(v: i32, target: i32, delta: i32) -> i32 {
    assert!(delta >= 0, "delta is a magnitude");
    if v < target {
        (v + delta).min(target)
    } else {
        (v - delta).max(target)
    }
}

/// `percent` % of `v`, computed on the absolute value, rounded down, then signed again
/// (criterion 25): the result is the same to the left and to the right.
/// Panics if the result does not fit in an `i32`.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "bunnyhop and slide jump arrive at tasks 6 and 7a")
)]
pub(crate) fn percent(v: i32, percent: u32) -> i32 {
    let magnitude = i64::from(v).abs() * i64::from(percent) / 100;
    let signed = if v < 0 { -magnitude } else { magnitude };
    i32::try_from(signed).expect("a percentage of a speed fits in an i32")
}

/// Moves one axis during a step (ADR 0002). `v0`: speed after dash and jumps, `v1`: speed
/// after gravity and accelerations, `rem`: remainder kept in the state, from 0 to 119.
/// Returns the new position and remainder. Holds in `i32` while |v| <= 2^30 - 60.
pub(crate) fn integrate_axis(pos: i32, rem: u8, v0: i32, v1: i32) -> (i32, u8) {
    assert!(i32::from(rem) < INTEGRATION_DIVISOR, "remainder below 120");
    let n = v0 + v1 + i32::from(rem);
    let rem = u8::try_from(n.rem_euclid(INTEGRATION_DIVISOR)).expect("remainder below 120");
    (pos + n.div_euclid(INTEGRATION_DIVISOR), rem)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PX: i32 = UNITS_PER_PIXEL;
    /// Gravity of the sheets, 3 200 px/s².
    const GRAVITY: i32 = accel_per_step(3200);

    #[test]
    fn accelerations_per_step_match_adr_0002() {
        assert_eq!(accel_per_step(3200), 13_653);
        assert_eq!(accel_per_step(4000), 17_067);
        assert_eq!(accel_per_step(2000), 8_533);
        assert_eq!(accel_per_step(0), 0);
        // Rounded to the nearest: 1 600 px/s² = 6 826.67 per step.
        assert_eq!(accel_per_step(1600), 6_827);
    }

    #[test]
    fn approach_stops_exactly_on_target_both_ways() {
        // Excess above 540 px/s falling at 4 000 px/s² (criterion 17), to the right.
        let decel = accel_per_step(4000);
        let mut v = 864 * PX;
        let mut seen = alloc::vec::Vec::new();
        for _ in 0..6 {
            v = approach(v, 540 * PX, decel);
            seen.push(v);
        }
        assert_eq!(seen, [204_117, 187_050, 169_983, 152_916, 138_240, 138_240]);
        // 797 px/s after one step (criterion 17).
        assert_eq!(seen[0].div_euclid(PX), 797);

        // The same to the left, mirrored exactly.
        let mut v = -864 * PX;
        for &expected in &seen {
            v = approach(v, -540 * PX, decel);
            assert_eq!(v, -expected);
        }
    }

    #[test]
    fn approach_crosses_zero_and_handles_small_gaps() {
        assert_eq!(approach(-100, 100, 150), 50);
        assert_eq!(approach(100, -100, 150), -50);
        assert_eq!(approach(-100, -99, 150), -99);
        assert_eq!(approach(7, 7, 150), 7);
        assert_eq!(approach(-7, -7, 0), -7);
        assert_eq!(approach(-7, 7, 0), -7);
    }

    // Critère 25 : pourcentage sur la valeur absolue, arrondi vers le bas, signe remis.
    #[test]
    fn percent_is_symmetric_and_rounds_magnitude_down() {
        // 138 243 × 108 % = 149 302,44 : 149 302 à droite, -149 302 à gauche
        // (un div_euclid donnerait -149 303).
        assert_eq!(percent(138_243, 108), 149_302);
        assert_eq!(percent(-138_243, 108), -149_302);
        assert_eq!(percent(-1, 50), 0);
        assert_eq!(percent(-199, 1), -1);
        assert_eq!(percent(0, 115), 0);
        assert_eq!(percent(-5, 0), 0);
        // 70 % of 540 px/s = 378 px/s exactly (criterion 18).
        assert_eq!(percent(540 * PX, 70), 378 * PX);
        assert_eq!(percent(-540 * PX, 70), -378 * PX);

        let mut v: i32 = -2_000_000;
        while v <= 2_000_000 {
            for pct in [0, 1, 8, 15, 70, 100, 108, 115, 333] {
                assert_eq!(percent(-v, pct), -percent(v, pct), "{v} × {pct} %");
                let floor = i64::from(v).abs() * i64::from(pct) / 100;
                assert_eq!(i64::from(percent(v, pct)).abs(), floor);
            }
            v += 997;
        }
    }

    #[test]
    fn percent_holds_at_the_ends_of_i32() {
        assert_eq!(percent(i32::MIN, 50), -1_073_741_824);
        assert_eq!(percent(i32::MAX, 100), i32::MAX);
        assert_eq!(percent(i32::MIN + 1, 100), i32::MIN + 1);
    }

    #[test]
    #[should_panic(expected = "fits in an i32")]
    fn percent_overflow_panics() {
        percent(i32::MAX, 101);
    }

    // Critère 25 : un bunnyhop donne la même vitesse à gauche et à droite
    // (critère 16 : plafond de 864 px/s atteint au 7e saut en partant de 540).
    #[test]
    fn bunnyhop_chain_is_the_same_both_ways() {
        let cap = 864 * PX;
        let hop = |v: i32| {
            let boosted = percent(v, 108);
            boosted.clamp(-cap, cap)
        };
        let mut right = 540 * PX;
        let mut left = -540 * PX;
        let mut chain = alloc::vec::Vec::new();
        for _ in 0..8 {
            right = hop(right);
            left = hop(left);
            assert_eq!(left, -right);
            chain.push(right);
        }
        assert_eq!(
            chain,
            [
                149_299, 161_242, 174_141, 188_072, 203_117, 219_366, cap, cap
            ]
        );
    }

    #[test]
    fn integration_keeps_the_remainder() {
        // 1 unit/s: 1 unit after 60 steps, nothing lost.
        let (mut pos, mut rem) = (0, 0);
        for step in 1..=60 {
            (pos, rem) = integrate_axis(pos, rem, 1, 1);
            assert_eq!(pos, if step == 60 { 1 } else { 0 });
            assert_eq!(i32::from(rem), (2 * step) % 120);
        }
        // Average of v0 and v1 over one step: (0 + 120) / 120 = 1 unit.
        assert_eq!(integrate_axis(10, 0, 0, 120), (11, 0));
        assert_eq!(integrate_axis(10, 0, 0, 60), (10, 60));
        assert_eq!(integrate_axis(10, 60, 0, 60), (11, 0));
    }

    #[test]
    fn integration_with_negative_speeds_and_positions() {
        // Floor rounding: -1 unit/s moves one unit at once, with 118 left over.
        assert_eq!(integrate_axis(0, 0, -1, -1), (-1, 118));
        assert_eq!(integrate_axis(-5, 119, -60, -60), (-6, 119));
        assert_eq!(integrate_axis(-5, 0, -60, -60), (-6, 0));
        // Mixed signs: v0 up, v1 down.
        assert_eq!(integrate_axis(-1000, 30, -300, 200), (-1001, 50));

        // Mirrored paths differ by one unit at most, and meet again every second.
        let (mut right, mut rem_r) = (0, 0);
        let (mut left, mut rem_l) = (0, 0);
        for step in 1..=600 {
            let v = 7_777;
            (right, rem_r) = integrate_axis(right, rem_r, v, v);
            (left, rem_l) = integrate_axis(left, rem_l, -v, -v);
            let gap = right + left;
            assert!((-1..=0).contains(&gap), "step {step}: {right} / {left}");
            if step % 60 == 0 {
                assert_eq!(gap, 0, "step {step}");
            }
        }
        assert_eq!(right, 77_770);
    }

    #[test]
    fn integration_at_the_i32_limit() {
        // ADR 0002: holds while |v| <= 2^30 - 60.
        let v = (1 << 30) - 60;
        assert_eq!(integrate_axis(0, 119, v, v), (17_895_697, 7));
        assert_eq!(integrate_axis(0, 119, -v, -v), (-17_895_696, 111));
    }

    #[test]
    fn constant_speed_gives_2304_units_per_step() {
        let (mut pos, mut rem) = (0, 0);
        for _ in 0..100 {
            let before = pos;
            (pos, rem) = integrate_axis(pos, rem, -138_240, -138_240);
            assert_eq!(pos - before, -2304);
            assert_eq!(rem, 0);
        }
    }

    #[test]
    #[should_panic(expected = "delta is a magnitude")]
    fn approach_refuses_a_negative_delta() {
        approach(0, 100, -1);
    }

    #[test]
    #[should_panic(expected = "remainder below 120")]
    fn integration_refuses_a_remainder_of_120() {
        integrate_axis(0, 120, 0, 0);
    }

    /// Jump from rest with `speed` upwards, plain gravity: highest point and its step.
    fn jump_peak(speed: i32) -> (i32, u32) {
        let (mut pos, mut rem) = (0, 0);
        let mut vel = -speed;
        let mut peak = (0, 0);
        for step in 1..=120 {
            let v0 = vel;
            let v1 = v0 + GRAVITY;
            (pos, rem) = integrate_axis(pos, rem, v0, v1);
            vel = v1;
            if -pos > peak.0 {
                peak = (-pos, step);
            }
        }
        peak
    }

    // ADR 0002, tableau de vérification : saut, 199,85 px au pas 21.
    #[test]
    fn jump_reaches_200_px() {
        assert_eq!(jump_peak(1131 * PX), (51_163, 21));
    }

    // ADR 0002, tableau de vérification : double saut, 160,03 px au pas 19.
    #[test]
    fn double_jump_reaches_160_px() {
        assert_eq!(jump_peak(1012 * PX), (40_967, 19));
    }

    // ADR 0002, tableau de vérification : dash de 9 pas, 61 440 unités = 240 px exactement.
    #[test]
    fn dash_moves_240_px_in_9_steps() {
        for v in [1600 * PX, -1600 * PX] {
            let (mut pos, mut rem) = (0, 0);
            for _ in 0..9 {
                (pos, rem) = integrate_axis(pos, rem, v, v);
            }
            assert_eq!(pos, 61_440 * v.signum());
            assert_eq!(rem, 0);
        }
    }
}
