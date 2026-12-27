use super::*;
use sb_sim::{Button, Direction, Horizontal, Pose, StepInput, Vertical};

const RIM: f64 = 650.0;

fn beam(prev_angle: i32, angle: i32, last_pass: u32, next_pass: u32) -> BeamView {
    BeamView {
        angle,
        prev_angle,
        last_pass,
        next_pass,
    }
}

fn round(over_at: u32, sudden_death: bool, survivors: u8) -> HopRoundView {
    HopRoundView {
        decided_at: over_at.saturating_sub(30),
        over_at,
        sudden_death,
        survivors,
    }
}

/// The texts when every step is settled: offline.
fn told(round: &HopRoundView, hoppers: &[HopperView], step: u32, local: Option<usize>) -> Hud {
    hud(round, hoppers, step, local, u32::MAX)
}

fn hopper(eliminated_at: u32, place: u8) -> HopperView {
    HopperView {
        eliminated_at,
        place,
    }
}

/// One beam stopped at `angle` (1/4 096 of a turn).
fn at(which: Beam, angle: i32) -> ShownBeam {
    let game = Hop::new(1, 1);
    let view = beam(angle, angle, 0, 0);
    let s = scene(
        game.arena(),
        &[(which, view)],
        &Headings::default(),
        &round(0, false, 1),
        1,
        1.0,
    );
    s.beams[0].clone()
}

