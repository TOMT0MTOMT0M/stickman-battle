//! Tests de la tâche 14 de la spec 006 : l'accroche au rebord (critère 18, et sa part des
//! critères 3, 12 et 16). Positions posées à la main. Numéros de pas de la convention : accroche
//! au pas G, suspendu à la fin des pas G à G + 59, lâcher au pas G + 60 ; coup reçu au pas H,
//! aucune accroche aux pas H + 1 à H + 30. « Haut » : le haut de la boîte, compté depuis le
//! dessus de la plateforme, positif vers le bas.

use super::strikes::{at, duel, play, strike, velocity, view};
use super::*;
use crate::movement::{AIR_ACCEL, GRAVITY, JUMP_SPEED};

const SIDES: [LedgeSide; 2] = [LedgeSide::Left, LedgeSide::Right];

/// Horizontal direction towards the platform from `side`.
fn towards(side: LedgeSide) -> Horizontal {
    if side == LedgeSide::Left { R } else { L }
}

fn away(side: LedgeSide) -> Horizontal {
    if side == LedgeSide::Left { L } else { R }
}

/// Feet of a standing box beside `platform`, on `side`: `gap` units between the flank and the
/// box, the top of the box `top` units under the top of the platform.
pub(super) fn beside(platform: &Rect, side: LedgeSide, gap: i32, top: i32) -> Vec2 {
    let out = gap + BODY_WIDTH / 2;
    Vec2 {
        x: if side == LedgeSide::Left {
            platform.min.x - out
        } else {
            platform.max.x + out
        },
        y: platform.min.y + top + BODY_HEIGHT,
    }
}

/// Puts slot 0 still in the air so that its next step, a fall from rest, ends exactly at
/// `beside(platform of that step, side, gap, top)`.
pub(super) fn drop_to(game: &mut LastStand, side: LedgeSide, gap: i32, top: i32) {
    let platform = platform_at(game.step() + 1);
    game.place(0, beside(&platform, side, gap, top - FIRST_FALL));
}

/// Whether slot 0 grabs the ledge at the very step that ends at `gap`, `top` from `side`.
fn grabs(side: LedgeSide, gap: i32, top: i32) -> bool {
    let mut game = duel(2, 31);
    grabs_next(&mut game, side, gap, top)
}

/// The same, from the state of `game`.
fn grabs_next(game: &mut LastStand, side: LedgeSide, gap: i32, top: i32) -> bool {
    drop_to(game, side, gap, top);
    play(game, &[]);
    let v = view(game, 0);
    if v.ledge_since == 0 {
        assert_eq!(v.ledge_side, LedgeSide::None);
        let platform = platform_at(game.step());
        let expected = beside(&platform, side, gap, top);
        assert_eq!(
            body(game, 0).pos,
            expected,
            "the step ends where it is meant to"
        );
        return false;
    }
    assert_eq!((v.ledge_since, v.ledge_side), (game.step(), side));
    true
}

/// Slot 0 hangs on `side` since step `since`, the top of its box at `top`; `players` players,
/// the others standing in the middle, where the platform never goes away.
fn hanging(players: usize, since: u32, side: LedgeSide, top: i32) -> LastStand {
    let mut game = duel(players, 32);
    for slot in 1..players {
        game.place(slot, at(0, 0));
    }
    idle_until(&mut game, since);
    assert!(grabs_next(&mut game, side, px(10), top));
    game
}

// ---------------------------------------------------------------------------------------------
// Zone de l'accroche.

// Bornes exactes, des deux côtés : 24 px du flanc compris, 24 px et une unité refusés ; haut de
// la boîte de 16 px au-dessus à 48 px sous le dessus de la plateforme, compris, une unité de plus
// refusée ; les quatre coins de la zone accrochent.
#[test]
fn the_zone_has_exact_bounds_on_both_sides() {
    for side in SIDES {
        for gap in [0, 1, px(12), px(24)] {
            for top in [-px(16), 0, px(16), px(48)] {
                assert!(grabs(side, gap, top), "{side:?} {gap} {top}");
            }
        }
        for (gap, top) in [
            (px(24) + 1, 0),
            (px(24) + 1, px(48)),
            (0, -px(16) - 1),
            (px(24), -px(16) - 1),
            (0, px(48) + 1),
            (px(24), px(48) + 1),
        ] {
            assert!(!grabs(side, gap, top), "{side:?} {gap} {top}");
        }
    }
}

// Pas d'accroche sous la plateforme (critère 3) : une boîte qui dépasse le flanc d'une unité
// vers l'intérieur, ou entièrement dessous, n'accroche pas, tête sous le dessous (16 à 48 px) ;
// ni une tête qui bute contre le dessous (vitesse verticale nulle).
#[test]
fn no_grab_under_the_platform() {
    for side in SIDES {
        for gap in [-1, -BODY_WIDTH / 2, -BODY_WIDTH, -px(200)] {
            for top in [px(17), px(30), px(48)] {
                assert!(!grabs(side, gap, top), "{side:?} {gap} {top}");
            }
        }
        let mut game = duel(2, 31);
        let under = beside(&platform_at(1), side, -BODY_WIDTH, px(18));
        game.place(0, under);
        game.players[0].body.vel.y = -px(600);
        play(&mut game, &[]);
        assert!(body(&game, 0).on_ceiling);
        assert_eq!(
            body(&game, 0).vel.y,
            0,
            "the head stops against the underside"
        );
        assert_eq!(view(&game, 0).ledge_since, 0);
    }
}

// Vitesse verticale à la fin du déplacement : nulle, il accroche ; une unité par seconde vers le
// haut, non ; il accroche au pas suivant, quand il descend.
#[test]
fn a_rising_player_does_not_grab() {
    for side in SIDES {
        for (speed, first) in [(0, true), (-1, false)] {
            let mut game = duel(2, 33);
            game.place(0, beside(&platform_at(1), side, px(5), 0));
            game.players[0].body.vel.y = speed - GRAVITY;
            play(&mut game, &[]);
            assert_eq!(view(&game, 0).ledge_since != 0, first, "{side:?} {speed}");
            if !first {
                assert_eq!(body(&game, 0).vel.y, speed);
                play(&mut game, &[]);
                assert_eq!(view(&game, 0).ledge_since, 2);
            }
        }
    }
}

