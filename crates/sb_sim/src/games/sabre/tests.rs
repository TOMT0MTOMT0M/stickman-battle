//! Tests des tâches 1b (critères 4 à 9), 2 (critères 11 à 19) et 3 (critères 20 à 24) de la spec
//! 003, et des cas limites de la simulation qu'elles couvrent ; ceux de la tâche 4 (critères 25 à
//! 27) sont dans le module `rounds`. Numéros de pas de la convention :
//! neutre aux pas 1 à 24, combat à partir du pas 25 ; dash déclenché au
//! pas 100, dash aux pas 100 à 108, temps mort aux pas 109 à 114 ; dash-saut qui finit le dash au
//! pas 104, temps mort aux pas 105 à 110.

extern crate std;

use alloc::vec;
use alloc::vec::Vec;
use core::mem::size_of;

use super::*;
use crate::input::{Direction, Horizontal, Vertical};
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
        parry: PRESS,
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
    assert_eq!(FighterAction::Stunned as u8, 6);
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
        // The clock ran for the first fighting step only (criterion 26).
        assert_eq!(m.round_steps_left, 2699);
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
// Critère 7 de la spec 003, changé par la spec 005 (critère 12) : Défense est toujours un dash du
// kit, avec ou sans direction ; elle n'ouvre jamais de parade.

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

// Sans direction horizontale, Défense est aussi un dash : le kit reçoit l'entrée telle quelle (le
// dash part vers le regard, ou à la verticale), et aucune parade ne s'ouvre.
#[test]
fn defense_without_a_horizontal_direction_is_a_dash_too() {
    for v in VERTICALS {
        let mut game = fighting_at(100);
        let mut kit = game.fighters[0].body.clone();
        move_player(&mut kit, &defense(N, v), 100, &obstacles(), SABRE_TUNING);
        let p = adv(&mut game, defense(N, v));
        assert_eq!(p, kit, "{v:?}");
        assert_eq!((p.pose, p.pose_since), (Pose::Dash, 100), "{v:?}");
        assert_eq!(p.dash_cooldown, 59);
        assert_eq!(action_of(&game, 0), (FighterAction::Neutral, 0));
    }
}

