//! Spec 016, tâche 1 : critères 2, 5, 7, 8 et 9 du Sabre, murs fixes.

use alloc::vec::Vec;

use super::*;
use crate::Sabre;
use crate::arena::ArenaId;
use crate::arena::test_support::*;
use crate::geom::Vec2;
use crate::input::{Horizontal, StepInput};
use crate::player::PlayerState;

/// The four sides then the inner solids.
fn solids(id: SabreArenaId) -> Vec<Rect> {
    let data = id.data();
    data.arena
        .solids
        .iter()
        .chain(data.inner)
        .copied()
        .collect()
}

#[test]
fn numbers_are_frozen_and_unknown_ones_refused() {
    assert_eq!(SabreArenaId::Flat as u8, 0);
    assert_eq!(SabreArenaId::Ledges as u8, 1);
    assert_eq!(SabreArenaId::Dojo as u8, 2);
    for number in 0..=u8::MAX {
        let id = SabreArenaId::from_u8(number);
        assert_eq!(id.map(|i| i as u8), (number < 3).then_some(number));
    }
    assert!(SabreArenaId::ALL.iter().all(|&id| (id as u8) < 15));
}

#[test]
fn flat_arena_is_the_existing_one() {
    let flat = SabreArenaId::Flat.data();
    assert!(core::ptr::eq(flat.arena, ArenaId::Sabre.data()));
    assert!(flat.inner.is_empty());
}

#[test]
fn ledges_have_the_geometry_of_the_spec() {
    let data = SabreArenaId::Ledges.data();
    assert!(core::ptr::eq(data.arena, ArenaId::Sabre.data()));
    assert_eq!(data.arena.frame, px_rect(0, 0, 1312, 632));
    assert_eq!(
        data.inner,
        [
            px_rect(16, 440, 216, 456),
            px_rect(1096, 440, 1296, 456),
            px_rect(556, 280, 756, 296),
        ]
    );
}

#[test]
fn the_dojo_has_the_geometry_of_the_spec() {
    let data = SabreArenaId::Dojo.data();
    assert!(core::ptr::eq(data.arena, ArenaId::Sabre.data()));
    assert_eq!(
        data.inner,
        [
            px_rect(556, 432, 756, 448),
            px_rect(16, 272, 256, 288),
            px_rect(1056, 272, 1296, 288),
        ]
    );
}

#[test]
fn every_arena_follows_the_common_rules() {
    for id in SabreArenaId::ALL {
        let data = id.data();
        let all = solids(id);
        let frame = data.arena.frame;
        assert_eq!(frame.max.y - frame.min.y, 632 * PX);
        for r in &all {
            assert!(r.min.x >= frame.min.x && r.max.x <= frame.max.x, "{r:?}");
            assert!(r.min.y >= frame.min.y && r.max.y <= frame.max.y, "{r:?}");
            assert!(r.min.x < r.max.x && r.min.y < r.max.y);
        }
        for r in data.inner {
            assert!(data.inner.contains(&mirrored(r, frame.max.x)), "{r:?}");
            assert_eq!(r.max.y - r.min.y, 16 * PX);
            // Against a wall, or 100 px at least from where the walls stop (456 and 856).
            let against_wall = r.min.x == 16 * PX || r.max.x == 1296 * PX;
            assert!(
                against_wall || (r.min.x >= 556 * PX && r.max.x <= 756 * PX),
                "{r:?}"
            );
        }
        check_passages(&all);
        if !data.inner.is_empty() {
            let floor = data.arena.solids[3];
            check_stage_heights(data.inner.iter().chain([&floor]).map(|r| r.min.y));
        }
    }
}

// Critère 5 : debout au sol, à 400 px, symétriques, sans solide dans le corps.
#[test]
fn both_players_start_standing_400_px_apart() {
    for id in SabreArenaId::ALL {
        let data = id.data();
        let all = solids(id);
        let [left, right] = data.start_x;
        assert_eq!([left, right], [456 * PX, 856 * PX]);
        assert_eq!(right - left, 400 * PX);
        assert_eq!(left + right, data.arena.frame.max.x);
        let game = Sabre::in_arena(2, 7, id);
        for (slot, x) in data.start_x.into_iter().enumerate() {
            assert_eq!(game.player_view(slot).pos, Vec2 { x, y: 616 * PX });
            let p = standing(&all, x, 616 * PX);
            assert!(p.on_ground && free(&all, &p.body_box()));
        }
    }
}