// Accroche venue d'un vrai déplacement : le joueur descend du bord par un seul pas de course,
// tombe le long du flanc et s'accroche. Sa dernière sortie de la plateforme ne change pas.
#[test]
fn a_player_stepping_off_the_edge_grabs_it() {
    for side in SIDES {
        let mut game = duel(2, 34);
        // One pixel of the box still on the platform.
        let mut feet = beside(&platform_at(1), side, -px(1), 0);
        feet.y = PLATFORM_TOP;
        game.place(0, feet);
        assert!(body(&game, 0).on_ground);
        play(&mut game, &[(0, go(away(side)))]);
        while !body(&game, 0).on_ground && view(&game, 0).ledge_since == 0 {
            play(&mut game, &[]);
            assert!(game.step() < 60);
        }
        let v = view(&game, 0);
        assert_eq!((v.ledge_side, v.ledge_since), (side, game.step()));
        assert_eq!(v.left_platform_at, 1);
        idle_until(&mut game, 100);
        assert_eq!(view(&game, 0).left_platform_at, 1);
    }
}

// ---------------------------------------------------------------------------------------------
// Suspendu : immobile 60 pas, puis lâcher, une seule accroche par passage en l'air.

// Accroché au pas 100 : collé au flanc à ce pas, regard vers la plateforme, immobile et sans
// vitesse jusqu'à la fin du pas 159 ; au pas 160 il lâche et tombe, sans se raccrocher alors qu'il
// est encore dans la zone, jusqu'à son élimination.
#[test]
fn hanging_lasts_60_steps_then_the_player_lets_go_and_falls() {
    for side in SIDES {
        for top in [-px(16), px(48)] {
            let mut game = duel(3, 35);
            idle_until(&mut game, 100);
            drop_to(&mut game, side, px(24), top);
            // It turned its back to the platform and moved along it: both are dropped.
            game.players[0].body.facing = if side == LedgeSide::Left {
                Facing::Left
            } else {
                Facing::Right
            };
            play(&mut game, &[]);
            let against = beside(&platform_at(100), side, 0, top);
            for step in 100..=159 {
                assert_eq!(game.step(), step);
                let (p, v) = (body(&game, 0), view(&game, 0));
                assert_eq!((v.ledge_side, v.ledge_since), (side, 100), "{step}");
                assert_eq!((p.pos, p.vel), (against, Vec2::default()), "{step}");
                assert_eq!((p.rem_x, p.rem_y), (0, 0));
                if step > 100 {
                    assert_eq!(p.prev_pos, against, "{step}");
                }
                let facing = if side == LedgeSide::Left {
                    Facing::Right
                } else {
                    Facing::Left
                };
                assert_eq!((p.facing, p.pose), (facing, Pose::Fall));
                assert!(!p.on_ground);
                play(&mut game, &[]);
            }
            assert_eq!(game.step(), 160);
            let (p, v) = (body(&game, 0), view(&game, 0));
            assert_eq!((v.ledge_side, v.ledge_since), (LedgeSide::None, 0));
            assert_eq!(p.pos.y, against.y + FIRST_FALL, "falls from rest");
            assert_eq!(p.vel.y, GRAVITY);
            let mut y = p.pos.y;
            while view(&game, 0).eliminated_at == 0 {
                play(&mut game, &[]);
                assert_eq!(view(&game, 0).ledge_since, 0, "no second grab");
                assert!(body(&game, 0).pos.y > y);
                y = body(&game, 0).pos.y;
            }
        }
    }
}

/// Slot 0 grabbed the ledge at step 1 and let go at step 61.
fn let_go(side: LedgeSide) -> LastStand {
    let mut game = hanging(2, 1, side, -px(16));
    idle_until(&mut game, 62);
    assert_eq!(view(&game, 0).ledge_since, 0);
    game
}

// Après un lâcher, reposé dans la zone : pas d'accroche, des deux côtés, tant qu'il est en l'air.
// Posé sur la plateforme un pas, l'accroche revient.
#[test]
fn a_landing_gives_the_grab_back() {
    for side in SIDES {
        let mut game = let_go(side);
        for again in SIDES {
            assert!(
                !grabs_next(&mut game, again, px(3), 0),
                "{side:?} {again:?}"
            );
        }
        // Just above the platform: it lands at this step.
        game.place(
            0,
            Vec2 {
                y: PLATFORM_TOP - 1,
                ..at(0, 0)
            },
        );
        play(&mut game, &[]);
        assert!(body(&game, 0).on_ground);
        assert!(grabs_next(&mut game, side, px(3), 0), "{side:?}");
    }
}

// Après un lâcher, un coup reçu en l'air rend l'accroche : dès le 31e pas après lui, sans passer
// par la plateforme.
#[test]
fn a_hit_gives_the_grab_back() {
    for side in SIDES {
        let mut game = let_go(side);
        let hit = strike_slot_0(&mut game);
        idle_until_far(&mut game, hit + 31);
        assert!(!body(&game, 0).on_ground);
        assert!(grabs_next(&mut game, side, px(3), 0), "{side:?}");
    }
}

/// Slot 1 strikes slot 0 (normal strike), both high above the platform; the step of the hit.
fn strike_slot_0(game: &mut LastStand) -> u32 {
    play(game, &[(1, strike(Vertical::None))]);
    let hit = game.step() + 6;
    while game.step() < hit {
        game.place(0, at(40, -300));
        game.place(1, at(0, -300));
        game.players[1].body.facing = Facing::Right;
        play(game, &[]);
    }
    assert_eq!(view(game, 0).hit_at, hit);
    game.place(1, at(-500, 0));
    hit
}

/// Empty inputs until `next` is the next step to play, slot 0 kept still high above the
/// platform.
fn idle_until_far(game: &mut LastStand, next: u32) {
    while game.step() + 1 < next {
        game.place(0, at(0, -300));
        play(game, &[]);
        assert_eq!(view(game, 0).ledge_since, 0);
    }
}

// ---------------------------------------------------------------------------------------------
// Remontée.

