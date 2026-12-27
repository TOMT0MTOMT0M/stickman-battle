//! Tests de la tâche 11 de la spec 006 (critères 1 à 9 et 20) : création, départs, kit,
//! plateforme, paliers et annonce, mort subite, élimination, classement, somme, taille et
//! déterminisme. Numéros de pas de la convention : l'état lu après `advance` est celui de la fin
//! du pas `game.step()` ; le palier k prend effet au pas 600 × k, annoncé à la fin des pas
//! 600 × k − 60 à 600 × k − 1.

extern crate std;

use alloc::vec;
use alloc::vec::Vec;
use core::mem::size_of;

use super::*;
use crate::arena::ArenaId;
use crate::input::{Direction, Horizontal, Vertical};
use crate::math::percent;
use crate::movement::{
    BUNNYHOP_PERCENT, COYOTE_STEPS, RUN_SPEED, WALL_JUMP_OUT_SPEED, WALL_SLIDE_MAX_FALL,
};
use crate::player::{BODY_HEIGHT, BODY_WIDTH, Pose};

const N: Horizontal = Horizontal::None;
const L: Horizontal = Horizontal::Left;
const R: Horizontal = Horizontal::Right;
const VERTICALS: [Vertical; 3] = [Vertical::None, Vertical::Up, Vertical::Down];
const PRESS: Button = Button {
    pressed: true,
    held: true,
};
const HOLD: Button = Button {
    pressed: false,
    held: true,
};
const NONE: Button = Button {
    pressed: false,
    held: false,
};

