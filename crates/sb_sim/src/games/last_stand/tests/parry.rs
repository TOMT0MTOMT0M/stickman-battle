//! Tests de la tâche 13 de la spec 006 : la parade (critères 15 et 16, et sa part des critères 7
//! et 17). Positions posées à la main. Numéros de pas de la convention : parade pressée au pas P,
//! fenêtre aux pas P à P + 13, parade ratée aux pas P + 14 à P + 31, neutre au pas P + 32 ; parade
//! réussie au pas R : le parant est neutre au pas R + 1, l'attaquant projeté au pas R et sans
//! contrôle aux pas R + 1 à R + 18 (H).

use super::strikes::{at, duel, play, strike, velocity, view};
use super::*;

/// The parry pressed, nothing else.
fn parry() -> StepInput {
    StepInput {
        parry: PRESS,
        ..idle()
    }
}

/// `input` with the parry pressed too.
fn with_parry(input: StepInput) -> StepInput {
    StepInput {
        parry: PRESS,
        ..input
    }
}

fn action(game: &LastStand, slot: usize) -> (ContenderAction, u32) {
    let v = view(game, slot);
    (v.action, v.action_since)
}

fn opposite(facing: Facing) -> Facing {
    match facing {
        Facing::Left => Facing::Right,
        Facing::Right => Facing::Left,
    }
}

/// Slot 0 at `at(0, 0)` facing right presses a normal strike at step `strike_at`: its first
/// active step is `strike_at + 6`, where its zone reaches slot 1, still at `at(50, 0)` and
/// facing `facing`. Slot 1 presses the parry at step `parry_at`. Returns the game after the
/// first active step.
fn exchange(players: usize, strike_at: u32, parry_at: u32, facing: Facing) -> LastStand {
    let mut game = duel(players, 21);
    game.place(1, at(50, 0));
    game.players[1].body.facing = facing;
    for step in 1..=strike_at + 6 {
        let mut inputs = Vec::new();
        if step == strike_at {
            inputs.push((0, strike(Vertical::None)));
        }
        if step == parry_at {
            inputs.push((1, parry()));
        }
        play(&mut game, &inputs);
    }
    game
}

/// The strike of slot 0, whose first active step is `contact`, was parried by slot 1.
fn assert_parried(game: &LastStand, contact: u32) {
    let (a, d) = (view(game, 0), view(game, 1));
    // The parrying player: not touched, neutral from the next step, its parry kept.
    assert_eq!((d.hit_at, d.hit_by, d.knocked_left), (0, 0, 0), "{contact}");
    assert_eq!(d.parried_at, contact);
    assert_eq!(action(game, 1), (ContenderAction::Neutral, contact + 1));
    assert_eq!(body(game, 1).vel, Vec2::default());
    // The attacker: knocked back the other way, its strike going on, its parrying player as its
    // last hit.
    assert_eq!(body(game, 0).vel, velocity(-900, -300));
    assert_eq!((a.hit_at, a.hit_by, a.knocked_left), (contact, 0b10, 18));
    assert_eq!(action(game, 0), (ContenderAction::Active, contact));
    assert_eq!(a.parried_at, 0);
    assert_eq!(game.players[0].struck, 0b10, "the contact is used");
}

/// The strike of slot 0, whose first active step is `contact`, touched slot 1, neutral since
/// `since` (`contact` when the hit cancelled its parry).
fn assert_touched(game: &LastStand, contact: u32, since: u32) {
    let (a, d) = (view(game, 0), view(game, 1));
    assert_eq!((d.hit_at, d.hit_by, d.knocked_left), (contact, 0b01, 18));
    assert_eq!(action(game, 1), (ContenderAction::Neutral, since));
    assert_eq!(body(game, 1).vel, velocity(900, -300));
    assert_eq!(d.parried_at, 0);
    assert_eq!((a.hit_at, a.knocked_left), (0, 0));
    assert_eq!(body(game, 0).vel, Vec2::default());
}

// ---------------------------------------------------------------------------------------------
// Critère 15 : ouverture, fenêtre de 14 pas (7 avant : Tom, 25/12/2026, (P)), parade ratée de 18 pas.

// Parade pressée au pas 100, au sol à l'arrêt, au sol en courant, en l'air en courant : fenêtre
// aux pas 100 à 113, parade ratée aux pas 114 à 131, neutre au pas 132. Pendant la fenêtre, le
// déplacement reste libre : le corps est celui de la même partie sans la parade.
#[test]
fn the_window_is_14_steps_then_the_missed_parry_18() {
    for (airborne, h) in [(false, N), (false, R), (true, L), (true, R)] {
        let mut game = duel(2, 2);
        idle_until(&mut game, 100);
        if airborne {
            // High above the frame beside the platform: no landing before step 132.
            game.place(0, at(-900, -2000));
        }
        let mut free = game.clone();
        play(&mut game, &[(0, with_parry(go(h)))]);
        play(&mut free, &[(0, go(h))]);
        assert_eq!(body(&game, 0).on_ground, !airborne);
        for step in 100..=131 {
            if step > 100 {
                play(&mut game, &[(0, go(h))]);
                play(&mut free, &[(0, go(h))]);
            }
            let expected = match step {
                100..=113 => (ContenderAction::Parry, 100),
                _ => (ContenderAction::ParryMissed, 114),
            };
            assert_eq!(action(&game, 0), expected, "{airborne} {h:?} {step}");
            if step <= 113 {
                assert_eq!(body(&game, 0), body(&free, 0), "{step}: moves stay free");
            }
        }
        play(&mut game, &[]);
        assert_eq!(action(&game, 0), (ContenderAction::Neutral, 132));
        assert_eq!(view(&game, 0).parried_at, 0);
    }
}