// Saut pressé au premier, au dixième ou au dernier pas de l'accroche : la vitesse verticale est
// celle du premier saut du sol, pas après pas ; même du point le plus bas de la zone, les pieds
// passent au-dessus de la plateforme et la direction tenue l'y pose. Aucune nouvelle accroche.
#[test]
fn a_jump_climbs_with_the_first_jump_of_the_kit() {
    for side in SIDES {
        for top in [-px(16), px(48)] {
            for wait in [1, 10, 59] {
                let mut game = hanging(2, 1, side, top);
                idle_until(&mut game, 1 + wait);
                assert_eq!(view(&game, 0).ledge_since, 1);
                // The same press from the ground, in the same game.
                let mut ground = duel(2, 32);
                idle_until(&mut ground, 1 + wait);

                let mut jump = with_jump(towards(side), PRESS);
                let mut highest = i32::MAX;
                loop {
                    play(&mut game, &[(0, jump)]);
                    play(&mut ground, &[(0, jump)]);
                    jump = with_jump(towards(side), HOLD);
                    assert_eq!(view(&game, 0).ledge_since, 0);
                    let p = body(&game, 0);
                    highest = highest.min(p.pos.y);
                    if p.on_ground {
                        break;
                    }
                    assert_eq!(p.vel.y, body(&ground, 0).vel.y, "{side:?} {top} {wait}");
                    assert!(p.double_jump_ready);
                    if game.step() == 1 + wait {
                        assert_eq!(p.vel.y, GRAVITY - JUMP_SPEED);
                        assert_eq!((p.pose, p.pose_since), (Pose::Jump, game.step()));
                    }
                }
                let feet_above = PLATFORM_TOP - highest;
                assert!(
                    feet_above > px(50),
                    "{side:?} {top}: {feet_above} units above"
                );
                assert_eq!(body(&game, 0).pos.y, PLATFORM_TOP);
            }
        }
    }
}

// Tête sous le dessous de la plateforme (haut de la boîte à plus de 16 px), la direction tenue
// vers elle ne fait pas passer dessous : ignorée jusqu'à ce que la tête touche le flanc, au plus
// deux pas (H). Tête à hauteur du flanc, la direction vers l'extérieur agit dès le deuxième pas.
#[test]
fn a_climb_never_goes_under_the_platform() {
    for side in SIDES {
        for top_px in 0..=48 {
            let mut game = hanging(2, 1, side, px(top_px));
            let x = body(&game, 0).pos.x;
            play(&mut game, &[(0, with_jump(towards(side), PRESS))]);
            while body(&game, 0).body_box().max.y > PLATFORM_TOP {
                let p = body(&game, 0);
                assert_eq!(p.pos.x, x, "{side:?} {top_px} step {}", game.step());
                assert!(p.vel.y < 0, "{side:?} {top_px}: no bump");
                play(&mut game, &[(0, go(towards(side)))]);
            }
            let mut out = hanging(2, 1, side, px(top_px));
            play(&mut out, &[(0, with_jump(away(side), PRESS))]);
            for _ in 0..2 {
                play(&mut out, &[(0, go(away(side)))]);
            }
            assert_eq!(out.step(), 4);
            assert_ne!(body(&out, 0).pos.x, x, "{side:?} {top_px}: moves away");
        }
    }
}

// Après la remontée, le double saut est disponible, même s'il avait servi avant l'accroche, à
// toute hauteur de la zone ; un seul.
#[test]
fn the_double_jump_is_available_after_the_climb() {
    for side in SIDES {
        for top in [-px(16), 0, px(16), px(48)] {
            let mut game = duel(2, 36);
            drop_to(&mut game, side, px(10), top);
            game.players[0].body.double_jump_ready = false;
            play(&mut game, &[]);
            assert_eq!(view(&game, 0).ledge_since, 1);
            // Away from the platform: no wall contact any more when it presses again.
            play(&mut game, &[(0, with_jump(away(side), PRESS))]);
            assert_eq!(body(&game, 0).pose, Pose::Jump);
            for _ in 0..5 {
                play(&mut game, &[(0, go(away(side)))]);
            }
            play(&mut game, &[(0, with_jump(away(side), PRESS))]);
            assert_eq!(body(&game, 0).pose, Pose::DoubleJump, "{side:?} {top}");
            assert!(!body(&game, 0).double_jump_ready);
            play(&mut game, &[(0, with_jump(away(side), PRESS))]);
            assert_eq!(body(&game, 0).pose_since, 8, "no third jump");
        }
    }
}

// Remonté sans direction, il retombe le long du flanc sans se raccrocher.
#[test]
fn a_climb_does_not_give_the_grab_back() {
    let mut game = hanging(3, 1, LedgeSide::Right, 0);
    play(&mut game, &[(0, with_jump(N, PRESS))]);
    let mut crossed = false;
    while view(&game, 0).eliminated_at == 0 {
        play(&mut game, &[]);
        assert_eq!(view(&game, 0).ledge_since, 0);
        let top = body(&game, 0).body_box().min.y - PLATFORM_TOP;
        crossed |= body(&game, 0).vel.y > 0 && (-px(16)..=px(48)).contains(&top);
    }
    assert!(crossed, "it falls through the zone");
}

// Au pas du lâcher (61), Saut n'est plus une remontée : c'est l'appui ordinaire du kit, ici le
// saut contre le flanc.
#[test]
fn a_jump_at_the_step_of_the_release_is_an_ordinary_one() {
    let mut game = hanging(2, 1, LedgeSide::Right, 0);
    idle_until(&mut game, 61);
    play(&mut game, &[(0, with_jump(N, PRESS))]);
    assert_eq!(body(&game, 0).pose, Pose::WallJump);
}

// Pendant l'accroche, seul l'appui sur Saut agit : direction, Bas, Saut tenu, Action, parade et
// Défense sont ignorés, sans mémoire, le pas du lâcher compris (joué sans rien presser). Au pas
// de l'accroche même, Action et parade ne partent pas non plus.
#[test]
fn everything_but_jump_is_ignored_while_hanging() {
    let mut down = go(L);
    down.direction.vertical = Vertical::Down;
    let inputs = [
        go(L),
        go(R),
        down,
        with_jump(N, HOLD),
        strike(Vertical::None),
        strike(Vertical::Up),
        strike(Vertical::Down),
        StepInput {
            parry: PRESS,
            ..idle()
        },
        StepInput {
            action: PRESS,
            defense: PRESS,
            parry: PRESS,
            ..with_jump(R, HOLD)
        },
    ];
    for side in SIDES {
        for (k, input) in inputs.into_iter().enumerate() {
            let mut game = hanging(2, 1, side, 0);
            let mut quiet = game.clone();
            for step in 2..=60 {
                play(&mut game, &[(0, input)]);
                play(&mut quiet, &[]);
                assert_eq!(game, quiet, "{side:?} {k} {step}");
                assert_eq!(view(&game, 0).ledge_since, 1);
            }
            play(&mut game, &[]);
            play(&mut quiet, &[]);
            assert_eq!(game, quiet, "{side:?} {k}: no memory");
            assert_eq!(view(&game, 0).ledge_since, 0);
        }
        for input in [inputs[4], inputs[7]] {
            let mut game = duel(2, 32);
            drop_to(&mut game, side, 0, 0);
            play(&mut game, &[(0, input)]);
            let v = view(&game, 0);
            assert_eq!((v.ledge_since, v.action), (1, ContenderAction::Neutral));
        }
    }
}

