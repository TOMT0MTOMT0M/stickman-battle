//! Spec 016, tâche 1 : critères 2, 8, 9, 11, 13 et 15 de Last Stand.

use alloc::vec;
use alloc::vec::Vec;

use super::*;
use crate::arena::ArenaId;
use crate::arena::test_support::*;
use crate::input::{Button, Horizontal, StepInput};
use crate::player::PlayerState;
use crate::{LastStand, MiniGame};

#[test]
fn numbers_are_frozen_and_unknown_ones_refused() {
    assert_eq!(LastStandArenaId::Flat as u8, 0);
    assert_eq!(LastStandArenaId::HangingRoof as u8, 1);
    assert_eq!(LastStandArenaId::Bleachers as u8, 2);
    assert_eq!(LastStandArenaId::Stairs as u8, 3);
    for number in 0..=u8::MAX {
        let id = LastStandArenaId::from_u8(number);
        assert_eq!(id.map(|i| i as u8), (number < 4).then_some(number));
    }
    assert!(LastStandArenaId::ALL.iter().all(|&id| (id as u8) < 15));
}

/// The floors of the Stairs on the left side at `stage`, then the same ones mirrored, in the order
/// of the list: top, middle steps, high risers, low steps, low risers.
fn stairs_of_the_spec(stage: usize) -> Vec<Rect> {
    let middle = [Some(348), Some(348), Some(348), Some(453), None, None][stage];
    let low = [Some(138), Some(243), None, None, None, None][stage];
    let mut floors = vec![if stage < 5 {
        px_rect(558, 460, 1118, 476)
    } else {
        px_rect(688, 460, 988, 476)
    }];
    let mut both = |left: Rect| floors.extend([left, mirrored(&left, 1676 * PX)]);
    if let Some(x) = middle {
        both(px_rect(x, 560, 558, 576));
        both(px_rect(558, 476, 574, 576));
    }
    if let Some(x) = low {
        both(px_rect(x, 660, 348, 676));
        both(px_rect(348, 576, 364, 676));
    }
    floors
}

#[test]
fn floors_have_the_literal_values_of_the_spec() {
    let lefts = [138, 243, 348, 453, 558, 688];
    let roofs = [
        Some((628, 1048)),
        Some((670, 1006)),
        Some((712, 964)),
        Some((754, 922)),
        Some((796, 880)),
        None,
    ];
    for id in LastStandArenaId::ALL {
        let data = id.data();
        assert!(core::ptr::eq(data.arena, ArenaId::LastStand.data()));
        for stage in 0..LAST_STAND_STAGES {
            let mut expected = vec![px_rect(lefts[stage], 560, 1676 - lefts[stage], 576)];
            match id {
                LastStandArenaId::Flat => {}
                LastStandArenaId::HangingRoof => {
                    expected.extend(roofs[stage].map(|(x0, x1)| px_rect(x0, 380, x1, 396)));
                }
                LastStandArenaId::Bleachers => {
                    if let Some(&x0) = [278, 383, 488].get(stage) {
                        expected.push(px_rect(x0, 400, 578, 416));
                        expected.push(px_rect(1098, 400, 1676 - x0, 416));
                    }
                }
                LastStandArenaId::Stairs => expected = stairs_of_the_spec(stage),
            }
            assert_eq!(data.floors[stage], expected, "{id:?} stage {stage}");
            // Criterion 11: the ends above the void are those of the flat platform.
            let left = expected.iter().map(|r| r.min.x).min();
            let right = expected.iter().map(|r| r.max.x).max();
            assert_eq!(
                (left, right),
                (Some(lefts[stage] * PX), Some((1676 - lefts[stage]) * PX))
            );
        }
    }
}

// Critères 2 et 11 : symétrie, passages, étages, cadre, aucun sol qui apparaît, fin plate.
#[test]
fn every_stage_follows_the_common_rules() {
    for id in LastStandArenaId::ALL {
        let data = id.data();
        let frame = data.arena.frame;
        assert_eq!(frame, px_rect(0, 0, 1676, 943));
        for (stage, floors) in data.floors.iter().enumerate() {
            for r in *floors {
                assert!(r.min.x >= frame.min.x && r.max.x <= frame.max.x);
                assert!(r.min.y >= frame.min.y && r.max.y <= frame.max.y);
                assert!(floors.contains(&mirrored(r, frame.max.x)), "{r:?}");
                if stage > 0 {
                    assert!(
                        data.floors[stage - 1].iter().any(|q| q.min.y == r.min.y
                            && q.max.y == r.max.y
                            && q.min.x <= r.min.x
                            && r.max.x <= q.max.x),
                        "{id:?}: {r:?} appears at stage {stage}"
                    );
                }
            }
            check_passages(floors);
            check_stage_heights(floors.iter().map(|r| r.min.y));
        }
        let last = data.floors[LAST_STAND_STAGES - 1];
        assert_eq!(last.len(), 1);
        assert_eq!(last[0].max.x - last[0].min.x, 300 * PX);
    }
}