/// Inputs that would move or act, tried during a missed parry: towards `h` and the other way,
/// jump pressed or held, Down, Action, parry, and everything at once.
fn escapes(h: Horizontal) -> Vec<StepInput> {
    let other = if h == R { L } else { R };
    let mut down = go(h);
    down.direction.vertical = Vertical::Down;
    let mut up = go(h);
    up.direction.vertical = Vertical::Up;
    vec![
        go(h),
        go(other),
        with_jump(h, PRESS),
        with_jump(N, HOLD),
        down,
        StepInput {
            action: PRESS,
            ..go(h)
        },
        with_parry(go(other)),
        StepInput {
            jump: PRESS,
            action: PRESS,
            defense: PRESS,
            parry: PRESS,
            ..up
        },
    ]
}

/// Slot 0 alone in the middle of the platform pressed the parry at step 100 and ran towards `h`
/// through its window; the game after step 113 (its last step).
fn missed_from_113(h: Horizontal) -> LastStand {
    let mut game = duel(2, 3);
    idle_until(&mut game, 100);
    play(&mut game, &[(0, with_parry(go(h)))]);
    idle_until_with(&mut game, 114, go(h));
    assert_eq!(action(&game, 0), (ContenderAction::Parry, 100));
    game
}

/// `input` for slot 0 until `next` is the next step to play.
fn idle_until_with(game: &mut LastStand, next: u32, input: StepInput) {
    while game.step() + 1 < next {
        play(game, &[(0, input)]);
    }
}

// Au sol : il courait pendant la fenêtre ; au pas 114, sa vitesse horizontale passe à 0 et il ne
// bouge plus jusqu'au pas 131, quoi qu'il tienne ; la partie est celle où il ne presse rien, pas
// après pas. Au pas 132, il court de nouveau.
#[test]
fn a_missed_parry_is_immobile_on_the_ground() {
    for h in [R, L] {
        let start = missed_from_113(h);
        let ran = body(&start, 0).clone();
        assert!(ran.on_ground && ran.vel.x != 0, "{h:?}: it runs");
        for (k, escape) in escapes(h).into_iter().enumerate() {
            let mut game = start.clone();
            let mut still = start.clone();
            for step in 114..=131 {
                play(&mut game, &[(0, escape)]);
                play(&mut still, &[]);
                assert_eq!(game, still, "{h:?} {k} step {step}");
                let p = body(&game, 0);
                assert_eq!(p.pos, ran.pos, "{h:?} {k} step {step}: never moves");
                assert_eq!(p.vel, Vec2::default());
                assert_eq!(p.facing, ran.facing);
                assert!(p.on_ground);
                assert_eq!(action(&game, 0), (ContenderAction::ParryMissed, 114));
            }
            play(&mut game, &[(0, go(h))]);
            assert_eq!(action(&game, 0), (ContenderAction::Neutral, 132));
            assert_ne!(body(&game, 0).pos, ran.pos, "{h:?} {k}: runs again");
        }
    }
}

// En l'air : à la fin du pas 113, il est en l'air, court vers `h` avec un saut gardé en mémoire et
// son double saut. Au pas 114, sa vitesse horizontale passe à 0 ; x ne bouge plus, il tombe tout
// droit (la gravité continue), sans le saut gardé ni le double saut, quoi qu'il tienne.
#[test]
fn a_missed_parry_in_the_air_falls_straight() {
    for h in [R, L] {
        for (k, escape) in escapes(h).into_iter().enumerate() {
            let mut game = missed_from_113(h);
            game.place(0, at(0, -300));
            let p = &mut game.players[0].body;
            p.vel.x = if h == R { RUN_SPEED } else { -RUN_SPEED };
            p.buffer_left = 6;
            assert!(p.double_jump_ready);
            let x = p.pos.x;
            let mut y = p.pos.y;
            let mut still = game.clone();
            for step in 114..=131 {
                play(&mut game, &[(0, escape)]);
                play(&mut still, &[]);
                assert_eq!(game, still, "{h:?} {k} step {step}");
                let p = body(&game, 0);
                assert_eq!((p.pos.x, p.vel.x), (x, 0), "{h:?} {k} step {step}");
                assert!(p.pos.y > y, "{h:?} {k} step {step}: falls");
                assert!(!p.on_ground);
                y = p.pos.y;
            }
            assert_eq!(action(&game, 0), (ContenderAction::ParryMissed, 114));
        }
    }
}

// La parade ne s'ouvre que sur l'appui : tenue seule, rien ; Défense ne fait rien non plus.
#[test]
fn the_parry_opens_on_the_press_only() {
    let mut game = duel(2, 4);
    let held = StepInput {
        parry: HOLD,
        defense: PRESS,
        ..idle()
    };
    for _ in 0..30 {
        play(&mut game, &[(0, held)]);
        assert_eq!(action(&game, 0), (ContenderAction::Neutral, 0));
    }
    play(&mut game, &[(0, parry())]);
    assert_eq!(action(&game, 0), (ContenderAction::Parry, 31));
}