fn bounds(points: &[Px]) -> (f64, f64, f64, f64) {
    points.iter().fold(
        (f64::MAX, f64::MIN, f64::MAX, f64::MIN),
        |(x0, x1, y0, y1), p| (x0.min(p.x), x1.max(p.x), y0.min(p.y), y1.max(p.y)),
    )
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

// ------------------------------------------------ geometry

#[test]
fn in_the_plane_the_drawing_is_exactly_the_killing_bands() {
    for which in [Beam::Low, Beam::High] {
        for angle in [0, 2048, 4096, -2048] {
            let shown = at(which, angle);
            assert!(shown.halves.iter().all(|h| h.front), "{angle}");
            for (i, &(low, high)) in Hop::beam_bands(which).iter().enumerate() {
                let both: Vec<Px> = shown
                    .halves
                    .iter()
                    .flat_map(|h| h.bars[i].clone())
                    .collect();
                let (x0, x1, y0, y1) = bounds(&both);
                assert!(close(x0, 58.0) && close(x1, 1358.0), "{x0} {x1}");
                assert!(close(y0, 600.0 - units_to_px(high)), "{y0}");
                assert!(close(y1, 600.0 - units_to_px(low)), "{y1}");
                // Four corners: a true rectangle, without a flat side.
                assert!(shown.halves.iter().all(|h| h.bars[i].len() == 4));
            }
        }
    }
}

#[test]
fn a_positive_sine_puts_the_positive_radius_behind_and_higher() {
    for (angle, positive_behind) in [
        (512, true),
        (1024, true),
        (1536, true),
        (2560, false),
        (3584, false),
    ] {
        let shown = at(Beam::Low, angle);
        let [positive, negative] = &shown.halves;
        assert_eq!(positive.front, !positive_behind, "{angle}");
        assert_eq!(negative.front, positive_behind, "{angle}");
        let (behind, ahead) = if positive_behind {
            (positive, negative)
        } else {
            (negative, positive)
        };
        // Tip on the ground: above the line of the feet behind the players, below it ahead.
        assert!(behind.plumb[1].y < 600.0 && ahead.plumb[1].y > 600.0);
    }
}

#[test]
fn the_tips_follow_the_formula_of_the_spec() {
    for angle in [0, 114, 512, 1024, 1700, 3000] {
        let theta = f64::from(angle) / 4096.0 * TAU;
        let shown = at(Beam::Low, angle);
        for (half, r) in shown.halves.iter().zip([RIM, -RIM]) {
            let [tip, ground] = half.plumb;
            assert!(close(ground.x, 708.0 + r * theta.cos()), "{angle}");
            assert!(close(ground.y, 600.0 - 0.15 * r * theta.sin()), "{angle}");
            // The low beam starts 14 px above the ground, straight above its shadow.
            assert!(close(tip.x, ground.x) && close(tip.y, ground.y - 14.0));
        }
    }
}

#[test]
fn a_beam_coming_at_us_keeps_a_width() {
    for half in &at(Beam::Low, 1024).halves {
        let (x0, x1, y0, y1) = bounds(&half.bars[0]);
        assert!(close(x1 - x0, 12.0), "{}", x1 - x0);
        assert!(close(y1 - y0, 0.15 * RIM + 12.0), "{}", y1 - y0);
    }
}

#[test]
fn every_outline_is_convex_at_every_angle() {
    for which in [Beam::Low, Beam::High] {
        for angle in 0..4096 {
            for half in at(which, angle).halves {
                for points in half.bars.iter().chain([&half.shadow]) {
                    let n = points.len();
                    assert!((4..=6).contains(&n), "{angle}: {n}");
                    for i in 0..n {
                        let (a, b, c) = (points[i], points[(i + 1) % n], points[(i + 2) % n]);
                        assert!(apart(a, b), "{angle}: two equal corners");
                        let turn = (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x);
                        assert!(turn > -1e-6, "{angle}: {points:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn the_beams_differ_by_their_shape() {
    assert!(at(Beam::Low, 300).halves.iter().all(|h| h.bars.len() == 1));
    assert!(at(Beam::High, 300).halves.iter().all(|h| h.bars.len() == 3));
}

#[test]
fn the_track_comes_from_the_arena() {
    let game = Hop::new(8, 1);
    let s = scene(
        game.arena(),
        &[],
        &Headings::default(),
        &round(0, false, 8),
        0,
        0.0,
    );
    assert!(s.beams.is_empty(), "no beam in play");
    let (x0, x1, y0, y1) = bounds(&disc(game.arena()));
    assert!(close(x0, 58.0) && close(x1, 1358.0));
    assert!(
        (y0 - 502.5).abs() < 0.1 && (y1 - 697.5).abs() < 0.1,
        "{y0} {y1}"
    );
    assert_eq!(s.floor.pos, Px { x: 58.0, y: 600.0 });
    // The post is planted in the middle and taller than the highest line.
    assert!(close(s.post.pos.x + s.post.size.x / 2.0, 708.0));
    assert!(close(s.post.pos.y + s.post.size.y, 600.0) && s.post.size.y > 254.0);
}

// ------------------------------------------------ angle and fill

#[test]
fn the_angle_goes_straight_through_the_turn_and_the_returns() {
    let degrees = |b: &BeamView, alpha| shown_angle(b, alpha).to_degrees();
    // From 4 090 to 6, given as -6 to 6.
    let wrap = beam(-6, 6, 0, 0);
    assert!(close(degrees(&wrap, 0.5), 0.0));
    assert!(degrees(&wrap, 0.25) < 0.0 && degrees(&wrap, 0.75) > 0.0);
    // The other way, from 6 to 4 090: given as 4 102 to 4 090.
    let back = beam(4102, 4090, 0, 0);
    assert!(close(degrees(&back, 0.5), 360.0));
    // Alpha is kept in [0, 1].
    assert!(close(degrees(&wrap, 9.0), degrees(&wrap, 1.0)));
    // Along a path that turns back, the end of a step is the start of the next one.
    let path = [1000, 1020, 1024, 1020, 1000];
    for w in path.windows(3) {
        let (first, next) = (beam(w[0], w[1], 0, 0), beam(w[1], w[2], 0, 0));
        assert!(close(shown_angle(&first, 1.0), shown_angle(&next, 0.0)));
    }
}

#[test]
fn the_fill_warns_one_second_ahead_and_is_full_around_the_pass() {
    let b = beam(0, 0, 100, 200);
    let playing = round(0, false, 2);
    let expected = [
        (100, Fill::Full),
        (104, Fill::Full),
        (105, Fill::Outline),
        (139, Fill::Outline),
        (140, Fill::Warning),
        (197, Fill::Warning),
        (198, Fill::Full),
        (200, Fill::Full),
    ];
    for (step, want) in expected {
        assert_eq!(fill(&b, &playing, step), want, "step {step}");
    }
    // Neither pass known: 0 is not a step.
    assert_eq!(fill(&beam(0, 0, 0, 0), &playing, 1), Fill::Outline);
    assert_eq!(
        [Fill::Outline, Fill::Warning, Fill::Full].map(Fill::opacity),
        [0.0, 0.3, 1.0]
    );
}

#[test]
fn the_fill_stays_the_one_of_the_end_of_the_round() {
    let b = beam(0, 0, 200, 290);
    for (over_at, want) in [
        (200, Fill::Full),
        (210, Fill::Outline),
        (230, Fill::Warning),
    ] {
        for step in [over_at, over_at + 1, over_at + 500] {
            assert_eq!(
                fill(&b, &round(over_at, false, 1), step),
                want,
                "{over_at} {step}"
            );
        }
    }
}

#[test]
fn the_trail_is_behind_the_tip_and_gone_when_the_beam_stops() {
    let game = Hop::new(1, 1);
    let trail = |prev, now| {
        let s = scene(
            game.arena(),
            &[(Beam::Low, beam(prev, now, 0, 0))],
            &Headings::default(),
            &round(0, false, 1),
            100,
            1.0,
        );
        s.beams[0].halves[0].clone()
    };
    for (prev, now) in [(480, 512), (544, 512)] {
        let half = trail(prev, now);
        let (first, last) = (half.trail[0], half.trail[TRAIL_POINTS]);
        assert!(close(last.x, half.plumb[1].x) && close(last.y, half.plumb[1].y));
        // Going up, the tip of the right half comes from the right; going down, from the left.
        assert_eq!(first.x > last.x, prev < now);
    }
    assert!(trail(512, 512).trail.is_empty());
    // A very fast step does not wind around the disc.
    let fast = trail(0, 1000);
    assert!(fast.trail.iter().all(|p| p.x > 700.0 && p.y < 604.0));
}

/// On the real rules, returns, feints and entries included: the trail never shows an angle the beam
/// has not been through since it goes this way.
#[test]
fn the_trail_never_leaves_the_path_of_the_beam() {
    let (mut returns, mut full) = (0, 0);
    for seed in 0..6 {
        let mut game = Hop::new(1, seed);
        let mut headings = Headings::default();
        // Way covered in the present direction, signed, per beam.
        let mut covered = [0, 0];
        for _ in 0..4_000 {
            game.advance(&[stay_alive(&game)]);
            headings.watch(&game);
            for (i, (which, v)) in beams_of(&game).into_iter().enumerate() {
                let turned = v.angle - v.prev_angle;
                if turned * covered[i] < 0 {
                    returns += 1;
                    covered[i] = 0;
                }
                covered[i] += turned;
                let steps = headings.trail_steps(which, game.step(), 1.0);
                let shown = f64::from(turned.abs()) * steps;
                // The way is rounded at each step: one unit per step shown.
                assert!(
                    shown <= f64::from(covered[i].abs()) + TRAIL_STEPS,
                    "seed {seed}, step {}: {shown} of {}",
                    game.step(),
                    covered[i]
                );
                full += u32::from(steps == TRAIL_STEPS);
            }
        }
    }
    assert!(returns >= 6, "{returns} returns");
    assert!(full > 10_000, "most of the time, the whole trail");
}

// ------------------------------------------------ texts

#[test]
fn the_times_are_exact() {
    assert_eq!(clock_text(0), "0:00");
    assert_eq!(clock_text(59), "0:00");
    assert_eq!(clock_text(3_900), "1:05");
    assert_eq!(time_text(0), "0:00.000");
    assert_eq!(time_text(240), "0:04.000");
    assert_eq!(time_text(241), "0:04.016");
    assert_eq!(time_text(10_800), "3:00.000");
    // Solo has no end: a very long round does not overflow.
    assert_eq!(time_text(u32::MAX), "1193046:28.250");
}

#[test]
fn a_round_shows_the_time_and_the_players_left() {
    let mut hs = [hopper(0, 0); 3];
    let h = told(&round(0, false, 3), &hs, 130, Some(0));
    assert_eq!((h.clock.as_str(), h.survivors), ("0:02", Some(3)));
    assert!(!h.over && !h.sudden_death && h.ranking.is_empty());
    assert_eq!(h.banner, Banner::None);
    // Somebody else falls: nothing more for me.
    hs[1] = hopper(240, 3);
    let h = told(&round(0, false, 2), &hs, 300, Some(0));
    assert_eq!((h.clock.as_str(), h.survivors), ("0:05", Some(2)));
    assert!(h.ranking.is_empty());
}

#[test]
fn an_eliminated_player_sees_a_frozen_time_and_the_ranking() {
    let hs = [hopper(240, 4), hopper(0, 0), hopper(500, 3), hopper(0, 0)];
    let playing = round(0, false, 2);
    let h = told(&playing, &hs, 600, Some(0));
    assert_eq!(h.clock, "0:04.000");
    assert_eq!(h, told(&playing, &hs, 700, Some(0)), "frozen");
    let rows: Vec<_> = h
        .ranking
        .iter()
        .map(|r| (r.slot, r.place, r.time.as_str()))
        .collect();
    // The survivors first, without a place, then the last fallen before the first one.
    assert_eq!(
        rows,
        [
            (1, 0, ""),
            (3, 0, ""),
            (2, 3, "0:08.333"),
            (0, 4, "0:04.000")
        ]
    );
    // Correction by a rollback: back in play, everything goes back.
    let back = [hopper(0, 0), hs[1], hs[2], hs[3]];
    let h = told(&round(0, false, 3), &back, 601, Some(0));
    assert!(h.ranking.is_empty() && h.clock == "0:10");
    // A viewer without a player sees the race, not a ranking.
    assert!(told(&playing, &hs, 600, None).ranking.is_empty());
}

#[test]
fn the_sudden_death_needs_several_survivors_and_a_round_in_play() {
    let hs = [hopper(0, 0); 2];
    assert!(told(&round(0, true, 2), &hs, 7_300, Some(0)).sudden_death);
    let alone = [hopper(0, 0), hopper(7_250, 2)];
    assert!(!told(&round(0, true, 1), &alone, 7_300, Some(0)).sudden_death);
    assert!(!told(&round(10_800, true, 2), &hs, 10_900, Some(0)).sudden_death);
}

#[test]
fn the_end_names_the_winner_or_the_tie() {
    // The winner falls during the closing: first all the same.
    let hs = [hopper(900, 2), hopper(915, 1), hopper(240, 3)];
    // The closing says nothing yet.
    assert_eq!(
        told(&round(0, false, 0), &hs, 920, Some(2)).banner,
        Banner::None
    );
    let h = told(&round(930, false, 0), &hs, 5_000, None);
    assert_eq!(h.banner, Banner::Winner(1));
    assert_eq!((h.clock.as_str(), h.survivors), ("0:15.500", None));
    assert_eq!(
        h.ranking.iter().map(|r| r.slot).collect::<Vec<_>>(),
        [1, 0, 2]
    );
    let tie = [hopper(240, 1), hopper(240, 1)];
    let h = told(&round(270, false, 0), &tie, 271, Some(1));
    assert_eq!(h.banner, Banner::Draw);
    assert_eq!(h.ranking.len(), 2);
}

/// Online, slot 1 is thought fallen at step 500 while 495 is settled, then turns out to have jumped.
#[test]
fn a_predicted_fall_changes_no_count_no_place_and_no_winner() {
    let standing = [hopper(0, 0); 2];
    let predicted = [hopper(0, 0), hopper(500, 2)];
    let before = hud(&round(0, false, 2), &standing, 503, Some(0), 495);
    let mut closing = round(0, false, 1);
    closing.decided_at = 500;
    let thought = hud(&closing, &predicted, 503, Some(0), 495);
    assert_eq!(thought, before, "nothing moves before the step is settled");
    // Cancelled: as if it had never been thought.
    assert_eq!(
        hud(&round(0, false, 2), &standing, 504, Some(0), 503),
        hud(&round(0, false, 2), &standing, 504, Some(0), u32::MAX)
    );
    // Settled instead: the count moves, then the winner at the settled end only.
    assert_eq!(
        hud(&closing, &predicted, 508, Some(0), 500).survivors,
        Some(1)
    );
    let ended = [hopper(0, 1), hopper(500, 2)];
    let over = round(530, false, 1);
    let early = hud(&over, &ended, 533, Some(0), 529);
    assert!(!early.over && early.banner == Banner::None && early.ranking.is_empty());
    assert_eq!(early.clock, "0:08", "the end is known, the time stops");
    let sure = hud(&over, &ended, 540, Some(0), 530);
    assert_eq!(sure.banner, Banner::Winner(0));
}

/// Never corrected: my own time freezes at once. My place counts the others: it waits.
#[test]
fn my_own_fall_freezes_my_time_at_once_and_my_place_waits() {
    let hs = [hopper(500, 2), hopper(0, 0), hopper(500, 2)];
    let h = hud(&round(0, false, 1), &hs, 503, Some(0), 495);
    assert_eq!(h.clock, "0:08.333");
    assert!(h.ranking.is_empty() && h.survivors == Some(3));
    let h = hud(&round(0, false, 1), &hs, 508, Some(0), 500);
    assert_eq!(h.ranking.len(), 3);
    assert_eq!(h.survivors, Some(1));
}

#[test]
fn nobody_left_during_the_closing_is_not_written() {
    let hs = [hopper(240, 1), hopper(240, 1)];
    let mut closing = round(0, false, 0);
    closing.decided_at = 240;
    assert_eq!(told(&closing, &hs, 250, Some(0)).survivors, None);
}

#[test]
fn crouching_in_place_has_no_slide_signal() {
    let mut v = body(Pose::Slide);
    v.pose_since = 77;
    v.prev_pos = v.pos;
    assert_eq!(slide_signal(&v), 0);
    v.prev_pos.x -= 1;
    assert_eq!(slide_signal(&v), 77);
    v.pose = Pose::Run;
    assert_eq!(slide_signal(&v), 0);
}

#[test]
fn alone_the_result_is_the_time() {
    let playing = told(&round(0, false, 1), &[hopper(0, 0)], 100, Some(0));
    assert_eq!(
        (playing.clock.as_str(), playing.survivors),
        ("0:01.666", None)
    );
    let h = told(&round(780, false, 0), &[hopper(780, 1)], 900, Some(0));
    assert_eq!(h.banner, Banner::Time("0:13.000".to_owned()));
    assert!(h.clock.is_empty() && h.ranking.is_empty() && h.survivors.is_none());
}

#[test]
fn the_others_are_lighter() {
    assert_eq!([0, 1, 2].map(|s| player_alpha(s, Some(1))), [0.6, 1.0, 0.6]);
    assert_eq!(player_alpha(3, None), 1.0);
    assert!(is_drawn(&hopper(0, 0)) && !is_drawn(&hopper(240, 1)));
}

// ------------------------------------------------ burst

fn body(pose: Pose) -> PlayerView {
    let mut v = Hop::new(1, 1).player_view(0);
    v.pose = pose;
    v
}

const FEET: Px = Px { x: 300.0, y: 560.0 };

#[test]
fn the_burst_starts_as_the_body_and_flies_away_from_it() {
    for pose in [Pose::Idle, Pose::Jump, Pose::Slide] {
        let v = body(pose);
        let h = hopper(240, 2);
        let first = burst(&h, &v, FEET, 240, 0.0).expect("bursting");
        let sk = skeleton::skeleton(&skeleton::anim_of(&v, 240));
        assert!(close(first.head.x, FEET.x + sk.head.x) && close(first.head.y, FEET.y + sk.head.y));
        assert!(close(first.lines[1][0].x, FEET.x + sk.torso[0].x));
        assert!(close(first.lines[1][0].y, FEET.y + sk.torso[0].y));
        assert_eq!(
            first.lines.len(),
            10,
            "neck, torso, two arms and two legs in two"
        );
        // No piece comes back below its start: none goes through the ground.
        let middle = |l: &[Px; 2]| (l[0].y + l[1].y) / 2.0;
        for age in 0..BURST_STEPS {
            for alpha in [0.0, 0.5, 0.99] {
                let b = burst(&h, &v, FEET, 240 + age, alpha).expect("bursting");
                assert!(b.head.y <= first.head.y);
                for (now, start) in b.lines.iter().zip(&first.lines) {
                    assert!(middle(now) <= middle(start) + 1e-9, "{pose:?} at {age}");
                }
            }
        }
    }
}

#[test]
fn the_burst_follows_the_state_under_rollback() {
    let v = body(Pose::Idle);
    let at = |h: HopperView, step| burst(&h, &v, FEET, step, 0.0);
    let fallen = hopper(240, 2);
    let first = at(fallen, 250).expect("bursting");
    // Same state, same picture: nothing is remembered.
    assert_eq!(at(fallen, 250), Some(first.clone()));
    assert_ne!(at(fallen, 251), Some(first.clone()));
    // Cancelled by a rollback, or shown before the elimination: nothing.
    assert_eq!(at(hopper(0, 0), 250), None);
    assert_eq!(at(fallen, 239), None);
    // Moved by two steps with the same body, it goes on from its new age.
    let mut later = v;
    later.pose_since += 2;
    assert_eq!(burst(&hopper(242, 2), &later, FEET, 252, 0.0), Some(first));
    // Over after 500 ms, never played again.
    assert_eq!(at(fallen, 240 + BURST_STEPS), None);
    assert_eq!(at(fallen, 9_000), None);
    assert!((at(fallen, 264).expect("fading").alpha - 0.5).abs() < 1e-9);
}

// ------------------------------------------------ with the real game

fn beams_of(game: &Hop) -> Vec<(Beam, BeamView)> {
    [Beam::Low, Beam::High]
        .into_iter()
        .filter_map(|b| game.beam_view(b).map(|v| (b, v)))
        .collect()
}

/// Keeps one player alive, reading `next_pass`: always down, except to jump 22 steps before a low
/// pass, once the high ones that come before it are over.
fn stay_alive(game: &Hop) -> StepInput {
    let ahead = |beam| {
        let next = game.beam_view(beam).map_or(0, |v| v.next_pass);
        next.checked_sub(game.step()).filter(|&left| left > 0)
    };
    let on_ground = game.player_view(0).pos.y == game.arena().solids[0].min.y;
    let jump = on_ground
        && ahead(Beam::Low)
            .is_some_and(|low| low <= 23 && ahead(Beam::High).is_none_or(|high| high > low));
    StepInput {
        jump: Button {
            pressed: jump,
            held: jump,
        },
        direction: Direction {
            horizontal: Horizontal::None,
            vertical: if jump { Vertical::None } else { Vertical::Down },
        },
        ..StepInput::default()
    }
}

/// The drawing meets the rules: at each real pass the beam lies in the plane, full, exactly on its
/// killing bands, and it is in the plane at no other step. Covers the turn copied in `TURN`.
#[test]
fn at_each_real_pass_the_drawing_is_the_killing_bands() {
    for seed in 0..6 {
        let mut game = Hop::new(1, seed);
        let mut passes = [0, 0];
        for _ in 0..4_000 {
            game.advance(&[stay_alive(&game)]);
            let step = game.step();
            let beams = beams_of(&game);
            let s = scene(
                game.arena(),
                &beams,
                &Headings::default(),
                &game.round_view(),
                step,
                1.0,
            );
            for ((which, view), shown) in beams.iter().zip(&s.beams) {
                let sin = shown_angle(view, 1.0).sin().abs();
                if view.last_pass != step {
                    assert!(sin > 1e-3, "seed {seed}, step {step}: in the plane");
                    continue;
                }
                passes[usize::from(*which == Beam::High)] += 1;
                assert!(sin < 1e-9, "seed {seed}, step {step}: {sin}");
                assert_eq!(shown.fill, Fill::Full, "seed {seed}, step {step}");
                let bands = Hop::beam_bands(*which);
                for (i, &(low, high)) in bands.iter().enumerate() {
                    let bars = shown.halves.iter().flat_map(|h| h.bars[i].clone());
                    let (x0, x1, y0, y1) = bounds(&bars.collect::<Vec<_>>());
                    let top = s.floor.pos.y;
                    assert!(close(x0, s.floor.pos.x) && close(x1, x0 + s.floor.size.x));
                    assert!(close(y0, top - units_to_px(high)), "{y0}");
                    assert!(close(y1, top - units_to_px(low)), "{y1}");
                }
                assert!(shown.halves.iter().all(|h| h.bars.len() == bands.len()));
            }
        }
        assert_eq!(game.hopper_view(0).eliminated_at, 0, "seed {seed}");
        assert!(passes[0] >= 10 && passes[1] >= 10, "{passes:?}");
    }
}

/// Without any input, everybody falls at the first pass: each one is drawn, then bursts for its 30
/// steps, and the round ends on a time or on a draw.
#[test]
fn a_real_round_without_inputs_is_drawn_to_its_end() {
    for players in [1, 2, 8] {
        let mut game = Hop::new(players, 7);
        let inputs = vec![StepInput::default(); players];
        let (mut drawn, mut bursting) = (0, 0);
        for _ in 0..600 {
            game.advance(&inputs);
            for slot in 0..players {
                let (hop, v) = (game.hopper_view(slot), game.player_view(slot));
                let feet = vec_to_px(v.pos);
                drawn += u32::from(is_drawn(&hop));
                bursting += u32::from(burst(&hop, &v, feet, game.step(), 0.0).is_some());
            }
        }
        let players_u32 = players as u32;
        let first_pass = game.hopper_view(0).eliminated_at;
        assert_eq!(
            drawn,
            players_u32 * (first_pass - 1),
            "until the step before"
        );
        assert_eq!(bursting, players_u32 * BURST_STEPS);
        assert_eq!(beams_of(&game).len(), 1, "the low beam, stopped");
        let hoppers: Vec<_> = (0..players).map(|slot| game.hopper_view(slot)).collect();
        let h = told(&game.round_view(), &hoppers, game.step(), Some(0));
        let expected = if players == 1 {
            Banner::Time(time_text(first_pass))
        } else {
            Banner::Draw
        };
        assert_eq!(h.banner, expected);
        assert!(h.over);
    }
}