// Cas limite : Défense pendant la recharge du dash, avec ou sans direction, refus du kit
// (`dash_early_at`), pas de parade.
#[test]
fn defense_during_the_cooldown_is_refused_by_the_kit() {
    for h in [N, L, R] {
        let mut game = fighting_at(100);
        adv(&mut game, defense(R, Vertical::None));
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
        action_end: _,
        attack_level: _,
        attack_landed: _,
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
        ("action", |f| f.action = FighterAction::Stunned),
        ("action_since", |f| f.action_since += 1),
        ("action_end", |f| f.action_end += 1),
        ("attack_level", |f| f.attack_level = Guard::Low),
        ("attack_landed", |f| f.attack_landed = !f.attack_landed),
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
        sum.write_u32(f.action_end);
        sum.write_u8(f.attack_level as u8);
        sum.write_u8(u8::from(f.attack_landed));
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
/// then, so that dashes, rests and every move of the kit happen; parries now and then, on their
/// own button, whatever the direction.
fn draw_input(rng: &mut Rng, last: StepInput) -> StepInput {
    let mut input = last;
    input.jump.pressed = false;
    input.action.pressed = false;
    input.defense.pressed = false;
    input.parry = Button::default();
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
    input.action.pressed = rng.below(ACTION_ODDS) == 0;
    input.defense.pressed = rng.below(25) == 0;
    if rng.below(PARRY_ODDS) == 0 {
        input.parry = PRESS;
    }
    input
}

/// Odds, one in so many steps, of the drawn inputs: Action pressed, a parry pressed, a turn
/// towards the other fighter, both attacking at once, a reaction to an attack in preparation
/// (a parry or a guard at its level, each with these odds). Chosen so that a run of 3 600 steps
/// holds attacks, blocks, touches, parries made and missed, and clashes.
const ACTION_ODDS: u32 = 35;
const PARRY_ODDS: u32 = 25;
const CHASE_ODDS: u32 = 6;
const BOTH_ODDS: u32 = 40;
const REACT_ODDS: u32 = 8;

/// Plays `steps` steps of inputs drawn from `rng`, each one following `last`; checksum after
/// each step. The draw reads the game, so that the fighters meet: now and then, a fighter turns
/// towards the other one, reacts to its attack, or both attack at the same step.
fn drawn_run(game: &mut Sabre, rng: &mut Rng, last: &mut [StepInput; 2], steps: u32) -> Vec<u64> {
    let mut sums = Vec::new();
    for _ in 0..steps {
        for (slot, input) in last.iter_mut().enumerate() {
            *input = draw_input(rng, *input);
            if rng.below(CHASE_ODDS) == 0 {
                let me = body(game, slot).pos.x;
                let other = body(game, 1 - slot).pos.x;
                input.direction.horizontal = match other.cmp(&me) {
                    core::cmp::Ordering::Greater => R,
                    core::cmp::Ordering::Less => L,
                    core::cmp::Ordering::Equal => N,
                };
            }
            // Now and then, against an attack in preparation, a parry or a guard at its level.
            let other = &game.fighters[1 - slot];
            if other.action == FighterAction::Preparation {
                match rng.below(REACT_ODDS) {
                    0 => input.parry = PRESS,
                    1 => {
                        input.direction.vertical = match other.attack_level {
                            Guard::High => Vertical::None,
                            Guard::Low => Vertical::Down,
                        };
                    }
                    _ => {}
                }
            }
        }
        // Now and then, both attack at the same step, with the same guard.
        if rng.below(BOTH_ODDS) == 0 {
            let vertical = last[0].direction.vertical;
            for input in last.iter_mut() {
                input.action.pressed = true;
                input.direction.vertical = vertical;
            }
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

// =============================================================================================
// Tâche 2 (critères 11 à 19). Numéros de pas de la convention : attaque pressée au pas 100,
// préparation aux pas 100 à 108, coup actif aux pas 109 à 111, récupération aux pas 112 à 126,
// neutre au pas 127 ; feinte au pas 104, préparation jusqu'au pas 114, actif aux pas 115 à 117 ;
// touche au pas 100, arrêt sur image aux pas 101 à 104, replacement et neutre aux pas 105 à
// 128, combat au pas 129.

const FLOOR: i32 = 616 * PX;
const MID: i32 = 656 * PX;
/// A gap at which every hit lands: 60 px.
const NEAR: i32 = 60 * PX;

fn with_action(input: StepInput) -> StepInput {
    StepInput {
        action: PRESS,
        ..input
    }
}

fn attack() -> StepInput {
    with_action(idle())
}

fn low() -> StepInput {
    go(N, Vertical::Down)
}

/// +1 when slot `a` faces right at the start (slot 0), -1 when it faces left (slot 1).
fn ahead(a: usize) -> i32 {
    if a == 0 { 1 } else { -1 }
}

/// The inputs of one step: `att` for slot `a`, `def` for the other one.
fn pair(a: usize, att: StepInput, def: StepInput) -> [StepInput; 2] {
    let mut inputs = [def; 2];
    inputs[a] = att;
    inputs
}

/// Places the attacker `a` in the middle of the floor and the defender `gap` units ahead of
/// it (towards the facing of the attacker at the start), between two steps.
fn close_in(game: &mut Sabre, a: usize, gap: i32) {
    game.place(a, Vec2 { x: MID, y: FLOOR });
    game.place(
        1 - a,
        Vec2 {
            x: MID + ahead(a) * gap,
            y: FLOOR,
        },
    );
}

/// A fighting game whose next step is `next`: the attacker `a` stands in the middle of the
/// floor, facing the defender, which stands `gap` units ahead of it, facing it.
fn duel(a: usize, next: u32, gap: i32) -> Sabre {
    let mut game = fighting_at(next);
    close_in(&mut game, a, gap);
    game
}

/// Plays `inputs` until `next` is the next step to play.
fn hold_until(game: &mut Sabre, next: u32, inputs: [StepInput; 2]) {
    while game.step() + 1 < next {
        game.advance(&inputs);
    }
    assert_eq!(game.step() + 1, next);
}

fn action_of(game: &Sabre, slot: usize) -> (FighterAction, u32) {
    let v = game.fighter_view(slot);
    (v.action, v.action_since)
}

/// What the convention expects, after step `t`, of an attack pressed at step 100 whose
/// preparation ends at step `prep_end` (108 without a feint); `since_prep` is the step of the
/// last feint (100 without one).
fn expected_attack(t: u32, since_prep: u32, prep_end: u32) -> (FighterAction, u32) {
    let active = prep_end + 1;
    let recovery = active + 3;
    let neutral = recovery + 15;
    if t <= prep_end {
        (FighterAction::Preparation, since_prep)
    } else if t < recovery {
        (FighterAction::Active, active)
    } else if t < neutral {
        (FighterAction::Recovery, recovery)
    } else {
        (FighterAction::Neutral, neutral)
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 11 : garde basse tant que Bas est tenu, haute sinon (H), changement immédiat.

#[test]
fn guard_is_low_exactly_while_down_is_held() {
    for slot in 0..2 {
        for h in [N, L, R] {
            let mut game = fighting_at(100);
            for (v, guard) in [
                (Vertical::Down, Guard::Low),
                (Vertical::None, Guard::High),
                (Vertical::Down, Guard::Low),
                (Vertical::Up, Guard::High),
            ] {
                let mut inputs = [idle(); 2];
                inputs[slot] = go(h, v);
                game.advance(&inputs);
                assert_eq!(game.fighter_view(slot).guard, guard, "{slot} {h:?} {v:?}");
                assert_eq!(game.fighter_view(1 - slot).guard, Guard::High);
            }
        }
    }
}

// Hors du combat, les entrées sont ignorées : la garde ne bouge pas.
#[test]
fn guard_does_not_move_outside_fighting() {
    let mut game = Sabre::new(2, 0);
    for _ in 1..=24 {
        game.advance(&[low(); 2]);
        assert_eq!(game.fighter_view(0).guard, Guard::High);
    }
    game.advance(&[low(); 2]);
    assert_eq!(game.fighter_view(0).guard, Guard::Low);
}

// ---------------------------------------------------------------------------------------------
// Critère 12 : attaque, numéros de pas de la convention, au sol et en l'air, déplacement libre.

#[test]
fn attack_follows_the_convention() {
    for a in 0..2 {
        let mut game = fighting_at(100);
        game.advance(&pair(a, attack(), idle()));
        assert_eq!(action_of(&game, a), (FighterAction::Preparation, 100));
        assert_eq!(game.fighter_view(a).attack_level, Guard::High);
        for t in 101..=130 {
            game.advance(&[idle(); 2]);
            assert_eq!(
                action_of(&game, a),
                expected_attack(t, 100, 108),
                "{a} step {t}"
            );
            assert_eq!(action_of(&game, 1 - a), (FighterAction::Neutral, 0));
        }
        // Too far apart (400 px): nothing touched.
        for slot in 0..2 {
            let v = game.fighter_view(slot);
            assert_eq!((v.hit_at, v.blocked_at, v.touches_left), (0, 0, 3));
        }
    }
    // Last image of each part and the next one.
    for (t, action, since) in [
        (108, FighterAction::Preparation, 100),
        (109, FighterAction::Active, 109),
        (111, FighterAction::Active, 109),
        (112, FighterAction::Recovery, 112),
        (126, FighterAction::Recovery, 112),
        (127, FighterAction::Neutral, 127),
    ] {
        assert_eq!(expected_attack(t, 100, 108), (action, since));
    }
}

#[test]
fn attack_starts_in_the_air() {
    for a in 0..2 {
        let mut game = fighting_at(98);
        game.advance(&pair(a, with_jump(N, PRESS), idle()));
        game.advance(&pair(a, with_jump(N, HOLD), idle()));
        assert!(!body(&game, a).on_ground);
        game.advance(&pair(a, with_action(with_jump(N, HOLD)), idle()));
        assert!(!body(&game, a).on_ground);
        assert_eq!(action_of(&game, a), (FighterAction::Preparation, 100));
    }
}

// (H) Le déplacement reste libre pendant l'attaque : le corps fait exactement ce qu'il ferait
// sans elle.
#[test]
fn moves_stay_free_during_an_attack() {
    for (a, h) in [(0, R), (0, L), (1, R), (1, L)] {
        let mut with = fighting_at(100);
        let mut without = with.clone();
        for t in 100..=127 {
            let run = if t == 105 {
                with_jump(h, PRESS)
            } else {
                go(h, Vertical::None)
            };
            let pressed = if t == 100 { with_action(run) } else { run };
            with.advance(&pair(a, pressed, idle()));
            without.advance(&pair(a, run, idle()));
            assert_eq!(body(&with, a), body(&without, a), "{a} {h:?} step {t}");
        }
        assert_eq!(action_of(&with, a), (FighterAction::Neutral, 127));
    }
}

// (H) Action pressée dans un autre état est ignorée, sans mémoire.
#[test]
fn action_outside_the_neutral_state_is_ignored_without_memory() {
    for a in 0..2 {
        let mut once = fighting_at(100);
        let mut mashed = once.clone();
        once.advance(&pair(a, attack(), idle()));
        mashed.advance(&pair(a, attack(), idle()));
        for t in 101..=126 {
            once.advance(&[idle(); 2]);
            mashed.advance(&pair(a, attack(), idle()));
            assert_eq!(once, mashed, "{a} step {t}");
        }
        // Step 127: neutral, the press of step 126 is not kept.
        let mut late = mashed.clone();
        mashed.advance(&[idle(); 2]);
        assert_eq!(action_of(&mashed, a), (FighterAction::Neutral, 127));
        // Pressed at step 127, it starts.
        late.advance(&pair(a, attack(), idle()));
        assert_eq!(action_of(&late, a), (FighterAction::Preparation, 127));
    }
}

// Critère 8 : pas d'attaque pendant le temps mort (pas 109 à 114 pour un dash au pas 100).
#[test]
fn no_attack_during_the_rest_after_a_dash() {
    for a in 0..2 {
        for h in [L, R] {
            let mut game = fighting_at(100);
            game.advance(&pair(a, defense(h, Vertical::None), idle()));
            hold_until(&mut game, 114, [idle(); 2]);
            let mut later = game.clone();
            game.advance(&pair(a, attack(), idle()));
            assert_eq!(
                action_of(&game, a),
                (FighterAction::Neutral, 0),
                "{a} {h:?}"
            );
            later.advance(&[idle(); 2]);
            later.advance(&pair(a, attack(), idle()));
            assert_eq!(action_of(&later, a), (FighterAction::Preparation, 115));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 13 : feinte, exemple de la convention.

#[test]
fn a_feint_at_step_104_follows_the_convention() {
    for a in 0..2 {
        // From the high guard to the low one, and the other way round.
        for (before, after, level) in [(idle(), low(), Guard::Low), (low(), idle(), Guard::High)] {
            let mut game = fighting_at(99);
            game.advance(&pair(a, before, idle()));
            game.advance(&pair(a, with_action(before), idle()));
            for t in 101..=103 {
                game.advance(&pair(a, before, idle()));
                assert_eq!(
                    action_of(&game, a),
                    (FighterAction::Preparation, 100),
                    "{t}"
                );
            }
            for t in 104..=140 {
                game.advance(&pair(a, after, idle()));
                assert_eq!(action_of(&game, a), expected_attack(t, 104, 114), "{a} {t}");
                assert_eq!(game.fighter_view(a).attack_level, level, "{a} {t}");
            }
        }
    }
    // Last images: preparation at 114, active from 115 to 117, recovery from 118.
    assert_eq!(
        expected_attack(114, 104, 114),
        (FighterAction::Preparation, 104)
    );
    assert_eq!(expected_attack(115, 104, 114), (FighterAction::Active, 115));
    assert_eq!(expected_attack(117, 104, 114), (FighterAction::Active, 115));
    assert_eq!(
        expected_attack(118, 104, 114),
        (FighterAction::Recovery, 118)
    );
}

// (H) Chaque changement de garde ajoute 6 images ; pas de limite au nombre de feintes.
#[test]
fn each_feint_adds_6_images() {
    for a in 0..2 {
        let mut game = fighting_at(100);
        game.advance(&pair(a, attack(), idle()));
        hold_until(&mut game, 104, [idle(); 2]);
        game.advance(&pair(a, low(), idle()));
        game.advance(&pair(a, low(), idle()));
        // Back to high at step 106: the preparation ends at 108 + 6 + 6 = 120.
        for t in 106..=140 {
            game.advance(&[idle(); 2]);
            assert_eq!(action_of(&game, a), expected_attack(t, 106, 120), "{a} {t}");
        }
        // Ten feints in a row, one per step from 101: 108 + 60 = 168.
        let mut game = fighting_at(100);
        game.advance(&pair(a, attack(), idle()));
        for t in 101..=110 {
            let input = if t % 2 == 1 { low() } else { idle() };
            game.advance(&pair(a, input, idle()));
            assert_eq!(action_of(&game, a), (FighterAction::Preparation, t));
        }
        assert_eq!(game.fighters[a].action_end, 168);
        hold_until(&mut game, 168, [idle(); 2]);
        game.advance(&[idle(); 2]);
        assert_eq!(action_of(&game, a), (FighterAction::Preparation, 110));
        game.advance(&[idle(); 2]);
        assert_eq!(action_of(&game, a), (FighterAction::Active, 169));
    }
}

// Une garde changée au pas de l'appui vient avant l'attaque : ce n'est pas une feinte (H).
// Changée au dernier pas de préparation (108) : feinte. Au premier pas actif (109) : non.
#[test]
fn feint_window_is_the_preparation() {
    for a in 0..2 {
        let mut game = fighting_at(100);
        game.advance(&pair(a, with_action(low()), idle()));
        for t in 101..=127 {
            game.advance(&pair(a, low(), idle()));
            assert_eq!(action_of(&game, a), expected_attack(t, 100, 108), "{a} {t}");
        }

        let mut game = fighting_at(100);
        game.advance(&pair(a, attack(), idle()));
        hold_until(&mut game, 108, [idle(); 2]);
        let mut at_109 = game.clone();
        game.advance(&pair(a, low(), idle()));
        assert_eq!(action_of(&game, a), (FighterAction::Preparation, 108));
        for t in 109..=130 {
            game.advance(&pair(a, low(), idle()));
            assert_eq!(action_of(&game, a), expected_attack(t, 108, 114), "{a} {t}");
        }

        at_109.advance(&[idle(); 2]);
        at_109.advance(&pair(a, low(), idle()));
        assert_eq!(action_of(&at_109, a), (FighterAction::Active, 109));
        assert_eq!(at_109.fighter_view(a).attack_level, Guard::Low);
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 14 : niveau du coup, celui de la garde au premier pas actif, gardé 3 pas (H).

#[test]
fn level_is_the_guard_of_the_first_active_step() {
    for a in 0..2 {
        for (before, first, then, level) in [
            (idle(), low(), idle(), Guard::Low),
            (low(), idle(), low(), Guard::High),
        ] {
            let mut game = fighting_at(100);
            game.advance(&pair(a, with_action(before), idle()));
            hold_until(&mut game, 109, pair(a, before, idle()));
            game.advance(&pair(a, first, idle()));
            assert_eq!(action_of(&game, a), (FighterAction::Active, 109));
            assert_eq!(game.fighter_view(a).attack_level, level);
            for t in 110..=126 {
                game.advance(&pair(a, then, idle()));
                let v = game.fighter_view(a);
                assert_eq!(v.attack_level, level, "{a} {t}");
                assert_ne!(v.guard, level);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 15 : zone de coup. La géométrie est vérifiée sur des combattants placés à la main ;
// la fenêtre des pas actifs, en jouant les pas.

/// Makes the fighter of `a` give an active hit of `level`, without its contact yet.
fn arm(game: &mut Sabre, a: usize, level: Guard) {
    let f = &mut game.fighters[a];
    f.action = FighterAction::Active;
    f.attack_level = level;
    f.attack_landed = false;
}

fn contact(game: &Sabre, a: usize) -> bool {
    game.fighters[a].gives_contact(&game.fighters[1 - a])
}

/// The attacker `a` in the middle of the floor, the defender `dx` units ahead of it (along its
/// facing) and `dy` units higher.
fn geometry(a: usize, level: Guard, dx: i32, dy: i32) -> Sabre {
    let mut game = fighting_at(100);
    game.place(a, Vec2 { x: MID, y: FLOOR });
    game.place(
        1 - a,
        Vec2 {
            x: MID + ahead(a) * dx,
            y: FLOOR - dy,
        },
    );
    arm(&mut game, a, level);
    game
}

#[test]
fn hit_zone_is_110_px_ahead_of_the_middle_of_the_body() {
    for a in 0..2 {
        for level in [Guard::High, Guard::Low] {
            // Body 28 px wide: the zone reaches a defender whose middle is up to 124 px ahead,
            // and one whose middle is less than 14 px behind.
            for (dx, touches) in [
                (124 * PX - 1, true),
                (124 * PX, false),
                (0, true),
                (-14 * PX + 1, true),
                (-14 * PX, false),
                (-60 * PX, false),
            ] {
                let game = geometry(a, level, dx, 0);
                assert_eq!(contact(&game, a), touches, "{a} {level:?} dx {dx}");
            }
        }
        // The facing of the kit sets the side (H): turned the other way, the defender ahead is
        // out of the zone and one behind is in it.
        let mut game = geometry(a, Guard::High, NEAR, 0);
        game.player_mut(a).facing = START_FACING[1 - a];
        assert!(!contact(&game, a));
        let mut game = geometry(a, Guard::High, -NEAR, 0);
        game.player_mut(a).facing = START_FACING[1 - a];
        assert!(contact(&game, a));
    }
}

#[test]
fn hit_zone_height_follows_the_level_from_the_feet_of_the_attacker() {
    for a in 0..2 {
        // A low hit passes under a defender whose feet are 48 px or more above those of the
        // attacker; a high hit reaches one up to 96 px above (a fighter in the air).
        for (level, dy, touches) in [
            (Guard::Low, 48 * PX - 1, true),
            (Guard::Low, 48 * PX, false),
            (Guard::High, 48 * PX, true),
            (Guard::High, 96 * PX - 1, true),
            (Guard::High, 96 * PX, false),
            // Defender lower than the attacker: the zone follows the attacker in the air.
            (Guard::Low, -96 * PX + 1, true),
            (Guard::Low, -96 * PX, false),
            (Guard::High, -48 * PX + 1, true),
            (Guard::High, -48 * PX, false),
        ] {
            let game = geometry(a, level, NEAR, dy);
            assert_eq!(contact(&game, a), touches, "{a} {level:?} dy {dy}");
        }
        // A sliding defender (28 × 48): the high hit passes over it, the low one touches it.
        for (level, touches) in [(Guard::High, false), (Guard::Low, true)] {
            let mut game = geometry(a, level, NEAR, 0);
            game.player_mut(1 - a).low_box = true;
            assert_eq!(contact(&game, a), touches, "{a} {level:?} sliding");
        }
        // The level of the attack counts, not the guard of the moment.
        let mut game = geometry(a, Guard::High, NEAR, 0);
        game.fighters[a].guard = Guard::Low;
        game.player_mut(1 - a).low_box = true;
        assert!(!contact(&game, a));
        // Only an active hit that has not landed gives a contact.
        for action in [
            FighterAction::Neutral,
            FighterAction::Preparation,
            FighterAction::Recovery,
        ] {
            let mut game = geometry(a, Guard::High, NEAR, 0);
            game.fighters[a].action = action;
            assert!(!contact(&game, a), "{action:?}");
        }
        let mut game = geometry(a, Guard::High, NEAR, 0);
        game.fighters[a].attack_landed = true;
        assert!(!contact(&game, a));
    }
}

// Une attaque lancée en l'air suit l'attaquant (attaque plongeante) : en jouant les pas, le coup
// bas d'un attaquant qui tombe de 60 px touche un défenseur au sol ; lancé de 200 px, il ne
// l'atteint pas pendant ses pas actifs.
#[test]
fn an_attack_from_the_air_follows_the_attacker() {
    for a in 0..2 {
        for (above_px, touched) in [(60, true), (200, false)] {
            let mut game = duel(a, 100, NEAR);
            game.place(
                a,
                Vec2 {
                    x: MID,
                    y: FLOOR - above_px * PX,
                },
            );
            game.advance(&pair(a, with_action(low()), idle()));
            assert!(!body(&game, a).on_ground);
            assert_eq!(action_of(&game, a), (FighterAction::Preparation, 100));
            hold_until(&mut game, 109, pair(a, low(), idle()));
            game.advance(&pair(a, low(), idle()));
            assert!(
                !body(&game, a).on_ground,
                "{a} {above_px}: in the air at 109"
            );
            hold_until(&mut game, 112, pair(a, low(), idle()));
            let v = game.fighter_view(1 - a);
            let expected = if touched { 109 } else { 0 };
            assert_eq!(v.hit_at, expected, "{a} {above_px}");
        }
    }
}

// Fenêtre des pas actifs : un défenseur à portée au pas 108 n'est pas touché ; aux pas 109 et
// 111, il l'est ; au pas 112, plus.
#[test]
fn the_hit_lands_only_during_steps_109_to_111() {
    for a in 0..2 {
        for (t, touched) in [(108, false), (109, true), (111, true), (112, false)] {
            let mut game = fighting_at(100);
            game.advance(&pair(a, attack(), low()));
            hold_until(&mut game, t, pair(a, idle(), low()));
            close_in(&mut game, a, NEAR);
            game.advance(&pair(a, idle(), low()));
            let v = game.fighter_view(1 - a);
            assert_eq!(v.hit_at == t, touched, "{a} step {t}");
            assert_eq!(v.hit_at == 0, !touched, "{a} step {t}");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 16 : un coup ne donne qu'un contact.

#[test]
fn a_hit_gives_one_contact_only() {
    for a in 0..2 {
        let mut game = duel(a, 100, NEAR);
        game.advance(&pair(a, attack(), idle()));
        hold_until(&mut game, 110, [idle(); 2]);
        assert_eq!(game.fighter_view(1 - a).blocked_at, 109);
        // Back in reach at step 110, guard at the level: no second block.
        close_in(&mut game, a, NEAR);
        game.advance(&[idle(); 2]);
        assert_eq!(game.fighter_view(1 - a).blocked_at, 109);
        assert_eq!(body(&game, 1 - a).pos.x, MID + ahead(a) * NEAR);
        // At step 111, guard at the other level: no touch either.
        game.advance(&pair(a, idle(), low()));
        let v = game.fighter_view(1 - a);
        assert_eq!((v.blocked_at, v.hit_at, v.touches_left), (109, 0, 3));
        assert_eq!(game.match_view().phase, MatchPhase::Fighting);
        assert_eq!(action_of(&game, a), (FighterAction::Active, 109));
        // A new attack gives a new contact.
        hold_until(&mut game, 127, [idle(); 2]);
        game.advance(&pair(a, attack(), idle()));
        hold_until(&mut game, 136, [idle(); 2]);
        close_in(&mut game, a, NEAR);
        game.advance(&[idle(); 2]);
        assert_eq!(game.fighter_view(1 - a).blocked_at, 136);
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 17 : bloc, recul de 120 px par les collisions.

#[test]
fn a_block_pushes_the_defender_120_px_towards_the_facing_of_the_attacker() {
    for a in 0..2 {
        for (def, level) in [(idle(), Guard::High), (low(), Guard::Low)] {
            let d = 1 - a;
            let mut game = duel(a, 100, NEAR);
            game.advance(&pair(a, with_action(def), def));
            hold_until(&mut game, 109, pair(a, def, def));
            let mut without = game.clone();
            without.fighters[a].action = FighterAction::Recovery;
            game.advance(&pair(a, def, def));
            without.advance(&pair(a, def, def));
            let v = game.fighter_view(d);
            assert_eq!(game.fighter_view(a).attack_level, level);
            assert_eq!((v.blocked_at, v.hit_at, v.touches_left), (109, 0, 3), "{a}");
            assert_eq!(game.match_view().phase, MatchPhase::Fighting);
            // Exactly the body it would have without the hit, 120 px further, x remainder at 0.
            let mut expected = body(&without, d).clone();
            expected.place_x(expected.pos.x + ahead(a) * 120 * PX);
            assert_eq!(body(&game, d), &expected, "{a} {level:?}");
            assert!(body(&game, d).on_ground);
            // The attacker goes on with its attack.
            assert_eq!(action_of(&game, a), (FighterAction::Active, 109));
            assert_eq!(body(&game, a), body(&without, a));
        }
    }
}

// Le reste de l'axe x est remis à 0, la vitesse est gardée, les contacts sont relus.
#[test]
fn a_block_resets_the_x_remainder_and_keeps_the_speed() {
    for a in 0..2 {
        let d = 1 - a;
        let towards = if a == 0 { L } else { R };
        let mut game = duel(a, 100, NEAR + 20 * PX);
        game.advance(&pair(a, attack(), idle()));
        hold_until(&mut game, 108, [idle(); 2]);
        // The defender walks towards the attacker at steps 108 and 109.
        game.advance(&pair(a, idle(), go(towards, Vertical::None)));
        // A remainder left by an earlier move.
        game.player_mut(d).rem_x = 50;
        let mut without = game.clone();
        without.fighters[a].action = FighterAction::Recovery;
        game.advance(&pair(a, idle(), go(towards, Vertical::None)));
        without.advance(&pair(a, idle(), go(towards, Vertical::None)));
        let free = body(&without, d);
        assert_ne!(free.rem_x, 0, "the walk leaves a remainder");
        assert_ne!(free.vel.x, 0);
        let p = body(&game, d);
        assert_eq!(game.fighter_view(d).blocked_at, 109);
        assert_eq!(p.pos.x, free.pos.x + ahead(a) * 120 * PX);
        assert_eq!((p.rem_x, p.rem_y), (0, free.rem_y));
        assert_eq!(p.vel, free.vel);
        assert!(p.on_ground && !p.wall_left && !p.wall_right);
    }
}

// (H) Le bloc ne dépend pas du sens où regarde le défenseur.
#[test]
fn a_block_does_not_depend_on_the_facing_of_the_defender() {
    for a in 0..2 {
        for facing in [Facing::Left, Facing::Right] {
            let mut game = duel(a, 100, NEAR);
            game.player_mut(1 - a).facing = facing;
            game.advance(&pair(a, attack(), idle()));
            hold_until(&mut game, 110, [idle(); 2]);
            assert_eq!(game.fighter_view(1 - a).blocked_at, 109, "{a} {facing:?}");
            assert_eq!(body(&game, 1 - a).facing, facing);
        }
    }
}

// Une garde à l'autre niveau ne bloque pas : touche.
#[test]
fn a_guard_at_the_other_level_does_not_block() {
    for a in 0..2 {
        for (att, def) in [(idle(), low()), (low(), idle())] {
            let mut game = duel(a, 100, NEAR);
            game.advance(&pair(a, with_action(att), def));
            hold_until(&mut game, 110, pair(a, att, def));
            let v = game.fighter_view(1 - a);
            assert_eq!((v.blocked_at, v.hit_at, v.touches_left), (0, 109, 2), "{a}");
        }
    }
}

// (H) Un défenseur en préparation, en coup actif, en récupération, désarmé ou en parade ratée ne
// bloque pas.
#[test]
fn only_a_neutral_defender_blocks() {
    for a in 0..2 {
        for action in [
            FighterAction::Preparation,
            FighterAction::Active,
            FighterAction::Recovery,
            FighterAction::Stunned,
            FighterAction::ParryMissed,
        ] {
            let mut game = duel(a, 100, NEAR);
            game.advance(&pair(a, attack(), idle()));
            hold_until(&mut game, 109, [idle(); 2]);
            let f = &mut game.fighters[1 - a];
            (f.action, f.action_since, f.action_end) = (action, 108, 200);
            // Its own hit, if any, has already landed.
            f.attack_landed = true;
            game.advance(&[idle(); 2]);
            let v = game.fighter_view(1 - a);
            assert_eq!((v.blocked_at, v.hit_at), (0, 109), "{a} {action:?}");
        }
    }
}

// Fenêtres de bloc en jouant les pas : récupération du défenseur jusqu'au pas 126, neutre au
// pas 127 ; temps mort jusqu'au pas 114, bloc au pas 115.
#[test]
fn block_windows_after_a_recovery_and_after_a_rest() {
    for a in 0..2 {
        let d = 1 - a;
        let away = if a == 0 { R } else { L };
        // The defender attacks at step 100 (far away): recovery until 126, neutral at 127.
        // The defender dashes at step 100: rest from 109 to 114.
        for (own, t, blocked) in [
            (attack(), 126, false),
            (attack(), 127, true),
            (defense(away, Vertical::None), 114, false),
            (defense(away, Vertical::None), 115, true),
        ] {
            let mut game = fighting_at(100);
            game.advance(&pair(a, idle(), own));
            hold_until(&mut game, t - 9, [idle(); 2]);
            game.advance(&pair(a, attack(), idle()));
            hold_until(&mut game, t, [idle(); 2]);
            close_in(&mut game, a, NEAR);
            game.advance(&[idle(); 2]);
            let v = game.fighter_view(d);
            assert_eq!(
                (v.blocked_at == t, v.hit_at == t),
                (blocked, !blocked),
                "{a} step {t}"
            );
        }
    }
}

// Cas limite : bloc contre un mur, le déplacement s'arrête au contact, le reste est perdu.
#[test]
fn a_block_against_a_wall_stops_at_the_wall() {
    // Slot 0 faces right: the defender goes to the right wall (inner face at 1 296 px); slot 1
    // faces left: to the left wall (inner face at 16 px). The defender stands 50 px from it.
    for (a, defender_px, wall_px) in [(0, 1296 - 14 - 50, 1296 - 14), (1, 16 + 14 + 50, 16 + 14)] {
        let d = 1 - a;
        let mut game = fighting_at(100);
        game.place(
            d,
            Vec2 {
                x: defender_px * PX,
                y: FLOOR,
            },
        );
        game.place(
            a,
            Vec2 {
                x: (defender_px - ahead(a) * 60) * PX,
                y: FLOOR,
            },
        );
        game.advance(&pair(a, attack(), idle()));
        hold_until(&mut game, 110, [idle(); 2]);
        let p = body(&game, d);
        assert_eq!(game.fighter_view(d).blocked_at, 109, "{a}");
        assert_eq!((p.pos.x, p.rem_x, p.vel.x), (wall_px * PX, 0, 0), "{a}");
        assert_eq!((p.wall_left, p.wall_right), (a == 1, a == 0));
        assert!(p.on_ground);
    }
}

// Cas limite : les deux joueurs au même x. Le sens du recul vient du regard de l'attaquant,
// jamais des positions.
#[test]
fn at_the_same_x_the_push_follows_the_facing_of_the_attacker() {
    for a in 0..2 {
        for (facing, s) in [(Facing::Right, 1), (Facing::Left, -1)] {
            let mut game = duel(a, 100, 0);
            game.player_mut(a).facing = facing;
            game.advance(&pair(a, attack(), idle()));
            hold_until(&mut game, 110, [idle(); 2]);
            assert_eq!(game.fighter_view(1 - a).blocked_at, 109);
            assert_eq!(
                body(&game, 1 - a).pos.x,
                MID + s * 120 * PX,
                "{a} {facing:?}"
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 18 : repoussé contre un mur par un bloc, saut mural au pas suivant.

#[test]
fn a_fighter_blocked_against_a_wall_can_wall_jump_at_the_next_step() {
    for (a, defender_px) in [(0, 1296 - 14 - 50), (1, 16 + 14 + 50)] {
        let d = 1 - a;
        let mut game = fighting_at(100);
        game.place(
            a,
            Vec2 {
                x: (defender_px - ahead(a) * 60) * PX,
                y: FLOOR,
            },
        );
        game.advance(&pair(a, attack(), idle()));
        hold_until(&mut game, 109, [idle(); 2]);
        // In the air, 30 px above the floor, as at the apex of a jump.
        game.place(
            d,
            Vec2 {
                x: defender_px * PX,
                y: FLOOR - 30 * PX,
            },
        );
        game.advance(&[idle(); 2]);
        assert_eq!(game.fighter_view(d).blocked_at, 109, "{a}");
        let p = body(&game, d);
        assert!(!p.on_ground && (p.wall_left || p.wall_right), "{a}");
        game.advance(&pair(a, idle(), with_jump(N, PRESS)));
        let p = body(&game, d);
        assert_eq!((p.pose, p.pose_since), (Pose::WallJump, 110), "{a}");
        assert_eq!(p.vel.x.signum(), -ahead(a));
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 19 : touche, arrêt sur image, replacement et neutre de la convention.

/// A duel where the attacker `a` touches the defender at step 100: the attack is pressed at
/// step 91 and the defender, in its own preparation from step 95, does not block. Returns the
/// game after step 100.
fn touch_at_100(a: usize) -> Sabre {
    let mut game = duel(a, 91, NEAR);
    game.advance(&pair(a, attack(), idle()));
    hold_until(&mut game, 95, [idle(); 2]);
    game.advance(&pair(a, idle(), attack()));
    hold_until(&mut game, 101, [idle(); 2]);
    game
}

#[test]
fn a_touch_follows_the_convention() {
    for a in 0..2 {
        let d = 1 - a;
        let mut game = touch_at_100(a);
        let v = game.fighter_view(d);
        assert_eq!((v.hit_at, v.touches_left, v.blocked_at), (100, 2, 0), "{a}");
        assert_eq!(game.fighter_view(a).touches_left, 3);
        // The attacks in progress are cancelled: the attacker's and the defender's own.
        assert_eq!(action_of(&game, a), (FighterAction::Neutral, 100));
        assert_eq!(action_of(&game, d), (FighterAction::Neutral, 100));
        let m = game.match_view();
        assert_eq!((m.phase, m.phase_since), (MatchPhase::HitStop, 101));
        let touched_at = [body(&game, 0).pos, body(&game, 1).pos];

        // Hit stop at steps 101 to 104: inputs ignored, nothing moves.
        for t in 101..=104 {
            let mut quiet = game.clone();
            quiet.advance(&[idle(); 2]);
            game.advance(&[wild(R), wild(L)]);
            assert_eq!(game, quiet, "{a} step {t}");
            let m = game.match_view();
            assert_eq!((m.phase, m.phase_since), (MatchPhase::HitStop, 101), "{t}");
            for (slot, at) in touched_at.into_iter().enumerate() {
                let p = body(&game, slot);
                assert_eq!((p.pos, p.prev_pos), (at, at));
            }
        }
        // A rest in progress goes back to 0 at the replacement.
        game.fighters[a].dash_rest_left = 3;
        // Step 105: both back at their starts, fresh bodies, neutral phase.
        game.advance(&[wild(R), wild(L)]);
        let m = game.match_view();
        assert_eq!((m.phase, m.phase_since), (MatchPhase::Neutral, 105));
        for slot in 0..2 {
            assert_eq!(body(&game, slot), &start_body(slot, 105), "{a} slot {slot}");
            assert_eq!(game.fighter_view(slot).dash_rest_left, 0);
        }
        assert_eq!(
            game.player_view(1).pos.x - game.player_view(0).pos.x,
            400 * PX
        );
        // Neutral until 128: inputs ignored.
        for t in 106..=128 {
            let mut quiet = game.clone();
            quiet.advance(&[idle(); 2]);
            game.advance(&[wild(R), wild(L)]);
            assert_eq!(game, quiet, "{a} step {t}");
            assert_eq!(game.match_view().phase, MatchPhase::Neutral);
        }
        // Fighting at 129: an attack starts.
        game.advance(&pair(a, attack(), idle()));
        let m = game.match_view();
        assert_eq!((m.phase, m.phase_since), (MatchPhase::Fighting, 129));
        assert_eq!(action_of(&game, a), (FighterAction::Preparation, 129));
        let v = game.fighter_view(d);
        assert_eq!((v.hit_at, v.touches_left), (100, 2));
    }
}

// Deux coups actifs au même pas, à des niveaux différents, tous deux à portée : chacun est
// résolu à part, les deux sont touchés (critère 23), et le résultat ne dépend pas de l'ordre des
// emplacements. Au même niveau, c'est un choc : voir le critère 23 plus bas.
#[test]
fn two_hits_at_the_same_step_are_resolved_each_on_its_own() {
    for (in0, in1) in [(idle(), low()), (low(), idle())] {
        let mut game = duel(0, 91, NEAR);
        game.advance(&[with_action(in0), with_action(in1)]);
        hold_until(&mut game, 101, [in0, in1]);
        for slot in 0..2 {
            let v = game.fighter_view(slot);
            assert_eq!((v.hit_at, v.touches_left, v.blocked_at), (100, 2, 0));
        }
        assert_eq!(game.match_view().phase, MatchPhase::HitStop);

        // Swapped slots: states, positions and inputs exchanged give the exchanged result.
        let mut swapped = duel(0, 91, NEAR);
        swapped.fighters.swap(0, 1);
        swapped.advance(&[with_action(in1), with_action(in0)]);
        hold_until(&mut swapped, 101, [in1, in0]);
        let mut expected = game.clone();
        expected.fighters.swap(0, 1);
        assert_eq!(swapped, expected);
    }
}

// ---------------------------------------------------------------------------------------------
// Cas limites de la simulation.

// Action et parade pressées au même pas, en état neutre : l'attaque part, la parade est
// ignorée (H, gardé par la spec 005) ; le kit reçoit l'entrée sans changement.
#[test]
fn action_and_parry_at_the_same_step_attack() {
    for a in 0..2 {
        for h in [N, L, R] {
            for v in VERTICALS {
                let mut game = fighting_at(100);
                let mut plain = game.clone();
                game.advance(&pair(a, with_action(parry_going(h, v)), idle()));
                plain.advance(&pair(a, with_action(go(h, v)), idle()));
                assert_eq!(action_of(&game, a), (FighterAction::Preparation, 100));
                assert_eq!(game, plain, "{a} {h:?} {v:?}");
            }
        }
    }
}

// Dash pendant une attaque : l'attaque continue pendant le dash et le temps mort (H).
#[test]
fn an_attack_goes_on_during_a_dash_and_its_rest() {
    for a in 0..2 {
        for h in [L, R] {
            let mut game = fighting_at(100);
            game.advance(&pair(a, attack(), idle()));
            hold_until(&mut game, 103, [idle(); 2]);
            game.advance(&pair(a, defense(h, Vertical::None), idle()));
            let p = body(&game, a);
            assert_eq!((p.pose, p.pose_since), (Pose::Dash, 103));
            let mut rest_in_recovery = 0;
            for t in 104..=130 {
                game.advance(&[idle(); 2]);
                assert_eq!(action_of(&game, a), expected_attack(t, 100, 108), "{a} {t}");
                let v = game.fighter_view(a);
                rest_in_recovery +=
                    u32::from(v.dash_rest_left > 0 && v.action == FighterAction::Recovery);
            }
            // Dash at steps 103 to 111; the counter is above 0 at the end of steps 111 to 116,
            // 5 of them in the recovery (112 to 116).
            assert_eq!(rest_in_recovery, 5, "{a} {h:?}");
        }
    }
}

// Déterminisme : les entrées tirées déclenchent des attaques, des blocs et des touches ; les
// tests de déterminisme plus haut couvrent donc ces règles.
#[test]
fn drawn_runs_attack_block_and_touch() {
    let mut game = Sabre::new(2, 5);
    let mut rng = Rng::from_seed(77);
    let mut last = [StepInput::default(); 2];
    let (mut attacks, mut blocks, mut touches) = (0, 0, 0);
    for _ in 0..3600 {
        drawn_run(&mut game, &mut rng, &mut last, 1);
        let step = game.step();
        for slot in 0..2 {
            let v = game.fighter_view(slot);
            attacks += u32::from(v.action == FighterAction::Preparation && v.action_since == step);
            blocks += u32::from(v.blocked_at == step);
            touches += u32::from(v.hit_at == step);
        }
    }
    std::println!("{attacks} attacks, {blocks} blocks, {touches} touches");
    assert!(attacks >= 20, "only {attacks} attacks");
    assert!(blocks >= 1, "no block");
    assert!(touches >= 1, "no touch");
}

// =============================================================================================
// Tâche 3 (critères 20 à 24). Numéros de pas de la convention : parade pressée au pas 100,
// fenêtre aux pas 100 à 106 ; ratée, vulnérable aux pas 107 à 124, neutre au pas 125 ; réussie au
// pas 103, défenseur neutre au pas 104, attaquant étourdi aux pas 104 à 133 (30 pas depuis la
// spec 005, 24 avant), neutre au pas 134. Depuis la spec 005, la parade a son propre bouton.
// Choc au pas 100 : les deux en récupération aux pas 101 à 115, neutres au pas 116.

const HIGH: Vertical = Vertical::None;
const LOW: Vertical = Vertical::Down;

/// The parry button pressed without a horizontal direction, guard set by `v`.
fn parry(v: Vertical) -> StepInput {
    parry_going(N, v)
}

/// The parry button pressed with this direction.
fn parry_going(horizontal: Horizontal, vertical: Vertical) -> StepInput {
    StepInput {
        parry: PRESS,
        ..go(horizontal, vertical)
    }
}

/// Plays until `next` is the next step to play: the inputs of `presses` at their steps, `hold`
/// at the others.
fn script(game: &mut Sabre, next: u32, hold: [StepInput; 2], presses: &[(u32, [StepInput; 2])]) {
    while game.step() + 1 < next {
        let t = game.step() + 1;
        let inputs = presses
            .iter()
            .find(|(at, _)| *at == t)
            .map_or(hold, |(_, inputs)| *inputs);
        game.advance(&inputs);
    }
    assert_eq!(game.step() + 1, next);
}

/// Inputs of a scripted step: the step, then the inputs of both slots.
type Press = (u32, [StepInput; 2]);

/// The same game with the two slots exchanged: states and positions.
fn swapped(game: &Sabre) -> Sabre {
    let mut other = game.clone();
    other.fighters.swap(0, 1);
    other
}

fn swap_inputs([i0, i1]: [StepInput; 2]) -> [StepInput; 2] {
    [i1, i0]
}

/// Criterion 24: plays `script` from `start`, and the same script with the slots exchanged
/// (states, positions and inputs) from `start` exchanged; the second result is the first one
/// exchanged. Returns the first one.
fn assert_swap(
    start: &Sabre,
    next: u32,
    hold: [StepInput; 2],
    presses: &[(u32, [StepInput; 2])],
) -> Sabre {
    let mut game = start.clone();
    script(&mut game, next, hold, presses);
    let mut other = swapped(start);
    let exchanged: Vec<(u32, [StepInput; 2])> = presses
        .iter()
        .map(|&(at, inputs)| (at, swap_inputs(inputs)))
        .collect();
    script(&mut other, next, swap_inputs(hold), &exchanged);
    assert_eq!(other, swapped(&game), "exchanged slots");
    game
}

/// The facing of `slot` at the start, towards the other slot.
fn start_facing(slot: usize) -> Facing {
    START_FACING[slot]
}

/// The signals of a fighter: (hit_at, blocked_at, parried_at, clashed_at, touches_left).
fn signals(game: &Sabre, slot: usize) -> (u32, u32, u32, u32, u8) {
    let v = game.fighter_view(slot);
    (
        v.hit_at,
        v.blocked_at,
        v.parried_at,
        v.clashed_at,
        v.touches_left,
    )
}

// ---------------------------------------------------------------------------------------------
// Critère 20 : parade.

// Parade réussie au pas 103, exemple de la convention : quel que soit le niveau du coup (H), et
// même avec la garde au niveau du coup (la parade passe avant le bloc). Échange des emplacements.
#[test]
fn a_parry_follows_the_convention() {
    for a in 0..2 {
        let d = 1 - a;
        for (att_v, def_v) in [(HIGH, HIGH), (HIGH, LOW), (LOW, HIGH), (LOW, LOW)] {
            let hold = pair(a, go(N, att_v), go(N, def_v));
            let start = duel(a, 94, NEAR);
            let before = assert_swap(
                &start,
                103,
                hold,
                &[
                    (94, pair(a, with_action(go(N, att_v)), go(N, def_v))),
                    (100, pair(a, go(N, att_v), parry(def_v))),
                ],
            );
            assert_eq!(action_of(&before, d), (FighterAction::Parry, 100));
            assert_eq!(action_of(&before, a), (FighterAction::Preparation, 94));
            let mut game = assert_swap(&before, 104, hold, &[]);
            let level = if att_v == LOW {
                Guard::Low
            } else {
                Guard::High
            };
            assert_eq!(game.fighter_view(a).attack_level, level);
            assert_eq!(
                signals(&game, d),
                (0, 0, 103, 0, 3),
                "{a} {att_v:?} {def_v:?}"
            );
            assert_eq!(signals(&game, a), (0, 0, 0, 0, 3));
            assert_eq!(game.match_view().phase, MatchPhase::Fighting);
            // The defender is neutral from step 104, the attacker stunned from 104 to 133.
            assert_eq!(action_of(&game, d), (FighterAction::Neutral, 104));
            assert_eq!(action_of(&game, a), (FighterAction::Stunned, 104));
            for t in 104..=136 {
                game.advance(&hold);
                let expected = if t <= 133 {
                    (FighterAction::Stunned, 104)
                } else {
                    (FighterAction::Neutral, 134)
                };
                assert_eq!(action_of(&game, a), expected, "{a} step {t}");
                assert_eq!(action_of(&game, d), (FighterAction::Neutral, 104));
                assert_eq!(signals(&game, a), (0, 0, 0, 0, 3));
            }
        }
    }
}

// Fenêtre : un coup qui porte au pas 106 est paré ; au pas 107, la parade est ratée et le coup
// touche, même avec la garde au niveau du coup.
#[test]
fn the_parry_window_covers_steps_100_to_106() {
    for a in 0..2 {
        let d = 1 - a;
        for (press, t, parried) in [(97, 106, true), (98, 107, false)] {
            let start = duel(a, 94, NEAR);
            let game = assert_swap(
                &start,
                t + 1,
                [idle(); 2],
                &[
                    (press, pair(a, attack(), idle())),
                    (100, pair(a, idle(), parry(HIGH))),
                ],
            );
            if parried {
                assert_eq!(signals(&game, d), (0, 0, t, 0, 3), "{a} step {t}");
                assert_eq!(action_of(&game, a), (FighterAction::Stunned, t + 1));
            } else {
                assert_eq!(signals(&game, d), (t, 0, 0, 0, 2), "{a} step {t}");
                assert_eq!(game.match_view().phase, MatchPhase::HitStop);
            }
        }
    }
}

// La parade s'ouvre en état neutre, hors d'un dash et de son temps mort : pas pendant une
// attaque, pas pendant le dash (pas 100 à 108 pour un dash au pas 100) ni son temps mort (pas 109
// à 114), mais au pas 115 ; sans mémoire. Le dash refusé suit son cours (cas limite de la spec
// 005).
#[test]
fn a_parry_opens_only_in_the_neutral_state_out_of_a_dash_and_its_rest() {
    for s in 0..2 {
        for v in VERTICALS {
            // During its own attack (pressed at 100): ignored, and not remembered at 127.
            let mut game = fighting_at(100);
            game.advance(&pair(s, with_action(go(N, v)), idle()));
            game.advance(&pair(s, parry(v), idle()));
            assert_eq!(action_of(&game, s), (FighterAction::Preparation, 100));
            hold_until(&mut game, 128, pair(s, go(N, v), idle()));
            assert_eq!(action_of(&game, s), (FighterAction::Neutral, 127));

            // Dash at step 100, rest from 109 to 114: refused from 101 to 114, opened at 115.
            for (t, opened) in [
                (101, false),
                (108, false),
                (109, false),
                (114, false),
                (115, true),
            ] {
                let mut game = fighting_at(100);
                game.advance(&pair(s, defense(R, Vertical::None), idle()));
                idle_until(&mut game, t);
                game.advance(&pair(s, parry(v), idle()));
                let expected = if opened {
                    (FighterAction::Parry, t)
                } else {
                    (FighterAction::Neutral, 0)
                };
                assert_eq!(action_of(&game, s), expected, "{s} {v:?} step {t}");
            }

            // During the dash itself, the dash goes on as without the parry.
            let mut game = fighting_at(100);
            game.advance(&pair(s, defense(L, Vertical::None), idle()));
            let mut plain = game.clone();
            game.advance(&pair(s, parry(v), idle()));
            plain.advance(&pair(s, go(N, v), idle()));
            assert_eq!(body(&game, s).pose, Pose::Dash);
            assert_eq!(game, plain, "{s} {v:?}");
        }
    }
}

// (H) La parade s'ouvre aussi en l'air, et pare.
#[test]
fn a_parry_works_in_the_air() {
    for a in 0..2 {
        let d = 1 - a;
        let mut game = duel(a, 94, NEAR);
        game.advance(&pair(a, attack(), idle()));
        idle_until(&mut game, 100);
        game.place(
            d,
            Vec2 {
                x: MID + ahead(a) * NEAR,
                y: FLOOR - 40 * PX,
            },
        );
        game.advance(&pair(a, idle(), parry(HIGH)));
        assert!(!body(&game, d).on_ground, "{a}: in the air at 100");
        assert_eq!(action_of(&game, d), (FighterAction::Parry, 100));
        idle_until(&mut game, 104);
        assert_eq!(signals(&game, d), (0, 0, 103, 0, 3), "{a}");
        assert_eq!(action_of(&game, a), (FighterAction::Stunned, 104));
    }
}

// (H) Pendant la fenêtre et la parade ratée, le déplacement reste libre, dash compris : les
// corps sont ceux d'une partie sans parade.
#[test]
fn moves_stay_free_during_a_parry_and_a_missed_parry() {
    for s in 0..2 {
        let h = if s == 0 { R } else { L };
        let mut with = fighting_at(100);
        let mut without = with.clone();
        with.advance(&pair(s, parry(HIGH), idle()));
        without.advance(&pair(s, go(N, HIGH), idle()));
        for t in 101..=130 {
            let input = match t {
                101 => go(h, HIGH),
                102 => with_jump(h, PRESS),
                103..=104 => with_jump(h, HOLD),
                110 => defense(h, Vertical::None),
                _ => go(h, HIGH),
            };
            with.advance(&pair(s, input, idle()));
            without.advance(&pair(s, input, idle()));
            assert_eq!(body(&with, s), body(&without, s), "{s} step {t}");
        }
        assert_eq!(action_of(&with, s), (FighterAction::Neutral, 125));
        // The dash at step 110 happened, during the missed parry.
        assert_eq!(body(&with, s).dash_cooldown, 60 - 21);
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 21 : désarmé.

/// A duel where the defender parries at step 103 the high hit of the attacker `a` (pressed at
/// 94, parry pressed at 100); the game after step 103.
fn parried_at_103(a: usize) -> Sabre {
    let mut game = duel(a, 94, NEAR);
    script(
        &mut game,
        104,
        [idle(); 2],
        &[
            (94, pair(a, attack(), idle())),
            (100, pair(a, idle(), parry(HIGH))),
        ],
    );
    assert_eq!(game.fighter_view(1 - a).parried_at, 103);
    game
}

// Spec 005, critère 8 : pendant les pas 104 à 133, l'étourdi ne peut ni attaquer, ni parer, ni
// dasher ; (P) il se déplace et saute : le kit reçoit son entrée sans Défense, et la partie est
// celle où il ne presse ni Action, ni Défense, ni la parade. Au pas 134, tout revient.
#[test]
fn a_stunned_fighter_moves_but_neither_attacks_parries_nor_dashes_until_step_133() {
    for a in 0..2 {
        let h = if a == 0 { L } else { R };
        let mut game = parried_at_103(a);
        let start = body(&game, a).pos;
        let mut jumped = false;
        for t in 104..=133 {
            let mut moving = game.clone();
            let all = wild(h);
            let moves_only = StepInput {
                action: Button::default(),
                defense: Button::default(),
                parry: Button::default(),
                ..all
            };
            moving.advance(&pair(a, moves_only, idle()));
            game.advance(&pair(a, all, idle()));
            assert_eq!(game, moving, "{a} step {t}");
            jumped |= body(&game, a).pos.y < start.y;
        }
        assert_eq!(action_of(&game, a), (FighterAction::Stunned, 104));
        let p = body(&game, a);
        assert_eq!((p.dash_early_at, p.dash_cooldown), (0, 0), "{a}: no dash");
        // It ran and jumped away from the defender.
        assert_eq!((p.pos.x - start.x).signum(), -ahead(a), "{a}");
        assert!(jumped, "{a}: it jumped");
        // Step 134: dash and attack are back.
        game.advance(&pair(a, with_action(defense(h, Vertical::None)), idle()));
        assert_eq!(body(&game, a).pose, Pose::Dash);
        assert_eq!(action_of(&game, a), (FighterAction::Preparation, 134));
    }
}

// Fenêtre de l'étourdissement, à sa dernière image et à la suivante : Action et parade refusées au
// pas 133, acceptées au pas 134 ; un coup qui porte au pas 133 touche malgré la garde au niveau,
// au pas 134 il est bloqué.
#[test]
fn the_stun_window_ends_at_step_133() {
    for a in 0..2 {
        let d = 1 - a;
        for (input, action) in [
            (attack(), FighterAction::Preparation),
            (parry(HIGH), FighterAction::Parry),
        ] {
            for (t, accepted) in [(133, false), (134, true)] {
                let mut game = parried_at_103(a);
                idle_until(&mut game, t);
                game.advance(&pair(a, input, idle()));
                let expected = if accepted {
                    (action, t)
                } else {
                    (FighterAction::Stunned, 104)
                };
                assert_eq!(action_of(&game, a), expected, "{a} {action:?} step {t}");
            }
        }
        // The counter of the defender, pressed at 124 (active at 133) or 125 (active at 134).
        for (press, t, blocked) in [(124, 133, false), (125, 134, true)] {
            let start = parried_at_103(a);
            let game = assert_swap(
                &start,
                t + 1,
                [idle(); 2],
                &[(press, pair(d, attack(), idle()))],
            );
            let expected = if blocked {
                (0, t, 0, 0, 3)
            } else {
                (t, 0, 0, 0, 2)
            };
            assert_eq!(signals(&game, a), expected, "{a} step {t}");
        }
    }
}

// Le contre : une attaque du défenseur pressée au pas qui suit la parade (104), à portée, touche au
// pas 113 un étourdi resté sur place, aux deux niveaux. (P, spec 005 critère 8 : l'étourdi peut
// fuir, le contre n'est plus garanti.) Pressée au pas de la parade (103), pendant la fenêtre, elle
// est ignorée.
#[test]
fn the_counter_after_a_parry_touches_a_stunned_fighter_who_stays() {
    for a in 0..2 {
        let d = 1 - a;
        for (att_v, def_v) in [(HIGH, HIGH), (HIGH, LOW), (LOW, HIGH), (LOW, LOW)] {
            let mut game = duel(a, 94, NEAR);
            let hold = pair(a, go(N, att_v), go(N, def_v));
            script(
                &mut game,
                103,
                hold,
                &[
                    (94, pair(a, with_action(go(N, att_v)), go(N, def_v))),
                    (100, pair(a, go(N, att_v), parry(def_v))),
                ],
            );
            // Action at the step of the parry: ignored, no memory.
            game.advance(&pair(a, go(N, att_v), with_action(go(N, def_v))));
            assert_eq!(game.fighter_view(d).parried_at, 103);
            assert_eq!(action_of(&game, d), (FighterAction::Neutral, 104));
            let start = game.clone();
            let game = assert_swap(
                &start,
                114,
                hold,
                &[(104, pair(a, go(N, att_v), with_action(go(N, def_v))))],
            );
            assert_eq!(
                signals(&game, a),
                (113, 0, 0, 0, 2),
                "{a} {att_v:?} {def_v:?}"
            );
            assert_eq!(game.match_view().phase, MatchPhase::HitStop);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 22 : parade ratée.

// Fenêtre puis parade ratée de la convention, sans coup : parade aux pas 100 à 106, vulnérable
// aux pas 107 à 124, neutre au pas 125.
#[test]
fn a_missed_parry_follows_the_convention() {
    for s in 0..2 {
        for v in VERTICALS {
            let mut game = fighting_at(100);
            game.advance(&pair(s, parry(v), idle()));
            for t in 100..=130 {
                if t > 100 {
                    game.advance(&[idle(); 2]);
                }
                let expected = match t {
                    ..=106 => (FighterAction::Parry, 100),
                    107..=124 => (FighterAction::ParryMissed, 107),
                    _ => (FighterAction::Neutral, 125),
                };
                assert_eq!(action_of(&game, s), expected, "{s} {v:?} step {t}");
                assert_eq!(game.fighter_view(s).parried_at, 0);
            }
        }
    }
}

// Vulnérable jusqu'au pas 124 : Action et parade refusées, coup touché malgré la garde au niveau ;
// au pas 125, tout revient.
#[test]
fn the_missed_parry_window_ends_at_step_124() {
    for s in 0..2 {
        for (input, action) in [
            (attack(), FighterAction::Preparation),
            (parry(HIGH), FighterAction::Parry),
        ] {
            for (t, accepted) in [(124, false), (125, true)] {
                let mut game = fighting_at(100);
                game.advance(&pair(s, parry(HIGH), idle()));
                idle_until(&mut game, t);
                game.advance(&pair(s, input, idle()));
                let expected = if accepted {
                    (action, t)
                } else {
                    (FighterAction::ParryMissed, 107)
                };
                assert_eq!(action_of(&game, s), expected, "{s} {action:?} step {t}");
            }
        }
    }
    for a in 0..2 {
        let d = 1 - a;
        for (press, t, blocked) in [(115, 124, false), (116, 125, true)] {
            let start = duel(a, 100, NEAR);
            let game = assert_swap(
                &start,
                t + 1,
                [idle(); 2],
                &[
                    (100, pair(a, idle(), parry(HIGH))),
                    (press, pair(a, attack(), idle())),
                ],
            );
            let expected = if blocked {
                (0, t, 0, 0, 3)
            } else {
                (t, 0, 0, 0, 2)
            };
            assert_eq!(signals(&game, d), expected, "{a} step {t}");
        }
    }
}

// Cas limite : deux parades face à face, aucun coup : deux parades ratées.
#[test]
fn two_parries_face_to_face_are_two_missed_parries() {
    let start = duel(0, 100, NEAR);
    let mut game = assert_swap(
        &start,
        101,
        [idle(); 2],
        &[(100, [parry(HIGH), parry(LOW)])],
    );
    for t in 101..=125 {
        game.advance(&[idle(); 2]);
        for slot in 0..2 {
            let expected = match t {
                ..=106 => (FighterAction::Parry, 100),
                107..=124 => (FighterAction::ParryMissed, 107),
                _ => (FighterAction::Neutral, 125),
            };
            assert_eq!(action_of(&game, slot), expected, "{slot} step {t}");
            assert_eq!(signals(&game, slot), (0, 0, 0, 0, 3));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 23 : choc.

/// Both fighters of `start` attack at step 91 at the level of `v`; plays until step 100
/// included, checking the exchanged slots.
fn clash_at_100(start: &Sabre, v: Vertical) -> Sabre {
    assert_eq!(start.step() + 1, 91);
    assert_swap(
        start,
        101,
        [go(N, v); 2],
        &[(91, [with_action(go(N, v)); 2])],
    )
}

// Choc au pas 100, exemple de la convention : personne n'est touché, chacun recule de 150 px à
// l'opposé de son regard, `clashed_at` pour les deux, récupération aux pas 101 à 115, neutre au
// pas 116.
#[test]
fn a_clash_follows_the_convention() {
    for v in [HIGH, LOW] {
        let mut game = clash_at_100(&duel(0, 91, NEAR), v);
        assert_eq!(game.match_view().phase, MatchPhase::Fighting);
        for slot in 0..2 {
            assert_eq!(signals(&game, slot), (0, 0, 0, 100, 3), "{v:?} {slot}");
            assert_eq!(action_of(&game, slot), (FighterAction::Recovery, 101));
            let p = body(&game, slot);
            assert!(p.on_ground);
            assert_eq!((p.rem_x, p.vel.x), (0, 0));
        }
        // Slot 0 looks right: pushed left; slot 1 looks left: pushed right.
        assert_eq!(body(&game, 0).pos.x, MID - 150 * PX);
        assert_eq!(body(&game, 1).pos.x, MID + NEAR + 150 * PX);
        for t in 101..=120 {
            game.advance(&[go(N, v); 2]);
            let expected = if t <= 115 {
                (FighterAction::Recovery, 101)
            } else {
                (FighterAction::Neutral, 116)
            };
            for slot in 0..2 {
                assert_eq!(action_of(&game, slot), expected, "{v:?} {slot} step {t}");
                assert_eq!(signals(&game, slot), (0, 0, 0, 100, 3));
            }
        }
    }
}

// Fenêtre de la récupération après un choc : Action refusée au pas 115, acceptée au pas 116.
#[test]
fn the_recovery_after_a_clash_ends_at_step_115() {
    for s in 0..2 {
        for (t, accepted) in [(115, false), (116, true)] {
            let mut game = clash_at_100(&duel(0, 91, NEAR), HIGH);
            idle_until(&mut game, t);
            game.advance(&pair(s, attack(), idle()));
            let expected = if accepted {
                (FighterAction::Preparation, t)
            } else {
                (FighterAction::Recovery, 101)
            };
            assert_eq!(action_of(&game, s), expected, "{s} step {t}");
        }
    }
}

// (H) Un seul des deux coups porte : c'est encore un choc. Aucun ne porte : rien. À des niveaux
// différents, seul le coup qui porte touche.
#[test]
fn a_clash_needs_one_contact_and_the_same_level() {
    for a in 0..2 {
        let d = 1 - a;
        // The other one looks away from `a`: its hit reaches nobody.
        let mut start = duel(a, 91, NEAR);
        start.player_mut(d).facing = start_facing(a);
        let game = clash_at_100(&start, HIGH);
        for slot in 0..2 {
            assert_eq!(signals(&game, slot), (0, 0, 0, 100, 3), "{a} {slot}");
        }
        // Both look the same way: both pushed against it.
        let back = -ahead(a) * 150 * PX;
        assert_eq!(body(&game, a).pos.x, MID + back);
        assert_eq!(body(&game, d).pos.x, MID + ahead(a) * NEAR + back);

        // Both look away from each other: no contact, no clash.
        let mut start = duel(a, 91, NEAR);
        start.player_mut(d).facing = start_facing(a);
        start.player_mut(a).facing = start_facing(d);
        let game = clash_at_100(&start, HIGH);
        for slot in 0..2 {
            assert_eq!(signals(&game, slot), (0, 0, 0, 0, 3), "{a} {slot}");
            assert_eq!(action_of(&game, slot), (FighterAction::Active, 100));
        }

        // Different levels, only `a` reaches: `d` is touched, `a` is not.
        let mut start = duel(a, 91, NEAR);
        start.player_mut(d).facing = start_facing(a);
        let game = assert_swap(
            &start,
            101,
            pair(a, idle(), low()),
            &[(91, pair(a, attack(), with_action(low())))],
        );
        assert_eq!(signals(&game, d), (100, 0, 0, 0, 2), "{a}");
        assert_eq!(signals(&game, a), (0, 0, 0, 0, 3), "{a}");
    }
}

// Cas limite : choc au même x. Le sens du recul vient du regard de chacun, jamais des positions.
#[test]
fn at_the_same_x_a_clash_pushes_each_one_against_its_facing() {
    for f0 in [Facing::Left, Facing::Right] {
        for f1 in [Facing::Left, Facing::Right] {
            let mut start = duel(0, 91, 0);
            start.player_mut(0).facing = f0;
            start.player_mut(1).facing = f1;
            let game = clash_at_100(&start, LOW);
            for (slot, facing) in [(0, f0), (1, f1)] {
                let back = if facing == Facing::Right { -150 } else { 150 };
                assert_eq!(game.fighter_view(slot).clashed_at, 100, "{f0:?} {f1:?}");
                assert_eq!(body(&game, slot).pos.x, MID + back * PX, "{f0:?} {f1:?}");
                assert_eq!(body(&game, slot).facing, facing);
            }
        }
    }
}

// Cas limite : choc contre un mur, le recul s'arrête au contact, le reste est perdu ; l'autre
// recule de 150 px.
#[test]
fn a_clash_against_a_wall_stops_at_the_wall() {
    // Slot 0 looks right, 50 px from the left wall (inner face at 16 px); slot 1 looks left,
    // 50 px from the right wall (inner face at 1 296 px). The other one stands 60 px ahead.
    for (s, x_px, wall_px) in [(0, 16 + 14 + 50, 16 + 14), (1, 1296 - 14 - 50, 1296 - 14)] {
        let o = 1 - s;
        let mut start = fighting_at(91);
        start.place(
            s,
            Vec2 {
                x: x_px * PX,
                y: FLOOR,
            },
        );
        start.place(
            o,
            Vec2 {
                x: (x_px + ahead(s) * 60) * PX,
                y: FLOOR,
            },
        );
        let game = clash_at_100(&start, HIGH);
        let p = body(&game, s);
        assert_eq!(game.fighter_view(s).clashed_at, 100, "{s}");
        assert_eq!((p.pos.x, p.rem_x, p.vel.x), (wall_px * PX, 0, 0), "{s}");
        assert_eq!((p.wall_left, p.wall_right), (s == 0, s == 1));
        assert!(p.on_ground);
        assert_eq!(
            body(&game, o).pos.x,
            (x_px + ahead(s) * 60 + ahead(s) * 150) * PX
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 24 : ordre de résolution, parade, choc, bloc, touche, pour les deux à la fois.

/// The resolution of a step 100 on a placed state; the same resolution on the exchanged state
/// gives the exchanged result.
fn resolve_both_ways(game: &Sabre, resting: [bool; 2]) -> Sabre {
    let mut once = game.clone();
    once.resolve_hits(resting, 100);
    let mut other = swapped(game);
    other.resolve_hits([resting[1], resting[0]], 100);
    assert_eq!(other, swapped(&once), "exchanged slots");
    once
}

#[test]
fn resolution_order_is_parry_clash_block_touch() {
    for a in 0..2 {
        let d = 1 - a;
        for level in [Guard::High, Guard::Low] {
            let other = match level {
                Guard::High => Guard::Low,
                Guard::Low => Guard::High,
            };
            // Parry before block: a parrying defender, guard at the level. (H) In a rest after a
            // dash, the window does not parry: a touch.
            for resting in [false, true] {
                let mut game = geometry(a, level, NEAR, 0);
                let f = &mut game.fighters[d];
                (f.guard, f.action, f.action_end) = (level, FighterAction::Parry, 106);
                let mut rest = [false; 2];
                rest[d] = resting;
                let r = resolve_both_ways(&game, rest);
                if resting {
                    assert_eq!(signals(&r, d), (100, 0, 0, 0, 2), "{a} {level:?} resting");
                    continue;
                }
                assert_eq!(signals(&r, d), (0, 0, 100, 0, 3), "{a} {level:?}");
                assert_eq!(action_of(&r, a), (FighterAction::Stunned, 101));
                assert_eq!(action_of(&r, d), (FighterAction::Neutral, 101));
            }
            // Clash before block and touch: a live hit at the same level, looking away (no
            // contact of its own), guard at the level.
            let mut game = geometry(a, level, NEAR, 0);
            arm(&mut game, d, level);
            game.fighters[d].guard = level;
            game.player_mut(d).facing = start_facing(a);
            assert!(contact(&game, a) && !contact(&game, d));
            let r = resolve_both_ways(&game, [false; 2]);
            for slot in 0..2 {
                assert_eq!(signals(&r, slot), (0, 0, 0, 100, 3), "{a} {level:?}");
            }
            // A live hit at the other level: no clash, a touch.
            let mut game = geometry(a, level, NEAR, 0);
            arm(&mut game, d, other);
            game.player_mut(d).facing = start_facing(a);
            let r = resolve_both_ways(&game, [false; 2]);
            assert_eq!(signals(&r, d), (100, 0, 0, 0, 2), "{a} {level:?}");
            assert_eq!(signals(&r, a), (0, 0, 0, 0, 3));
            // A hit that already landed does not clash: a touch.
            let mut game = geometry(a, level, NEAR, 0);
            arm(&mut game, d, level);
            game.fighters[d].attack_landed = true;
            let r = resolve_both_ways(&game, [false; 2]);
            assert_eq!(signals(&r, d), (100, 0, 0, 0, 2), "{a} {level:?}");
            // Block before touch: a neutral defender, guard at the level; at the other level, a
            // touch.
            for (guard, expected) in [(level, (0, 100, 0, 0, 3)), (other, (100, 0, 0, 0, 2))] {
                let mut game = geometry(a, level, NEAR, 0);
                game.fighters[d].guard = guard;
                let r = resolve_both_ways(&game, [false; 2]);
                assert_eq!(signals(&r, d), expected, "{a} {level:?} {guard:?}");
            }
        }
    }
}

// Déterminisme : les entrées tirées ouvrent des parades, en réussissent et en ratent, étourdissent,
// et donnent des chocs ; les tests de déterminisme plus haut couvrent donc ces règles.
#[test]
fn drawn_runs_parry_stun_and_clash() {
    let mut game = Sabre::new(2, 5);
    let mut rng = Rng::from_seed(77);
    let mut last = [StepInput::default(); 2];
    let (mut parries, mut parried, mut missed, mut stunned, mut clashes) = (0, 0, 0, 0, 0);
    for _ in 0..3600 {
        drawn_run(&mut game, &mut rng, &mut last, 1);
        let step = game.step();
        for slot in 0..2 {
            let v = game.fighter_view(slot);
            let starts = |action| u32::from(v.action == action && v.action_since == step);
            parries += starts(FighterAction::Parry);
            missed += starts(FighterAction::ParryMissed);
            stunned += u32::from(v.action == FighterAction::Stunned && v.action_since == step + 1);
            parried += u32::from(v.parried_at == step);
            clashes += u32::from(v.clashed_at == step);
        }
    }
    std::println!(
        "{parries} parries, {parried} parried, {missed} missed, {stunned} stunned, {clashes} \
         clashes"
    );
    assert!(parries >= 20, "only {parries} parries");
    assert!(missed >= 10, "only {missed} missed parries");
    assert!(parried >= 2, "only {parried} successful parries");
    assert_eq!(stunned, parried);
    // A clash counts once per fighter.
    assert!(clashes >= 2, "no clash");
}

// ---------------------------------------------------------------------------------------------
// Relecture de la tâche 3 : première image de la fenêtre, parade et temps mort, étourdi en
// plein dash.

// Première image de la fenêtre : un coup qui porte au pas même de l'appui de parade (100) est
// paré ; un coup qui porte au pas 99 ne l'est pas (bloqué ici, garde au niveau du coup).
#[test]
fn the_parry_window_starts_at_the_step_of_the_press() {
    for a in 0..2 {
        let d = 1 - a;
        for (press, t, parried) in [(91, 100, true), (90, 99, false)] {
            let start = duel(a, 90, NEAR);
            let game = assert_swap(
                &start,
                101,
                [idle(); 2],
                &[
                    (press, pair(a, attack(), idle())),
                    (100, pair(a, idle(), parry(HIGH))),
                ],
            );
            if parried {
                assert_eq!(signals(&game, d), (0, 0, 100, 0, 3), "{a} step {t}");
                assert_eq!(action_of(&game, a), (FighterAction::Stunned, 101));
            } else {
                assert_eq!(signals(&game, d), (0, 99, 0, 0, 3), "{a} step {t}");
                assert_eq!(action_of(&game, d), (FighterAction::Parry, 100));
            }
        }
    }
}

/// Towards the attacker `a`, for the defender (the facing of the attacker turned around).
fn towards_attacker(a: usize) -> Horizontal {
    if a == 0 { L } else { R }
}

// (H) Une fenêtre ouverte avant le temps mort ne pare pas pendant le temps mort (critère 8) :
// parade pressée au pas 100, dash-saut vers l'attaquant au pas 101 (le dash finit à ce pas, temps
// mort aux pas 102 à 107), coup qui porte au pas 102 : touche. Sans le dash, le même coup est paré.
#[test]
fn a_parry_window_does_not_parry_during_a_rest() {
    for a in 0..2 {
        let d = 1 - a;
        for dashed in [true, false] {
            let mut game = duel(a, 93, NEAR);
            let second = if dashed {
                let dash_jump = StepInput {
                    jump: PRESS,
                    ..defense(towards_attacker(a), Vertical::None)
                };
                pair(a, idle(), dash_jump)
            } else {
                [idle(); 2]
            };
            script(
                &mut game,
                102,
                [idle(); 2],
                &[
                    (93, pair(a, attack(), idle())),
                    (100, pair(a, idle(), parry(HIGH))),
                    (101, second),
                ],
            );
            assert_eq!(action_of(&game, d), (FighterAction::Parry, 100));
            assert_eq!(game.fighter_view(d).dash_rest_left > 0, dashed);
            // Back in reach, still (the dash-jump took it away).
            close_in(&mut game, a, NEAR);
            let game = assert_swap(&game, 103, [idle(); 2], &[]);
            let expected = if dashed {
                (102, 0, 0, 0, 2)
            } else {
                (0, 0, 102, 0, 3)
            };
            assert_eq!(signals(&game, d), expected, "{a} dashed {dashed}");
        }
    }
}

// (H) Une parade réussie au dernier pas d'un dash remet le temps mort du défenseur à 0 : le contre
// pressé au pas suivant part. Parade pressée au pas 100 (hors dash), dash vers l'attaquant pendant
// la fenêtre au pas 101, dash-saut qui le finit au pas 103, coup paré au pas 103, contre pressé
// au pas 104.
#[test]
fn a_parry_at_the_last_step_of_a_dash_still_gives_the_counter() {
    for a in 0..2 {
        let d = 1 - a;
        let toward = towards_attacker(a);
        let mut game = duel(a, 94, NEAR);
        script(
            &mut game,
            103,
            [idle(); 2],
            &[
                (94, pair(a, attack(), idle())),
                (100, pair(a, idle(), parry(HIGH))),
                (101, pair(a, idle(), defense(toward, Vertical::None))),
            ],
        );
        // Back in reach, standing, still dashing.
        close_in(&mut game, a, NEAR);
        assert!(body(&game, d).dash_left > 0, "{a}");
        assert_eq!(action_of(&game, d), (FighterAction::Parry, 100));
        game.advance(&pair(a, idle(), with_jump(toward, PRESS)));
        assert_eq!(signals(&game, d), (0, 0, 103, 0, 3), "{a}");
        assert_eq!(body(&game, d).dash_left, 0);
        assert_eq!(game.fighter_view(d).dash_rest_left, 0);
        game.advance(&pair(d, attack(), idle()));
        assert_eq!(action_of(&game, d), (FighterAction::Preparation, 104));
    }
}

// (H) Étourdi en plein dash : le dash s'arrête net ; l'étourdi qui ne presse rien ne bouge plus
// et reste à portée du contre. Attaque pressée au pas 94, dash vers le défenseur au pas 99 depuis
// 100 px derrière, coup paré au pas 103 (dash jusqu'au pas 107 sinon), contre pressé au pas 104,
// touche au pas 113.
#[test]
fn a_dash_stops_dead_when_stunned() {
    for a in 0..2 {
        let d = 1 - a;
        let towards_defender = if a == 0 { R } else { L };
        let mut game = duel(a, 94, NEAR);
        script(
            &mut game,
            99,
            [idle(); 2],
            &[(94, pair(a, attack(), idle()))],
        );
        game.place(
            a,
            Vec2 {
                x: MID - ahead(a) * 100 * PX,
                y: FLOOR,
            },
        );
        script(
            &mut game,
            104,
            [idle(); 2],
            &[
                (
                    99,
                    pair(a, defense(towards_defender, Vertical::None), idle()),
                ),
                (100, pair(a, idle(), parry(HIGH))),
            ],
        );
        assert_eq!(signals(&game, d), (0, 0, 103, 0, 3), "{a}");
        let p = body(&game, a).clone();
        assert_eq!((p.dash_left, p.vel), (0, Vec2::default()), "{a}");
        assert_eq!(game.fighter_view(a).dash_rest_left, 0);
        // Still in front of the defender.
        assert_eq!((body(&game, d).pos.x - p.pos.x).signum(), ahead(a));
        let start = game.clone();
        let game = assert_swap(
            &start,
            114,
            [idle(); 2],
            &[(104, pair(d, attack(), idle()))],
        );
        assert_eq!(signals(&game, a), (113, 0, 0, 0, 2), "{a}");
        assert_eq!(body(&game, a).pos, p.pos, "{a}: it did not move by itself");
    }
}

// =============================================================================================
// Spec 005, tâche 3 : la parade sur son propre bouton (critères 5, 6, 11 et 13, cas limites).
// Les critères 7 (parade ratée) et 8 (étourdi) sont dans les tests de la tâche 3 de la spec 003
// plus haut, mis à jour.

// Critère 11 : la parade s'ouvre sur l'appui de son bouton, sans direction ou en courant dans un
// sens, au sol comme en l'air ; le kit reçoit la même entrée que sans la parade, le déplacement
// continue.
#[test]
fn a_parry_opens_on_its_button_whatever_the_direction_on_the_ground_and_in_the_air() {
    for s in 0..2 {
        for h in [N, L, R] {
            for v in VERTICALS {
                for airborne in [false, true] {
                    let mut game = fighting_at(90);
                    hold_until(&mut game, 100, pair(s, go(h, v), idle()));
                    if airborne {
                        let mut pos = body(&game, s).pos;
                        pos.y -= 40 * PX;
                        game.place(s, pos);
                    }
                    let mut plain = game.clone();
                    game.advance(&pair(s, parry_going(h, v), idle()));
                    plain.advance(&pair(s, go(h, v), idle()));
                    let what = std::format!("{s} {h:?} {v:?} airborne {airborne}");
                    assert_eq!(action_of(&game, s), (FighterAction::Parry, 100), "{what}");
                    assert_eq!(body(&game, s), body(&plain, s), "{what}");
                    assert_eq!(body(&game, s).on_ground, !airborne, "{what}");
                }
            }
        }
    }
}

// Critère 11 et ADR 0013 : le bouton seulement tenu n'ouvre rien, ni depuis l'état neutre, ni à la
// fin d'une parade ratée tenue depuis son appui.
#[test]
fn a_parry_button_only_held_opens_nothing() {
    let held = StepInput {
        parry: HOLD,
        ..idle()
    };
    for s in 0..2 {
        let mut game = fighting_at(100);
        let mut plain = game.clone();
        hold_until(&mut game, 140, pair(s, held, idle()));
        hold_until(&mut plain, 140, [idle(); 2]);
        assert_eq!(game, plain, "{s}");

        let mut game = fighting_at(100);
        game.advance(&pair(s, parry(HIGH), idle()));
        hold_until(&mut game, 160, pair(s, held, idle()));
        assert_eq!(action_of(&game, s), (FighterAction::Neutral, 125), "{s}");
    }
}

// Critère 13 (P) : parade et dash pressés au même pas, la parade l'emporte : le dash ne part pas,
// le kit reçoit l'entrée sans Défense, avec ou sans direction.
#[test]
fn parry_and_dash_at_the_same_step_the_parry_wins() {
    for s in 0..2 {
        for h in [N, L, R] {
            for v in VERTICALS {
                let mut game = fighting_at(100);
                let mut plain = game.clone();
                let both = StepInput {
                    parry: PRESS,
                    ..defense(h, v)
                };
                game.advance(&pair(s, both, idle()));
                plain.advance(&pair(s, go(h, v), idle()));
                assert_eq!(action_of(&game, s), (FighterAction::Parry, 100));
                assert_eq!(body(&game, s), body(&plain, s), "{s} {h:?} {v:?}");
                let p = body(&game, s);
                assert_eq!((p.dash_cooldown, p.dash_early_at), (0, 0));
            }
        }
    }
}

// Choix de la tâche (la spec ne dit rien) : quand la parade ne peut pas s'ouvrir (pendant sa
// propre attaque), Défense pressée au même pas reste un dash.
#[test]
fn parry_and_dash_when_the_parry_cannot_open_dash() {
    for s in 0..2 {
        let mut game = fighting_at(100);
        game.advance(&pair(s, attack(), idle()));
        let both = StepInput {
            parry: PRESS,
            ..defense(R, Vertical::None)
        };
        game.advance(&pair(s, both, idle()));
        assert_eq!(action_of(&game, s), (FighterAction::Preparation, 100));
        let p = body(&game, s);
        assert_eq!((p.pose, p.pose_since), (Pose::Dash, 101), "{s}");
    }
}

// Critères 5 et 11 : en marchant vers l'attaquant, la parade pressée en mouvement pare le coup qui
// porte pendant sa fenêtre ; l'attaquant est étourdi.
#[test]
fn a_parry_while_moving_parries() {
    for a in 0..2 {
        let d = 1 - a;
        let toward = go(towards_attacker(a), Vertical::None);
        let start = duel(a, 94, 100 * PX);
        let game = assert_swap(
            &start,
            104,
            pair(a, idle(), toward),
            &[
                (94, pair(a, attack(), toward)),
                (
                    100,
                    pair(a, idle(), parry_going(towards_attacker(a), Vertical::None)),
                ),
            ],
        );
        assert_eq!(signals(&game, d), (0, 0, 103, 0, 3), "{a}");
        assert_eq!(action_of(&game, a), (FighterAction::Stunned, 104));
        assert_ne!(
            body(&game, d).pos.x,
            MID + ahead(a) * 100 * PX,
            "{a}: it walked"
        );
    }
}

// Critère 6 : jamais de dos. Un défenseur qui regarde dans le même sens que l'attaquant au pas du
// contact est touché pendant sa fenêtre : tourné dès le départ, ou parti en marchant dans le sens
// opposé à l'attaquant après avoir pressé la parade.
#[test]
fn a_parry_never_parries_from_behind() {
    for a in 0..2 {
        let d = 1 - a;
        let away = if a == 0 { R } else { L };
        let mut turned = duel(a, 94, NEAR);
        turned.player_mut(d).facing = start_facing(a);
        let walk = go(away, Vertical::None);
        let cases: [(Sabre, &[Press]); 2] = [
            (
                turned,
                &[
                    (94, pair(a, attack(), idle())),
                    (100, pair(a, idle(), parry(HIGH))),
                ],
            ),
            (
                duel(a, 94, NEAR),
                &[
                    (94, pair(a, attack(), idle())),
                    (100, pair(a, idle(), parry_going(away, Vertical::None))),
                    (101, pair(a, idle(), walk)),
                    (102, pair(a, idle(), walk)),
                    (103, pair(a, idle(), walk)),
                ],
            ),
        ];
        for (start, presses) in cases {
            let game = assert_swap(&start, 104, [idle(); 2], presses);
            assert_eq!(body(&game, d).facing, start_facing(a), "{a}");
            assert_eq!(signals(&game, d), (103, 0, 0, 0, 2), "{a}");
            assert_eq!(game.match_view().phase, MatchPhase::HitStop);
        }
    }
}

// Cas limite : dos à dos, aucune parade, tout coup qui donne un contact touche. Le défenseur se
// tient 10 px derrière le milieu du corps de l'attaquant, dans sa zone de coup. Témoins : le même
// défenseur tourné vers l'attaquant pare ; au même x, (choix de la tâche) des regards opposés
// parent et des regards dans le même sens touchent.
#[test]
fn back_to_back_nothing_is_parried() {
    for a in 0..2 {
        let d = 1 - a;
        for level in [Guard::High, Guard::Low] {
            for (dx, facing, parried) in [
                (-10 * PX, start_facing(d), false),
                (-10 * PX, start_facing(a), false),
                (NEAR, start_facing(d), true),
                (0, start_facing(d), true),
                (0, start_facing(a), false),
            ] {
                let mut game = geometry(a, level, dx, 0);
                game.player_mut(d).facing = facing;
                let f = &mut game.fighters[d];
                (f.guard, f.action, f.action_end) = (level, FighterAction::Parry, 106);
                assert!(contact(&game, a), "{a} {dx} {facing:?}");
                let r = resolve_both_ways(&game, [false; 2]);
                let expected = if parried {
                    (0, 0, 100, 0, 3)
                } else {
                    (100, 0, 0, 0, 2)
                };
                assert_eq!(signals(&r, d), expected, "{a} {level:?} {dx} {facing:?}");
            }
        }
    }
}

mod rounds;