// (H) Une parade ratée commencée avant l'accroche va à son terme : Saut est ignoré jusqu'à son
// dernier pas (32), la remontée est possible au pas 33. (Parade ratée aux pas 15 à 32.)
#[test]
fn a_missed_parry_goes_on_while_hanging() {
    let mut game = duel(2, 37);
    game.place(0, at(0, -300));
    play(
        &mut game,
        &[(
            0,
            StepInput {
                parry: PRESS,
                ..idle()
            },
        )],
    );
    idle_until(&mut game, 17);
    assert!(grabs_next(&mut game, LedgeSide::Right, 0, 0));
    for step in 18..=32 {
        play(&mut game, &[(0, with_jump(N, PRESS))]);
        let v = view(&game, 0);
        assert_eq!(
            (v.ledge_since, v.action, v.action_since),
            (17, ContenderAction::ParryMissed, 15),
            "{step}"
        );
    }
    play(&mut game, &[(0, with_jump(N, PRESS))]);
    assert_eq!(view(&game, 0).ledge_since, 0);
    assert_eq!(body(&game, 0).pose, Pose::Jump);
}

// ---------------------------------------------------------------------------------------------
// Coups et rétrécissement.

// Interdiction de 30 pas après un coup reçu : refusée aux pas 1, 18, 19, 29 et 30 après lui,
// permise au 31e, des deux côtés.
#[test]
fn no_grab_during_the_30_steps_after_a_hit() {
    for side in SIDES {
        for (after, allowed) in [
            (1, false),
            (18, false),
            (19, false),
            (29, false),
            (30, false),
            (31, true),
        ] {
            let mut game = duel(2, 38);
            let hit = strike_slot_0(&mut game);
            idle_until_far(&mut game, hit + after);
            assert_eq!(
                grabs_next(&mut game, side, 0, 0),
                allowed,
                "{side:?} {after}"
            );
            assert_eq!(game.step(), hit + after);
        }
    }
}

// Tout coup décroche (P), des trois sortes, au pas de la touche : projection normale, action de
// la cible libre, interdiction de 30 pas. Sans le coup, il serait resté accroché.
#[test]
fn every_strike_makes_a_hanging_player_let_go() {
    for side in SIDES {
        for vertical in VERTICALS {
            // As high as the zone goes: a normal strike from the platform covers what is above its
            // top, and nothing of a box whose top is at or under it.
            let mut game = hanging(2, 10, side, -px(16));
            let target = body(&game, 0).pos;
            // Outwards for the normal strike, from the platform; right under or above it for
            // the two others, out of the zone of the ledge.
            let facing = if side == LedgeSide::Left {
                Facing::Left
            } else {
                Facing::Right
            };
            let (feet, kind) = match vertical {
                Vertical::None => (
                    Vec2 {
                        y: PLATFORM_TOP,
                        x: beside(&platform_at(10), side, -px(60), 0).x,
                    },
                    Strike::Normal,
                ),
                Vertical::Up => (
                    Vec2 {
                        y: target.y + px(106),
                        ..target
                    },
                    Strike::Up,
                ),
                Vertical::Down => (
                    Vec2 {
                        y: target.y - px(106),
                        ..target
                    },
                    Strike::Down,
                ),
            };
            game.place(1, at(0, -300));
            play(&mut game, &[(1, strike(vertical))]);
            idle_until(&mut game, 17);
            game.place(1, feet);
            game.players[1].body.facing = facing;
            // A strike that is not active touches nobody: the player would still hang.
            let mut quiet = game.clone();
            quiet.players[1].action = ContenderAction::Neutral;
            play(&mut quiet, &[]);
            assert_eq!(view(&quiet, 0).ledge_since, 10);

            play(&mut game, &[]);
            let v = view(&game, 0);
            assert_eq!(
                (v.hit_at, v.knocked_left),
                (17, 18),
                "{side:?} {vertical:?}"
            );
            assert_eq!((v.ledge_side, v.ledge_since), (LedgeSide::None, 0));
            let expected = knockback(kind, facing, 1000, 1000);
            assert_eq!(body(&game, 0).vel, expected);
            assert_eq!(body(&game, 0).pos, target);
            play(&mut game, &[]);
            assert_ne!(body(&game, 0).pos, target, "the knockback carries it");
            assert_eq!(view(&game, 0).ledge_since, 0);
        }
    }
}

// (H) Un coup commencé avant l'accroche, Action relâchée, va à son terme ; paré par un joueur de la plateforme, son
// auteur accroché est projeté vers son dos et décroché. Le renvoi compte comme un coup reçu : pas
// d'accroche aux 29e et 30e pas après lui, permise au 31e.
#[test]
fn a_parried_strike_makes_its_hanging_author_let_go() {
    for side in SIDES {
        let mut game = duel(2, 39);
        game.place(0, at(0, -300));
        play(&mut game, &[(0, strike(Vertical::None))]);
        assert!(grabs_next(&mut game, side, 0, -px(16)));
        assert_eq!(view(&game, 0).action, ContenderAction::Preparation);
        // On the platform, 30 px from its edge, facing outwards.
        let mut feet = beside(&platform_at(1), side, -px(44), 0);
        feet.y = PLATFORM_TOP;
        game.place(1, feet);
        game.players[1].body.facing = if side == LedgeSide::Left {
            Facing::Left
        } else {
            Facing::Right
        };
        play(
            &mut game,
            &[(
                1,
                StepInput {
                    parry: PRESS,
                    ..idle()
                },
            )],
        );
        idle_until(&mut game, 7);
        assert_eq!(view(&game, 0).ledge_since, 2);
        play(&mut game, &[]);
        assert_eq!(view(&game, 1).parried_at, 7, "{side:?}");
        let v = view(&game, 0);
        assert_eq!((v.ledge_side, v.ledge_since), (LedgeSide::None, 0));
        assert_eq!((v.hit_at, v.action), (7, ContenderAction::Active));
        let out = if side == LedgeSide::Left { -900 } else { 900 };
        assert_eq!(body(&game, 0).vel, velocity(out, -300));

        for (after, allowed) in [(29, false), (30, false), (31, true)] {
            let mut later = game.clone();
            idle_until_far(&mut later, 7 + after);
            assert_eq!(
                grabs_next(&mut later, side, 0, 0),
                allowed,
                "{side:?} {after}"
            );
        }
    }
}

