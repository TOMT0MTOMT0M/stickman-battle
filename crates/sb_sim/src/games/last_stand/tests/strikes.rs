//! Tests de la tâche 12 de la spec 006 : les coups (critères 10, 11, 12, 17 et 19, et
//! l'application du multiplicateur du critère 7). Positions posées à la main. Numéros de pas de
//! la convention : coup pressé au pas P, préparation aux pas P à P + 5, actif aux pas P + 6 à
//! P + 9, récupération aux pas P + 10 à P + 21, neutre au pas P + 22 ; une touche au pas H, perte
//! de contrôle aux pas H + 1 à H + 18.

use super::*;

/// Action pressed, with `vertical` held.
pub(super) fn strike(vertical: Vertical) -> StepInput {
    StepInput {
        direction: Direction {
            horizontal: N,
            vertical,
        },
        action: PRESS,
        ..StepInput::default()
    }
}

/// Feet at `dx`, `dy` px from the middle of the top of the platform (y downwards).
pub(super) fn at(dx: i32, dy: i32) -> Vec2 {
    Vec2 {
        x: MIDDLE_X + px(dx),
        y: PLATFORM_TOP + px(dy),
    }
}

/// `players` players: slot 0 at `at(0, 0)` facing right, the others far on the left, out of
/// reach, facing right too.
pub(super) fn duel(players: usize, seed: u64) -> LastStand {
    let mut game = steady(players, seed);
    for slot in 0..players {
        game.place(slot, at(-500, 0));
        game.players[slot].body.facing = Facing::Right;
    }
    game.place(0, at(0, 0));
    game
}

/// Plays one step with `inputs` for the slots it names, the empty input for the others.
pub(super) fn play(game: &mut LastStand, inputs: &[(usize, StepInput)]) {
    let mut all = vec![idle(); game.player_count()];
    for &(slot, input) in inputs {
        all[slot] = input;
    }
    game.advance(&all);
}

pub(super) fn view(game: &LastStand, slot: usize) -> ContenderView {
    game.contender_view(slot)
}

