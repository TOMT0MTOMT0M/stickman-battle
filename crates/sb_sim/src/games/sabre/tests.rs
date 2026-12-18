//! Tests de la tâche 1b de la spec 003 (critères 4 à 9 et cas limites de la simulation). Numéros
//! de pas de la convention : neutre aux pas 1 à 24, combat à partir du pas 25 ; dash déclenché au
//! pas 100, dash aux pas 100 à 108, temps mort aux pas 109 à 114 ; dash-saut qui finit le dash au
//! pas 104, temps mort aux pas 105 à 110.

extern crate std;

use alloc::vec;
use alloc::vec::Vec;
use core::mem::size_of;

use super::*;
use crate::input::{Direction, Vertical};
use crate::movement::{DASH_STEPS, RUN_SPEED, WALL_JUMP_STEPS};
use crate::player::Pose;

const PX: i32 = UNITS_PER_PIXEL;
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

/// Field name and the edit that changes only this field.
type Change<T> = (&'static str, fn(&mut T));

fn idle() -> StepInput {
    StepInput::default()
}

fn go(horizontal: Horizontal, vertical: Vertical) -> StepInput {
    StepInput {
        direction: Direction {
            horizontal,
            vertical,
        },
        ..StepInput::default()
    }
}

fn with_jump(horizontal: Horizontal, jump: Button) -> StepInput {
    StepInput {
        jump,
        ..go(horizontal, Vertical::None)
    }
}

/// Defense pressed with this direction.
fn defense(horizontal: Horizontal, vertical: Vertical) -> StepInput {
    StepInput {
        defense: PRESS,
        ..go(horizontal, vertical)
    }
}

/// Everything at once, towards `h`: whatever reaches the kit changes the state.
fn wild(h: Horizontal) -> StepInput {
    StepInput {
        direction: Direction {
            horizontal: h,
            vertical: Vertical::Up,
        },
        jump: PRESS,
        action: PRESS,
        defense: PRESS,
    }
}

/// Plays one step, `input` for slot 0, the empty input for slot 1; the body of slot 0 after it.
fn adv(game: &mut Sabre, input: StepInput) -> PlayerState {
    game.advance(&[input, idle()]);
    game.fighters[0].body.clone()
}

/// Empty inputs until `next` is the next step to play.
fn idle_until(game: &mut Sabre, next: u32) {
    while game.step() + 1 < next {
        game.advance(&[idle(); 2]);
    }
    assert_eq!(game.step() + 1, next);
}

/// A new game whose next step is `next`, in the fighting phase (`next` >= 25).
fn fighting_at(next: u32) -> Sabre {
    assert!(next >= 25);
    let mut game = Sabre::new(2, 7);
    idle_until(&mut game, next);
    game
}

fn body(game: &Sabre, slot: usize) -> &PlayerState {
    &game.fighters[slot].body
}

// ---------------------------------------------------------------------------------------------
// Critère 4 : création, contrat, vues.

#[test]
fn creation_follows_the_contract_and_the_views_of_adr_0009() {
    let game = Sabre::new(2, 9);
    assert_eq!(Sabre::PLAYERS, 2);
    assert_eq!(game.step(), 0);
    assert!(game.ranking().is_empty());
    assert!(core::ptr::eq(game.arena(), ArenaId::Sabre.data()));
    assert_eq!(
        game.match_view(),
        MatchView {
            phase: MatchPhase::Neutral,
            phase_since: 1,
            round: 1,
            round_steps_left: 2700,
            sudden_death: false,
            last_round_winner: 255,
        }
    );
    for slot in 0..2 {
        assert_eq!(
            game.fighter_view(slot),
            FighterView {
                guard: Guard::High,
                action: FighterAction::Neutral,
                action_since: 0,
                attack_level: Guard::High,
                touches_left: 3,
                rounds_won: 0,
                hit_at: 0,
                blocked_at: 0,
                parried_at: 0,
                clashed_at: 0,
                dash_rest_left: 0,
                dash_cooldown_max: 60,
            }
        );
        assert_eq!(game.player_view(slot), body(&game, slot).view());
    }
    let copy = game.clone();
    assert_eq!(copy, game);
    assert_eq!(copy.checksum(), game.checksum());
}

#[test]
#[should_panic(expected = "the sabre duel takes 2 players, got 1")]
fn one_player_panics() {
    let _ = Sabre::new(1, 0);
}

#[test]
#[should_panic(expected = "the sabre duel takes 2 players, got 3")]
fn three_players_panic() {
    let _ = Sabre::new(3, 0);
}

#[test]
#[should_panic(expected = "the sabre duel takes 2 players, got 0")]
fn zero_players_panic() {
    let _ = Sabre::new(0, 0);
}

// Cas limite : `Sabre` avancé avec un nombre d'entrées différent de 2.
#[test]
#[should_panic(expected = "one input per player is required")]
fn one_input_panics() {
    Sabre::new(2, 0).advance(&[idle()]);
}

#[test]
#[should_panic(expected = "one input per player is required")]
fn three_inputs_panic() {
    Sabre::new(2, 0).advance(&[idle(); 3]);
}

#[test]
#[should_panic(expected = "index out of bounds")]
fn fighter_view_of_slot_2_panics() {
    let _ = Sabre::new(2, 0).fighter_view(2);
}

#[test]
#[should_panic(expected = "index out of bounds")]
fn player_view_of_slot_2_panics() {
    let _ = Sabre::new(2, 0).player_view(2);
}

// Numéros des énumérations, un par un : ils ne changent plus (ADR 0009).
#[test]
fn enum_numbers_are_those_of_adr_0009() {
    assert_eq!(Guard::High as u8, 0);
    assert_eq!(Guard::Low as u8, 1);
    assert_eq!(FighterAction::Neutral as u8, 0);
    assert_eq!(FighterAction::Preparation as u8, 1);
    assert_eq!(FighterAction::Active as u8, 2);
    assert_eq!(FighterAction::Recovery as u8, 3);
    assert_eq!(FighterAction::Parry as u8, 4);
    assert_eq!(FighterAction::ParryMissed as u8, 5);
    assert_eq!(FighterAction::Disarmed as u8, 6);
    assert_eq!(MatchPhase::Fighting as u8, 0);
    assert_eq!(MatchPhase::HitStop as u8, 1);
    assert_eq!(MatchPhase::Neutral as u8, 2);
    assert_eq!(MatchPhase::Over as u8, 3);
}

// ---------------------------------------------------------------------------------------------
// Critère 5 : places de départ et regards.

#[test]
fn fighters_start_400_px_apart_facing_each_other() {
    let arena = ArenaId::Sabre.data();
    let inner_left = arena.solids[0].max.x;
    assert_eq!(inner_left, 16 * PX);
    let mut game = Sabre::new(2, 0);
    for t in 0..=25 {
        if t > 0 {
            game.advance(&[idle(); 2]);
        }
        for (slot, x_px, from_wall_px, facing) in
            [(0, 456, 440, Facing::Right), (1, 856, 840, Facing::Left)]
        {
            let v = game.player_view(slot);
            let pos = Vec2 {
                x: x_px * PX,
                y: 616 * PX,
            };
            assert_eq!((v.pos, v.prev_pos), (pos, pos), "slot {slot} step {t}");
            assert_eq!(v.pos.x - inner_left, from_wall_px * PX);
            assert_eq!(v.facing, facing, "slot {slot} step {t}");
            assert_eq!((v.pose, v.vel), (Pose::Idle, Vec2::default()));
            assert_eq!(v.dash_cooldown, 0);
            assert!(body(&game, slot).on_ground, "slot {slot} step {t}");
        }
        assert_eq!(
            game.player_view(1).pos.x - game.player_view(0).pos.x,
            400 * PX
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Début du match : neutre aux pas 1 à 24, combat à partir du pas 25 ; hors du combat, le kit ne
// tourne pas, les entrées sont ignorées et `prev_pos = pos`.

#[test]
fn the_match_starts_with_24_neutral_images() {
    for h in [L, R] {
        let mut quiet = Sabre::new(2, 3);
        let mut busy = Sabre::new(2, 3);
        for t in 1..=24 {
            quiet.advance(&[idle(); 2]);
            busy.advance(&[wild(h), wild(h)]);
            assert_eq!(busy, quiet, "step {t}");
            let m = busy.match_view();
            assert_eq!((m.phase, m.phase_since), (MatchPhase::Neutral, 1), "{t}");
        }
        // Step 25: fighting, the inputs reach the kit.
        quiet.advance(&[idle(); 2]);
        busy.advance(&[wild(h), wild(h)]);
        let m = busy.match_view();
        assert_eq!((m.phase, m.phase_since), (MatchPhase::Fighting, 25));
        assert_eq!(quiet.match_view(), m);
        for slot in 0..2 {
            let p = body(&busy, slot);
            assert_eq!(p.dash_cooldown, 59, "{h:?} slot {slot}: a dash started");
            assert_ne!(p, body(&quiet, slot));
        }
        // Nothing else moved: neutral values of the tasks to come.
        assert_eq!(m.round_steps_left, 2700);
        assert!(busy.ranking().is_empty());
    }
}

// Hors du combat, chaque joueur a `prev_pos = pos`, même placé à la main autrement.
#[test]
fn outside_fighting_prev_pos_is_pos() {
    let mut game = Sabre::new(2, 0);
    idle_until(&mut game, 10);
    for fighter in &mut game.fighters {
        fighter.body.prev_pos = Vec2 { x: 1, y: 2 };
    }
    let before = game.clone();
    game.advance(&[wild(R), wild(L)]);
    for slot in 0..2 {
        let (p, b) = (body(&game, slot), body(&before, slot));
        assert_eq!((p.prev_pos, p.pos), (b.pos, b.pos));
    }
    // HitStop and Over too (tasks 2 and 4 enter them).
    for phase in [MatchPhase::HitStop, MatchPhase::Over] {
        let mut game = fighting_at(100);
        game.phase = phase;
        game.phase_since = 99;
        game.fighters[0].body.prev_pos = Vec2 { x: 5, y: 5 };
        let before = game.clone();
        game.advance(&[wild(R), wild(L)]);
        assert_eq!(game.match_view().phase, phase);
        assert_eq!(game.step(), 100);
        let p = body(&game, 0);
        assert_eq!(
            (p.prev_pos, p.pos),
            (body(&before, 0).pos, body(&before, 0).pos)
        );
        let mut expected = before.clone();
        expected.step = 100;
        expected.fighters[0].body.prev_pos = body(&before, 0).pos;
        assert_eq!(game, expected, "{phase:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 6 : le kit complet, avec une recharge du dash de 60 images.

#[test]
fn dash_cooldown_is_60_images() {
    for (first, second) in [(R, L), (L, R)] {
        let mut game = fighting_at(100);
        let p = adv(&mut game, defense(first, Vertical::None));
        assert_eq!((p.pose, p.pose_since), (Pose::Dash, 100));
        assert_eq!(p.dash_cooldown, 59);
        idle_until(&mut game, 159);
        assert_eq!(body(&game, 0).dash_cooldown, 1);
        // Refused by the kit at step 159, accepted at step 160.
        let p = adv(&mut game, defense(second, Vertical::None));
        assert_eq!(p.dash_early_at, 159);
        assert_ne!(p.pose, Pose::Dash);
        assert_eq!(p.dash_cooldown, 0);
        let p = adv(&mut game, defense(second, Vertical::None));
        assert_eq!((p.pose, p.pose_since), (Pose::Dash, 160));
        assert_eq!(p.dash_dir.horizontal, second);
        assert_eq!(p.dash_cooldown, 59);
        assert_eq!(game.fighter_view(0).dash_cooldown_max, 60);
    }
}

#[test]
fn run_jump_and_ground_slide_work() {
    for (h, s) in [(R, 1), (L, -1)] {
        let mut game = fighting_at(25);
        let start_x = body(&game, 0).pos.x;
        for _ in 0..30 {
            adv(&mut game, go(h, Vertical::None));
        }
        let p = body(&game, 0).clone();
        assert_eq!((p.pose, p.vel.x), (Pose::Run, s * RUN_SPEED), "{h:?}");
        assert!((p.pos.x - start_x) * s > 0);
        // Ground slide (H: it stays in the sabre duel).
        let p = adv(&mut game, go(h, Vertical::Down));
        assert_eq!(p.pose, Pose::Slide, "{h:?}");
        assert!(p.low_box && p.sliding);
        // Jump.
        let mut game = fighting_at(25);
        let p = adv(&mut game, with_jump(N, PRESS));
        assert_eq!(p.pose, Pose::Jump);
        assert!(p.vel.y < 0 && !p.on_ground);
    }
}

/// A ground jump at the next step, held to the apex: returns when the next step begins without
/// rising.
fn jump_to_apex(game: &mut Sabre, h: Horizontal) {
    assert_eq!(adv(game, with_jump(h, PRESS)).pose, Pose::Jump);
    while body(game, 0).vel.y < 0 {
        adv(game, with_jump(h, HOLD));
    }
}

/// Slot 0 walked towards `h` until it stands against the wall on that side.
fn at_the_wall(h: Horizontal) -> Sabre {
    let mut game = fighting_at(25);
    while !(body(&game, 0).wall_left || body(&game, 0).wall_right) {
        adv(&mut game, go(h, Vertical::None));
        assert!(game.step() < 200, "never reached the wall");
    }
    game
}

#[test]
fn wall_jump_and_hang_work() {
    for (h, away, s) in [(L, R, 1), (R, L, -1)] {
        let mut game = at_the_wall(h);
        jump_to_apex(&mut game, h);
        let w = game.step() + 1;
        let p = adv(&mut game, with_jump(h, PRESS));
        assert_eq!((p.pose, p.pose_since), (Pose::WallJump, w), "{h:?}");
        assert!(p.vel.x * s > 0);
        // Away from the wall, double jump at the apex, then the hang under the ceiling.
        while body(&game, 0).vel.y < 0 {
            adv(&mut game, with_jump(away, HOLD));
        }
        assert_eq!(
            adv(&mut game, with_jump(away, PRESS)).pose,
            Pose::DoubleJump
        );
        assert!(game.step() > w + u32::from(WALL_JUMP_STEPS));
        while !body(&game, 0).on_ceiling {
            assert!(body(&game, 0).vel.y < 0, "{h:?}: fell before the ceiling");
            adv(&mut game, with_jump(away, HOLD));
        }
        let hang_at = game.step() + 1;
        let p = adv(&mut game, with_jump(away, HOLD));
        assert!(p.hanging, "{h:?}");
        assert_eq!((p.pose, p.pose_since), (Pose::Ceiling, hang_at));
    }
}

// (H) Les stickmen se traversent : chacun court comme s'il était seul.
#[test]
fn fighters_run_through_each_other() {
    let mut both = fighting_at(25);
    let mut alone0 = fighting_at(25);
    let mut alone1 = fighting_at(25);
    let (right, left) = (go(R, Vertical::None), go(L, Vertical::None));
    for _ in 0..60 {
        both.advance(&[right, left]);
        alone0.advance(&[right, idle()]);
        alone1.advance(&[idle(), left]);
        assert_eq!(body(&both, 0), body(&alone0, 0));
        assert_eq!(body(&both, 1), body(&alone1, 1));
    }
    assert!(body(&both, 0).pos.x > body(&both, 1).pos.x + 100 * PX);
}

// ---------------------------------------------------------------------------------------------
// Critère 7 : Défense avec une direction horizontale est un dash du kit ; sans, jamais.

#[test]
fn defense_with_a_horizontal_direction_is_a_dash() {
    for h in [L, R] {
        for v in VERTICALS {
            let mut game = fighting_at(100);
            let p = adv(&mut game, defense(h, v));
            assert_eq!((p.pose, p.pose_since), (Pose::Dash, 100), "{h:?} {v:?}");
            assert_eq!(
                p.dash_dir,
                Direction {
                    horizontal: h,
                    vertical: v
                }
            );
            assert_eq!(p.dash_left, DASH_STEPS - 1);
        }
    }
}

#[test]
fn defense_without_a_horizontal_direction_never_reaches_the_kit() {
    for v in VERTICALS {
        // Cooldown at 0: no dash. During the cooldown: no `dash_early_at` either.
        let mut with = fighting_at(100);
        let mut without = with.clone();
        with.advance(&[defense(N, v), defense(N, v)]);
        without.advance(&[go(N, v), go(N, v)]);
        assert_eq!(with, without, "{v:?}");
        assert_eq!(body(&with, 0).dash_cooldown, 0);
        assert_ne!(body(&with, 0).pose, Pose::Dash);

        let mut game = fighting_at(100);
        adv(&mut game, defense(R, Vertical::None));
        idle_until(&mut game, 130);
        let mut with = game.clone();
        let mut without = game.clone();
        adv(&mut with, defense(N, v));
        adv(&mut without, go(N, v));
        assert_eq!(with, without, "{v:?}");
        assert_eq!(body(&with, 0).dash_early_at, 0);
    }
}

// Cas limite : Défense avec une direction horizontale pendant la recharge du dash, refus du kit
// (`dash_early_at`), pas de parade.
#[test]
fn defense_with_a_direction_during_the_cooldown_is_refused_by_the_kit() {
    for h in [L, R] {
        let mut game = fighting_at(100);
        adv(&mut game, defense(h, Vertical::None));
        idle_until(&mut game, 130);
        let p = adv(&mut game, defense(h, Vertical::Down));
        assert_eq!(p.dash_early_at, 130, "{h:?}");
        assert_ne!(p.pose, Pose::Dash);
        assert_eq!(game.fighter_view(0).action, FighterAction::Neutral);
        assert_eq!(game.fighter_view(0).parried_at, 0);
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 8 : temps mort du dash, 6 images à partir du pas qui suit le dernier pas de dash.

/// From `game`, whose next step is `first`, checks that steps `first` to `last` give the kit the
/// empty input (the game equals one played with empty inputs), the counter going from 5 down to
/// 0, and that step `last + 1` reaches the kit again: a dash pressed there is refused by the kit
/// (`dash_early_at`), since the cooldown still runs.
fn rest_covers(mut game: Sabre, first: u32, last: u32, h: Horizontal) {
    assert_eq!(game.step() + 1, first);
    assert_eq!(game.fighter_view(0).dash_rest_left, DASH_REST_STEPS);
    for t in first..=last {
        let mut quiet = game.clone();
        quiet.advance(&[idle(); 2]);
        game.advance(&[wild(h), idle()]);
        assert_eq!(game, quiet, "step {t}");
        assert_eq!(
            u32::from(game.fighter_view(0).dash_rest_left),
            last - t,
            "step {t}"
        );
        // No dash, not even a refused one.
        assert_eq!(body(&game, 0).dash_early_at, 0, "step {t}");
    }
    let mut quiet = game.clone();
    quiet.advance(&[idle(); 2]);
    let p = adv(&mut game, defense(h, Vertical::None));
    assert_ne!(game, quiet);
    assert_eq!(p.dash_early_at, last + 1);
    assert_eq!(game.fighter_view(0).dash_rest_left, 0);
}

#[test]
fn rest_after_a_dash_covers_steps_109_to_114() {
    for h in [L, R] {
        let mut game = fighting_at(100);
        adv(&mut game, defense(h, Vertical::None));
        for t in 101..=108 {
            assert_eq!(game.fighter_view(0).dash_rest_left, 0, "before step {t}");
            let p = adv(&mut game, go(h, Vertical::None));
            assert_eq!(p.pose, Pose::Dash, "step {t}");
        }
        assert_eq!(body(&game, 0).dash_left, 0);
        rest_covers(game, 109, 114, h);
    }
}

#[test]
fn rest_after_a_dash_jump_at_step_104_covers_steps_105_to_110() {
    for h in [L, R] {
        let mut game = fighting_at(100);
        adv(&mut game, defense(h, Vertical::None));
        idle_until(&mut game, 104);
        assert_eq!(body(&game, 0).dash_left, 5);
        assert_eq!(game.fighter_view(0).dash_rest_left, 0);
        let p = adv(&mut game, with_jump(h, PRESS));
        assert_eq!(p.dash_left, 0);
        assert!(p.vel.y < 0, "a dash-jump");
        rest_covers(game, 105, 110, h);
    }
}

// Un dash commencé et fini au même pas (dash-saut au pas du dash) : temps mort aux 6 pas
// suivants.
#[test]
fn a_dash_jump_at_the_step_of_the_dash_rests_from_the_next_step() {
    let mut game = fighting_at(100);
    let p = adv(
        &mut game,
        StepInput {
            jump: PRESS,
            ..defense(R, Vertical::None)
        },
    );
    assert_eq!((p.dash_left, p.dash_cooldown), (0, 59));
    rest_covers(game, 101, 106, R);
}

// ---------------------------------------------------------------------------------------------
// Critère 9 : taille, somme de tout l'état, déterminisme.

#[test]
fn state_size_fits_the_budget() {
    let size = size_of::<Sabre>();
    std::println!(
        "Sabre {size} bytes (Fighter {} bytes, PlayerState {} bytes), no heap",
        size_of::<Fighter>(),
        size_of::<PlayerState>()
    );
    assert!(size <= 4096, "state is {size} bytes");
}

// Changer un seul champ de `Sabre`, de `Fighter` ou du corps change la somme (ADR 0006, test 6).
#[test]
fn every_field_changes_the_checksum() {
    let mut base = fighting_at(100);
    base.advance(&[defense(R, Vertical::None), go(L, Vertical::None)]);
    let base_sum = base.checksum();

    // Un champ ajouté ne compile plus ici tant qu'il n'a pas sa ligne plus bas.
    let Sabre {
        step: _,
        rng: _,
        fighters: _,
        phase: _,
        phase_since: _,
        round: _,
        round_steps_left: _,
        sudden_death: _,
        last_round_winner: _,
    } = &base;
    let Fighter {
        body: _,
        guard: _,
        action: _,
        action_since: _,
        attack_level: _,
        touches_left: _,
        rounds_won: _,
        hit_at: _,
        blocked_at: _,
        parried_at: _,
        clashed_at: _,
        dash_rest_left: _,
    } = &base.fighters[0];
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
        slide_cooldown: _,
        wall_jump_left: _,
        hanging: _,
        hang_left: _,
    } = &base.fighters[0].body;

    let game_changes: Vec<Change<Sabre>> = vec![
        ("step", |g| g.step += 1),
        ("rng", |g| g.rng = Rng::from_seed(8)),
        ("phase", |g| g.phase = MatchPhase::HitStop),
        ("phase_since", |g| g.phase_since += 1),
        ("round", |g| g.round += 1),
        ("round_steps_left", |g| g.round_steps_left -= 1),
        ("round_steps_left high byte", |g| g.round_steps_left -= 256),
        ("sudden_death", |g| g.sudden_death = !g.sudden_death),
        ("last_round_winner", |g| g.last_round_winner = 0),
    ];
    let fighter_changes: Vec<Change<Fighter>> = vec![
        ("guard", |f| f.guard = Guard::Low),
        ("action", |f| f.action = FighterAction::Disarmed),
        ("action_since", |f| f.action_since += 1),
        ("attack_level", |f| f.attack_level = Guard::Low),
        ("touches_left", |f| f.touches_left -= 1),
        ("rounds_won", |f| f.rounds_won += 1),
        ("hit_at", |f| f.hit_at += 1),
        ("blocked_at", |f| f.blocked_at += 1),
        ("parried_at", |f| f.parried_at += 1),
        ("clashed_at", |f| f.clashed_at += 1),
        ("dash_rest_left", |f| f.dash_rest_left += 1),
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
        ("slide_cooldown", |p| p.slide_cooldown += 1),
        ("wall_jump_left", |p| p.wall_jump_left += 1),
        ("hanging", |p| p.hanging = !p.hanging),
        ("hang_left", |p| p.hang_left -= 1),
    ];

    for (name, change) in game_changes {
        let mut game = base.clone();
        change(&mut game);
        assert_ne!(game.checksum(), base_sum, "Sabre::{name}");
    }
    for slot in 0..2 {
        for (name, change) in &fighter_changes {
            let mut game = base.clone();
            change(&mut game.fighters[slot]);
            assert_ne!(game.checksum(), base_sum, "fighters[{slot}].{name}");
        }
        for (name, change) in &body_changes {
            let mut game = base.clone();
            change(&mut game.fighters[slot].body);
            assert_ne!(game.checksum(), base_sum, "fighters[{slot}].body.{name}");
        }
    }
    // Swapping the two fighters changes the sum: the slots are written in order.
    let mut swapped = base.clone();
    swapped.fighters.swap(0, 1);
    assert_ne!(swapped.checksum(), base_sum);
}

// La somme suit l'ordre de l'ADR 0002 : pas, tirage, combattants par emplacement (corps puis
// champs du Sabre), puis le reste du jeu, chaque entier en petit-boutiste.
#[test]
fn checksum_follows_the_order_of_adr_0002() {
    let mut game = fighting_at(100);
    game.advance(&[defense(R, Vertical::Up), go(L, Vertical::None)]);
    game.round_steps_left = 0x0102;
    game.fighters[1].hit_at = 0x0a0b_0c0d;
    let mut sum = Checksum::new();
    sum.write_u32(game.step);
    game.rng.write_to(&mut sum);
    for f in &game.fighters {
        f.body.write_to(&mut sum);
        for byte in [f.guard as u8, f.action as u8] {
            sum.write_u8(byte);
        }
        sum.write_u32(f.action_since);
        sum.write_u8(f.attack_level as u8);
        sum.write_u8(f.touches_left);
        sum.write_u8(f.rounds_won);
        for at in [f.hit_at, f.blocked_at, f.parried_at, f.clashed_at] {
            sum.write_u32(at);
        }
        sum.write_u8(f.dash_rest_left);
    }
    sum.write_u8(game.phase as u8);
    sum.write_u32(game.phase_since);
    sum.write_u8(game.round);
    sum.write_u8(0x02);
    sum.write_u8(0x01);
    sum.write_u8(u8::from(game.sudden_death));
    sum.write_u8(game.last_round_winner);
    assert_eq!(game.checksum(), sum.finish());
}

/// Inputs drawn from `rng`: a direction kept for a while, jump held, buttons tapped now and
/// then, so that dashes, rests and every move of the kit happen.
fn draw_input(rng: &mut Rng, last: StepInput) -> StepInput {
    let mut input = last;
    input.jump.pressed = false;
    input.action.pressed = false;
    input.defense.pressed = false;
    if rng.below(20) == 0 {
        input.direction.horizontal = [N, L, R, R][rng.below(4) as usize];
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
    input.action.pressed = rng.below(50) == 0;
    input.defense.pressed = rng.below(25) == 0;
    input
}

/// Plays `steps` steps of inputs drawn from `rng`, each one following `last`; checksum after
/// each step.
fn drawn_run(game: &mut Sabre, rng: &mut Rng, last: &mut [StepInput; 2], steps: u32) -> Vec<u64> {
    let mut sums = Vec::new();
    for _ in 0..steps {
        for input in last.iter_mut() {
            *input = draw_input(rng, *input);
        }
        game.advance(&last[..]);
        sums.push(game.checksum());
    }
    sums
}

// Déterminisme : deux exécutions identiques sur 3 600 pas d'entrées tirées, un clone pris au
// milieu reprend à l'identique ; une autre graine donne d'autres sommes.
#[test]
fn drawn_runs_are_deterministic() {
    let run = |seed: u64| {
        let mut game = Sabre::new(2, seed);
        let mut rng = Rng::from_seed(77);
        let mut last = [StepInput::default(); 2];
        let first = drawn_run(&mut game, &mut rng, &mut last, 1800);
        let saved = (game.clone(), rng.clone(), last);
        let second = drawn_run(&mut game, &mut rng, &mut last, 1800);
        (first, second, saved, game)
    };
    let (a1, a2, saved, end) = run(5);
    let (b1, b2, _, other_end) = run(5);
    assert_eq!((a1.len(), a2.len()), (1800, 1800));
    assert_eq!(a1, b1);
    assert_eq!(a2, b2);
    assert_eq!(end, other_end);
    let (mut game, mut rng, mut last) = saved;
    assert_eq!(drawn_run(&mut game, &mut rng, &mut last, 1800), a2);
    assert_eq!(game, end);
    let (c1, _, _, _) = run(6);
    assert_ne!(a1, c1);
}

// Le tirage des entrées déclenche bien des dashs et des temps morts : le test ne prouve rien
// sans eux.
#[test]
fn drawn_runs_dash_and_rest() {
    let mut game = Sabre::new(2, 5);
    let mut rng = Rng::from_seed(77);
    let mut last = [StepInput::default(); 2];
    let (mut dashes, mut rests) = (0, 0);
    for _ in 0..3600 {
        drawn_run(&mut game, &mut rng, &mut last, 1);
        for slot in 0..2 {
            let p = body(&game, slot);
            dashes += u32::from(p.pose == Pose::Dash && p.pose_since == game.step());
            rests += u32::from(game.fighter_view(slot).dash_rest_left == DASH_REST_STEPS);
        }
    }
    assert!(dashes >= 20, "only {dashes} dashes");
    assert!(rests >= 20, "only {rests} rests");
}

// ---------------------------------------------------------------------------------------------
// Cas limite « sortie des limites » : impossible dans l'arène fermée ; si elle arrive (état
// placé à la main), retour à la place de départ de l'emplacement, d'un corps neuf.

#[test]
fn leaving_the_bounds_brings_back_to_the_start_of_the_slot() {
    let outside = [
        Vec2 {
            x: -200 * PX,
            y: 300 * PX,
        },
        Vec2 {
            x: 1600 * PX,
            y: 300 * PX,
        },
        Vec2 {
            x: 600 * PX,
            y: 900 * PX,
        },
    ];
    for slot in 0..2 {
        for pos in outside {
            let mut game = fighting_at(100);
            let other = 1 - slot;
            let f = &mut game.fighters[slot];
            f.body.pos = pos;
            f.body.prev_pos = pos;
            f.body.dash_cooldown = 30;
            f.body.facing = START_FACING[other];
            f.dash_rest_left = 3;
            let before_other = game.fighters[other].clone();
            let mut inputs = [idle(); 2];
            inputs[slot] = wild(R);
            game.advance(&inputs);
            let f = &game.fighters[slot];
            assert_eq!(f.body, start_body(slot, 100), "slot {slot} {pos:?}");
            assert_eq!(f.dash_rest_left, 0);
            let v = game.player_view(slot);
            assert_eq!((v.pos, v.prev_pos), (start_pos(slot), start_pos(slot)));
            assert_eq!((v.pose, v.pose_since), (Pose::Idle, 100));
            assert_eq!(v.facing, START_FACING[slot]);
            // The other fighter only stood there.
            let mut expected = before_other;
            expected.body.pose_since = game.fighters[other].body.pose_since;
            assert_eq!(game.fighters[other], expected);
        }
    }
}