/// Field name and the edit that changes only this field.
type Change<T> = (&'static str, fn(&mut T));

fn idle() -> StepInput {
    StepInput::default()
}

fn go(horizontal: Horizontal) -> StepInput {
    StepInput {
        direction: Direction {
            horizontal,
            vertical: Vertical::None,
        },
        ..StepInput::default()
    }
}

fn with_jump(horizontal: Horizontal, jump: Button) -> StepInput {
    StepInput {
        jump,
        ..go(horizontal)
    }
}

/// `input` for slot 0, the empty input for the others.
fn first(game: &LastStand, input: StepInput) -> Vec<StepInput> {
    let mut inputs = vec![idle(); game.player_count()];
    inputs[0] = input;
    inputs
}

/// Empty inputs until `next` is the next step to play.
fn idle_until(game: &mut LastStand, next: u32) {
    let inputs = vec![idle(); game.player_count()];
    while game.step() + 1 < next {
        game.advance(&inputs);
    }
    assert_eq!(game.step() + 1, next);
}

fn body(game: &LastStand, slot: usize) -> &PlayerState {
    &game.players[slot].body
}

fn px(v: i32) -> i32 {
    v * PX
}

/// `players` players all placed still in the middle of the platform, where it never goes away:
/// nobody falls, the round goes on.
fn steady(players: usize, seed: u64) -> LastStand {
    let mut game = LastStand::new(players, seed);
    for slot in 0..players {
        game.place(
            slot,
            Vec2 {
                x: MIDDLE_X,
                y: PLATFORM_TOP,
            },
        );
    }
    game
}

/// Puts the player of `slot` still in the air beside the platform, the top of its box `gap`
/// units above the elimination line.
fn above_the_line(game: &mut LastStand, slot: usize, gap: i32) {
    game.place(
        slot,
        Vec2 {
            x: px(60),
            y: ELIMINATION_LINE - gap + BODY_HEIGHT,
        },
    );
}

/// From rest, the first step of a fall moves 113 units down (13 653 / 120, ADR 0002), the
/// second one 342 more.
const FIRST_FALL: i32 = 113;

// ---------------------------------------------------------------------------------------------
// Critère 1 : création de 2 à 8 joueurs, contrat `MiniGame`, classement vide.

#[test]
fn creation_from_2_to_8_players_follows_the_contract() {
    for players in 2..=8 {
        let game = LastStand::new(players, 3);
        assert_eq!(game.player_count(), players);
        assert_eq!(game.step(), 0);
        assert!(game.ranking().is_empty());
        assert!(core::ptr::eq(game.arena(), ArenaId::LastStand.data()));
        let round = game.round_view();
        assert_eq!(
            round,
            RoundView {
                steps_left: 4200,
                in_play: u8::try_from(players).unwrap(),
                over_at: 0,
                sudden_death: false,
                knockback_permille: 1000,
            }
        );
        for slot in 0..players {
            assert_eq!(
                game.contender_view(slot),
                ContenderView {
                    eliminated_at: 0,
                    left_platform_at: 0,
                    pushes: 0,
                    place: 0,
                    action: ContenderAction::Neutral,
                    action_since: 0,
                    strike: Strike::Normal,
                    held_steps: 0,
                    knocked_left: 0,
                    hit_at: 0,
                    hit_by: 0,
                    parried_at: 0,
                    ledge_side: LedgeSide::None,
                    ledge_since: 0,
                }
            );
        }
    }
    assert_eq!((LastStand::MIN_PLAYERS, LastStand::MAX_PLAYERS), (2, 8));
}

#[test]
#[should_panic(expected = "Last Stand takes 2 to 8 players, got 0")]
fn zero_players_panic() {
    let _ = LastStand::new(0, 1);
}

#[test]
#[should_panic(expected = "Last Stand takes 2 to 8 players, got 1")]
fn one_player_panics() {
    let _ = LastStand::new(1, 1);
}

#[test]
#[should_panic(expected = "Last Stand takes 2 to 8 players, got 9")]
fn nine_players_panic() {
    let _ = LastStand::new(9, 1);
}

#[test]
#[should_panic(expected = "one input per player is required")]
fn a_missing_input_panics() {
    let mut game = LastStand::new(3, 1);
    game.advance(&[idle(); 2]);
}

#[test]
#[should_panic(expected = "index out of bounds")]
fn contender_view_past_the_players_panics() {
    let _ = LastStand::new(3, 1).contender_view(3);
}

// ---------------------------------------------------------------------------------------------
// Critère 2 : départs. N + 1 parts égales, joueurs aux N frontières, places tirées au sort,
// tout le monde regarde vers le centre, le joueur du centre d'un côté tiré au sort.

/// The places of the starts from the left, in units: k × 1 400 px / (N + 1) from the left edge.
fn borders(players: usize) -> Vec<i32> {
    let parts = i32::try_from(players + 1).unwrap();
    (1..=parts - 1)
        .map(|k| px(138) + k * px(1400) / parts)
        .collect()
}

#[test]
fn starts_are_at_the_borders_of_n_plus_1_parts_facing_the_middle() {
    // N = 2: 1 400 px / 3 does not fall on a unit, the division is done in units.
    assert_eq!(borders(2), vec![35_328 + 119_466, 35_328 + 238_933]);
    for players in 2..=8 {
        for seed in 0..20 {
            let game = LastStand::new(players, seed);
            let mut xs: Vec<i32> = (0..players).map(|s| body(&game, s).pos.x).collect();
            xs.sort_unstable();
            assert_eq!(xs, borders(players), "{players} players, seed {seed}");
            for slot in 0..players {
                let p = body(&game, slot);
                assert_eq!(p.pos.y, PLATFORM_TOP);
                assert_eq!(p.prev_pos, p.pos);
                assert_eq!(p.vel, Vec2::default());
                assert!(p.on_ground && !p.on_ceiling && !p.wall_left && !p.wall_right);
                assert_eq!(p.pose, Pose::Idle);
                // A free part at each end: nobody stands within 1 400 / 9 px of an edge.
                assert!(p.pos.x - px(138) >= px(1400) / 9);
                assert!(px(1538) - p.pos.x >= px(1400) / 9);
                match p.pos.x.cmp(&MIDDLE_X) {
                    core::cmp::Ordering::Less => assert_eq!(p.facing, Facing::Right),
                    core::cmp::Ordering::Greater => assert_eq!(p.facing, Facing::Left),
                    core::cmp::Ordering::Equal => assert_eq!(players % 2, 1),
                }
            }
        }
    }
}

// Les places sont tirées avec le tirage de la partie (Fisher-Yates depuis la droite) : même
// graine, mêmes places ; d'une graine à l'autre, chaque emplacement change de place.
#[test]
fn places_are_drawn_with_the_seed_of_the_game() {
    for players in 2..=8 {
        let mut seen = vec![Vec::new(); players];
        for seed in 0..64 {
            let game = LastStand::new(players, seed);
            assert_eq!(game, LastStand::new(players, seed));
            // The same draw, written out: order[k] is the slot of the k-th place.
            let mut rng = Rng::from_seed(seed);
            let mut order: Vec<usize> = (0..players).collect();
            for i in (1..players).rev() {
                let j = rng.below(u32::try_from(i + 1).unwrap()) as usize;
                order.swap(i, j);
            }
            for (k, &slot) in order.iter().enumerate() {
                assert_eq!(body(&game, slot).pos.x, borders(players)[k], "seed {seed}");
                if !seen[slot].contains(&k) {
                    seen[slot].push(k);
                }
            }
        }
        for (slot, places) in seen.iter().enumerate() {
            assert_eq!(places.len(), players, "slot {slot} of {players} players");
        }
    }
}

// Le joueur posé au centre (N impair) regarde d'un côté tiré au sort après les places : même
// graine, même côté ; les deux côtés arrivent selon la graine.
#[test]
fn the_player_in_the_middle_faces_a_drawn_side() {
    for players in [3, 5, 7] {
        let mut sides = [0; 2];
        for seed in 0..64 {
            let game = LastStand::new(players, seed);
            let middle = (0..players)
                .find(|&s| body(&game, s).pos.x == MIDDLE_X)
                .unwrap();
            let facing = body(&game, middle).facing;
            assert_eq!(body(&LastStand::new(players, seed), middle).facing, facing);
            // The draw after the N - 1 draws of the places: 0 faces left, 1 faces right.
            let mut rng = Rng::from_seed(seed);
            for i in (1..players).rev() {
                rng.below(u32::try_from(i + 1).unwrap());
            }
            let expected = if rng.below(2) == 0 {
                Facing::Left
            } else {
                Facing::Right
            };
            assert_eq!(facing, expected, "{players} players, seed {seed}");
            assert_eq!(game.rng, rng, "nothing else is drawn at creation");
            sides[facing as usize] += 1;
        }
        assert!(sides[0] > 0 && sides[1] > 0, "{sides:?}");
    }
    // N even: nobody in the middle, nothing more drawn than the places.
    for players in [2, 4, 6, 8] {
        let game = LastStand::new(players, 9);
        let mut rng = Rng::from_seed(9);
        for i in (1..players).rev() {
            rng.below(u32::try_from(i + 1).unwrap());
        }
        assert_eq!(game.rng, rng);
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 3 : kit. Défense n'a aucun effet (pas de dash), pas de bunnyhop, pas d'accroche sous
// la plateforme ; la course, le saut, le double saut et la glissade restent.

// Défense, pressée ou tenue avec toutes les directions, ne change rien : les mêmes sommes à
// chaque pas qu'avec les mêmes entrées sans Défense, jamais de pose de dash ni de recharge.
#[test]
fn defense_has_no_effect() {
    let mut with = LastStand::new(4, 11);
    let mut without = with.clone();
    let mut rng = Rng::from_seed(12);
    let mut last = vec![idle(); 4];
    for _ in 0..600 {
        for input in &mut last {
            *input = draw_input(&mut rng, *input);
            input.defense = if rng.below(3) == 0 { PRESS } else { HOLD };
        }
        let cut: Vec<StepInput> = last
            .iter()
            .map(|i| StepInput {
                defense: NONE,
                ..*i
            })
            .collect();
        with.advance(&last);
        without.advance(&cut);
        assert_eq!(with.checksum(), without.checksum(), "step {}", with.step());
        for slot in 0..4 {
            let p = body(&with, slot);
            assert!(p.pose != Pose::Dash && p.dash_cooldown == 0 && p.dash_left == 0);
        }
    }
}

// Course, saut, double saut et glissade au sol restent.
#[test]
fn run_jump_double_jump_and_slide_stay() {
    let mut game = LastStand::new(2, 4);
    game.place(
        0,
        Vec2 {
            x: px(400),
            y: PLATFORM_TOP,
        },
    );
    for _ in 0..4 {
        game.advance(&first(&game, go(R)));
    }
    assert_eq!(body(&game, 0).vel.x, RUN_SPEED);
    assert_eq!(body(&game, 0).pose, Pose::Run);
    let slide = StepInput {
        direction: Direction {
            horizontal: R,
            vertical: Vertical::Down,
        },
        ..idle()
    };
    game.advance(&first(&game, slide));
    assert!(body(&game, 0).sliding);
    assert_eq!(body(&game, 0).pose, Pose::Slide);
    game.advance(&first(&game, with_jump(R, PRESS)));
    assert!(
        body(&game, 0).vel.y < 0 && !body(&game, 0).on_ground,
        "slide jump"
    );
    game.advance(&first(&game, with_jump(R, NONE)));
    game.advance(&first(&game, with_jump(R, PRESS)));
    assert_eq!(body(&game, 0).pose, Pose::DoubleJump);
}

/// Slot 0 placed at 300 px on the platform runs right; a tapped jump at step 10, then `extra`
/// pressed at its step. The states of slot 0 after each step, `rec[t]` at the end of step `t`.
fn hop_run(extra: Option<u32>) -> Vec<PlayerState> {
    let mut game = LastStand::new(2, 5);
    game.place(
        0,
        Vec2 {
            x: px(300),
            y: PLATFORM_TOP,
        },
    );
    let mut rec = vec![body(&game, 0).clone()];
    for t in 1..=60 {
        let jump = if t == 10 || Some(t) == extra {
            PRESS
        } else {
            NONE
        };
        game.advance(&first(&game, with_jump(R, jump)));
        rec.push(body(&game, 0).clone());
    }
    rec
}

// Critère 3 : bunnyhop coupé (Hugo, 20/12, réponse 2). Atterri à 540 px/s, direction tenue, un
// saut aux pas L + 1 à L + 5 part à 540 px/s, sans le + 8 % (583 px/s avec le bunnyhop).
#[test]
fn no_bunnyhop() {
    let dry = hop_run(None);
    let landing = (11..=60).find(|&t| dry[t].on_ground).unwrap();
    let l = u32::try_from(landing).unwrap();
    assert_eq!(dry[landing].landed_at, l);
    assert_eq!(dry[landing].vel.x, RUN_SPEED);
    assert_ne!(percent(RUN_SPEED, BUNNYHOP_PERCENT), RUN_SPEED);
    for k in 1..=5 {
        let rec = hop_run(Some(l + k));
        let at = landing + usize::try_from(k).unwrap();
        assert_eq!(rec[at].pose, Pose::Jump, "{k}");
        assert_eq!(rec[at].vel.x, RUN_SPEED, "{k}");
    }
}

// Critère 3 : pas d'accroche sous la plateforme (Hugo, 20/12, réponse 19). Lancé vers le haut
// sous la plateforme, saut tenu : la tête touche le dessous, jamais accroché, jamais la pose
// `Ceiling`. Le même corps avec le kit des fiches s'y accroche : le test mord.
#[test]
fn no_hang_under_the_platform() {
    let mut game = LastStand::new(2, 6);
    game.place(
        0,
        Vec2 {
            x: MIDDLE_X,
            y: PLATFORM_TOP + THICKNESS + BODY_HEIGHT + px(20),
        },
    );
    game.players[0].body.vel.y = -px(600);
    let mut sheet = body(&game, 0).clone();
    let solids = [platform_at(0)];
    let mut bumped = false;
    let mut hung = false;
    for t in 1..=20 {
        game.advance(&first(&game, with_jump(N, HOLD)));
        let p = body(&game, 0);
        bumped |= p.on_ceiling;
        assert!(!p.hanging && p.pose != Pose::Ceiling, "step {t}");
        move_player(
            &mut sheet,
            &with_jump(N, HOLD),
            t,
            &Obstacles { solids: &solids },
            SHEET_TUNING,
        );
        hung |= sheet.hanging;
    }
    assert!(bumped, "the head reached the underside");
    assert!(hung, "the kit of the sheets would hang there");
}

// Critère 3 et cas limites : le sol disparaît sous les pieds au palier du pas 600. Le contact de
// la fin du pas 599 sert au pas 600 : saut du sol au pas 600, sol perdu à la fin du pas 600,
// délai de grâce de 5 pas (601 à 605) ; au pas 606, un appui donne le double saut.
#[test]
fn coyote_time_when_the_ground_disappears() {
    // Box from 174 to 202 px: entirely in the band 138..243 px taken at step 600.
    let on_the_band = |next_press: Option<u32>| {
        let mut game = steady(2, 8);
        game.place(
            0,
            Vec2 {
                x: px(188),
                y: PLATFORM_TOP,
            },
        );
        idle_until(&mut game, 600);
        assert!(body(&game, 0).on_ground);
        let mut rec = vec![body(&game, 0).clone()];
        for t in 600..=606 {
            let jump = if Some(t) == next_press { PRESS } else { NONE };
            game.advance(&first(&game, with_jump(N, jump)));
            rec.push(body(&game, 0).clone());
            if t == 600 && next_press != Some(600) {
                assert_eq!(game.contender_view(0).left_platform_at, 600);
            }
        }
        rec
    };
    let fall = on_the_band(None);
    assert!(!fall[1].on_ground);
    assert_eq!(fall[1].coyote_left, COYOTE_STEPS);
    assert_eq!(COYOTE_STEPS, 5);
    for t in [600, 601, 605] {
        let rec = on_the_band(Some(t));
        let p = &rec[usize::try_from(t - 599).unwrap()];
        assert_eq!(p.pose, Pose::Jump, "step {t}");
        assert!(p.vel.y < 0 && p.double_jump_ready, "step {t}");
    }
    let rec = on_the_band(Some(606));
    assert_eq!(rec[7].pose, Pose::DoubleJump);
    assert!(!rec[7].double_jump_ready);
}

// Cas limite : un rétrécissement sous les pieds fait tomber seulement si plus aucune partie de
// la boîte ne touche la plateforme. Une unité de bord commun suffit pour rester debout.
#[test]
fn a_shrink_drops_only_a_box_entirely_off_the_platform() {
    let new_left = px(243);
    for (overlap, stands) in [(1, true), (0, false)] {
        let mut game = steady(2, 8);
        let x = new_left + overlap - BODY_WIDTH / 2;
        game.place(0, Vec2 { x, y: PLATFORM_TOP });
        idle_until(&mut game, 600);
        game.advance(&first(&game, idle()));
        assert_eq!(body(&game, 0).on_ground, stands, "{overlap}");
        assert_eq!(body(&game, 0).pos.x, x, "no teleport");
    }
}

// Critère 3 : la glissade et le saut contre le flanc de la plateforme sont gardés (Hugo, 20/12,
// réponse 2). En l'air contre le flanc (bord droit à 1 538 px, bord gauche à 138 px), poussé vers
// lui et lancé vers le bas à 600 px/s : contact de mur, chute ramenée à 260 px/s, pose de
// glissade murale ; puis Saut : saut mural, 600 px/s vers l'extérieur, vers le haut.
#[test]
fn the_flank_of_the_platform_keeps_the_wall_slide_and_the_wall_jump() {
    for (edge, towards, away) in [(px(1538), L, 1), (px(138), R, -1)] {
        let mut game = steady(2, 3);
        // Box against the flank, from 484 to 580 px: it overlaps the 16 px of the flank.
        let x = edge + away * BODY_WIDTH / 2;
        game.place(0, Vec2 { x, y: px(580) });
        assert_eq!(
            (body(&game, 0).wall_left, body(&game, 0).wall_right),
            (away == 1, away == -1)
        );
        game.players[0].body.vel.y = px(600);
        game.advance(&first(&game, go(towards)));
        let p = body(&game, 0);
        assert_eq!(p.vel.y, WALL_SLIDE_MAX_FALL, "{away}");
        assert_eq!(p.pose, Pose::WallSlide, "{away}");
        assert_eq!(p.pos.x, x, "held against the flank");
        assert!(p.wall_left || p.wall_right, "still touching the flank");
        game.advance(&first(&game, with_jump(towards, PRESS)));
        let p = body(&game, 0);
        assert_eq!(p.pose, Pose::WallJump, "{away}");
        assert_eq!(p.vel.x, away * WALL_JUMP_OUT_SPEED, "{away}");
        assert!(p.vel.y < 0, "{away}");
    }
}

// ---------------------------------------------------------------------------------------------
// Critères 4 et 5 : plateforme de départ, puis paliers aux pas exacts.

/// Width of the platform simulated at `step`, in px (criterion 5).
fn expected_width_px(step: u32) -> i32 {
    match step {
        0..600 => 1400,
        600..1200 => 1190,
        1200..1800 => 980,
        1800..2400 => 770,
        2400..3000 => 560,
        _ => 300,
    }
}

#[test]
fn the_starting_platform_is_1400_px_wide_16_thick_top_at_560_centred() {
    let game = LastStand::new(8, 1);
    let view = game.platform_view();
    assert_eq!(
        view,
        PlatformView {
            prev_left: px(138),
            prev_right: px(1538),
            left: px(138),
            right: px(1538),
            top: px(560),
            bottom: px(576),
            next_left: px(138),
            next_right: px(1538),
            change_at: 0,
        }
    );
    assert_eq!(view.left + view.right, px(1676), "centred in the frame");
    assert!(game.arena().solids.is_empty(), "nothing else is solid");
    assert_eq!(
        game.arena().frame.max,
        Vec2 {
            x: px(1676),
            y: px(943)
        }
    );
}

#[test]
fn the_platform_shrinks_by_105_px_per_side_at_steps_600_to_2400_then_to_300_at_3000() {
    let mut game = steady(2, 2);
    let inputs = [idle(); 2];
    for step in 1..=3300 {
        game.advance(&inputs);
        let view = game.platform_view();
        let half = px(expected_width_px(step)) / 2;
        assert_eq!(
            (view.left, view.right),
            (MIDDLE_X - half, MIDDLE_X + half),
            "{step}"
        );
        assert_eq!((view.prev_left, view.prev_right), (view.left, view.right));
        assert_eq!((view.top, view.bottom), (px(560), px(576)));
    }
    for (step, left, right) in [
        (599, 138, 1538),
        (600, 243, 1433),
        (1200, 348, 1328),
        (1800, 453, 1223),
        (2400, 558, 1118),
        (2999, 558, 1118),
        (3000, 688, 988),
    ] {
        let p = platform_at(step);
        assert_eq!((p.min.x, p.max.x), (px(left), px(right)), "{step}");
    }
    assert_eq!(game.round_view().in_play, 2);
}

// ---------------------------------------------------------------------------------------------
// Critère 6 : annonce de la bande qui va disparaître, pendant les 60 pas qui précèdent chaque
// changement, le pas 3 000 compris ; rien en dehors.

#[test]
fn each_change_is_announced_during_the_60_steps_before_it() {
    let mut game = steady(3, 2);
    assert_eq!(game.platform_view().change_at, 0);
    let inputs = [idle(); 3];
    let mut announced = Vec::new();
    for step in 1..=3300 {
        game.advance(&inputs);
        let view = game.platform_view();
        let due = [600, 1200, 1800, 2400, 3000]
            .into_iter()
            .find(|&at| step < at && step + 60 >= at);
        match due {
            Some(at) => {
                let half = px(expected_width_px(at)) / 2;
                assert_eq!(view.change_at, at, "{step}");
                assert_eq!(
                    (view.next_left, view.next_right),
                    (MIDDLE_X - half, MIDDLE_X + half)
                );
                announced.push(step);
            }
            None => {
                assert_eq!(view.change_at, 0, "{step}");
                assert_eq!((view.next_left, view.next_right), (view.left, view.right));
            }
        }
    }
    assert_eq!(announced.len(), 5 * 60);
    for (step, at) in [
        (539, 0),
        (540, 600),
        (599, 600),
        (600, 0),
        (1140, 1200),
        (2940, 3000),
    ] {
        let mut g = steady(2, 2);
        idle_until(&mut g, step + 1);
        assert_eq!(g.platform_view().change_at, at, "{step}");
    }
    // The band of step 3 000: 558 to 688 px and 988 to 1 118 px.
    let mut g = steady(2, 2);
    idle_until(&mut g, 2941);
    let view = g.platform_view();
    assert_eq!(
        (view.left, view.next_left, view.next_right, view.right),
        (px(558), px(688), px(988), px(1118))
    );
}

// ---------------------------------------------------------------------------------------------
// Critère 7 : mort subite à partir du pas 4 200, multiplicateur calculé depuis le pas.

#[test]
fn sudden_death_multiplier_from_the_step() {
    for (step, permille) in [
        (0, 1000),
        (4199, 1000),
        (4200, 1500),
        (4499, 1500),
        (4500, 1750),
        (4799, 1750),
        (4800, 2000),
        (4200 + 300 * 20, 1500 + 250 * 20),
    ] {
        assert_eq!(knockback_permille(step), permille, "{step}");
    }
    // The cap: × 10 from step 14 400 (P, Tom, 21/12), up to the last step a u32 can count.
    for (step, permille) in [
        (14_099, 9500),
        (14_100, 9750),
        (14_399, 9750),
        (14_400, 10_000),
        (20_000, 10_000),
        (u32::MAX, 10_000),
    ] {
        assert_eq!(knockback_permille(step), permille, "{step}");
    }
}

// La manche continue à 70 s avec plusieurs joueurs en jeu : la vue passe en mort subite au pas
// 4 200, avec son multiplicateur ; jamais de première place partagée (classement vide).
#[test]
fn the_round_goes_on_in_sudden_death_after_70_s() {
    let mut game = steady(3, 4);
    for (step, steps_left, sudden, permille) in [
        (4199, 1, false, 1000),
        (4200, 0, true, 1500),
        (4499, 0, true, 1500),
        (4500, 0, true, 1750),
        (4800, 0, true, 2000),
    ] {
        idle_until(&mut game, step);
        game.advance(&[idle(); 3]);
        let round = game.round_view();
        assert_eq!(
            (
                round.steps_left,
                round.sudden_death,
                round.knockback_permille
            ),
            (steps_left, sudden, permille),
            "{step}"
        );
        assert_eq!((round.in_play, round.over_at), (3, 0));
        assert!(game.ranking().is_empty());
    }
}

// Une manche qui finit en mort subite, par une élimination au pas 4 650 : la vue garde la mort
// subite et le multiplicateur du pas de fin (1 750), même au-delà du pas 4 800 ; le classement
// est complet et sans égalité.
#[test]
fn a_round_ended_in_sudden_death_keeps_its_multiplier() {
    let mut game = steady(3, 4);
    idle_until(&mut game, 4500);
    above_the_line(&mut game, 0, FIRST_FALL);
    game.advance(&[idle(); 3]);
    assert_eq!(game.contender_view(0).eliminated_at, 4500);
    assert!(game.ranking().is_empty());
    idle_until(&mut game, 4650);
    above_the_line(&mut game, 1, FIRST_FALL);
    game.advance(&[idle(); 3]);
    let end = game.round_view();
    assert_eq!(
        end,
        RoundView {
            steps_left: 0,
            in_play: 1,
            over_at: 4650,
            sudden_death: true,
            knockback_permille: 1750,
        }
    );
    idle_until(&mut game, 5001);
    assert_eq!(knockback_permille(5000), 2000);
    assert_eq!(game.round_view(), end);
    assert_eq!(game.ranking(), vec![3, 2, 1]);
}

// ---------------------------------------------------------------------------------------------
// Critère 8 : élimination sous le bas du cadre (943 px), corps figé, entrées ignorées ; aucune
// limite sur les côtés ni en haut.

#[test]
fn a_box_entirely_under_943_px_is_eliminated_at_the_end_of_the_step() {
    // Top of the box 113 units above the line: exactly on it after the first step, eliminated.
    let mut game = steady(3, 1);
    above_the_line(&mut game, 0, FIRST_FALL);
    game.advance(&[idle(); 3]);
    assert_eq!(body(&game, 0).body_box().min.y, ELIMINATION_LINE);
    assert_eq!(game.contender_view(0).eliminated_at, 1);
    assert_eq!(game.round_view().in_play, 2);
    // One unit more: one unit above the line after the first step, still in play; eliminated at
    // the second step.
    let mut game = steady(3, 1);
    above_the_line(&mut game, 0, FIRST_FALL + 1);
    game.advance(&[idle(); 3]);
    assert_eq!(body(&game, 0).body_box().min.y, ELIMINATION_LINE - 1);
    assert_eq!(game.contender_view(0).eliminated_at, 0);
    game.advance(&[idle(); 3]);
    assert_eq!(game.contender_view(0).eliminated_at, 2);
}

#[test]
fn an_eliminated_body_is_frozen_and_its_inputs_ignored() {
    let mut game = steady(3, 1);
    above_the_line(&mut game, 0, FIRST_FALL);
    game.advance(&[idle(); 3]);
    let frozen = body(&game, 0).clone();
    let mut quiet = game.clone();
    for t in 0..30 {
        let wild = StepInput {
            direction: Direction {
                horizontal: if t % 2 == 0 { L } else { R },
                vertical: Vertical::Up,
            },
            jump: PRESS,
            action: PRESS,
            defense: PRESS,
            parry: PRESS,
        };
        game.advance(&first(&game, wild));
        quiet.advance(&[idle(); 3]);
        let p = body(&game, 0);
        assert_eq!(p.pos, frozen.pos);
        assert_eq!(p.prev_pos, p.pos);
        assert_eq!(*p, frozen.clone_with_prev(p.prev_pos));
        assert_eq!(game.checksum(), quiet.checksum());
    }
    assert_eq!(game.contender_view(0).eliminated_at, 1);
}

impl PlayerState {
    fn clone_with_prev(&self, prev_pos: Vec2) -> Self {
        Self {
            prev_pos,
            ..self.clone()
        }
    }
}

// Aucune limite sur les côtés ni en haut (P, critère 8) : hors de l'image, à gauche, à droite
// ou très haut, le joueur reste en jeu.
#[test]
fn no_limit_on_the_sides_nor_at_the_top() {
    for (x, feet) in [
        (-px(3000), px(300)),
        (px(5000), px(300)),
        (MIDDLE_X, -px(5000)),
        (-px(3000), -px(5000)),
    ] {
        let mut game = steady(2, 1);
        game.place(0, Vec2 { x, y: feet });
        game.advance(&[idle(); 2]);
        assert_eq!(game.contender_view(0).eliminated_at, 0, "{x} {feet}");
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 9 : classement sans égalité, selon l'ordre d'élimination ; la manche finit quand il
// reste au plus un joueur en jeu.

#[test]
fn the_ranking_follows_the_order_of_elimination() {
    let mut game = steady(4, 3);
    let inputs = [idle(); 4];
    for (slot, place) in [(2, 4), (0, 3)] {
        above_the_line(&mut game, slot, FIRST_FALL);
        game.advance(&inputs);
        assert_eq!(game.contender_view(slot).place, place);
        assert!(game.ranking().is_empty());
        assert_eq!(game.round_view().over_at, 0);
    }
    idle_until(&mut game, 40);
    above_the_line(&mut game, 3, FIRST_FALL);
    game.advance(&inputs);
    assert_eq!(game.round_view().over_at, 40);
    assert_eq!(game.round_view().in_play, 1);
    assert_eq!(game.ranking(), vec![3, 1, 4, 2]);
    assert_eq!(
        game.contender_view(1).eliminated_at,
        0,
        "the last one stays in play"
    );
}

/// 3 players before step 1: slots 0 and 1 about to fall together at step 1, slot 2 on the
/// platform; `setup` writes their fields.
fn before_same_step_fall(seed: u64, setup: impl Fn(&mut [Contender])) -> LastStand {
    let mut game = steady(3, seed);
    above_the_line(&mut game, 0, FIRST_FALL);
    above_the_line(&mut game, 1, FIRST_FALL);
    setup(&mut game.players);
    game
}

/// The same, after step 1 played with empty inputs.
fn same_step_fall(seed: u64, setup: impl Fn(&mut [Contender])) -> LastStand {
    let mut game = before_same_step_fall(seed, setup);
    game.advance(&[idle(); 3]);
    assert_eq!(game.contender_view(0).eliminated_at, 1);
    assert_eq!(game.contender_view(1).eliminated_at, 1);
    game
}

// Départage (1) : le joueur qui a quitté la plateforme le plus tard est devant ; aucun tirage.
#[test]
fn a_tie_goes_first_to_who_left_the_platform_last() {
    for (left, ranking) in [([50, 80], [3, 2, 1]), ([80, 50], [2, 3, 1])] {
        for pushes in [[0, 0], [5, 0], [0, 5]] {
            let start = steady(3, 21).rng;
            let game = same_step_fall(21, |c| {
                (c[0].left_platform_at, c[1].left_platform_at) = (left[0], left[1]);
                (c[0].pushes, c[1].pushes) = (pushes[0], pushes[1]);
            });
            assert_eq!(game.ranking(), ranking.to_vec(), "{left:?} {pushes:?}");
            assert_eq!(game.rng, start, "no draw without a tie");
        }
    }
}

// Départage (2) : à sortie égale, le plus de poussées est devant ; aucun tirage.
#[test]
fn then_to_more_pushes() {
    for (pushes, ranking) in [([2, 1], [2, 3, 1]), ([1, 2], [3, 2, 1])] {
        let start = steady(3, 22).rng;
        let game = same_step_fall(22, |c| {
            (c[0].left_platform_at, c[1].left_platform_at) = (70, 70);
            (c[0].pushes, c[1].pushes) = (pushes[0], pushes[1]);
        });
        assert_eq!(game.ranking(), ranking.to_vec(), "{pushes:?}");
        assert_eq!(game.rng, start);
    }
}

// Départage (3) : à sortie et poussées égales, le tirage de la partie, identique sur toutes les
// machines (même graine, même classement), consommé seulement pour l'égalité ; les deux ordres
// arrivent selon la graine.
#[test]
fn then_to_the_draw_of_the_game() {
    let mut orders = [0; 2];
    for seed in 0..64 {
        let tie = |c: &mut [Contender]| {
            (c[0].left_platform_at, c[1].left_platform_at) = (70, 70);
            (c[0].pushes, c[1].pushes) = (1, 1);
        };
        let game = same_step_fall(seed, tie);
        let again = same_step_fall(seed, tie);
        assert_eq!(game.ranking(), again.ranking());
        assert_eq!(game, again);
        // Rollback through the draw: a copy taken before the step of the falls, the game played
        // on with other inputs (nobody falls: they jump), then the copy loaded again and the same
        // empty inputs played: the state, the ranking and the draw of the game played at once.
        let saved = before_same_step_fall(seed, tie);
        let mut live = saved.clone();
        live.advance(&[with_jump(R, PRESS); 3]);
        assert_eq!(live.contender_view(0).eliminated_at, 0);
        assert_ne!(live, game);
        live.clone_from(&saved);
        live.advance(&[idle(); 3]);
        assert_eq!(live, game);
        assert_eq!(live.ranking(), game.ranking());
        assert_eq!(live.rng, game.rng);
        let ranking = game.ranking();
        assert!(ranking == [2, 3, 1] || ranking == [3, 2, 1], "{ranking:?}");
        let mut rng = steady(3, seed).rng;
        let swapped = rng.below(2) == 0;
        assert_eq!(game.rng, rng, "exactly one draw for a tie of two");
        assert_eq!(ranking == [2, 3, 1], !swapped, "seed {seed}");
        orders[usize::from(ranking[0] == 2)] += 1;
    }
    assert!(orders[0] > 0 && orders[1] > 0, "{orders:?}");
}

/// `players` players placed in the middle, then the slots of `falls` about to fall at step 1,
/// each with its (last exit, pushes); step 1 played with empty inputs. Returns the game and the
/// draw as it was before step 1.
fn fall_together(players: usize, seed: u64, falls: &[(usize, u32, u8)]) -> (LastStand, Rng) {
    let mut game = steady(players, seed);
    for &(slot, left, pushes) in falls {
        above_the_line(&mut game, slot, FIRST_FALL);
        game.players[slot].left_platform_at = left;
        game.players[slot].pushes = pushes;
    }
    let before = game.rng.clone();
    game.advance(&vec![idle(); players]);
    for &(slot, _, _) in falls {
        assert_eq!(game.contender_view(slot).eliminated_at, 1);
    }
    (game, before)
}

/// `rng` after `draws` draws.
fn drawn(mut rng: Rng, draws: u32) -> Rng {
    for _ in 0..draws {
        rng.next_u64();
    }
    rng
}

// Départage par tirage de trois joueurs à égalité totale (4 joueurs, 3 tombent au même pas) :
// Fisher-Yates sur 3, donc 2 tirages exactement ; places 2 à 4 sans égalité ; résultat figé
// pour la graine 7 ; les 6 ordres arrivent selon la graine.
#[test]
fn a_tie_of_three_is_drawn_with_two_draws() {
    let tied = [(0, 70, 1), (1, 70, 1), (2, 70, 1)];
    let mut orders = Vec::new();
    for seed in 0..64 {
        let (game, before) = fall_together(4, seed, &tied);
        assert_eq!(game.rng, drawn(before, 2), "seed {seed}");
        let ranking = game.ranking();
        assert_eq!(ranking[3], 1);
        let mut places = ranking[..3].to_vec();
        places.sort_unstable();
        assert_eq!(places, vec![2, 3, 4]);
        if !orders.contains(&ranking) {
            orders.push(ranking);
        }
    }
    assert_eq!(orders.len(), 6, "{orders:?}");
    let (game, _) = fall_together(4, 7, &tied);
    assert_eq!(game.ranking(), FROZEN_TIE_OF_THREE);
}

/// Ranking of `a_tie_of_three_is_drawn_with_two_draws` for the seed 7.
const FROZEN_TIE_OF_THREE: [u8; 4] = [3, 4, 2, 1];

// Deux groupes à égalité dans le même pas (5 joueurs) : les deux qui ont quitté la plateforme au
// pas 80 prennent les places 2 et 3, les deux du pas 50 les places 4 et 5 ; un tirage par groupe,
// donc 2 tirages ; résultat figé pour la graine 7.
#[test]
fn two_tied_groups_at_the_same_step_draw_once_each() {
    let falls = [(0, 50, 2), (1, 80, 2), (2, 50, 2), (3, 80, 2)];
    let mut orders = Vec::new();
    for seed in 0..64 {
        let (game, before) = fall_together(5, seed, &falls);
        assert_eq!(game.rng, drawn(before, 2), "seed {seed}");
        let ranking = game.ranking();
        assert_eq!(ranking[4], 1);
        let mut late = [ranking[1], ranking[3]];
        late.sort_unstable();
        assert_eq!(late, [2, 3], "seed {seed}");
        let mut early = [ranking[0], ranking[2]];
        early.sort_unstable();
        assert_eq!(early, [4, 5], "seed {seed}");
        if !orders.contains(&ranking) {
            orders.push(ranking);
        }
    }
    assert_eq!(orders.len(), 4, "{orders:?}");
    let (game, _) = fall_together(5, 7, &falls);
    assert_eq!(game.ranking(), FROZEN_TWO_GROUPS);
}

/// Ranking of `two_tied_groups_at_the_same_step_draw_once_each` for the seed 7.
const FROZEN_TWO_GROUPS: [u8; 5] = [5, 3, 4, 2, 1];

// Les deux derniers tombent au même pas : la manche finit, le départage donne le premier.
// Tous tombés au même pas : les places 1 à N, sans égalité.
#[test]
fn the_last_ones_falling_together_are_ranked_too() {
    let mut game = steady(2, 5);
    above_the_line(&mut game, 0, FIRST_FALL);
    above_the_line(&mut game, 1, FIRST_FALL);
    game.players[0].left_platform_at = 9;
    game.players[1].left_platform_at = 8;
    game.advance(&[idle(); 2]);
    assert_eq!(game.round_view().over_at, 1);
    assert_eq!(game.round_view().in_play, 0);
    assert_eq!(game.ranking(), vec![1, 2]);

    for seed in 0..16 {
        let mut game = steady(8, seed);
        for slot in 0..8 {
            above_the_line(&mut game, slot, FIRST_FALL);
        }
        game.advance(&[idle(); 8]);
        let mut ranking = game.ranking();
        ranking.sort_unstable();
        assert_eq!(ranking, (1..=8).collect::<Vec<u8>>(), "seed {seed}");
    }
}

// Le pas de la dernière sortie de la plateforme est gardé dans l'état : un saut quitte la
// plateforme, l'atterrissage n'efface rien, la sortie suivante le remplace.
#[test]
fn the_last_exit_of_the_platform_is_kept() {
    let mut game = steady(2, 5);
    idle_until(&mut game, 10);
    game.advance(&first(&game, with_jump(N, PRESS)));
    assert_eq!(game.contender_view(0).left_platform_at, 10);
    let mut t = 10;
    while !body(&game, 0).on_ground {
        game.advance(&first(&game, idle()));
        t += 1;
        assert!(t < 100);
    }
    assert_eq!(game.contender_view(0).left_platform_at, 10);
    idle_until(&mut game, 80);
    game.advance(&first(&game, with_jump(N, PRESS)));
    assert_eq!(game.contender_view(0).left_platform_at, 80);
    assert_eq!(game.contender_view(1).left_platform_at, 0);
}

// Après la fin de la manche, seul le pas avance : corps, plateforme, horloge et classement
// figés, entrées ignorées.
#[test]
fn after_the_end_only_the_step_goes_on() {
    let mut game = steady(2, 5);
    idle_until(&mut game, 590);
    above_the_line(&mut game, 0, FIRST_FALL);
    game.advance(&[idle(); 2]);
    assert_eq!(game.round_view().over_at, 590);
    let (platform, round, ranking) = (game.platform_view(), game.round_view(), game.ranking());
    assert_eq!(platform.change_at, 0, "no announcement after the end");
    assert_eq!(round.steps_left, 4200 - 590);
    let bodies: Vec<PlayerState> = game.players.iter().map(|c| c.body.clone()).collect();
    for _ in 0..700 {
        game.advance(&[with_jump(R, PRESS); 2]);
    }
    assert_eq!(game.step(), 1290);
    assert_eq!(game.platform_view(), platform);
    assert_eq!(game.round_view(), round);
    assert_eq!(game.ranking(), ranking);
    for (c, b) in game.players.iter().zip(&bodies) {
        assert_eq!(c.body, b.clone_with_prev(c.body.pos));
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 20 : taille, somme de tout l'état, déterminisme.

#[test]
fn state_with_8_players_fits_in_4096_bytes() {
    let game = LastStand::new(8, 1);
    let size = size_of::<LastStand>() + game.players.capacity() * size_of::<Contender>();
    std::println!(
        "LastStand at 8 players: {size} bytes ({} + 8 × Contender {} bytes, PlayerState {} bytes)",
        size_of::<LastStand>(),
        size_of::<Contender>(),
        size_of::<PlayerState>()
    );
    assert!(size <= 4096, "state is {size} bytes");
}

// Changer un seul champ de `LastStand`, de `Contender` ou du corps change la somme (ADR 0006,
// test 6).
#[test]
fn every_field_changes_the_checksum() {
    let mut base = LastStand::new(3, 5);
    for _ in 0..30 {
        base.advance(&[go(R), with_jump(L, PRESS), idle()]);
    }
    let base_sum = base.checksum();

    // Un champ ajouté ne compile plus ici tant qu'il n'a pas sa ligne plus bas.
    let LastStand {
        step: _,
        rng: _,
        players: _,
        over_at: _,
        arena: _,
    } = &base;
    let Contender {
        body: _,
        eliminated_at: _,
        left_platform_at: _,
        pushes: _,
        place: _,
        action: _,
        action_since: _,
        action_end: _,
        strike: _,
        held_steps: _,
        struck: _,
        knocked_left: _,
        hit_at: _,
        hit_by: _,
        parried_at: _,
        ledge_since: _,
        ledge_used: _,
    } = &base.players[0];
    let PlayerState {
        prev_pos: _,
        pos: _,
        vel: _,
        pose_since: _,
        landed_at: _,
        dash_refused_at: _,
        dash_early_at: _,
        facing: _,
        pose: _,
        dash_dir: _,
        dash_cooldown: _,
        rem_x: _,
        rem_y: _,
        on_ground: _,
        wall_left: _,
        wall_right: _,
        on_ceiling: _,
        coyote_left: _,
        buffer_left: _,
        apex_left: _,
        double_jump_ready: _,
        dash_left: _,
        sliding: _,
        low_box: _,
        slide_left: _,
        real_slide: _,
        down_since_landing: _,
        slide_cooldown: _,
        wall_jump_left: _,
        hanging: _,
        hang_left: _,
    } = &base.players[0].body;

    let game_changes: Vec<Change<LastStand>> = vec![
        ("step", |g| g.step += 1),
        ("rng", |g| g.rng = Rng::from_seed(8)),
        ("players (one more)", |g| {
            let extra = g.players[0].clone();
            g.players.push(extra);
        }),
        ("arena", |g| g.arena = LastStandArenaId::HangingRoof),
        ("over_at", |g| g.over_at += 1),
        ("over_at high byte", |g| g.over_at += 1 << 24),
    ];
    let contender_changes: Vec<Change<Contender>> = vec![
        ("eliminated_at", |c| c.eliminated_at += 1),
        ("eliminated_at high byte", |c| c.eliminated_at += 1 << 24),
        ("left_platform_at", |c| c.left_platform_at += 1),
        ("left_platform_at high byte", |c| {
            c.left_platform_at += 1 << 24;
        }),
        ("pushes", |c| c.pushes += 1),
        ("place", |c| c.place += 1),
        ("action", |c| {
            c.action = if c.action == ContenderAction::Recovery {
                ContenderAction::Active
            } else {
                ContenderAction::Recovery
            };
        }),
        ("action Parry", |c| {
            c.action = if c.action == ContenderAction::Parry {
                ContenderAction::ParryMissed
            } else {
                ContenderAction::Parry
            };
        }),
        ("action ParryMissed", |c| {
            c.action = if c.action == ContenderAction::ParryMissed {
                ContenderAction::Parry
            } else {
                ContenderAction::ParryMissed
            };
        }),
        ("action Charging", |c| {
            c.action = if c.action == ContenderAction::Charging {
                ContenderAction::Preparation
            } else {
                ContenderAction::Charging
            };
        }),
        ("action_since", |c| c.action_since += 1),
        ("action_since high byte", |c| c.action_since += 1 << 24),
        ("action_end", |c| c.action_end += 1),
        ("action_end high byte", |c| c.action_end += 1 << 24),
        ("strike", |c| {
            c.strike = if c.strike == Strike::Up {
                Strike::Down
            } else {
                Strike::Up
            };
        }),
        ("held_steps", |c| c.held_steps += 1),
        ("held_steps high byte", |c| c.held_steps += 1 << 24),
        ("struck", |c| c.struck ^= 1 << 7),
        ("knocked_left", |c| c.knocked_left += 1),
        ("hit_at", |c| c.hit_at += 1),
        ("hit_at high byte", |c| c.hit_at += 1 << 24),
        ("hit_by", |c| c.hit_by ^= 1 << 7),
        ("parried_at", |c| c.parried_at += 1),
        ("parried_at high byte", |c| c.parried_at += 1 << 24),
        ("ledge_since", |c| c.ledge_since += 1),
        ("ledge_since high byte", |c| c.ledge_since += 1 << 24),
        ("ledge_used", |c| c.ledge_used = !c.ledge_used),
    ];
    let body_changes: Vec<Change<PlayerState>> = vec![
        ("prev_pos.x", |p| p.prev_pos.x += 1),
        ("prev_pos.y", |p| p.prev_pos.y += 1),
        ("pos.x", |p| p.pos.x += 1),
        ("pos.y", |p| p.pos.y += 1),
        ("vel.x", |p| p.vel.x += 1),
        ("vel.y", |p| p.vel.y += 1),
        ("pose_since", |p| p.pose_since += 1),
        ("landed_at", |p| p.landed_at += 1),
        ("dash_refused_at", |p| p.dash_refused_at += 1),
        ("dash_early_at", |p| p.dash_early_at += 1),
        ("facing", |p| {
            p.facing = match p.facing {
                Facing::Left => Facing::Right,
                Facing::Right => Facing::Left,
            };
        }),
        ("pose", |p| p.pose = Pose::Ceiling),
        ("dash_dir.horizontal", |p| {
            p.dash_dir.horizontal = if p.dash_dir.horizontal == N { L } else { N };
        }),
        ("dash_dir.vertical", |p| {
            p.dash_dir.vertical = if p.dash_dir.vertical == Vertical::Up {
                Vertical::None
            } else {
                Vertical::Up
            };
        }),
        ("dash_cooldown", |p| p.dash_cooldown += 1),
        ("rem_x", |p| p.rem_x = (p.rem_x + 1) % 120),
        ("rem_y", |p| p.rem_y = (p.rem_y + 1) % 120),
        ("on_ground", |p| p.on_ground = !p.on_ground),
        ("wall_left", |p| p.wall_left = !p.wall_left),
        ("wall_right", |p| p.wall_right = !p.wall_right),
        ("on_ceiling", |p| p.on_ceiling = !p.on_ceiling),
        ("coyote_left", |p| p.coyote_left += 1),
        ("buffer_left", |p| p.buffer_left += 1),
        ("apex_left", |p| p.apex_left += 1),
        ("double_jump_ready", |p| {
            p.double_jump_ready = !p.double_jump_ready;
        }),
        ("dash_left", |p| p.dash_left += 1),
        ("sliding", |p| p.sliding = !p.sliding),
        ("low_box", |p| p.low_box = !p.low_box),
        ("slide_left", |p| p.slide_left += 1),
        ("real_slide", |p| p.real_slide = !p.real_slide),
        ("down_since_landing", |p| {
            p.down_since_landing = !p.down_since_landing;
        }),
        ("slide_cooldown", |p| p.slide_cooldown += 1),
        ("wall_jump_left", |p| p.wall_jump_left += 1),
        ("hanging", |p| p.hanging = !p.hanging),
        ("hang_left", |p| p.hang_left -= 1),
    ];

    for (name, change) in game_changes {
        let mut game = base.clone();
        change(&mut game);
        assert_ne!(game.checksum(), base_sum, "LastStand::{name}");
    }
    for slot in 0..3 {
        for (name, change) in &contender_changes {
            let mut game = base.clone();
            change(&mut game.players[slot]);
            assert_ne!(game.checksum(), base_sum, "players[{slot}].{name}");
        }
        for (name, change) in &body_changes {
            let mut game = base.clone();
            change(&mut game.players[slot].body);
            assert_ne!(game.checksum(), base_sum, "players[{slot}].body.{name}");
        }
    }
    // Swapping two players changes the sum: the slots are written in order.
    let mut swapped = base.clone();
    swapped.players.swap(0, 1);
    assert_ne!(swapped.checksum(), base_sum);
}

// La somme suit l'ordre de l'ADR 0002 : pas, tirage, longueur du `Vec` puis joueurs par
// emplacement (corps puis champs du Last Stand), puis le reste du jeu, en petit-boutiste.
#[test]
fn checksum_follows_the_order_of_adr_0002() {
    let mut game = LastStand::new(3, 5);
    game.advance(&[go(R), idle(), go(L)]);
    game.players[1].eliminated_at = 0x0102_0304;
    game.players[2].left_platform_at = 0x0a0b_0c0d;
    game.players[0].pushes = 7;
    game.players[2].place = 3;
    game.players[0].action = ContenderAction::Recovery;
    game.players[1].action_since = 0x1112_1314;
    game.players[2].action_end = 0x2122_2324;
    game.players[0].strike = Strike::Down;
    game.players[2].held_steps = 0x6162_6364;
    game.players[1].struck = 0b101;
    game.players[2].knocked_left = 17;
    game.players[0].hit_at = 0x3132_3334;
    game.players[1].hit_by = 0b100;
    game.players[2].parried_at = 0x4142_4344;
    game.players[0].ledge_since = 0x5152_5354;
    game.players[1].ledge_used = true;
    game.over_at = 0x0506_0708;
    let mut sum = Checksum::new();
    sum.write_u32(game.step);
    game.rng.write_to(&mut sum);
    sum.write_u8(3);
    for _ in 0..3 {
        sum.write_u8(0);
    }
    for c in &game.players {
        c.body.write_to(&mut sum);
        sum.write_u32(c.eliminated_at);
        sum.write_u32(c.left_platform_at);
        sum.write_u8(c.pushes);
        sum.write_u8(c.place);
        sum.write_u8(c.action as u8);
        sum.write_u32(c.action_since);
        sum.write_u32(c.action_end);
        sum.write_u8(c.strike as u8);
        sum.write_u32(c.held_steps);
        sum.write_u8(c.struck);
        sum.write_u8(c.knocked_left);
        sum.write_u32(c.hit_at);
        sum.write_u8(c.hit_by);
        sum.write_u32(c.parried_at);
        sum.write_u32(c.ledge_since);
        sum.write_u8(u8::from(c.ledge_used));
    }
    for b in [0x08, 0x07, 0x06, 0x05] {
        sum.write_u8(b);
    }
    assert_eq!(game.checksum(), sum.finish());
}

/// Inputs drawn from `rng`: a direction kept for a while, jump held, buttons tapped now and
/// then, so that every move of the kit happens.
fn draw_input(rng: &mut Rng, last: StepInput) -> StepInput {
    let mut input = last;
    input.jump.pressed = false;
    input.action.pressed = false;
    input.defense.pressed = false;
    input.parry = Button::default();
    if rng.below(20) == 0 {
        input.direction.horizontal = [N, L, R, N][rng.below(4) as usize];
    }
    if rng.below(40) == 0 {
        input.direction.vertical = VERTICALS[rng.below(3) as usize];
    }
    if rng.below(8) == 0 {
        let down = !input.jump.held;
        input.jump = Button {
            pressed: down || rng.below(4) == 0,
            held: down,
        };
    }
    if rng.below(30) == 0 {
        input.jump.pressed = true;
    }
    input.action.pressed = rng.below(35) == 0;
    input.defense.pressed = rng.below(25) == 0;
    if rng.below(25) == 0 {
        input.parry = PRESS;
    }
    input
}

/// Odds, one in so many steps, that a player turns towards the middle of the platform: enough
/// for the rounds to cross several steps of the shrinking, not so much that nobody falls.
const BACK_ODDS: u32 = 15;

/// Plays `steps` steps of inputs drawn from `rng`, each one following `last`; checksum after
/// each step. The draw reads the game: now and then, a player turns towards the middle.
fn drawn_run(game: &mut LastStand, rng: &mut Rng, last: &mut [StepInput], steps: u32) -> Vec<u64> {
    let mut sums = Vec::new();
    for _ in 0..steps {
        for (slot, input) in last.iter_mut().enumerate() {
            *input = draw_input(rng, *input);
            if rng.below(BACK_ODDS) == 0 {
                input.direction.horizontal = match body(game, slot).pos.x.cmp(&MIDDLE_X) {
                    core::cmp::Ordering::Less => R,
                    core::cmp::Ordering::Greater => L,
                    core::cmp::Ordering::Equal => N,
                };
            }
        }
        game.advance(last);
        sums.push(game.checksum());
    }
    sums
}

/// Step after which the drawn runs are copied: the round is still going on, before the first
/// step of the shrinking (600) and before eliminations that the runs go through.
const SAVE_AT: u32 = 300;

/// Length of the drawn runs.
const DRAWN_STEPS: u32 = 3600;

// Déterminisme (critère 20) : à 2, 3, 5 et 8 joueurs, deux exécutions de 3 600 pas d'entrées
// tirées donnent les mêmes sommes à chaque pas et le même état ; une copie prise au pas 300
// (sauvegarde), manche en cours, reprend à l'identique ; une autre graine de partie donne
// d'autres sommes. Après la copie, chaque partie traverse au moins un palier et une
// élimination : la reprise passe par eux. Rien n'exige que la partie finisse.
#[test]
fn drawn_runs_are_deterministic_at_2_3_5_and_8_players() {
    for players in [2, 3, 5, 8] {
        let run = |seed: u64| {
            let mut game = LastStand::new(players, seed);
            let mut rng = Rng::from_seed(77 + u64::try_from(players).unwrap());
            let mut last = vec![StepInput::default(); players];
            let first = drawn_run(&mut game, &mut rng, &mut last, SAVE_AT);
            let saved = (game.clone(), rng.clone(), last.clone());
            let second = drawn_run(&mut game, &mut rng, &mut last, DRAWN_STEPS - SAVE_AT);
            (first, second, saved, game)
        };
        let (a1, a2, saved, end) = run(5);
        let (b1, b2, _, other_end) = run(5);
        assert_eq!(a1.len() + a2.len(), 3600);
        assert_eq!(a1, b1, "{players} players");
        assert_eq!(a2, b2, "{players} players");
        assert_eq!(end, other_end);
        assert_eq!(saved.0.round_view().over_at, 0, "the copy is taken in play");
        let (mut game, mut rng, mut last) = saved.clone();
        assert_eq!(
            drawn_run(&mut game, &mut rng, &mut last, DRAWN_STEPS - SAVE_AT),
            a2
        );
        assert_eq!(game, end);
        let (c1, c2, _, _) = run(6);
        assert_ne!((a1, a2), (c1, c2), "{players} players");

        // What the resumed part goes through: a step of the shrinking with the round still
        // going on, and an elimination.
        let round = end.round_view();
        let out_after: Vec<u32> = (0..players)
            .map(|s| end.contender_view(s).eliminated_at)
            .filter(|&at| at > SAVE_AT)
            .collect();
        std::println!(
            "{players} players: over at step {}, eliminated after the copy at {out_after:?}",
            round.over_at
        );
        assert!(
            round.over_at == 0 || round.over_at > 600,
            "{players} players: the round is in play at step 600"
        );
        assert!(
            !out_after.is_empty(),
            "{players} players: an elimination after the copy"
        );
        if round.over_at != 0 {
            assert!(round.over_at > SAVE_AT);
            let mut ranking = end.ranking();
            ranking.sort_unstable();
            assert_eq!(
                ranking,
                (1..=u8::try_from(players).unwrap()).collect::<Vec<u8>>()
            );
        }
    }
}

mod active;
mod arenas;
mod bot;
mod charge;
mod ledge;
mod parry;
mod parry_facing;
mod strikes;
