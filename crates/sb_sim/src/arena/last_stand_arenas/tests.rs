//! Spec 016, tâche 1 : critères 2, 8, 9, 11, 13 et 15 de Last Stand.

use alloc::vec;
use alloc::vec::Vec;

use super::*;
use crate::arena::ArenaId;
use crate::arena::test_support::*;
use crate::input::{Horizontal, StepInput};
use crate::player::PlayerState;
use crate::{LastStand, MiniGame};

#[test]
fn numbers_are_frozen_and_unknown_ones_refused() {
    assert_eq!(LastStandArenaId::Flat as u8, 0);
    assert_eq!(LastStandArenaId::HangingRoof as u8, 1);
    assert_eq!(LastStandArenaId::Bleachers as u8, 2);
    for number in 0..=u8::MAX {
        let id = LastStandArenaId::from_u8(number);
        assert_eq!(id.map(|i| i as u8), (number < 3).then_some(number));
    }
    assert!(LastStandArenaId::ALL.iter().all(|&id| (id as u8) < 15));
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
            }
            assert_eq!(data.floors[stage], expected, "{id:?} stage {stage}");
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

// La plateforme principale est celle que calcule le jeu à chaque palier.
#[test]
fn main_platform_is_the_one_of_the_game() {
    let mut game = LastStand::new(2, 3);
    for stage in 0..LAST_STAND_STAGES {
        while game.step() < 600 * stage as u32 {
            game.advance(&[StepInput::default(); 2]);
        }
        let view = game.platform_view();
        for id in LastStandArenaId::ALL {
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
                    assert!(stands_on(&p, &floors[0]));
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
/// that one.
fn upper_floors() -> impl Iterator<Item = (&'static [Rect], Rect)> {
    LastStandArenaId::ALL
        .into_iter()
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
            if floors.len() > 1 && (stage == 0 || id == LastStandArenaId::HangingRoof) {
                assert!(!reaches(floors, true, &|p| p.hanging), "{id:?}, {stage}");
            }
        }
    }
}

/// No input, except to walk off the upper floor, towards the middle, or right from one that covers
/// it: the stickman ends on the main platform.
fn comes_back_to_the_platform(mut p: PlayerState, step: u32, floors: &[Rect]) -> bool {
    (0..180).any(|t| {
        let mut input = StepInput::default();
        if let Some(upper) = floors[1..].iter().find(|upper| stands_on(&p, upper)) {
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
// remontée n'est demandée qu'aux positions au-dessus de la plateforme, à 100 px des bouts :
// plus loin, tomber dans le vide est le jeu.
#[test]
fn drawn_inputs_never_enter_a_solid_nor_get_stuck() {
    for id in LastStandArenaId::ALL {
        for (stage, floors) in id.data().floors.iter().enumerate() {
            let main = floors[0];
            let inside = (main.min.x + 100 * PX)..=(main.max.x - 100 * PX);
            let mut visited = [false; 3];
            let mut checked_upstairs = false;
            for seed in 0..200u64 {
                let run = |check: bool, visited: &mut [bool; 3], upstairs: &mut bool| {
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
                            && p.pos.y <= main.min.y
                            && inside.contains(&p.pos.x)
                        {
                            *upstairs |= floors[1..].iter().any(|upper| stands_on(&p, upper));
                            assert!(
                                comes_back_to_the_platform(p.clone(), step + 1, floors),
                                "stage {stage} seed {seed} step {step}: {:?}",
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
            for k in 0..floors.len() {
                assert!(visited[k], "{id:?} stage {stage}: never on {:?}", floors[k]);
            }
            // The narrowest roof is stood on too seldom to be asked for.
            if floors.len() > 1 && stage < 3 {
                assert!(checked_upstairs, "{id:?} stage {stage}");
            }
        }
    }
}