// La plateforme principale est celle que montre le jeu à chaque palier.
#[test]
fn main_platform_is_the_one_of_the_game() {
    for id in LastStandArenaId::ALL {
        let mut game = LastStand::in_arena(2, 3, id);
        for stage in 0..LAST_STAND_STAGES {
            while game.step() < 600 * stage as u32 {
                game.advance(&[StepInput::default(); 2]);
            }
            let view = game.platform_view();
            let main = id.data().floors[stage][0];
            assert_eq!(
                (main.min.x, main.max.x, main.min.y, main.max.y),
                (view.left, view.right, view.top, view.bottom),
                "{id:?} stage {stage}"
            );
        }
    }
}

// Critère 13 : les départs du jeu, de 2 à 8, sur chaque arène.
#[test]
fn starts_stand_clear_of_every_solid() {
    for id in LastStandArenaId::ALL {
        let floors = id.data().floors[0];
        for players in 2..=8 {
            for seed in 0..20 {
                let game = LastStand::in_arena(players, seed, id);
                let mut xs: Vec<i32> = (0..players).map(|s| game.player_view(s).pos.x).collect();
                for (slot, &x) in xs.iter().enumerate() {
                    let feet = game.player_view(slot).pos.y;
                    let p = standing(floors, x, feet);
                    let stands = |floor: &Rect| stands_on(&p, floor);
                    assert!(floors[..id.data().start_floors].iter().any(stands));
                    assert!(stands(&floors[0]) || id == LastStandArenaId::Stairs);
                    assert!(free(floors, &p.body_box()));
                }
                xs.sort_unstable();
                let gaps: Vec<i32> = xs.windows(2).map(|w| w[1] - w[0]).collect();
                let (min, max) = (gaps.iter().min(), gaps.iter().max());
                if let (Some(min), Some(max)) = (min, max) {
                    assert!(max - min <= 1, "{gaps:?}");
                }
            }
        }
    }
}

/// Each floor above the main platform, at each stage of each arena: the floors of the stage, and
/// that one. In the Stairs, the main platform is the highest: no such floor.
fn upper_floors() -> impl Iterator<Item = (&'static [Rect], Rect)> {
    LastStandArenaId::ALL
        .into_iter()
        .filter(|&id| id != LastStandArenaId::Stairs)
        .flat_map(|id| id.data().floors)
        .flat_map(|floors| floors[1..].iter().map(move |&upper| (floors, upper)))
}

// Critère 8 : chaque étage, d'un saut simple depuis la plateforme, à chaque palier où il existe.
#[test]
fn every_upper_floor_is_reached_from_the_platform() {
    assert_eq!(upper_floors().count(), 5 + 6);
    for (floors, upper) in upper_floors() {
        let main = floors[0];
        assert!(
            some_jump_reaches(floors, LAST_STAND_KIT, &main, false, true, |p| stands_on(
                p, &upper
            )),
            "{upper:?}"
        );
    }
}

// Critère 8, aux Marches : chaque marche d'un saut simple depuis celle du dessous, des deux côtés,
// à chaque palier où elles existent.
#[test]
fn every_step_of_the_stairs_is_climbed_with_a_single_jump() {
    let data = LastStandArenaId::Stairs.data();
    let climbs = |floors: &[Rect], from: usize, to: usize| {
        some_jump_reaches(floors, LAST_STAND_KIT, &floors[from], false, true, |p| {
            stands_on(p, &floors[to])
        })
    };
    let mut climbed = 0;
    for floors in &data.floors[..4] {
        for side in [1, 2] {
            assert!(climbs(floors, side, 0), "middle step {side} to the top");
            climbed += 1;
            if floors.len() == 9 {
                assert!(climbs(floors, 4 + side, side), "low step {side}");
                climbed += 1;
            }
        }
    }
    assert_eq!(climbed, 8 + 4);
}