// Un rétrécissement décroche (P) dès son pas, aux cinq paliers : accroché à la fin du pas
// d'avant, il tombe de son repos au pas du palier et ne se raccroche pas.
#[test]
fn a_shrink_makes_a_hanging_player_let_go() {
    for change in CHANGE_STEPS {
        for side in SIDES {
            let mut game = hanging(2, change - 5, side, 0);
            let y = body(&game, 0).pos.y;
            idle_until(&mut game, change);
            assert_eq!(view(&game, 0).ledge_since, change - 5);
            assert_eq!(body(&game, 0).pos.y, y);
            play(&mut game, &[]);
            let v = view(&game, 0);
            assert_eq!((v.ledge_side, v.ledge_since), (LedgeSide::None, 0));
            assert_eq!(body(&game, 0).pos.y, y + FIRST_FALL, "{change} {side:?}");
            for _ in 0..5 {
                play(&mut game, &[]);
                assert_eq!(view(&game, 0).ledge_since, 0);
            }
        }
    }
}

// Au pas d'un palier, l'accroche se lit sur la nouvelle plateforme : le nouveau flanc accroche,
// l'ancien non.
#[test]
fn a_grab_at_the_step_of_a_shrink_reads_the_new_platform() {
    for side in SIDES {
        let mut game = duel(2, 40);
        idle_until(&mut game, 600);
        let mut old = game.clone();
        old.place(0, beside(&platform_at(599), side, 0, -FIRST_FALL));
        play(&mut old, &[]);
        assert_eq!(view(&old, 0).ledge_since, 0);
        assert!(grabs_next(&mut game, side, px(24), 0));
        assert_eq!(body(&game, 0).pos, beside(&platform_at(600), side, 0, 0));
    }
}

/// Horizontal speed `v` towards the platform from `side`, signed.
fn inwards(side: LedgeSide, v: i32) -> i32 {
    if side == LedgeSide::Left { v } else { -v }
}

fn facing_outwards(side: LedgeSide) -> Facing {
    if side == LedgeSide::Left {
        Facing::Left
    } else {
        Facing::Right
    }
}

// Remontée tête sous le dessous, Saut au pas 599 : au palier du pas 600, le flanc a reculé et
// son contact ne viendra pas ; la direction agit dès ce pas, vers la plateforme ou vers
// l'extérieur. Un saut contre le flanc parti au même pas garde ses 8 images sans direction : même
// trajet que le même saut loin d'un palier.
#[test]
fn a_climb_through_a_shrink_gets_its_direction_back_at_once() {
    for side in SIDES {
        for top_px in [35, 40, 48] {
            for h in [towards(side), away(side)] {
                let mut game = hanging(2, 590, side, px(top_px));
                idle_until(&mut game, 599);
                let x = body(&game, 0).pos.x;
                play(&mut game, &[(0, with_jump(h, PRESS))]);
                let p = body(&game, 0);
                assert_eq!((p.pose, p.pos.x, p.vel.x), (Pose::Jump, x, 0));
                assert!(!p.wall_left && !p.wall_right, "{top_px}: still under");
                assert!(p.wall_jump_left > 0);
                play(&mut game, &[(0, go(h))]);
                let accel = if h == R { AIR_ACCEL } else { -AIR_ACCEL };
                let p = body(&game, 0);
                assert_eq!((p.vel.x, p.wall_jump_left), (accel, 0), "{side:?} {top_px}");
                assert_ne!(p.pos.x, x);
                assert_eq!(p.facing.horizontal(), h);
            }
        }

        // A real wall jump, pressed at step 599, or at step 499.
        let wall_jump = |pressed_at: u32| {
            let mut game = duel(2, 41);
            game.place(1, at(0, 0));
            idle_until(&mut game, pressed_at);
            // Above the zone of the ledge.
            let start = beside(&platform_at(pressed_at), side, 0, -px(50));
            game.place(0, start);
            play(&mut game, &[(0, with_jump(N, PRESS))]);
            assert_eq!(body(&game, 0).pose, Pose::WallJump);
            let mut path = Vec::new();
            for _ in 0..12 {
                play(&mut game, &[(0, go(towards(side)))]);
                let p = body(&game, 0);
                path.push((
                    p.pos.x - start.x,
                    p.pos.y,
                    p.vel,
                    p.wall_jump_left,
                    p.facing,
                ));
            }
            path
        };
        let path = wall_jump(599);
        assert_eq!(path, wall_jump(499), "{side:?}");
        assert_eq!(path[0].3, 6);
        assert_eq!(path[6].2.x, inwards(side, -WALL_JUMP_OUT_SPEED), "step 606");
        assert_ne!(path[7].2.x, inwards(side, -WALL_JUMP_OUT_SPEED), "step 607");
    }
}

// (H) Saut pressé au pas exact d'un palier : décroché, puis un pas ordinaire du kit avec les
// contacts du pas d'avant. Haut de la boîte à moins de 16 px sous le dessus : saut contre le flanc
// qui vient de reculer ; à 16 px ou plus : double saut.
#[test]
fn a_jump_at_the_step_of_a_shrink_is_an_ordinary_one() {
    for side in SIDES {
        for (top, expected) in [
            (-px(16), Pose::WallJump),
            (0, Pose::WallJump),
            (px(16) - 1, Pose::WallJump),
            (px(16), Pose::DoubleJump),
            (px(48), Pose::DoubleJump),
        ] {
            let mut game = hanging(2, 590, side, top);
            idle_until(&mut game, 600);
            assert_eq!(view(&game, 0).ledge_since, 590);
            play(&mut game, &[(0, with_jump(N, PRESS))]);
            let p = body(&game, 0);
            assert_eq!(view(&game, 0).ledge_since, 0);
            assert_eq!((p.pose, p.pose_since), (expected, 600), "{side:?} {top}");
            let wall = expected == Pose::WallJump;
            assert_eq!(p.double_jump_ready, wall);
            let out = if wall { -WALL_JUMP_OUT_SPEED } else { 0 };
            assert_eq!(p.vel.x, inwards(side, out), "{side:?} {top}");
        }
    }
}

/// Puts slot 1 right before the first active step of the strike `vertical`, placed so that the
/// strike touches a player beside the platform on `side`, its feet at `target`: on the platform
/// for the normal strike, facing outwards; right under or above the target for the two others,
/// out of the zone of the ledge. Returns the strike.
fn strike_next(game: &mut LastStand, side: LedgeSide, vertical: Vertical, target: Vec2) -> Strike {
    let (feet, kind) = match vertical {
        Vertical::None => (
            Vec2 {
                x: beside(&platform_at(game.step()), side, -px(60), 0).x,
                y: PLATFORM_TOP,
            },
            Strike::Normal,
        ),
        Vertical::Up => (
            Vec2 {
                y: target.y + px(106),
                ..target
            },
            Strike::Up,
        ),
        Vertical::Down => (
            Vec2 {
                y: target.y - px(106),
                ..target
            },
            Strike::Down,
        ),
    };
    game.place(1, feet);
    let step = game.step();
    let c = &mut game.players[1];
    c.body.facing = facing_outwards(side);
    c.strike = kind;
    c.struck = 0;
    c.action = ContenderAction::Preparation;
    c.action_since = step - 5;
    c.action_end = step;
    kind
}