// Action et parade pressées au même pas : la parade part, le coup jamais (ni préparation, ni coup
// retenu, ni cible touchée).
#[test]
fn action_and_parry_at_the_same_step_parry() {
    for vertical in VERTICALS {
        let mut game = duel(2, 5);
        game.place(1, at(50, 0));
        let both = StepInput {
            parry: PRESS,
            ..strike(vertical)
        };
        play(&mut game, &[(0, both)]);
        assert_eq!(action(&game, 0), (ContenderAction::Parry, 1));
        assert_eq!(game.players[0].strike, Strike::Normal, "{vertical:?}");
        idle_until(&mut game, 40);
        assert_eq!(view(&game, 1).hit_at, 0);
        assert_eq!(action(&game, 0), (ContenderAction::Neutral, 33));
    }
}

// Une attaque ou une parade pressée pendant un coup (récupération comprise), une fenêtre ou une
// parade ratée est ignorée, sans mémoire : l'enchaînement est celui de la partie où rien n'est
// pressé, et rien ne part au pas où l'on redevient neutre.
#[test]
fn presses_in_another_state_are_ignored_with_no_memory() {
    let presses = [
        parry(),
        strike(Vertical::None),
        with_parry(strike(Vertical::Up)),
    ];
    for (k, press) in presses.into_iter().enumerate() {
        // During a strike pressed at step 1: neutral at step 23.
        let mut game = duel(2, 6);
        let mut quiet = duel(2, 6);
        play(&mut game, &[(0, strike(Vertical::None))]);
        play(&mut quiet, &[(0, strike(Vertical::None))]);
        for step in 2..=22 {
            play(&mut game, &[(0, press)]);
            play(&mut quiet, &[]);
            assert_eq!(action(&game, 0), action(&quiet, 0), "{k} {step}");
        }
        assert_eq!(action(&game, 0), (ContenderAction::Recovery, 11));
        play(&mut game, &[]);
        assert_eq!(action(&game, 0), (ContenderAction::Neutral, 23));

        // During a parry pressed at step 30 and its missed parry: neutral at step 62.
        idle_until(&mut game, 30);
        play(&mut game, &[(0, parry())]);
        for step in 31..=61 {
            play(&mut game, &[(0, press)]);
            let expected = if step <= 43 {
                (ContenderAction::Parry, 30)
            } else {
                (ContenderAction::ParryMissed, 44)
            };
            assert_eq!(action(&game, 0), expected, "{k} {step}");
        }
        play(&mut game, &[]);
        assert_eq!(action(&game, 0), (ContenderAction::Neutral, 62));
        play(&mut game, &[(0, parry())]);
        assert_eq!(action(&game, 0), (ContenderAction::Parry, 63));
    }
}

// Pendant les 18 pas de perte de contrôle (touché au pas 7 : pas 8 à 25), la parade pressée est
// ignorée, sans mémoire ; au pas 26, elle s'ouvre.
#[test]
fn no_parry_during_the_loss_of_control() {
    let mut game = exchange(2, 1, 0, Facing::Left);
    assert_touched(&game, 7, 0);
    let mut quiet = game.clone();
    for step in 8..=25 {
        play(&mut game, &[(1, parry())]);
        play(&mut quiet, &[]);
        assert_eq!(game, quiet, "{step}");
    }
    play(&mut game, &[(1, parry())]);
    assert_eq!(action(&game, 1), (ContenderAction::Parry, 26));
}

// ---------------------------------------------------------------------------------------------
// Critère 16 : parade réussie, aux bornes exactes de la fenêtre.

// Parade pressée au pas 10 : fenêtre aux pas 10 à 23. Un contact au pas 9 touche ; aux pas 10
// (pressée au pas même du contact) et 23 (dernier pas de la fenêtre), il est paré ; au pas 24, la
// parade est ratée et le contact touche, la parade ratée annulée.
#[test]
fn a_contact_in_the_window_is_parried_at_its_exact_steps() {
    assert_touched(&exchange(2, 3, 10, Facing::Left), 9, 0);
    for strike_at in [4, 17] {
        assert_parried(&exchange(2, strike_at, 10, Facing::Left), strike_at + 6);
    }
    let late = exchange(2, 18, 10, Facing::Left);
    assert_touched(&late, 24, 24);
}

// On ne pare pas de dos : le parant qui tourne le dos à l'attaquant est touché, sa parade
// annulée. (H) À la même abscisse, l'attaquant est devant lui, quel que soit son regard.
#[test]
fn no_parry_from_behind() {
    let game = exchange(2, 1, 5, Facing::Right);
    assert_touched(&game, 7, 7);
    assert_parried(&exchange(2, 1, 5, Facing::Left), 7);

    for facing in [Facing::Left, Facing::Right] {
        let mut game = steady(2, 1);
        game.place(0, at(0, -200));
        game.place(1, at(0, -100));
        let a = &mut game.players[0];
        a.body.facing = Facing::Right;
        a.strike = Strike::Down;
        a.action = ContenderAction::Active;
        let d = &mut game.players[1];
        d.body.facing = facing;
        d.action = ContenderAction::Parry;
        game.resolve_strikes(1);
        assert_eq!(game.players[1].parried_at, 1, "{facing:?}");
        assert_eq!(game.players[1].hit_at, 0);
        assert_eq!(game.players[0].body.vel, velocity(0, 800));
    }
}