// Critère 9 : sous un étage, on se cogne et on ne s'y suspend pas. La recherche de ce qui n'arrive
// jamais essaie tous les sauts : à chaque palier du toit, et au départ des autres arènes.
#[test]
fn nobody_hangs_under_an_upper_floor() {
    let reaches = |floors: &[Rect], double: bool, goal: &dyn Fn(&PlayerState) -> bool| {
        some_jump_reaches(floors, LAST_STAND_KIT, &floors[0], double, false, goal)
    };
    for (floors, upper) in upper_floors() {
        assert!(
            reaches(floors, false, &|p| p.on_ceiling
                && p.body_box().min.y == upper.max.y),
            "{upper:?}"
        );
    }
    for id in LastStandArenaId::ALL {
        for (stage, floors) in id.data().floors.iter().enumerate() {
            let asked = match id {
                LastStandArenaId::HangingRoof => floors.len() > 1,
                LastStandArenaId::Bleachers => stage == 0,
                LastStandArenaId::Flat | LastStandArenaId::Stairs => false,
            };
            if asked {
                assert!(!reaches(floors, true, &|p| p.hanging), "{id:?}, {stage}");
            }
        }
    }
}

/// No input, except to walk off the upper floor, towards the middle, or right from one that covers
/// it: the stickman ends on the main platform. In the Stairs, while a step is left, towards the
/// middle all the way, above the top too, with a jump held from each landing on a step: a jump whose
/// direction is let go at the height of the top falls back on its step.
fn comes_back_to_the_platform(mut p: PlayerState, step: u32, floors: &[Rect]) -> bool {
    let steps = floors.iter().any(|floor| floor.min.y > floors[0].min.y);
    (0..180).any(|t| {
        let mut input = StepInput::default();
        if steps {
            input.direction.horizontal = if p.pos.x > 838 * PX {
                Horizontal::Left
            } else {
                Horizontal::Right
            };
            input.jump = Button {
                pressed: p.on_ground,
                held: true,
            };
        } else if let Some(upper) = floors[1..].iter().find(|upper| stands_on(&p, upper)) {
            input.direction.horizontal = if upper.min.x > 838 * PX {
                Horizontal::Left
            } else {
                Horizontal::Right
            };
        }
        advance(&mut p, &input, step + t, floors, LAST_STAND_KIT);
        assert!(free(floors, &p.body_box()));
        stands_on(&p, &floors[0])
    })
}

// Critère 15, par palier (et déterminisme). Sous la ligne d'élimination, le joueur repart. La
// remontée n'est demandée qu'aux positions au-dessus d'un sol, à 100 px des bouts : plus loin, tomber
// dans le vide est le jeu.
#[test]
fn drawn_inputs_never_enter_a_solid_nor_get_stuck() {
    for id in LastStandArenaId::ALL {
        for (stage, floors) in id.data().floors.iter().enumerate() {
            let main = floors[0];
            let left = floors.iter().map(|r| r.min.x).min().expect("a floor");
            let inside = (left + 100 * PX)..=(1676 * PX - left - 100 * PX);
            let mut visited = [false; 9];
            let mut checked_upstairs = false;
            for seed in 0..200u64 {
                let run = |check: bool, visited: &mut [bool; 9], upstairs: &mut bool| {
                    let mut drawn = Drawn::new(seed, false);
                    let span = u64::try_from(main.max.x - main.min.x).expect("positive");
                    let x = main.min.x + i32::try_from(seed * 7_919 * 256 % span).expect("small");
                    let mut p = standing(floors, x, main.min.y);
                    for step in 1..=300 {
                        advance(&mut p, &drawn.next(), step, floors, LAST_STAND_KIT);
                        let body = p.body_box();
                        assert!(free(floors, &body), "seed {seed} step {step}: {body:?}");
                        assert!(!p.hanging);
                        for (k, floor) in floors.iter().enumerate() {
                            visited[k] |= stands_on(&p, floor);
                        }
                        if check
                            && step % 10 == 0
                            && inside.contains(&p.pos.x)
                            && floors.iter().any(|r| {
                                p.pos.y <= r.min.y && r.min.x < body.max.x && body.min.x < r.max.x
                            })
                        {
                            *upstairs |= floors[1..].iter().any(|upper| stands_on(&p, upper));
                            assert!(
                                comes_back_to_the_platform(p.clone(), step + 1, floors),
                                "{id:?} stage {stage} seed {seed} step {step}: {:?}",
                                p.pos
                            );
                        }
                        if p.body_box().min.y > 943 * PX {
                            p = standing(floors, x, main.min.y);
                        }
                    }
                    p
                };
                let first = run(true, &mut visited, &mut checked_upstairs);
                let second = run(false, &mut visited, &mut checked_upstairs);
                assert_eq!(first, second, "stage {stage} seed {seed}");
            }
            for (k, floor) in floors.iter().enumerate() {
                // The risers of the Stairs are covered by the floor above them.
                let riser = floor.max.x - floor.min.x == 16 * PX;
                assert_eq!(visited[k], !riser, "{id:?} stage {stage}: {floor:?}");
            }
            // The narrowest roof is stood on too seldom to be asked for.
            if floors.len() > 1 && stage < 3 {
                assert!(checked_upstairs, "{id:?} stage {stage}");
            }
        }
    }
}
