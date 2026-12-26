use super::*;
use sb_sim::{MAX_GATES, PARKOUR_RESTART_STEPS, RunStatus};

fn run(elapsed_ms: i32, gates_passed: u8) -> RunView {
    let mut gate_ms = [-7; MAX_GATES];
    gate_ms[0] = 100;
    gate_ms[1] = 200;
    RunView {
        status: RunStatus::Running,
        elapsed_ms,
        gates_passed,
        gate_ms,
    }
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> PxRect {
    PxRect {
        pos: Px { x, y },
        size: Px { x: w, y: h },
    }
}

#[test]
fn times_are_written_to_the_millisecond() {
    assert_eq!(time_text(0), "0:00,000");
    assert_eq!(time_text(16), "0:00,016");
    assert_eq!(time_text(12_345), "0:12,345");
    assert_eq!(time_text(62_005), "1:02,005");
    assert_eq!(time_text(300_000), "5:00,000");
}

#[test]
fn the_countdown_shows_3_2_1() {
    let at = |left| countdown_text(SoloPhase::Countdown { left });
    assert_eq!(
        [at(180), at(121), at(120), at(61), at(60), at(1)],
        ["3", "3", "2", "2", "1", "1"]
    );
    assert_eq!(countdown_text(SoloPhase::Running), "");
}

#[test]
fn only_the_passed_gates_are_read() {
    assert!(passed_splits(&run(0, 0)).is_empty());
    assert_eq!(passed_splits(&run(0, 2)), [100, 200]);
}

#[test]
fn the_time_is_written_once_at_the_finish() {
    let shown = hud(SoloPhase::Finished, &run(5_001, 0));
    assert!(shown.finished);
    assert_eq!(shown.clock, "");
    assert_eq!(shown.final_time, "0:05,001");
    let running = hud(SoloPhase::Running, &run(5_001, 0));
    assert!(!running.finished);
    assert_eq!(running.clock, "0:05,001");
    assert_eq!(running.final_time, "");
}

#[test]
fn the_burst_of_a_death_ends_with_the_return_to_the_start() {
    let feet = Px { x: 100.0, y: 200.0 };
    assert!(death_burst(0.0, feet, true).is_some());
    let last = death_burst(f64::from(PARKOUR_RESTART_STEPS) - 0.5, feet, true).unwrap();
    assert!(last.alpha < 0.2, "{}", last.alpha);
    assert!(death_burst(f64::from(PARKOUR_RESTART_STEPS), feet, true).is_none());
}

#[test]
fn the_camera_follows_both_ways_and_stays_in_the_frame() {
    let frame = rect(0.0, 0.0, 2400.0, 897.0);
    let visible = Px {
        x: 1418.0,
        y: 798.0,
    };
    let at = |x, y| follow_camera(Px { x, y }, 96.0, frame, visible);
    assert_eq!(at(100.0, 100.0), Px { x: 709.0, y: 399.0 });
    assert_eq!(
        at(1200.0, 497.0),
        Px {
            x: 1200.0,
            y: 449.0
        }
    );
    assert_eq!(
        at(2390.0, 2000.0),
        Px {
            x: 1691.0,
            y: 498.0
        }
    );
    // Cadre plus petit que la vue : centré.
    let small = rect(0.0, 0.0, 400.0, 300.0);
    assert_eq!(
        follow_camera(Px { x: 9.0, y: 9.0 }, 96.0, small, visible),
        Px { x: 200.0, y: 150.0 }
    );
}

#[test]
fn spikes_fill_their_zone_and_point_to_their_side() {
    let zone = rect(800.0, 857.0, 160.0, 24.0);
    for side in [Side::Up, Side::Down, Side::Left, Side::Right] {
        let teeth = spike_teeth(zone, side);
        assert!(!teeth.is_empty());
        for p in teeth.iter().flatten() {
            assert!((800.0..=960.0).contains(&p.x) && (857.0..=881.0).contains(&p.y));
        }
    }
    let up = spike_teeth(zone, Side::Up);
    assert_eq!(up.len(), 8);
    assert!(up.iter().all(|t| t[1].y == 857.0 && t[0].y == 881.0));
    let down = spike_teeth(zone, Side::Down);
    assert!(down.iter().all(|t| t[2].y == 881.0));
    assert!(
        spike_teeth(zone, Side::Left)
            .iter()
            .all(|t| t[2].x == 800.0)
    );
    assert!(
        spike_teeth(zone, Side::Right)
            .iter()
            .all(|t| t[1].x == 960.0)
    );
}