// Après la parade réussie au pas 7, le parant est neutre au pas 8 et peut frapper ; l'attaquant va
// au bout de son coup (actif aux pas 7 à 10, récupération aux pas 11 à 22, neutre au pas 23), sans
// rien pouvoir faire pendant ses 18 pas de perte de contrôle (pas 8 à 25, H) : les entrées les plus
// folles donnent le même état que l'entrée vide ; en l'air, sa vitesse horizontale est gardée. Au
// pas 26, il rejoue. Son coup ne touche plus le parant, même remis dans sa zone.
#[test]
fn the_parried_attacker_goes_to_the_end_of_its_recovery_without_control() {
    let mut game = exchange(2, 1, 5, Facing::Left);
    assert_parried(&game, 7);
    // (H) Sent back upwards, it left the platform at the step of the parry.
    assert!(!body(&game, 0).on_ground);
    assert_eq!(view(&game, 0).left_platform_at, 7);

    let mut striking = game.clone();
    play(&mut striking, &[(1, strike(Vertical::None))]);
    assert_eq!(action(&striking, 1), (ContenderAction::Preparation, 8));

    let mut quiet = game.clone();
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
        if step <= 10 {
            // Back in its zone: the strike touched it once already.
            game.place(1, at(50, 0));
            quiet.place(1, at(50, 0));
        }
        play(&mut game, &[(0, wild)]);
        play(&mut quiet, &[]);
        assert_eq!(game, quiet, "{step}");
        assert_eq!(view(&game, 1).hit_at, 0, "{step}");
        let expected = match step {
            8..=10 => (ContenderAction::Active, 7),
            11..=22 => (ContenderAction::Recovery, 11),
            _ => (ContenderAction::Neutral, 23),
        };
        assert_eq!(action(&game, 0), expected, "{step}");
        assert_eq!(
            view(&game, 0).knocked_left,
            u8::try_from(25 - step).unwrap()
        );
        let p = body(&game, 0);
        if !p.on_ground {
            airborne += 1;
            assert_eq!(p.vel.x, -900 * PX, "{step}: kept in the air");
        }
    }
    assert!(airborne >= 10, "{airborne} steps in the air");
    play(&mut game, &[(0, parry())]);
    assert_eq!(action(&game, 0), (ContenderAction::Parry, 26));
}

/// The knockback sent back to slot 0, whose strike (`vertical` held at the press, facing
/// `facing`) has its first active step at `contact` and is parried by slot 1. At the press and
/// at the end of the step before the contact, slot 0 is put at `attacker` and slot 1 at `target`,
/// facing slot 0; slot 1 pressed the parry two steps before the contact.
fn sent_back_at(
    contact: u32,
    vertical: Vertical,
    facing: Facing,
    attacker: Vec2,
    target: Vec2,
) -> Vec2 {
    let mut game = duel(2, 8);
    game.place(1, at(50, 0));
    idle_until(&mut game, contact - 6);
    game.place(0, attacker);
    game.place(1, target);
    game.players[0].body.facing = facing;
    game.players[1].body.facing = opposite(facing);
    play(&mut game, &[(0, strike(vertical))]);
    idle_until(&mut game, contact - 2);
    play(&mut game, &[(1, parry())]);
    play(&mut game, &[]);
    game.place(0, attacker);
    game.place(1, target);
    play(&mut game, &[]);
    assert_eq!(game.step(), contact);
    assert_eq!(
        view(&game, 1).parried_at,
        contact,
        "{vertical:?} {facing:?}"
    );
    assert_eq!(view(&game, 1).hit_at, 0);
    assert_eq!(
        (view(&game, 0).hit_at, view(&game, 0).hit_by),
        (contact, 0b10)
    );
    body(&game, 0).vel
}

// Projection renvoyée exacte pour les trois coups et les deux regards : celle qu'aurait reçue la
// victime, l'horizontale inversée, la verticale gardée (H) ; la mort subite comprise (critère 7,
// P) : ×1 au pas 4 199, ×1,5 au pas 4 200.
#[test]
fn the_knockback_sent_back_for_the_three_strikes_and_the_sudden_death() {
    for (contact, scale) in [(4199, 2), (4200, 3)] {
        for (facing, sign) in [(Facing::Right, 1), (Facing::Left, -1)] {
            let cases = [
                (Vertical::None, at(0, 0), at(sign * 50, 0), (-900, -300)),
                (Vertical::Up, at(0, 0), at(sign * 30, -120), (-200, -1000)),
                (
                    Vertical::Down,
                    at(-900, -400),
                    at(-900 + sign * 30, -350),
                    (0, 800),
                ),
            ];
            for (vertical, attacker, target, (out, up)) in cases {
                let v = sent_back_at(contact, vertical, facing, attacker, target);
                assert_eq!(
                    v,
                    velocity(sign * out * scale / 2, up * scale / 2),
                    "{contact} {vertical:?} {facing:?}"
                );
            }
        }
    }
}