pub(super) fn velocity(out: i32, vertical: i32) -> Vec2 {
    Vec2 {
        x: out * PX,
        y: vertical * PX,
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 10 : préparation de 6 pas, actif de 4, récupération de 12 ; Action pressée hors de
// l'état neutre ignorée, sans mémoire.

#[test]
fn a_strike_is_6_steps_of_preparation_4_active_12_of_recovery() {
    for airborne in [false, true] {
        let mut game = duel(2, 1);
        idle_until(&mut game, 100);
        if airborne {
            // High in the air beside the platform: the whole strike happens before the fall
            // ends.
            game.place(0, at(-800, -1000));
        }
        play(&mut game, &[(0, strike(Vertical::None))]);
        assert_eq!(body(&game, 0).on_ground, !airborne);
        let expected = |step: u32| match step {
            100..=105 => (ContenderAction::Preparation, 100),
            106..=109 => (ContenderAction::Active, 106),
            110..=121 => (ContenderAction::Recovery, 110),
            _ => unreachable!(),
        };
        let v = view(&game, 0);
        assert_eq!((v.action, v.action_since), expected(100));
        // Action pressed at each step until the end of the recovery: ignored.
        for step in 101..=121 {
            play(&mut game, &[(0, strike(Vertical::None))]);
            let v = view(&game, 0);
            assert_eq!((v.action, v.action_since), expected(step), "{step}");
        }
        // No memory: neutral at step 122 without a press, a new strike at step 123.
        play(&mut game, &[]);
        let v = view(&game, 0);
        assert_eq!((v.action, v.action_since), (ContenderAction::Neutral, 122));
        play(&mut game, &[(0, strike(Vertical::None))]);
        let v = view(&game, 0);
        assert_eq!(
            (v.action, v.action_since),
            (ContenderAction::Preparation, 123)
        );
    }
}

// Un coup ne touche qu'à ses pas actifs, une seule fois par cible : la cible dans la zone dès
// l'appui est touchée au premier pas actif ; remise dans la zone au pas suivant, elle n'est plus
// touchée par ce coup. Le déplacement de l'attaquant reste libre pendant le coup.
#[test]
fn a_strike_touches_at_its_first_active_step_and_each_target_once() {
    let mut game = duel(2, 1);
    game.place(1, at(50, 0));
    play(&mut game, &[(0, strike(Vertical::None))]);
    for _ in 2..=6 {
        play(&mut game, &[]);
        assert_eq!(view(&game, 1).hit_at, 0);
    }
    play(&mut game, &[]);
    assert_eq!((view(&game, 1).hit_at, view(&game, 1).hit_by), (7, 0b01));
    assert_eq!(game.players[0].struck, 0b10);
    for step in 8..=10 {
        game.place(1, at(50, 0));
        play(&mut game, &[]);
        assert_eq!(view(&game, 1).hit_at, 7, "{step}");
        assert_eq!(view(&game, 0).action, ContenderAction::Active);
    }
    assert_eq!(view(&game, 1).knocked_left, 18 - 3);

    // The attacker runs during its strike, as without it.
    let mut runs = duel(2, 1);
    let mut strikes = runs.clone();
    play(
        &mut strikes,
        &[(
            0,
            StepInput {
                action: PRESS,
                ..go(L)
            },
        )],
    );
    play(&mut runs, &[(0, go(L))]);
    for _ in 0..21 {
        play(&mut strikes, &[(0, go(L))]);
        play(&mut runs, &[(0, go(L))]);
        assert_eq!(body(&strikes, 0), body(&runs, 0));
    }
}

// Un coup peut toucher plusieurs cibles au même pas ; ni celle qui est derrière, ni celle qui
// affleure le bout de la zone.
#[test]
fn a_strike_touches_several_targets() {
    let mut game = duel(5, 2);
    game.place(1, at(30, 0));
    game.place(2, at(80, 0));
    game.place(3, at(-30, 0));
    game.place(4, at(104, 0));
    play(&mut game, &[(0, strike(Vertical::None))]);
    idle_until(&mut game, 8);
    let hits: Vec<u32> = (1..5).map(|slot| view(&game, slot).hit_at).collect();
    assert_eq!(hits, [7, 7, 0, 0]);
    for slot in [1, 2] {
        assert_eq!(body(&game, slot).vel, velocity(900, -300));
        assert_eq!(view(&game, slot).hit_by, 0b1);
        assert_eq!(body(&game, slot).facing, Facing::Right, "facing kept");
    }
    assert_eq!(game.players[0].struck, 0b110);
}

// ---------------------------------------------------------------------------------------------
// Critère 11 : les zones et leurs bornes exactes, pour les deux regards (rectangles
// semi-ouverts). Résolution seule, sur des états posés à la main, sans déplacement.

/// Slot 0 active with `strike`, facing `facing`, feet 400 px above the platform; slot 1 with its
/// feet `dx`, `dy` units away (x towards the facing, y downwards). True if the strikes of a step
/// touch slot 1.
fn touches(strike: Strike, facing: Facing, dx: i32, dy: i32) -> bool {
    let mut game = steady(2, 1);
    let feet = at(0, -400);
    let sign = match facing {
        Facing::Right => 1,
        Facing::Left => -1,
    };
    game.place(0, feet);
    game.place(
        1,
        Vec2 {
            x: feet.x + sign * dx,
            y: feet.y + dy,
        },
    );
    let a = &mut game.players[0];
    a.body.facing = facing;
    a.strike = strike;
    a.action = ContenderAction::Active;
    game.resolve_strikes(1);
    let touched = game.players[1].hit_at == 1;
    assert_eq!(game.players[0].hit_at, 0, "never the attacker itself");
    touched
}

#[test]
fn the_normal_strike_covers_90_px_ahead_on_the_whole_height_of_the_body() {
    let (w, h) = (BODY_WIDTH / 2, BODY_HEIGHT);
    for facing in [Facing::Right, Facing::Left] {
        let t = |dx, dy| touches(Strike::Normal, facing, dx, dy);
        // Ahead: the box of the target reaches into [0, 90 px[.
        assert!(t(px(90) + w - 1, 0));
        assert!(!t(px(90) + w, 0));
        // Behind: only a box that overlaps the middle of the attacker.
        assert!(t(-w + 1, 0));
        assert!(!t(-w, 0));
        // Height: the whole box of the attacker, 96 px.
        assert!(t(px(40), h - 1));
        assert!(!t(px(40), h));
        assert!(t(px(40), -h + 1));
        assert!(!t(px(40), -h));
    }
}

#[test]
fn the_strike_up_covers_a_band_of_48_px_above_the_head() {
    let (w, h) = (BODY_WIDTH / 2, BODY_HEIGHT);
    for facing in [Facing::Right, Facing::Left] {
        let t = |dx, dy| touches(Strike::Up, facing, dx, dy);
        // Not a body at its own height, nor under it.
        assert!(!t(px(40), 0));
        assert!(!t(px(40), px(30)));
        // Feet in the band [head − 48 px, head[, or a head that reaches into it.
        assert!(t(px(40), -1));
        assert!(t(px(40), -h));
        assert!(t(px(40), -h - px(48) + 1));
        assert!(!t(px(40), -h - px(48)));
        // Same width as the normal strike.
        assert!(t(px(90) + w - 1, -px(100)));
        assert!(!t(px(90) + w, -px(100)));
        assert!(t(-w + 1, -px(100)));
        assert!(!t(-w, -px(100)));
    }
}

#[test]
fn the_strike_down_covers_a_band_of_48_px_under_the_feet() {
    let (w, h) = (BODY_WIDTH / 2, BODY_HEIGHT);
    for facing in [Facing::Right, Facing::Left] {
        let t = |dx, dy| touches(Strike::Down, facing, dx, dy);
        // Not a body at its own height, nor above it.
        assert!(!t(px(40), 0));
        assert!(!t(px(40), -px(30)));
        // A head in the band [feet, feet + 48 px[.
        assert!(t(px(40), 1));
        assert!(t(px(40), h + px(48) - 1));
        assert!(!t(px(40), h + px(48)));
        // Same width as the normal strike.
        assert!(t(px(90) + w - 1, px(100)));
        assert!(!t(px(90) + w, px(100)));
        assert!(t(-w + 1, px(100)));
        assert!(!t(-w, px(100)));
    }
}

// La direction est prise au pas de l'appui : Haut donne le coup haut, au sol comme en l'air ;
// Bas en l'air le coup bas ; Bas au sol un coup normal ; la direction horizontale n'y fait rien ;
// changer de direction après l'appui ne change pas le coup.
#[test]
fn the_direction_is_taken_at_the_press_and_down_on_the_ground_is_normal() {
    for (airborne, vertical, expected) in [
        (false, Vertical::None, Strike::Normal),
        (false, Vertical::Up, Strike::Up),
        (false, Vertical::Down, Strike::Normal),
        (true, Vertical::None, Strike::Normal),
        (true, Vertical::Up, Strike::Up),
        (true, Vertical::Down, Strike::Down),
    ] {
        for horizontal in [N, L, R] {
            let mut game = duel(2, 3);
            if airborne {
                game.place(0, at(0, -300));
            }
            let press = StepInput {
                direction: Direction {
                    horizontal,
                    vertical,
                },
                ..strike(vertical)
            };
            play(&mut game, &[(0, press)]);
            assert_eq!(body(&game, 0).on_ground, !airborne);
            assert_eq!(view(&game, 0).strike, expected, "{airborne} {vertical:?}");
            // Another direction held afterwards changes nothing.
            for vertical in VERTICALS {
                let hold = StepInput {
                    direction: Direction {
                        horizontal,
                        vertical,
                    },
                    ..idle()
                };
                play(&mut game, &[(0, hold)]);
                assert_eq!(view(&game, 0).strike, expected);
            }
        }
    }

    // Bas au sol frappe sur toute la hauteur, comme le coup normal : une cible debout à côté
    // est touchée, et projetée comme par le coup normal.
    let mut game = duel(2, 3);
    game.place(1, at(50, 0));
    play(&mut game, &[(0, strike(Vertical::Down))]);
    idle_until(&mut game, 8);
    assert_eq!(view(&game, 1).hit_at, 7);
    assert_eq!(body(&game, 1).vel, velocity(900, -300));
}

// ---------------------------------------------------------------------------------------------
// Critère 12 : projection qui remplace la vitesse, dans le sens où regarde l'attaquant.

#[test]
fn knockbacks_of_the_three_strikes() {
    for (strike, out, vertical) in [
        (Strike::Normal, 900, -300),
        (Strike::Up, 200, -1000),
        (Strike::Down, 0, 800),
    ] {
        assert_eq!(
            knockback(strike, Facing::Right, 1000, 1000),
            velocity(out, vertical)
        );
        assert_eq!(
            knockback(strike, Facing::Left, 1000, 1000),
            velocity(-out, vertical)
        );
    }
}

/// Slot 0 strikes with `vertical` held at step 1, facing `facing`; at the end of step 6 (just
/// before its first active step), both players are put still, slot 0 at `attacker`, slot 1 at
/// `target` with the speed `speed`. Returns the game after step 7.
fn real_hit(
    vertical: Vertical,
    facing: Facing,
    attacker: Vec2,
    target: Vec2,
    speed: Vec2,
) -> LastStand {
    let mut game = duel(2, 4);
    game.place(0, attacker);
    game.players[0].body.facing = facing;
    play(&mut game, &[(0, strike(vertical))]);
    idle_until(&mut game, 7);
    game.place(0, attacker);
    game.place(1, target);
    game.players[1].body.vel = speed;
    play(&mut game, &[]);
    assert_eq!(view(&game, 1).hit_at, 7);
    game
}

#[test]
fn the_knockback_replaces_the_speed_where_the_attacker_faces() {
    let speed = velocity(-400, 500);
    for (facing, sign) in [(Facing::Right, 1), (Facing::Left, -1)] {
        // Normal, on the ground.
        let game = real_hit(Vertical::None, facing, at(0, 0), at(sign * 50, 0), speed);
        assert_eq!(body(&game, 1).vel, velocity(sign * 900, -300));
        // Up, from the ground, on a target in the air above the head.
        let game = real_hit(Vertical::Up, facing, at(0, 0), at(sign * 30, -120), speed);
        assert_eq!(body(&game, 1).vel, velocity(sign * 200, -1000));
        // Down, in the air, on a target under the feet: straight down.
        let game = real_hit(
            Vertical::Down,
            facing,
            at(-900, -400),
            at(-900 + sign * 30, -350),
            speed,
        );
        assert_eq!(body(&game, 1).vel, velocity(0, 800));
    }
}

// L'action en cours de la cible est annulée : touchée pendant sa préparation, elle repasse au
// neutre au pas de la touche et son coup ne part jamais.
#[test]
fn the_target_loses_its_action() {
    let mut game = duel(2, 5);
    game.place(1, at(50, 0));
    game.players[1].body.facing = Facing::Left;
    play(&mut game, &[(0, strike(Vertical::None))]);
    idle_until(&mut game, 4);
    // Slot 1 strikes at step 4: it would be active at step 10, out of reach by then anyway.
    play(&mut game, &[(1, strike(Vertical::None))]);
    idle_until(&mut game, 7);
    play(&mut game, &[]);
    let v = view(&game, 1);
    assert_eq!(
        (v.action, v.action_since, v.hit_at),
        (ContenderAction::Neutral, 7, 7)
    );
    for _ in 8..=30 {
        play(&mut game, &[]);
        assert_eq!(view(&game, 1).action, ContenderAction::Neutral);
    }
    assert_eq!(view(&game, 0).hit_at, 0, "the strike of slot 1 never came");
}

// Deux joueurs qui se frappent au même pas sont touchés tous les deux, sans choc : chacun
// projeté par le coup de l'autre, son action annulée, ses 18 pas de perte de contrôle.
#[test]
fn crossed_strikes_touch_both_without_a_clash() {
    let mut game = duel(2, 6);
    game.place(1, at(60, 0));
    game.players[1].body.facing = Facing::Left;
    play(
        &mut game,
        &[(0, strike(Vertical::None)), (1, strike(Vertical::None))],
    );
    idle_until(&mut game, 8);
    for (slot, by, out) in [(0, 0b10, -900), (1, 0b01, 900)] {
        let v = view(&game, slot);
        assert_eq!(
            (v.hit_at, v.hit_by, v.knocked_left, v.action),
            (7, by, 18, ContenderAction::Neutral),
            "{slot}"
        );
        assert_eq!(body(&game, slot).vel, velocity(out, -300));
    }
}

// (H) Une projection vers le haut décolle tout de suite une cible posée sur la plateforme :
// juste après la touche, plus de contact au sol, et la sortie de la plateforme est comptée au pas
// de la touche ; au pas suivant, le kit ne la freine pas au sol. Une projection vers le bas
// laisse au sol une cible qui y est.
#[test]
fn a_knockback_upwards_lifts_a_target_off_the_platform() {
    for vertical in [Vertical::None, Vertical::Up] {
        let target = if vertical == Vertical::Up {
            // On the platform, its feet in the band above the head of an attacker standing
            // lower, beside the platform, out of reach of its ledge (more than 24 px).
            at(-680, 0)
        } else {
            at(50, 0)
        };
        let attacker = if vertical == Vertical::Up {
            at(-740, 110)
        } else {
            at(0, 0)
        };
        let game = real_hit(vertical, Facing::Right, attacker, target, Vec2::default());
        let p = body(&game, 1);
        assert!(!p.on_ground, "{vertical:?}");
        assert_eq!(view(&game, 1).left_platform_at, 7, "{vertical:?}");
        let out = p.vel.x;
        let mut next = game.clone();
        play(&mut next, &[]);
        assert_eq!(body(&next, 1).vel.x, out, "{vertical:?}: not braked");
        assert!(!body(&next, 1).on_ground);
    }
    // Down, on a target standing on the platform: still on the ground, nothing left.
    let mut game = steady(2, 1);
    game.place(0, at(0, -120));
    game.place(1, at(30, 0));
    let a = &mut game.players[0];
    a.body.facing = Facing::Right;
    a.strike = Strike::Down;
    a.action = ContenderAction::Active;
    game.resolve_strikes(1);
    assert_eq!(game.players[1].hit_at, 1);
    assert!(game.players[1].body.on_ground);
    assert_eq!(game.players[1].left_platform_at, 0);
}

// Pendant les 18 pas qui suivent une touche (pas 8 à 25 pour une touche au pas 7), la cible ne
// peut rien faire : les entrées les plus folles (course, saut, double saut, coup, parade, Bas)
// donnent le même état que l'entrée vide ; en l'air, sa vitesse horizontale est gardée (H), la
// gravité continue. Au pas 26, elle rejoue.
#[test]
fn a_target_can_do_nothing_for_18_steps() {
    let mut wild_game = duel(2, 7);
    wild_game.place(1, at(50, 0));
    play(&mut wild_game, &[(0, strike(Vertical::None))]);
    idle_until(&mut wild_game, 7);
    play(&mut wild_game, &[]);
    assert_eq!(view(&wild_game, 1).knocked_left, 18);
    assert!(body(&wild_game, 1).double_jump_ready);
    let mut quiet = wild_game.clone();
    let mut airborne = 0;
    for step in 8..=25u32 {
        let wild = StepInput {
            direction: Direction {
                horizontal: if step % 2 == 0 { L } else { R },
                vertical: VERTICALS[step as usize % 3],
            },
            jump: PRESS,
            action: PRESS,
            defense: PRESS,
            parry: PRESS,
        };
        play(&mut wild_game, &[(1, wild)]);
        play(&mut quiet, &[]);
        assert_eq!(wild_game, quiet, "{step}");
        let p = body(&wild_game, 1);
        if !p.on_ground {
            airborne += 1;
            assert_eq!(p.vel.x, 900 * PX, "{step}: kept in the air");
        }
        assert_eq!(
            view(&wild_game, 1).knocked_left,
            u8::try_from(25 - step).unwrap()
        );
        assert_eq!(view(&wild_game, 1).action, ContenderAction::Neutral);
    }
    assert!(airborne >= 10, "{airborne} steps in the air");
    play(&mut wild_game, &[(1, strike(Vertical::None))]);
    let v = view(&wild_game, 1);
    assert_eq!(
        (v.action, v.action_since),
        (ContenderAction::Preparation, 26)
    );
}

// ---------------------------------------------------------------------------------------------
// Critère 7, appliqué : le multiplicateur de la mort subite sur toutes les composantes.

/// The knockback of a normal strike whose first active step is `contact`.
fn knockback_at(contact: u32) -> Vec2 {
    let mut game = duel(2, 8);
    game.place(1, at(50, 0));
    idle_until(&mut game, contact - 6);
    game.place(0, at(0, 0));
    game.place(1, at(50, 0));
    play(&mut game, &[(0, strike(Vertical::None))]);
    idle_until(&mut game, contact + 1);
    assert_eq!(view(&game, 1).hit_at, contact);
    body(&game, 1).vel
}

#[test]
fn the_sudden_death_multiplies_every_component() {
    assert_eq!(knockback_at(4199), velocity(900, -300));
    assert_eq!(knockback_at(4200), velocity(1350, -450));
    assert_eq!(knockback_at(4499), velocity(1350, -450));
    assert_eq!(knockback_at(4500), velocity(1575, -525));
    assert_eq!(knockback_at(4800), velocity(1800, -600));
    for (strike, out, vertical) in [
        (Strike::Normal, 1350, -450),
        (Strike::Up, 300, -1500),
        (Strike::Down, 0, 1200),
    ] {
        assert_eq!(
            knockback(strike, Facing::Left, knockback_permille(4200), 1000),
            velocity(-out, vertical)
        );
    }
}

// Arrondi à l'unité la plus proche, moitiés loin de 0, le même des deux côtés ; les deux
// multiplicateurs (mort subite et charge) se multiplient (P) ; garde contre le débordement.
#[test]
fn knockbacks_are_rounded_to_the_nearest_unit() {
    for (v, a, b, expected) in [
        (1, 1500, 1000, 2),
        (1, 1250, 1000, 1),
        (3, 1250, 1000, 4),
        (2, 1250, 1000, 3),
        (1000, 1500, 1800, 2700),
        (7, 1750, 1300, 16),
        (0, 9999, 9999, 0),
    ] {
        assert_eq!(scaled(v, a, b), expected, "{v} {a} {b}");
        assert_eq!(scaled(-v, a, b), -expected, "{v} {a} {b}");
    }
    assert_eq!(scaled(i32::MAX, u32::MAX, u32::MAX), 1 << 29);
    assert_eq!(scaled(i32::MIN, u32::MAX, u32::MAX), -(1 << 29));
    // The greatest knockbacks of a game: the cap of the sudden death (× 10) times a full charge
    // (× 1.8), far under the guard.
    for (strike, out, vertical) in [
        (Strike::Normal, 16_200, -5_400),
        (Strike::Up, 3_600, -18_000),
        (Strike::Down, 0, 14_400),
    ] {
        let max = knockback(strike, Facing::Right, knockback_permille(u32::MAX), 1800);
        assert_eq!(max, velocity(out, vertical), "{strike:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 17 : dernier touché, fenêtre de 180 pas, plusieurs attaquants.

/// 4 players: slot 0 hits slot 1 at step 7; slot 1 is eliminated at the end of step
/// `7 + after`. Returns the game after that step.
fn eliminated_after(after: u32, attacker_out_at: Option<u32>) -> LastStand {
    let mut game = duel(4, 9);
    game.place(1, at(50, 0));
    play(&mut game, &[(0, strike(Vertical::None))]);
    idle_until(&mut game, 8);
    assert_eq!((view(&game, 1).hit_at, view(&game, 1).hit_by), (7, 0b1));
    if let Some(out) = attacker_out_at {
        idle_until(&mut game, out);
        above_the_line(&mut game, 0, FIRST_FALL);
        play(&mut game, &[]);
        assert_eq!(view(&game, 0).eliminated_at, out);
    }
    idle_until(&mut game, 7 + after);
    above_the_line(&mut game, 1, FIRST_FALL);
    play(&mut game, &[]);
    assert_eq!(view(&game, 1).eliminated_at, 7 + after);
    game
}

#[test]
fn a_fall_at_most_180_steps_after_the_hit_gives_a_push() {
    for (after, pushes) in [(179, 1), (180, 1), (181, 0)] {
        let game = eliminated_after(after, None);
        assert_eq!(view(&game, 0).pushes, pushes, "{after}");
        assert_eq!(view(&game, 1).pushes, 0);
    }
    // Even when the attacker was eliminated in between.
    let game = eliminated_after(150, Some(60));
    assert_eq!(view(&game, 0).pushes, 1);
}

// Deux attaquants qui touchent la même cible au même pas ont tous les deux le bonus ; la
// dernière projection écrite, dans l'ordre des emplacements, l'emporte (P). Une touche suivante
// remplace les derniers touchants.
#[test]
fn two_attackers_at_the_same_step_both_get_the_push() {
    let setup = || {
        let mut game = duel(4, 10);
        game.place(1, at(50, 0));
        game.place(2, at(120, 0));
        game.players[2].body.facing = Facing::Left;
        play(
            &mut game,
            &[(0, strike(Vertical::None)), (2, strike(Vertical::None))],
        );
        idle_until(&mut game, 8);
        game
    };
    let mut game = setup();
    let v = view(&game, 1);
    assert_eq!((v.hit_at, v.hit_by), (7, 0b101));
    assert_eq!(body(&game, 1).vel, velocity(-900, -300), "slot 2 wins");
    idle_until(&mut game, 50);
    above_the_line(&mut game, 1, FIRST_FALL);
    play(&mut game, &[]);
    let pushes: Vec<u8> = (0..4).map(|s| view(&game, s).pushes).collect();
    assert_eq!(pushes, [1, 0, 1, 0]);

    // Hit again by slot 2 alone: only slot 2 gets the push.
    let mut game = setup();
    idle_until(&mut game, 40);
    game.place(1, at(50, 0));
    game.place(2, at(120, 0));
    play(&mut game, &[(2, strike(Vertical::None))]);
    idle_until(&mut game, 47);
    let v = view(&game, 1);
    assert_eq!((v.hit_at, v.hit_by), (46, 0b100));
    above_the_line(&mut game, 1, FIRST_FALL);
    play(&mut game, &[]);
    let pushes: Vec<u8> = (0..4).map(|s| view(&game, s).pushes).collect();
    assert_eq!(pushes, [0, 0, 1, 0]);
}

// Critère 9 avec de vraies poussées : à sortie de plateforme égale, le joueur qui a le plus de
// poussées est devant, sans tirage. (H) Une poussée gagnée au pas même de l'élimination compte :
// l'attaquant et sa cible tombent ensemble, l'attaquant est devant.
#[test]
fn pushes_break_a_tie_of_the_same_step() {
    for seed in 0..8 {
        let mut game = duel(3, seed);
        game.place(1, at(50, 0));
        play(&mut game, &[(0, strike(Vertical::None))]);
        idle_until(&mut game, 20);
        above_the_line(&mut game, 0, FIRST_FALL);
        above_the_line(&mut game, 1, FIRST_FALL);
        game.players[0].left_platform_at = 15;
        game.players[1].left_platform_at = 15;
        let rng = game.rng.clone();
        play(&mut game, &[]);
        assert_eq!(view(&game, 0).pushes, 1);
        assert_eq!(game.ranking(), vec![2, 3, 1], "seed {seed}");
        assert_eq!(game.rng, rng, "no draw");
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 19 : rien d'autre. Se poser sur un joueur n'a aucun effet ; aucun arrêt sur image ; un
// éliminé ne touche ni n'est touché.

#[test]
fn landing_on_a_player_does_nothing() {
    let mut on_top = duel(2, 11);
    on_top.place(0, at(0, -200));
    on_top.place(1, at(0, 0));
    // The same falls, one of the two players moved away.
    let mut alone = on_top.clone();
    alone.place(1, at(-500, 0));
    let mut apart = on_top.clone();
    apart.place(0, at(-300, -200));
    for _ in 0..60 {
        for game in [&mut on_top, &mut alone, &mut apart] {
            play(game, &[]);
        }
        assert_eq!(body(&on_top, 0), body(&alone, 0));
        assert_eq!(body(&on_top, 1), body(&apart, 1));
        assert_eq!(view(&on_top, 1), view(&apart, 1));
    }
    assert!(body(&on_top, 0).on_ground);
    assert_eq!(body(&on_top, 0).pos, at(0, 0));
    assert_eq!(view(&on_top, 1).hit_at, 0);
}

#[test]
fn no_hit_stop() {
    let run = |target_x: i32| {
        let mut game = duel(3, 12);
        game.place(1, at(target_x, 0));
        game.place(2, at(-300, 0));
        play(&mut game, &[(0, strike(Vertical::None)), (2, go(R))]);
        for _ in 2..=12 {
            play(&mut game, &[(2, go(R))]);
        }
        game
    };
    let (hit, miss) = (run(50), run(400));
    assert_eq!(view(&hit, 1).hit_at, 7);
    assert_eq!(view(&miss, 1).hit_at, 0);
    assert_eq!(hit.step(), 12);
    assert_eq!(body(&hit, 2), body(&miss, 2), "the others go on");
    assert_eq!(view(&hit, 0), view(&miss, 0), "the attacker goes on");
}

#[test]
fn an_eliminated_player_neither_strikes_nor_is_struck() {
    for eliminated in [0, 1] {
        let mut game = steady(3, 1);
        game.place(0, at(0, 0));
        game.place(1, at(50, 0));
        game.players[0].body.facing = Facing::Right;
        game.players[0].action = ContenderAction::Active;
        game.players[eliminated].eliminated_at = 1;
        game.resolve_strikes(2);
        assert_eq!(game.players[1].hit_at, 0, "{eliminated}");
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 20 avec les coups : parties tirées où touchent des coups des trois sortes ;
// déterminisme long, et reprise depuis trois copies : juste avant la première touche, à la fin
// du pas de cette touche, et entre elle et la première élimination qui rapporte une poussée.
// Après chaque copie, au moins une poussée, et une élimination.

/// Inputs drawn as in the drawn runs, with more strikes, each one with a vertical direction
/// drawn among the three so that the strikes up and down happen; recorded for each step.
fn record(players: usize, seed: u64, steps: u32) -> Vec<Vec<StepInput>> {
    let mut game = LastStand::new(players, seed);
    let mut rng = Rng::from_seed(seed + 100);
    let mut last = vec![StepInput::default(); players];
    let mut all = Vec::new();
    for _ in 0..steps {
        for (slot, input) in last.iter_mut().enumerate() {
            *input = draw_input(&mut rng, *input);
            if rng.below(12) == 0 {
                input.action.pressed = true;
                input.direction.vertical = VERTICALS[rng.below(3) as usize];
            }
            if rng.below(BACK_ODDS) == 0 {
                input.direction.horizontal = match body(&game, slot).pos.x.cmp(&MIDDLE_X) {
                    core::cmp::Ordering::Less => R,
                    core::cmp::Ordering::Greater => L,
                    core::cmp::Ordering::Equal => N,
                };
            }
        }
        game.advance(&last);
        all.push(last.clone());
    }
    all
}

fn sums(game: &mut LastStand, inputs: &[Vec<StepInput>]) -> Vec<u64> {
    inputs
        .iter()
        .map(|i| {
            game.advance(i);
            game.checksum()
        })
        .collect()
}

fn total_pushes(game: &LastStand) -> u32 {
    (0..game.player_count())
        .map(|s| u32::from(game.contender_view(s).pushes))
        .sum()
}

/// A drawn run and what happens in it.
struct DrawnRun {
    seed: u64,
    inputs: Vec<Vec<StepInput>>,
    /// `states[k]`: the state at the end of step k.
    states: Vec<LastStand>,
    /// Step of each hit, one per target touched by a strike (a parried attacker is not).
    hits: Vec<u32>,
    /// Hits of each strike (normal, up, down), one per attacker.
    kinds: [u32; 3],
    /// First step at which a push is given.
    first_push: Option<u32>,
}

fn drawn_strikes(players: usize, seed: u64) -> DrawnRun {
    let inputs = record(players, seed, 3600);
    let mut game = LastStand::new(players, seed);
    let mut run = DrawnRun {
        seed,
        inputs: Vec::new(),
        states: vec![game.clone()],
        hits: Vec::new(),
        kinds: [0; 3],
        first_push: None,
    };
    for i in &inputs {
        let pushes_before = total_pushes(&game);
        game.advance(i);
        let step = game.step();
        for t in 0..players {
            let v = game.contender_view(t);
            if v.hit_at != step {
                continue;
            }
            // An author that parried at this step sent a strike back, it struck nobody: a
            // parrying player has no active strike.
            let mut touched = false;
            for a in (0..players).filter(|&a| v.hit_by & bit(a) != 0) {
                let author = game.contender_view(a);
                if author.parried_at != step {
                    run.kinds[author.strike as usize] += 1;
                    touched = true;
                }
            }
            if touched {
                run.hits.push(step);
            }
        }
        if total_pushes(&game) > pushes_before && run.first_push.is_none() {
            run.first_push = Some(step);
        }
        run.states.push(game.clone());
    }
    run.inputs = inputs;
    run
}

#[test]
fn strikes_replay_the_same_from_copies_around_a_hit() {
    // Hits of each strike, all runs together.
    let mut kinds = [0u32; 3];
    for players in [2, 3, 5, 8] {
        // The first seed whose run has hits of the three strikes, and a push at least two steps
        // after the first hit.
        let run = (30..80)
            .map(|seed| drawn_strikes(players, seed))
            .find(|run| {
                run.kinds.iter().all(|&n| n > 0)
                    && match (run.hits.first(), run.first_push) {
                        (Some(&hit), Some(push)) => push >= hit + 2,
                        _ => false,
                    }
            })
            .expect("a seed with a hit and a push");
        let DrawnRun {
            seed,
            inputs,
            states,
            hits,
            kinds: run_kinds,
            first_push,
        } = run;
        let game = states.last().unwrap().clone();
        let end = game;
        let first_hit = *hits.first().expect("at least one hit");
        let first_push = first_push.unwrap();
        std::println!(
            "{players} players, seed {seed}: {} hits (normal, up, down: {run_kinds:?}), first at {first_hit}, \
             first push at {first_push}, {} pushes, over at {}",
            hits.len(),
            total_pushes(&end),
            end.round_view().over_at
        );
        for (k, n) in kinds.iter_mut().zip(run_kinds) {
            *k += n;
        }

        // The end of the step of the first hit: a target with its 18 steps to come, its last hit
        // and its authors, an attacker that remembers it.
        let at_hit = &states[usize::try_from(first_hit).unwrap()];
        assert!((0..players).any(|t| {
            let v = at_hit.contender_view(t);
            v.knocked_left == 18 && v.hit_at == first_hit && v.hit_by != 0
        }));
        assert!(at_hit.players.iter().any(|c| c.struck != 0));

        // Two runs from scratch, then each copy resumed: the same sums at each step.
        let a = sums(&mut LastStand::new(players, seed), &inputs);
        let b = sums(&mut LastStand::new(players, seed), &inputs);
        assert_eq!(a, b, "{players} players");
        let between = first_hit + (first_push - first_hit) / 2;
        for copy_step in [first_hit - 1, first_hit, between] {
            let k = usize::try_from(copy_step).unwrap();
            let copy = states[k].clone();
            assert_eq!(copy.step(), copy_step);
            let mut resumed = copy.clone();
            let tail = sums(&mut resumed, &inputs[k..]);
            assert_eq!(tail, a[k..], "{players} players, copy at {copy_step}");
            assert_eq!(resumed, end);
            // After the copy: a push, and an elimination.
            assert!(
                total_pushes(&end) > total_pushes(&copy),
                "{players} players, copy at {copy_step}: a push after it"
            );
            let last_out = (0..players)
                .map(|s| end.contender_view(s).eliminated_at)
                .max()
                .unwrap();
            assert!(last_out > copy_step, "{players}: an elimination after it");
        }
        // Before the first copy, no hit at all.
        assert!((0..players).all(|s| {
            states[usize::try_from(first_hit - 1).unwrap()]
                .contender_view(s)
                .hit_at
                == 0
        }));
    }
    std::println!("hits of each strike (normal, up, down): {kinds:?}");
    assert!(
        kinds.iter().all(|&n| n > 0),
        "strikes of the three kinds touch"
    );
}

// ---------------------------------------------------------------------------------------------
// Déterminisme : le même scénario à deux attaquants au même pas, rejoué avec d'autres
// emplacements (dont le 7). Les derniers touchants, les cibles retenues par chaque coup, les
// poussées et l'annulation sont les mêmes ; seule la vitesse finale suit la règle du plus grand
// emplacement (P).

/// What the scenario gives, read by role: attacker `a` on the left facing right, target `t`,
/// attacker `b` on the right facing left; the target presses a strike at step 3 (towards `b`),
/// `a` and `b` strike at step 1 and touch it at step 7; the target falls at step 20.
#[derive(Debug, PartialEq, Eq)]
struct Outcome {
    hit_at: u32,
    by_a: bool,
    by_b: bool,
    other_bits: u8,
    struck_a: bool,
    struck_b: bool,
    target_action: (ContenderAction, u32),
    b_touched: bool,
    pushes: (u8, u8),
    others_pushes: u32,
}

fn two_attackers(a: usize, t: usize, b: usize) -> (Outcome, Vec2) {
    let mut game = duel(8, 40);
    // Everyone far on the left, out of reach (slot 0 too), then the three roles.
    game.place(0, at(-500, 0));
    game.place(a, at(0, 0));
    game.place(t, at(50, 0));
    game.place(b, at(120, 0));
    game.players[a].body.facing = Facing::Right;
    game.players[t].body.facing = Facing::Right;
    game.players[b].body.facing = Facing::Left;
    play(
        &mut game,
        &[(a, strike(Vertical::None)), (b, strike(Vertical::None))],
    );
    idle_until(&mut game, 3);
    play(&mut game, &[(t, strike(Vertical::None))]);
    idle_until(&mut game, 8);
    let velocity = body(&game, t).vel;
    let v = view(&game, t);
    let target_action = (v.action, v.action_since);
    let (hit_at, hit_by) = (v.hit_at, v.hit_by);
    idle_until(&mut game, 20);
    above_the_line(&mut game, t, FIRST_FALL);
    play(&mut game, &[]);
    assert_eq!(view(&game, t).eliminated_at, 20);
    let others_pushes = (0..8)
        .filter(|&s| s != a && s != b)
        .map(|s| u32::from(view(&game, s).pushes))
        .sum();
    let outcome = Outcome {
        hit_at,
        by_a: hit_by & bit(a) != 0,
        by_b: hit_by & bit(b) != 0,
        other_bits: hit_by & !(bit(a) | bit(b)),
        struck_a: game.players[a].struck == bit(t),
        struck_b: game.players[b].struck == bit(t),
        target_action,
        b_touched: view(&game, b).hit_at != 0,
        pushes: (view(&game, a).pushes, view(&game, b).pushes),
        others_pushes,
    };
    (outcome, velocity)
}

#[test]
fn two_attackers_give_the_same_outcome_whatever_their_slots() {
    let (reference, _) = two_attackers(0, 1, 2);
    assert_eq!(
        reference,
        Outcome {
            hit_at: 7,
            by_a: true,
            by_b: true,
            other_bits: 0,
            struck_a: true,
            struck_b: true,
            target_action: (ContenderAction::Neutral, 7),
            b_touched: false,
            pushes: (1, 1),
            others_pushes: 0,
        }
    );
    for (a, t, b) in [
        (0, 1, 2),
        (2, 1, 0),
        (7, 3, 0),
        (0, 3, 7),
        (5, 7, 1),
        (1, 7, 5),
        (7, 0, 6),
        (6, 0, 7),
    ] {
        let (outcome, speed) = two_attackers(a, t, b);
        assert_eq!(outcome, reference, "{a} {t} {b}");
        // The greatest slot writes last: its knockback wins.
        let out = if a > b { 900 } else { -900 };
        assert_eq!(speed, velocity(out, -300), "{a} {t} {b}");
    }
}

// ---------------------------------------------------------------------------------------------
// Test d'information (sans limite) : distance parcourue par un joueur projeté, sans et avec la
// direction opposée tenue, pour régler les 18 pas de perte de contrôle (H9). La direction tenue
// est ignorée pendant ces 18 pas (le kit reçoit l'entrée vide) : la tenir dès la touche ou
// seulement dès le pas 19 revient au même, et la distance au pas 18 est identique avec ou sans
// elle ; elle ne joue qu'ensuite (pas 30 et 60). Pour comparer, le même joueur avec le contrôle
// en l'air gardé pendant les 18 pas (le kit qui freine de 135 px/s par pas sans direction), ce
// que la coupure (H) évite.

/// x travelled by slot 1 from the hit (step 7) to the end of steps 7 + 18, 7 + 30 and 7 + 60,
/// holding `held` from step 19 after the hit on (ignored before anyway); slot 0 at `attacker`,
/// slot 1 at `target` just before the hit. `air_control`: the kit brakes in the air during the
/// 18 steps.
fn travel(attacker: Vec2, target: Vec2, held: Horizontal, air_control: bool) -> [i32; 3] {
    let mut game = duel(2, 13);
    game.place(0, attacker);
    play(&mut game, &[(0, strike(Vertical::None))]);
    idle_until(&mut game, 7);
    game.place(0, attacker);
    game.place(1, target);
    play(&mut game, &[]);
    assert_eq!(view(&game, 1).hit_at, 7);
    let from = body(&game, 1).pos.x;
    let platform = [platform_at(8)];
    let obstacles = Obstacles { solids: &platform };
    let mut travelled = [0; 3];
    for t in 1..=60 {
        if air_control && t <= 18 {
            // The same steps through the kit with its air control, the empty input.
            let p = &mut game.players[1].body;
            move_player(p, &idle(), 7 + t, &obstacles, LAST_STAND_TUNING);
            game.step += 1;
            if t == 18 {
                game.players[1].knocked_left = 0;
            }
        } else {
            let input = if t <= 18 { idle() } else { go(held) };
            play(&mut game, &[(1, input)]);
        }
        let d = body(&game, 1).pos.x - from;
        match t {
            18 => travelled[0] = d,
            30 => travelled[1] = d,
            60 => travelled[2] = d,
            _ => {}
        }
    }
    travelled
}

#[test]
fn information_distance_of_a_knockback() {
    for (name, attacker, target) in [
        ("on the platform", at(0, 0), at(50, 0)),
        ("in the air", at(0, -300), at(50, -300)),
    ] {
        for air_control in [false, true] {
            let [idle_18, ..] = travel(attacker, target, N, air_control);
            let [opposite_18, ..] = travel(attacker, target, L, air_control);
            assert_eq!(
                idle_18, opposite_18,
                "the direction plays no part in the 18 steps"
            );
            for held in [N, L] {
                let [at_18, at_30, at_60] = travel(attacker, target, held, air_control);
                std::println!(
                    "knockback x1, {name}, {}, {}: {} px after 18 steps, {} after 30, {} after \
                     60",
                    if held == N {
                        "no direction"
                    } else {
                        "opposite held from step 19"
                    },
                    if air_control {
                        "with air control (kit braking)"
                    } else {
                        "no air control (H)"
                    },
                    at_18 / PX,
                    at_30 / PX,
                    at_60 / PX
                );
            }
        }
    }
}