// Critère 8, sans dash. La corniche d'un saut simple depuis le sol ; la poutre depuis une
// corniche ou depuis le sol avec le double saut : à 340 px de la corniche, la recherche ne trouve
// aucun saut simple qui l'atteigne (glissade et bunnyhop non essayés).
#[test]
fn every_stage_is_reached_without_a_dash() {
    let all = solids(SabreArenaId::Ledges);
    let floor = all[3];
    let [left, right, beam] = [all[4], all[5], all[6]];
    let reaches = |from: &Rect, to: &Rect, double: bool| {
        some_jump_reaches(&all, SABRE_KIT, from, double, true, |p| stands_on(p, to))
    };
    for ledge in [&left, &right] {
        assert!(reaches(&floor, ledge, false), "floor to {ledge:?}");
        assert!(reaches(ledge, &beam, true), "{ledge:?} to beam");
    }
    assert!(reaches(&floor, &beam, true), "floor to beam");
}

// Critère 8, au Dojo : la poutre d'un saut simple ; les galeries depuis la poutre, et depuis le sol
// sans passer par elle, au double saut (344 px pour un double saut d'environ 360).
#[test]
fn every_stage_of_the_dojo_is_reached_without_a_dash() {
    let all = solids(SabreArenaId::Dojo);
    let floor = all[3];
    let beam = all[4];
    let reaches = |from: &Rect, to: &Rect, double: bool| {
        some_jump_reaches(&all, SABRE_KIT, from, double, true, |p| stands_on(p, to))
    };
    assert!(reaches(&floor, &beam, false), "floor to beam");
    for gallery in &all[5..] {
        assert!(reaches(&beam, gallery, true), "beam to {gallery:?}");
        assert!(reaches(&floor, gallery, true), "floor to {gallery:?}");
    }
}

// Critère 9.
#[test]
fn one_hangs_under_every_inner_solid() {
    for id in SabreArenaId::ALL {
        let all = solids(id);
        let floor = all[3];
        for solid in &all[4..] {
            assert!(
                some_jump_reaches(&all, SABRE_KIT, &floor, true, false, |p| hangs_under(
                    p, solid
                )),
                "{id:?}: {solid:?}"
            );
        }
    }
}

/// Right during 60 steps, then left: from anywhere, the stickman ends on the floor.
fn comes_back_to_the_floor(mut p: PlayerState, step: u32, all: &[Rect]) -> bool {
    let floor = all[3];
    (0..180).any(|t| {
        let mut input = StepInput::default();
        input.direction.horizontal = if t < 60 {
            Horizontal::Right
        } else {
            Horizontal::Left
        };
        advance(&mut p, &input, step + t, all, SABRE_KIT);
        assert!(free(all, &p.body_box()));
        stands_on(&p, &floor)
    })
}

// Critère 7 (et déterminisme : les mêmes graines donnent les mêmes corps).
#[test]
fn drawn_inputs_never_enter_a_solid_nor_get_stuck() {
    for id in SabreArenaId::ALL {
        let data = id.data();
        let all = solids(id);
        let frame = data.arena.frame;
        let mut visited = [false; 7];
        let mut hung = [false; 7];
        for seed in 0..200u64 {
            let run = |check: bool, visited: &mut [bool; 7], hung: &mut [bool; 7]| {
                let mut drawn = Drawn::new(seed, true);
                let x = data.start_x[(seed % 2) as usize];
                let mut p = standing(&all, x, 616 * PX);
                for step in 1..=600 {
                    advance(&mut p, &drawn.next(), step, &all, SABRE_KIT);
                    let body = p.body_box();
                    assert!(free(&all, &body), "seed {seed} step {step}: {body:?}");
                    assert!(
                        body.min.x >= frame.min.x
                            && body.min.y >= frame.min.y
                            && body.max.x <= frame.max.x
                            && body.max.y <= frame.max.y,
                        "seed {seed} step {step}: {body:?}"
                    );
                    for (k, solid) in all.iter().enumerate() {
                        visited[k] |= stands_on(&p, solid);
                        hung[k] |= hangs_under(&p, solid);
                    }
                    if check && step % 15 == 0 {
                        assert!(
                            comes_back_to_the_floor(p.clone(), step + 1, &all),
                            "seed {seed} step {step}: {:?}",
                            p.pos
                        );
                    }
                }
                p
            };
            let first = run(true, &mut visited, &mut hung);
            assert_eq!(first, run(false, &mut visited, &mut hung), "seed {seed}");
        }
        // The draws do go everywhere: every floor stood on, every ceiling hung from.
        for k in 3..all.len() {
            assert!(visited[k], "{id:?}: never on {:?}", all[k]);
        }
        for k in 2..all.len() {
            if k != 3 {
                assert!(hung[k], "{id:?}: never under {:?}", all[k]);
            }
        }
    }
}