/// Slot 0 was hit at this step by the strike `kind`: knocked back, not hanging, its grab given
/// back but banned for 30 steps.
fn assert_knocked_off(game: &LastStand, side: LedgeSide, kind: Strike) {
    let v = view(game, 0);
    assert_eq!(
        (v.hit_at, v.hit_by, v.knocked_left),
        (game.step(), 0b10, 18)
    );
    assert_eq!((v.ledge_side, v.ledge_since), (LedgeSide::None, 0));
    let p = body(game, 0);
    assert_eq!(p.vel, knockback(kind, facing_outwards(side), 1000, 1000));
    assert_eq!((p.wall_jump_left, p.coyote_left, p.buffer_left), (0, 0, 0));
    assert!(!game.players[0].ledge_used);
    for (after, allowed) in [(30, false), (31, true)] {
        let mut later = game.clone();
        // The attacker of the strikes up and down is in the air: back on the platform.
        later.place(1, at(0, 0));
        idle_until_far(&mut later, game.step() + after);
        assert_eq!(grabs_next(&mut later, side, 0, 0), allowed, "{after}");
    }
}

// Accroche et coup au même pas : le déplacement accroche, puis le coup, lu après, décroche ; le
// joueur est projeté depuis le flanc où l'accroche l'a collé.
#[test]
fn a_grab_and_a_hit_at_the_same_step() {
    for side in SIDES {
        for vertical in VERTICALS {
            let mut game = duel(2, 42);
            idle_until(&mut game, 20);
            drop_to(&mut game, side, px(24), -px(16));
            let target = beside(&platform_at(20), side, 0, -px(16));
            let kind = strike_next(&mut game, side, vertical, target);
            play(&mut game, &[]);
            assert_eq!(
                body(&game, 0).pos,
                target,
                "{side:?} {vertical:?}: it grabbed"
            );
            assert_knocked_off(&game, side, kind);
        }
    }
}

// Remontée et coup au même pas : le premier pas de la remontée est joué, puis la projection
// remplace sa vitesse ; tête sous le dessous comprise, dont les images sans direction s'arrêtent.
#[test]
fn a_climb_and_a_hit_at_the_same_step() {
    for side in SIDES {
        for (vertical, top) in [
            (Vertical::None, -px(16)),
            (Vertical::Up, px(48)),
            (Vertical::Down, px(48)),
        ] {
            let mut game = hanging(2, 10, side, top);
            let target = body(&game, 0).pos;
            let kind = strike_next(&mut game, side, vertical, target);
            play(&mut game, &[(0, with_jump(towards(side), PRESS))]);
            assert_eq!(body(&game, 0).pose, Pose::Jump);
            assert!(
                body(&game, 0).pos.y < target.y,
                "{side:?} {vertical:?}: it climbed"
            );
            assert_knocked_off(&game, side, kind);
        }
    }
}

// (H) Accroche pendant la phase active d'un coup, pendant sa récupération, pendant la fenêtre de
// parade : l'action va à son terme, aux mêmes pas que celle d'un joueur qui ne s'accroche pas ;
// l'accroche tient ses 60 pas.
#[test]
fn a_grab_during_an_action_lets_it_go_on() {
    let parry = StepInput {
        parry: PRESS,
        ..idle()
    };
    // Input at step 1, step of the grab, action at that step, step of the neutral state.
    for (input, grab, action, neutral) in [
        (strike(Vertical::None), 8, ContenderAction::Active, 23),
        (strike(Vertical::None), 15, ContenderAction::Recovery, 23),
        (parry, 4, ContenderAction::Parry, 33),
    ] {
        for side in SIDES {
            let mut game = duel(2, 43);
            game.place(0, at(0, -2000));
            play(&mut game, &[(0, input)]);
            idle_until(&mut game, grab);
            let mut free = game.clone();
            assert!(grabs_next(&mut game, side, 0, 0));
            play(&mut free, &[]);
            assert_eq!(view(&game, 0).action, action);
            for step in grab..grab + 60 {
                assert_eq!(game.step(), step);
                let (v, f) = (view(&game, 0), view(&free, 0));
                assert_eq!((v.action, v.action_since), (f.action, f.action_since));
                assert_eq!(v.action == ContenderAction::Neutral, step >= neutral);
                assert_eq!(v.ledge_since, grab, "{action:?} {side:?} {step}");
                play(&mut game, &[]);
                play(&mut free, &[]);
            }
            assert_eq!(view(&game, 0).ledge_since, 0);
        }
    }
}

// (H) La fenêtre de parade ouverte avant l'accroche pare un coup donné depuis la plateforme : le
// parant, qui la regarde, n'est pas touché et reste accroché.
#[test]
fn a_parry_window_still_parries_while_hanging() {
    for side in SIDES {
        let mut game = duel(2, 44);
        game.place(0, at(0, -300));
        idle_until(&mut game, 10);
        let parry = StepInput {
            parry: PRESS,
            ..idle()
        };
        play(&mut game, &[(0, parry)]);
        assert!(grabs_next(&mut game, side, 0, -px(16)));
        let target = body(&game, 0).pos;
        strike_next(&mut game, side, Vertical::None, target);
        play(&mut game, &[]);
        let v = view(&game, 0);
        assert_eq!((v.parried_at, v.hit_at, v.ledge_since), (12, 0, 11));
        assert_eq!(view(&game, 1).hit_at, 12);
        idle_until(&mut game, 71);
        assert_eq!(view(&game, 0).ledge_since, 11, "{side:?}");
    }
}