// Deux coups au même pas sur un même parant (un coup normal devant lui, un coup vers le bas
// au-dessus de lui) : tous les deux parés, chaque attaquant projeté. (H) Un troisième coup, de
// dos au même pas, le touche : il est projeté par lui et sa parade annulée, mais les deux autres
// restent parés. Le même résultat quels que soient les emplacements, à 8 joueurs.
#[test]
fn two_strikes_at_the_same_step_are_both_parried() {
    for from_behind in [false, true] {
        for (a, p, b, c) in [(0, 1, 2, 3), (3, 2, 1, 0), (7, 0, 5, 6), (1, 7, 0, 4)] {
            let mut game = duel(8, 30);
            let roles = [
                (a, at(0, 0), Facing::Right),
                (p, at(50, 0), Facing::Left),
                (b, at(30, -110), Facing::Right),
                (c, at(if from_behind { 140 } else { -300 }, 0), Facing::Left),
            ];
            let put = |game: &mut LastStand| {
                for &(slot, pos, facing) in &roles {
                    game.place(slot, pos);
                    game.players[slot].body.facing = facing;
                }
            };
            for slot in 0..8 {
                game.place(slot, at(-500, 0));
            }
            put(&mut game);
            let mut presses = vec![(a, strike(Vertical::None)), (b, strike(Vertical::Down))];
            if from_behind {
                presses.push((c, strike(Vertical::None)));
            }
            play(&mut game, &presses);
            assert_eq!(game.players[b].strike, Strike::Down);
            idle_until(&mut game, 5);
            play(&mut game, &[(p, parry())]);
            play(&mut game, &[]);
            put(&mut game);
            play(&mut game, &[]);
            let name = (from_behind, a, p, b, c);
            for attacker in [a, b] {
                let v = view(&game, attacker);
                assert_eq!((v.hit_at, v.hit_by), (7, bit(p)), "{name:?}");
                assert_eq!(v.knocked_left, 18);
                assert_eq!(action(&game, attacker), (ContenderAction::Active, 7));
                assert_eq!(game.players[attacker].struck, bit(p));
            }
            assert_eq!(body(&game, a).vel, velocity(-900, -300));
            assert_eq!(body(&game, b).vel, velocity(0, 800));
            let d = view(&game, p);
            assert_eq!(d.parried_at, 7, "{name:?}");
            if from_behind {
                assert_eq!((d.hit_at, d.hit_by), (7, bit(c)), "{name:?}");
                assert_eq!(action(&game, p), (ContenderAction::Neutral, 7));
                assert_eq!(body(&game, p).vel, velocity(-900, -300));
                assert_eq!(view(&game, c).hit_at, 0);
            } else {
                assert_eq!((d.hit_at, d.knocked_left), (0, 0), "{name:?}");
                assert_eq!(action(&game, p), (ContenderAction::Neutral, 8));
            }
            for other in (0..8).filter(|s| ![a, p, b].contains(s)) {
                assert_eq!(view(&game, other).hit_at, 0, "{name:?} {other}");
            }
        }
    }
}