// Portée du coup normal donné depuis la plateforme : il ne touche un joueur accroché que si sa
// tête dépasse du dessus, d'une unité au moins ; au niveau du dessus ou plus bas, jamais, ses
// quatre pas actifs compris. Comportement figé ici en attendant Hugo : la question « Est-ce
// voulu ? » est dans `docs/decisions-jour.md`, tâche 14, et dans la spec 006 (point ouvert 9).
#[test]
fn a_normal_strike_from_the_platform_reaches_only_a_head_above_it() {
    for side in SIDES {
        for (top, touched) in [
            (-px(16), true),
            (-1, true),
            (0, false),
            (1, false),
            (px(16), false),
            (px(48), false),
        ] {
            let mut game = hanging(2, 10, side, top);
            let target = body(&game, 0).pos;
            strike_next(&mut game, side, Vertical::None, target);
            assert!(body(&game, 1).on_ground);
            for _ in 0..4 {
                play(&mut game, &[]);
                assert_eq!(view(&game, 1).action, ContenderAction::Active);
            }
            let expected = if touched { (11, 0) } else { (0, 10) };
            let v = view(&game, 0);
            assert_eq!((v.hit_at, v.ledge_since), expected, "{side:?} {top}");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Rollback : prédiction corrigée, et reprise à travers chaque fin d'accroche.

/// The inputs of a step, by slot; the empty input for the slots it does not name.
pub(super) type Script<'a> = &'a dyn Fn(u32) -> Vec<(usize, StepInput)>;

/// Plays the next step with the inputs of `script`.
fn scripted(game: &mut LastStand, script: Script) {
    let inputs = script(game.step() + 1);
    play(game, &inputs);
}

/// The states of `script` played in one go from `start` to the end of step `end`: the first one
/// is `start`.
pub(super) fn straight(start: &LastStand, script: Script, end: u32) -> Vec<LastStand> {
    let mut game = start.clone();
    let mut states = vec![game.clone()];
    while game.step() < end {
        scripted(&mut game, script);
        states.push(game.clone());
    }
    states
}

/// Plays `script` from `game` and compares the state and the checksum, step after step, with
/// `states`, played in one go from `states[0]`.
fn assert_follows(game: &mut LastStand, script: Script, states: &[LastStand], name: &str) {
    let saved_at = game.step();
    let first = states[0].step();
    for expected in &states[(saved_at - first) as usize + 1..] {
        scripted(game, script);
        assert_eq!(game, expected, "{name}, copy at {saved_at}");
        assert_eq!(game.checksum(), expected.checksum(), "{name}");
    }
}

/// `scripts` have the same inputs up to the step `shared`. Each one in turn is the real one: a
/// copy at the end of each step up to `shared`, the other script played to the end of each step of
/// `wrong_until` (where the state is then a wrong one), the copy loaded back by `clone_from`,
/// then the real inputs give the states played in one go, up to step `end`.
pub(super) fn assert_corrected(
    name: &str,
    start: &LastStand,
    scripts: [Script; 2],
    shared: u32,
    wrong_until: &[u32],
    end: u32,
) {
    let first = start.step();
    for (real, wrong) in [(scripts[0], scripts[1]), (scripts[1], scripts[0])] {
        for step in first + 1..=shared {
            assert_eq!(real(step), wrong(step), "{name}: shared up to {shared}");
        }
        let states = straight(start, real, end);
        for saved_at in first..=shared {
            for &until in wrong_until {
                let saved = states[(saved_at - first) as usize].clone();
                let mut game = saved.clone();
                while game.step() < until {
                    scripted(&mut game, wrong);
                }
                assert_ne!(game, states[(until - first) as usize], "{name} {until}");
                game.clone_from(&saved);
                assert_eq!(game.step(), saved_at);
                assert_follows(&mut game, real, &states, name);
            }
        }
    }
}

// L'appui de la remontée arrive en retard, ou a été joué à tort : la fausse branche va parfois
// au-delà du lâcher (pas 61).
#[test]
fn a_mispredicted_climb_is_corrected_by_the_rollback() {
    for side in SIDES {
        for top in [-px(16), px(48)] {
            let start = hanging(2, 1, side, top);
            let climb = |step| match step {
                30 => vec![(0, with_jump(towards(side), PRESS))],
                31.. => vec![(0, with_jump(towards(side), HOLD))],
                _ => vec![],
            };
            // The directions alone do nothing while hanging: only the press differs.
            let held = |step| match step {
                30.. => vec![(0, with_jump(towards(side), HOLD))],
                _ => vec![],
            };
            let still = straight(&start, &held, 61);
            assert_eq!(view(&still[59], 0).ledge_since, 1);
            assert_eq!(view(&still[60], 0).ledge_since, 0, "let go at step 61");
            assert_eq!(view(&straight(&start, &climb, 30)[29], 0).ledge_since, 0);
            assert_corrected(
                "climb",
                &start,
                [&climb, &held],
                29,
                &[30, 31, 45, 60, 61, 75],
                110,
            );
        }
    }
}

// Tête sous le dessous de la plateforme, remontée au pas 5 : la direction du pas 6 est encore
// ignorée, celle du pas 7 agit. Copie prise jusqu'à la fin du pas 5, pendant qu'elle est ignorée ;
// la direction (vers la plateforme, vers l'extérieur, aucune) est corrigée après elle.
#[test]
fn a_mispredicted_direction_of_a_climb_is_corrected_by_the_rollback() {
    for side in SIDES {
        let start = hanging(2, 1, side, px(48));
        let climb = |h: Horizontal| {
            move |step| match step {
                5 => vec![(0, with_jump(towards(side), PRESS))],
                6.. => vec![(0, with_jump(h, HOLD))],
                _ => vec![],
            }
        };
        let (inwards, outwards, none) = (climb(towards(side)), climb(away(side)), climb(N));
        let states = straight(&start, &inwards, 60);
        let ignored = body(&states[4], 0);
        assert!(states[4].step() == 5 && ignored.wall_jump_left > 0);
        assert!(!ignored.wall_left && !ignored.wall_right);
        assert!(states.iter().any(|g| g.step() > 5 && body(g, 0).on_ground));
        let scripts: [Script; 2] = [&inwards, &outwards];
        assert_corrected("outwards", &start, scripts, 5, &[7, 12, 40], 90);
        // Against the flank, pushing towards it or not is the same until the feet pass its top.
        assert_corrected("none", &start, [&inwards, &none], 5, &[20, 40], 90);
    }
}

// Une direction corrigée en retard change le fait de s'accrocher : sans direction, le joueur
// tombe à 20 px du flanc et s'accroche ; vers l'extérieur dès le pas 2, il passe à plus de 24 px.
#[test]
fn a_mispredicted_direction_before_a_grab_is_corrected_by_the_rollback() {
    for side in SIDES {
        let mut start = duel(2, 45);
        start.place(1, at(0, 0));
        start.place(0, beside(&platform_at(0), side, px(20), -px(40)));
        let none = |_| vec![];
        let outwards = |step| match step {
            2.. => vec![(0, go(away(side)))],
            _ => vec![],
        };
        let grabbed = |states: &[LastStand]| states.iter().any(|g| view(g, 0).ledge_since != 0);
        assert!(grabbed(&straight(&start, &none, 20)));
        assert!(!grabbed(&straight(&start, &outwards, 80)));
        assert_corrected("grab", &start, [&none, &outwards], 1, &[2, 9, 20, 72], 110);
    }
}

// Un coup adverse non prédit, ou joué à tort : pressé au pas 5, il touche et décroche au pas 11.
#[test]
fn a_mispredicted_strike_on_a_hanging_player_is_corrected_by_the_rollback() {
    for side in SIDES {
        let mut start = hanging(2, 1, side, -px(16));
        let mut feet = beside(&platform_at(1), side, -px(60), 0);
        feet.y = PLATFORM_TOP;
        start.place(1, feet);
        start.players[1].body.facing = facing_outwards(side);
        let none = |_| vec![];
        let strikes = |step| match step {
            5 => vec![(1, strike(Vertical::None))],
            _ => vec![],
        };
        let states = straight(&start, &strikes, 11);
        assert_eq!(view(&states[9], 0).ledge_since, 1);
        let v = view(&states[10], 0);
        assert_eq!((v.hit_at, v.ledge_since), (11, 0));
        assert_corrected(
            "strike",
            &start,
            [&none, &strikes],
            4,
            &[5, 11, 12, 30, 65],
            110,
        );
    }
}

// Reprise à travers chaque fin d'accroche (lâcher au pas 500, remontée au pas 570, palier au
// pas 600) : une copie à la fin de chacun des 6 pas d'avant, du pas de l'événement et des 3
// suivants, chargée par `clone_from` dans une autre partie, redonne les états et les sommes de la
// partie jouée d'une traite. Pour les copies d'avant, l'accroche finit bien après la copie.
#[test]
fn a_copy_resumes_through_each_end_of_a_hang() {
    for side in SIDES {
        for top in [-px(16), px(48)] {
            let none = |_: u32| vec![];
            let climb = |step| match step {
                570 => vec![(0, with_jump(towards(side), PRESS))],
                571.. => vec![(0, with_jump(towards(side), HOLD))],
                _ => vec![],
            };
            // Name, step of the grab, step of the end of the hang, inputs.
            let cases: [(&str, u32, u32, Script); 3] = [
                ("release", 440, 500, &none),
                ("climb", 550, 570, &climb),
                ("shrink", 580, 600, &none),
            ];
            for (name, grab, event, script) in cases {
                let start = hanging(3, grab, side, top);
                let states = straight(&start, script, event + 60);
                let at_step = |step: u32| &states[(step - grab) as usize];
                assert_eq!(view(at_step(event - 1), 0).ledge_since, grab, "{name}");
                assert_eq!(view(at_step(event), 0).ledge_since, 0, "{name}");
                for copy_step in event - 6..=event + 3 {
                    let mut game = LastStand::new(3, 46);
                    game.clone_from(at_step(copy_step));
                    assert_eq!(game.step(), copy_step);
                    let hangs = view(&game, 0).ledge_since != 0;
                    assert_eq!(hangs, copy_step < event, "{name} {copy_step}");
                    assert_follows(&mut game, script, &states, name);
                    assert_eq!(view(&game, 0).ledge_since, 0);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 20 avec l'accroche : parties tirées où ont lieu des accroches ; déterminisme long, et
// reprise depuis une copie prise juste avant une accroche et une autre prise pendant elle. Après
// chaque copie, une accroche au moins commence.

/// A drawn run: its inputs, the state at the end of each step (`states[k]` after step k) and its
/// grabs, slot and step, in order.
struct LedgeRun {
    seed: u64,
    inputs: Vec<Vec<StepInput>>,
    states: Vec<LastStand>,
    grabs: Vec<(usize, u32)>,
}

fn drawn_grabs(players: usize, seed: u64) -> LedgeRun {
    let mut game = LastStand::new(players, seed);
    let mut rng = Rng::from_seed(seed + 300);
    let mut last = vec![StepInput::default(); players];
    let mut run = LedgeRun {
        seed,
        inputs: Vec::new(),
        states: vec![game.clone()],
        grabs: Vec::new(),
    };
    for _ in 0..3600 {
        drawn_run(&mut game, &mut rng, &mut last, 1);
        let step = game.step();
        for slot in 0..players {
            if game.round_view().over_at == 0 && view(&game, slot).ledge_since == step {
                run.grabs.push((slot, step));
            }
        }
        run.inputs.push(last.clone());
        run.states.push(game.clone());
    }
    run
}

fn replay(game: &mut LastStand, inputs: &[Vec<StepInput>]) -> Vec<u64> {
    inputs
        .iter()
        .map(|i| {
            game.advance(i);
            game.checksum()
        })
        .collect()
}

#[test]
fn ledge_grabs_replay_the_same_from_copies_around_a_grab() {
    for players in [2, 3, 5, 8] {
        // The first seed whose first grab still holds at the next step and is followed later
        // by another one.
        let run = (1..200)
            .map(|seed| drawn_grabs(players, seed))
            .find(|run| {
                run.grabs.first().is_some_and(|&(slot, step)| {
                    let next = &run.states[usize::try_from(step + 1).unwrap()];
                    view(next, slot).ledge_since == step
                        && run.grabs.iter().any(|&(_, later)| later > step + 1)
                })
            })
            .expect("a seed with ledge grabs");
        let LedgeRun {
            seed,
            inputs,
            states,
            grabs,
        } = run;
        let end = states.last().unwrap();
        let (slot, first) = grabs[0];
        std::println!(
            "{players} players, seed {seed}: grabs (slot, step) {grabs:?}, over at {}",
            end.round_view().over_at
        );

        let a = replay(&mut LastStand::new(players, seed), &inputs);
        let b = replay(&mut LastStand::new(players, seed), &inputs);
        assert_eq!(a, b, "{players} players");
        // Just before the grab, then in the middle of it.
        for (copy_step, since) in [(first - 1, 0), (first + 1, first)] {
            let k = usize::try_from(copy_step).unwrap();
            let mut resumed = states[k].clone();
            assert_eq!(resumed.step(), copy_step);
            assert_eq!(view(&resumed, slot).ledge_since, since);
            assert!(grabs.iter().any(|&(_, step)| step > copy_step));
            let tail = replay(&mut resumed, &inputs[k..]);
            assert_eq!(tail, a[k..], "{players} players, copy at {copy_step}");
            assert_eq!(&resumed, end);
        }
    }
}