// (H) Un attaquant paré et touché au même pas par un tiers (coup vers le bas au-dessus de lui) :
// ses deux auteurs sont ses derniers touchants, la vitesse vient du plus grand emplacement (le
// parant donne la projection renvoyée, le tiers la sienne), et son action est annulée par la
// touche. Résolution seule, sur des états posés à la main.
#[test]
fn a_parried_attacker_touched_at_the_same_step() {
    for (a, p, c) in [(0, 1, 2), (2, 1, 0), (1, 2, 0), (0, 2, 1)] {
        let mut game = steady(3, 1);
        for (slot, pos, facing, action, strike) in [
            (
                a,
                at(0, 0),
                Facing::Right,
                ContenderAction::Active,
                Strike::Normal,
            ),
            (
                p,
                at(50, 0),
                Facing::Left,
                ContenderAction::Parry,
                Strike::Normal,
            ),
            (
                c,
                at(0, -110),
                Facing::Left,
                ContenderAction::Active,
                Strike::Down,
            ),
        ] {
            game.place(slot, pos);
            let x = &mut game.players[slot];
            x.body.facing = facing;
            x.action = action;
            x.strike = strike;
        }
        game.resolve_strikes(3);
        let v = view(&game, a);
        assert_eq!((v.hit_at, v.hit_by), (3, bit(p) | bit(c)), "{a} {p} {c}");
        assert_eq!(action(&game, a), (ContenderAction::Neutral, 3));
        let expected = if p > c {
            velocity(-900, -300)
        } else {
            velocity(0, 800)
        };
        assert_eq!(body(&game, a).vel, expected, "{a} {p} {c}");
        assert_eq!(view(&game, p).parried_at, 3);
        assert_eq!(view(&game, p).hit_at, 0);
        assert_eq!(view(&game, c).hit_at, 0);
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 17 : un coup paré n'est pas une touche ; le parant est le dernier touchant de
// l'attaquant paré, avec la même fenêtre de 180 pas.

/// 4 players: slot 1 parries the strike of slot 0 at step 7; slot 0, put back still on the
/// platform, is eliminated at the end of step `7 + after`.
fn parried_attacker_falls_after(after: u32) -> LastStand {
    let mut game = exchange(4, 1, 5, Facing::Left);
    assert_parried(&game, 7);
    game.place(0, at(0, 0));
    idle_until(&mut game, 7 + after);
    above_the_line(&mut game, 0, FIRST_FALL);
    play(&mut game, &[]);
    assert_eq!(view(&game, 0).eliminated_at, 7 + after);
    game
}

#[test]
fn the_push_goes_to_the_parrying_player_179_180_not_181() {
    for (after, pushes) in [(179, 1), (180, 1), (181, 0)] {
        let game = parried_attacker_falls_after(after);
        assert_eq!(view(&game, 1).pushes, pushes, "{after}");
        assert_eq!(view(&game, 0).pushes, 0);
        assert_eq!(view(&game, 1).hit_at, 0, "a parried strike is no hit");
        for other in 2..4 {
            assert_eq!(view(&game, other).pushes, 0);
        }
    }
}

// Un seul coup normal, trois cibles au même pas : deux parants qui regardent l'attaquant et un
// joueur qui ne pare pas. Les deux parants sont les derniers touchants de l'attaquant, le
// troisième est touché ; le coup retient les trois. Si l'attaquant tombe dans les 180 pas, chaque
// parant a sa poussée, le troisième joueur rien. À 8 joueurs, plusieurs répartitions des rôles.
#[test]
fn one_strike_parried_twice_and_touching_a_third_player() {
    for (a, p1, p2, t) in [(0, 1, 2, 3), (3, 2, 1, 0), (7, 0, 5, 6), (1, 7, 4, 0)] {
        let name = (a, p1, p2, t);
        let mut game = duel(8, 31);
        for slot in 0..8 {
            game.place(slot, at(-500, 0));
        }
        for (slot, x, facing) in [
            (a, 0, Facing::Right),
            (p1, 50, Facing::Left),
            (p2, 70, Facing::Left),
            (t, 85, Facing::Left),
        ] {
            game.place(slot, at(x, 0));
            game.players[slot].body.facing = facing;
        }
        play(&mut game, &[(a, strike(Vertical::None))]);
        idle_until(&mut game, 5);
        play(&mut game, &[(p1, parry()), (p2, parry())]);
        idle_until(&mut game, 8);

        let v = view(&game, a);
        assert_eq!((v.hit_at, v.hit_by), (7, bit(p1) | bit(p2)), "{name:?}");
        assert_eq!((v.knocked_left, v.parried_at), (18, 0));
        assert_eq!(action(&game, a), (ContenderAction::Active, 7));
        assert_eq!(game.players[a].struck, bit(p1) | bit(p2) | bit(t));
        assert_eq!(body(&game, a).vel, velocity(-900, -300));
        for p in [p1, p2] {
            let v = view(&game, p);
            assert_eq!((v.parried_at, v.hit_at, v.hit_by), (7, 0, 0), "{name:?}");
            assert_eq!(action(&game, p), (ContenderAction::Neutral, 8));
            assert_eq!(body(&game, p).vel, Vec2::default());
        }
        let v = view(&game, t);
        assert_eq!((v.hit_at, v.hit_by, v.parried_at), (7, bit(a), 0));
        assert_eq!(v.knocked_left, 18);
        assert_eq!(body(&game, t).vel, velocity(900, -300));

        game.place(a, at(0, 0));
        for (after, pushes) in [(179, 1), (180, 1), (181, 0)] {
            let mut game = game.clone();
            idle_until(&mut game, 7 + after);
            above_the_line(&mut game, a, FIRST_FALL);
            play(&mut game, &[]);
            assert_eq!(view(&game, a).eliminated_at, 7 + after);
            for slot in 0..8 {
                let expected = if slot == p1 || slot == p2 { pushes } else { 0 };
                assert_eq!(
                    view(&game, slot).pushes,
                    expected,
                    "{name:?} {after} {slot}"
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Rollback : une prédiction fausse, puis l'état rechargé et les vraies entrées rejouées.

/// The inputs of slot 1 at the steps named, nothing at the others.
type Script = [(u32, StepInput)];

/// Plays the next step of the exchange: slot 0 pressed its strike at step 1 (contact at step 7),
/// slot 1 follows `script`.
fn scripted(game: &mut LastStand, script: &Script) {
    let step = game.step() + 1;
    let mut inputs = Vec::new();
    if step == 1 {
        inputs.push((0, strike(Vertical::None)));
    }
    inputs.extend(
        script
            .iter()
            .filter(|(at, _)| *at == step)
            .map(|&(_, i)| (1, i)),
    );
    play(game, &inputs);
}

/// Who the contact of step 7 knocked back: the attacker (parried) or slot 1 (touched).
fn assert_contact_at_7(game: &LastStand, parried: bool, name: &str) {
    let (a, d) = (view(game, 0), view(game, 1));
    let expected = if parried {
        ((7, 0b10), (0, 0), 7)
    } else {
        ((0, 0), (7, 0b01), 0)
    };
    assert_eq!(
        ((a.hit_at, a.hit_by), (d.hit_at, d.hit_by), d.parried_at),
        expected,
        "{name}"
    );
}

// Le vrai cas en ligne : l'appui (jamais prédit) ou la direction de l'adversaire arrive en retard.
// La branche mal prédite passe le contact du pas 7 et le résout à l'envers (touche au lieu d'une
// parade, ou l'inverse) ; l'état rechargé par `clone_from` puis les vraies entrées redonnent, pas
// après pas, l'état et la somme de la partie jouée d'une traite.
#[test]
fn a_mispredicted_parry_is_corrected_by_the_rollback() {
    let press: &Script = &[(5, parry())];
    let turn_left: &Script = &[(5, parry()), (6, go(L))];
    let turn_right: &Script = &[(5, parry()), (6, go(R))];
    // Name, facing of slot 1 at the start, one script whose contact is parried, one whose
    // contact touches, last step they share.
    let cases = [
        ("press", Facing::Left, press, &[] as &Script, 4),
        ("facing it late", Facing::Right, turn_left, press, 5),
        ("turning its back", Facing::Left, press, turn_right, 5),
    ];
    for (name, facing, parried, touched, shared) in cases {
        let mut start = duel(2, 22);
        start.place(1, at(50, 0));
        start.players[1].body.facing = facing;
        for (real, wrong, parries) in [(parried, touched, true), (touched, parried, false)] {
            // `straight[k]`: the state at the end of step k, played in one go.
            let mut game = start.clone();
            let mut straight = vec![game.clone()];
            for _ in 1..=60 {
                scripted(&mut game, real);
                straight.push(game.clone());
            }
            assert_contact_at_7(&straight[7], parries, name);
            for saved_at in 0..=shared {
                for wrong_until in [7, 8, 12, 30] {
                    let mut game = start.clone();
                    for _ in 1..=saved_at {
                        scripted(&mut game, real);
                    }
                    let saved = game.clone();
                    while game.step() < wrong_until {
                        scripted(&mut game, wrong);
                    }
                    assert_contact_at_7(&game, !parries, name);
                    game.clone_from(&saved);
                    assert_eq!(game.step(), saved_at);
                    for expected in &straight[saved_at as usize + 1..] {
                        scripted(&mut game, real);
                        assert_eq!(game, *expected, "{name} {parries} {saved_at} {wrong_until}");
                        assert_eq!(game.checksum(), expected.checksum());
                    }
                }
            }
        }
    }
}

// Copie prise entre la parade (pas 7) et la chute de l'attaquant paré, 179, 180 ou 181 pas après :
// une branche mal prédite où il saute (il n'est pas éliminé au bon pas), puis l'état rechargé et
// les vraies entrées : même élimination, même poussée du parant (aucune à 181), mêmes sommes.
// Rien n'est posé à la main après la copie : l'attaquant tombe de lui-même.
#[test]
fn the_push_of_a_parry_survives_a_rollback_before_the_fall() {
    for (after, pushes) in [(179u32, 1), (180, 1), (181, 0)] {
        let out = 7 + after;
        // The height, beside the platform, from which the attacker is eliminated at step `out`.
        let start = (0..400)
            .map(|k| {
                let mut game = exchange(4, 1, 5, Facing::Left);
                game.place(0, at(-900, -10 * k));
                game
            })
            .find(|start| {
                let mut game = start.clone();
                idle_until(&mut game, out + 1);
                view(&game, 0).eliminated_at == out
            })
            .expect("a height");
        assert_eq!(view(&start, 0).hit_by, 0b10);
        let mut game = start.clone();
        let mut straight = vec![game.clone()];
        while game.step() < out + 20 {
            play(&mut game, &[]);
            straight.push(game.clone());
        }
        assert_eq!(view(&game, 1).pushes, pushes, "{after}");
        let at_step = |step: u32| &straight[(step - 7) as usize];
        for saved_at in [7, 8, 25, 100, out - 1] {
            let saved = at_step(saved_at).clone();
            let mut game = saved.clone();
            let jump = with_jump(N, PRESS);
            while game.step() < out {
                play(&mut game, &[(0, jump)]);
            }
            assert_eq!(view(&game, 0).eliminated_at, 0, "{after} {saved_at}");
            assert_eq!(view(&game, 1).pushes, 0);
            game.clone_from(&saved);
            for step in saved_at + 1..=out + 20 {
                play(&mut game, &[]);
                assert_eq!(game, *at_step(step), "{after} {saved_at} {step}");
                assert_eq!(game.checksum(), at_step(step).checksum());
            }
            assert_eq!(view(&game, 0).eliminated_at, out);
            assert_eq!(view(&game, 1).pushes, pushes, "{after} {saved_at}");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Joueur éliminé pendant sa parade : tout s'arrête avec lui. Sa parade reste figée (ni parade
// ratée, ni renvoi), ses entrées sont ignorées, un coup sur lui n'a aucun effet.

#[test]
fn a_player_eliminated_during_its_parry_stops_there() {
    let mut game = duel(3, 9);
    play(&mut game, &[(0, parry())]);
    above_the_line(&mut game, 0, FIRST_FALL);
    play(&mut game, &[]);
    assert_eq!(view(&game, 0).eliminated_at, 2);
    let mut quiet = game.clone();
    for step in 3..=40 {
        play(&mut game, &[(0, with_parry(strike(Vertical::Up)))]);
        play(&mut quiet, &[]);
        assert_eq!(game, quiet, "{step}");
        assert_eq!(action(&game, 0), (ContenderAction::Parry, 1));
    }
    // A strike right on it: neither parried nor touching.
    let mut struck = game.clone();
    let feet = body(&struck, 0).pos;
    struck.place(
        1,
        Vec2 {
            x: feet.x - px(40),
            y: feet.y,
        },
    );
    let a = &mut struck.players[1];
    a.body.facing = Facing::Right;
    a.action = ContenderAction::Active;
    struck.resolve_strikes(41);
    assert_eq!(view(&struck, 0).parried_at, 0);
    assert_eq!((view(&struck, 1).hit_at, struck.players[1].struck), (0, 0));
}

// ---------------------------------------------------------------------------------------------
// Critère 20 avec la parade : parties tirées où ont lieu des parades réussies et ratées ;
// déterminisme long, et reprise depuis une copie prise juste avant la première parade réussie et
// une autre prise à la fin de son pas. Après chaque copie, une parade réussie au moins, et le
// début d'une parade ratée au moins.

/// Inputs drawn as in the drawn runs, with more strikes and more parries, players turned towards
/// the middle now and then; recorded for each step.
fn record_parries(players: usize, seed: u64, steps: u32) -> Vec<Vec<StepInput>> {
    let mut game = LastStand::new(players, seed);
    let mut rng = Rng::from_seed(seed + 200);
    let mut last = vec![StepInput::default(); players];
    let mut all = Vec::new();
    for _ in 0..steps {
        for (slot, input) in last.iter_mut().enumerate() {
            *input = draw_input(&mut rng, *input);
            if rng.below(10) == 0 {
                input.action.pressed = true;
                input.direction.vertical = VERTICALS[rng.below(3) as usize];
            }
            if rng.below(8) == 0 {
                input.parry = PRESS;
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

/// A drawn run: its inputs, the state at the end of each step (`states[k]` after step k), the
/// steps of its successful parries (one per parrying player) and the first steps of its missed
/// parries.
struct ParryRun {
    seed: u64,
    inputs: Vec<Vec<StepInput>>,
    states: Vec<LastStand>,
    parries: Vec<u32>,
    missed: Vec<u32>,
}

fn drawn_parries(players: usize, seed: u64) -> ParryRun {
    let inputs = record_parries(players, seed, 3600);
    let mut game = LastStand::new(players, seed);
    let mut run = ParryRun {
        seed,
        inputs: Vec::new(),
        states: vec![game.clone()],
        parries: Vec::new(),
        missed: Vec::new(),
    };
    for i in &inputs {
        game.advance(i);
        let step = game.step();
        for s in 0..players {
            let v = game.contender_view(s);
            if v.parried_at == step {
                run.parries.push(step);
            }
            if v.action == ContenderAction::ParryMissed && v.action_since == step {
                run.missed.push(step);
            }
        }
        run.states.push(game.clone());
    }
    run.inputs = inputs;
    run
}

fn replay_sums(game: &mut LastStand, inputs: &[Vec<StepInput>]) -> Vec<u64> {
    inputs
        .iter()
        .map(|i| {
            game.advance(i);
            game.checksum()
        })
        .collect()
}

#[test]
fn parries_replay_the_same_from_copies_around_a_parry() {
    for players in [2, 3, 5, 8] {
        // The first seed whose run has two successful parries at two different steps, the first
        // one after step 1, and a missed parry that starts after the first successful one.
        let run = (1..120)
            .map(|seed| drawn_parries(players, seed))
            .find(|run| {
                run.missed.last() > run.parries.first()
                    && run.parries.first().is_some_and(|&p| p >= 2)
                    && run.parries.last() > run.parries.first()
            })
            .expect("a seed with parries");
        let ParryRun {
            seed,
            inputs,
            states,
            parries,
            missed,
        } = run;
        let end = states.last().unwrap().clone();
        let first = parries[0];
        std::println!(
            "{players} players, seed {seed}: {} successful parries (first at {first}), {} \
             missed, over at {}",
            parries.len(),
            missed.len(),
            end.round_view().over_at
        );

        let a = replay_sums(&mut LastStand::new(players, seed), &inputs);
        let b = replay_sums(&mut LastStand::new(players, seed), &inputs);
        assert_eq!(a, b, "{players} players");
        for copy_step in [first - 1, first] {
            let k = usize::try_from(copy_step).unwrap();
            let copy = states[k].clone();
            assert_eq!(copy.step(), copy_step);
            assert!(
                parries.iter().any(|&p| p > copy_step),
                "{players} players, copy at {copy_step}: a successful parry after it"
            );
            assert!(
                missed.iter().any(|&m| m > copy_step),
                "{players} players, copy at {copy_step}: a missed parry starts after it"
            );
            let mut resumed = copy.clone();
            let tail = replay_sums(&mut resumed, &inputs[k..]);
            assert_eq!(tail, a[k..], "{players} players, copy at {copy_step}");
            assert_eq!(resumed, end);
        }
        // The copy taken at the end of the step of the first parry holds it.
        let at_parry = &states[usize::try_from(first).unwrap()];
        assert!((0..players).any(|s| at_parry.contender_view(s).parried_at == first));
        assert!((0..players).any(|s| {
            let v = at_parry.contender_view(s);
            v.hit_at == first && v.knocked_left == 18
        }));
        // Before the first copy, no successful parry.
        let before = &states[usize::try_from(first - 1).unwrap()];
        assert!((0..players).all(|s| before.contender_view(s).parried_at == 0));
    }
}
