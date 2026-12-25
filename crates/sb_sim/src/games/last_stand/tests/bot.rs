//! Tests de la tâche 12 de la spec 013 : le bot de Last Stand survit (choix 4, règles 1 à 4 ;
//! critères 17, 18 et 19). Convention : l'entrée du pas 101 se lit dans l'état de la fin du
//! pas 100.
//!
//! « Seul sur la plateforme » : la manche finit quand il reste un joueur, donc un autre reste en
//! jeu, posé 110 000 px au-dessus et 2 000 px à côté du cadre. Il y tombe pendant plus de 70 s
//! (25 px par pas au plus) sans jamais approcher la plateforme.

use super::strikes::{play, view};
use super::*;
use crate::movement::GRAVITY;

const SIDES: [LedgeSide; 2] = [LedgeSide::Left, LedgeSide::Right];

/// Steps from the grab of the ledge to the jump of the bot (choice 4, rule 2).
const LEDGE_WAIT: u32 = 12;

/// 70 s (criterion 18).
const SEVENTY_SECONDS: u32 = 4200;

/// No return lasts longer: the bot is back or out well before.
const RETURN_STEPS: u32 = 600;

/// Puts `slot` so high beside the frame that it falls for more than 70 s.
fn into_the_sky(game: &mut LastStand, slot: usize) {
    game.place(
        slot,
        Vec2 {
            x: px(-2_000),
            y: px(-110_000),
        },
    );
}

/// Two players at the end of `step`, slot 1 in the sky. Slot 0 is left to the test.
fn alone_at(step: u32) -> LastStand {
    let mut game = steady(2, 21);
    game.step = step;
    into_the_sky(&mut game, 1);
    game
}

fn towards(side: LedgeSide) -> Horizontal {
    match side {
        LedgeSide::Left => R,
        _ => L,
    }
}

fn jump_towards(side: LedgeSide) -> StepInput {
    with_jump(towards(side), PRESS)
}

/// Feet beside the platform of the end of `game.step()`: the box `gap` units outside its flank
/// (negative: inside), the feet `feet` units under its top (negative: above).
fn beside(game: &LastStand, side: LedgeSide, gap: i32, feet: i32) -> Vec2 {
    let platform = platform_at(game.step());
    let x = match side {
        LedgeSide::Left => platform.min.x - gap - BODY_WIDTH / 2,
        _ => platform.max.x + gap + BODY_WIDTH / 2,
    };
    Vec2 {
        x,
        y: platform.min.y + feet,
    }
}

/// Slot 0 at `beside`, at `out` units per second away from the platform and `vy` downwards.
fn thrown(step: u32, side: LedgeSide, gap: i32, feet: i32, (out, vy): (i32, i32)) -> LastStand {
    let mut game = alone_at(step);
    let pos = beside(&game, side, gap, feet);
    game.place(0, pos);
    let x = if side == LedgeSide::Left { -out } else { out };
    game.players[0].body.vel = Vec2 { x, y: vy };
    game
}

/// Plays the bot of slot 0, the others with the empty input, and checks that a press is one
/// jump: the body goes up at once, and the next step does not press again.
fn play_bot(game: &mut LastStand) {
    let input = game.bot_input(0);
    play(game, &[(0, input)]);
    if input.jump.pressed {
        assert!(
            body(game, 0).vel.y < 0,
            "the press of {} jumps",
            game.step()
        );
        assert!(!game.bot_input(0).jump.pressed, "{}", game.step());
    }
}

/// The bot plays slot 0 until it stands on the platform (true) or is eliminated (false).
/// `first_jump`: its first jump goes at that step instead (1 is the next one), whatever its rule.
fn comes_back(mut game: LastStand, first_jump: Option<u32>) -> bool {
    let mut imposed = first_jump;
    for n in 1..=RETURN_STEPS {
        match imposed {
            Some(at) if game.players[0].ledge_since == 0 => {
                let mut input = game.bot_input(0);
                input.jump = if n == at { PRESS } else { NONE };
                if n == at {
                    imposed = None;
                }
                play(&mut game, &[(0, input)]);
            }
            _ => play_bot(&mut game),
        }
        if body(&game, 0).on_ground {
            return true;
        }
        if view(&game, 0).eliminated_at != 0 {
            return false;
        }
    }
    panic!("neither back nor eliminated");
}

// ---------------------------------------------------------------------------------------------
// Règle 1 : rien si éliminé, manche finie, sans contrôle ou en parade ratée. Chaque scène est
// d'abord une scène où le bot agirait : trop près du bord.

/// Three players, slot 0 standing 5 px inside the left edge, where rule 4 acts.
fn near_the_edge() -> LastStand {
    let mut game = steady(3, 22);
    let pos = beside(&game, LedgeSide::Left, -px(5) - BODY_WIDTH, 0);
    game.place(0, pos);
    assert_eq!(game.bot_input(0), go(R));
    game
}

#[test]
fn nothing_when_eliminated() {
    let mut game = near_the_edge();
    above_the_line(&mut game, 0, FIRST_FALL);
    assert_ne!(game.bot_input(0), idle(), "still in play");
    play(&mut game, &[]);
    assert_eq!(view(&game, 0).eliminated_at, 1);
    assert_eq!(game.round_view().over_at, 0);
    assert_eq!(game.bot_input(0), idle());
}

#[test]
fn nothing_after_the_end_of_the_round() {
    let mut game = near_the_edge();
    for slot in [1, 2] {
        above_the_line(&mut game, slot, FIRST_FALL);
    }
    play(&mut game, &[]);
    assert_eq!(game.round_view().over_at, 1);
    assert_eq!(view(&game, 0).eliminated_at, 0, "the winner");
    assert_eq!(game.bot_input(0), idle());
}

#[test]
fn nothing_during_the_loss_of_control() {
    let mut game = near_the_edge();
    game.players[0].knocked_left = 1;
    assert_eq!(game.bot_input(0), idle());
    game.players[0].knocked_left = 0;
    assert_eq!(game.bot_input(0), go(R));
}

// Parade pressée au pas 100 (critère 15 de la spec 006) : ratée aux pas 107 à 124, dont les
// entrées se lisent à la fin des pas 106 à 123 ; à la fin du pas 124, le bot joue déjà le pas 125,
// que le jeu lit.
#[test]
fn nothing_during_a_missed_parry() {
    let mut game = near_the_edge();
    game.step = 99;
    let parry = StepInput {
        parry: PRESS,
        ..idle()
    };
    play(&mut game, &[(0, parry)]);
    while game.step() < 130 {
        let missed = (106..=123).contains(&game.step());
        let expected = if missed { idle() } else { go(R) };
        assert_eq!(game.bot_input(0), expected, "after step {}", game.step());
        // The game says the same: the next step only reads the input out of the missed parry.
        let (mut quiet, mut moving) = (game.clone(), game.clone());
        play(&mut quiet, &[]);
        play(&mut moving, &[(0, go(R))]);
        assert_eq!(quiet == moving, missed, "after step {}", game.step());
        play(&mut game, &[]);
    }
}

// ---------------------------------------------------------------------------------------------
// Règle 2 : accroché au pas 100, immobile jusqu'au pas 111, saut vers la plateforme au pas 112.

#[test]
fn a_hanging_bot_climbs_after_12_steps() {
    for side in SIDES {
        let mut game = alone_at(99);
        let pos = beside(&game, side, px(10), px(100) - FIRST_FALL);
        game.place(0, pos);
        play(&mut game, &[]);
        let v = view(&game, 0);
        assert_eq!((v.ledge_since, v.ledge_side), (100, side));
        while game.step() < 111 {
            assert_eq!(game.bot_input(0), idle(), "after step {}", game.step());
            play_bot(&mut game);
        }
        assert_eq!(game.bot_input(0), jump_towards(side));
        assert!(comes_back(game, None), "{side:?}");
    }
}

// Accroché à n'importe quel moment autour d'un palier, à toute hauteur de la zone, des deux
// côtés : que le palier le décroche, tombe au pas de son saut ou pendant sa remontée, il revient,
// à chacun des cinq paliers.
#[test]
fn a_hanging_bot_survives_a_shrink() {
    let mut let_go = 0;
    for change in CHANGE_STEPS {
        for side in SIDES {
            for since in change - 50..change {
                for feet in (80..=144).step_by(16) {
                    let mut game = alone_at(since - 1);
                    let pos = beside(&game, side, 0, px(feet));
                    game.place(0, pos);
                    game.step = since;
                    let platform = platform_at(since);
                    let obstacles = Obstacles {
                        solids: &[platform],
                    };
                    game.players[0].grab_ledge(side, &obstacles, since);
                    let_go += u32::from(since + LEDGE_WAIT >= change);
                    assert!(
                        comes_back(game, None),
                        "{side:?}, since {since}, feet {feet} px under the top"
                    );
                }
            }
        }
    }
    assert_eq!(let_go, 5 * 2 * 12 * 5, "no jump before the shrink");
}

// ---------------------------------------------------------------------------------------------
// Règle 3 : hors de la plateforme.

// En l'air à côté : vers la plateforme. Le double saut attend que les pieds soient 80 px sous le
// dessus, en retombant ; sans double saut, rien à presser.
#[test]
fn off_the_platform_the_bot_steers_back_and_double_jumps_while_falling() {
    for side in SIDES {
        let input = |feet: i32, vy: i32, ready: bool| {
            let mut game = thrown(100, side, px(100), feet, (0, px(vy)));
            game.players[0].body.double_jump_ready = ready;
            game.bot_input(0)
        };
        let depth = px(80);
        for (feet, vy, ready, jump) in [
            (depth, 300, true, PRESS),
            (depth - 1, 300, true, NONE),
            (depth, 300, false, NONE),
            // Rising: never pressed, held for the reduced gravity of the apex.
            (depth, -300, true, HOLD),
            (depth, 0, true, HOLD),
            (-px(200), 300, true, NONE),
        ] {
            assert_eq!(
                input(feet, vy, ready),
                with_jump(towards(side), jump),
                "{side:?}, feet {feet}, vy {vy}, ready {ready}"
            );
        }
    }
}

// Sol perdu sans saut : saut du sol pendant les 5 pas de grâce, double saut gardé, puis double
// saut en retombant. Sorti au pas 101 : les pas 102 à 106 sautent encore du sol, le 107 non.
#[test]
fn a_bot_walked_off_jumps_then_double_jumps() {
    for side in SIDES {
        for late in 0..=5 {
            let mut game = alone_at(100);
            let pos = beside(&game, side, -1, 0);
            game.place(0, pos);
            game.players[0].body.vel.x = if side == LedgeSide::Left { -1 } else { 1 } * px(540);
            // The player leaves, its stickman goes on for a while, then the bot takes over.
            let out = if side == LedgeSide::Left { L } else { R };
            for _ in 0..=late {
                play(&mut game, &[(0, go(out))]);
            }
            assert_eq!(view(&game, 0).left_platform_at, 101);
            assert_eq!(game.bot_input(0).jump.pressed, late < 5, "late {late}");
            let before = game.step();
            play_bot(&mut game);
            assert_eq!(body(&game, 0).pose == Pose::Jump, late < 5);
            assert!(body(&game, 0).double_jump_ready, "from the ground");
            assert_eq!(game.step(), before + 1);
            assert!(comes_back(game, None));
        }
    }
}

// Tête sous la plateforme : il s'arrête au flanc sans passer dessous ; déjà dessous, il en sort, et
// ne double saute que s'il est dehors avant que sa tête monte jusqu'à elle.
#[test]
fn the_bot_does_not_jump_under_the_platform() {
    for side in SIDES {
        let away = if side == LedgeSide::Left { L } else { R };
        let at = |gap: i32| thrown(100, side, px(gap), px(150), (0, px(300))).bot_input(0);
        assert_eq!(at(13), jump_towards(side));
        assert_eq!(at(12), with_jump(N, PRESS));
        assert_eq!(at(0), with_jump(N, PRESS));
        // A pixel under it, the jump leaves before the head comes up to the underside.
        assert_eq!(at(-1), with_jump(away, PRESS));
        assert_eq!(at(-30), go(away));
        assert_eq!(at(-300), go(away));
        assert!(comes_back(
            thrown(100, side, px(-40), px(150), (0, 0)),
            None
        ));
    }
}

// Lancé vers la plateforme plus vite que la course, la tête déjà dessous : il freine à temps pour
// ne pas passer dessous, ou, s'il est trop tard, saute assez tôt pour en ressortir avant de s'y
// cogner la tête.
#[test]
fn thrown_fast_towards_the_platform_the_bot_brakes_before_going_under() {
    for side in SIDES {
        for (step, gap, feet, throw, used) in [
            (4300, 120, 200, (-px(1350), px(510)), false),
            (100, 20, 250, (-px(900), 0), false),
            (100, 0, 250, (-px(540), 0), false),
            // Already 5 px under, without the ledge to help: a jump one step too early meets the
            // underside.
            (100, -5, 212, (-px(540), px(300)), true),
        ] {
            let mut game = thrown(step, side, px(gap), px(feet), throw);
            game.players[0].ledge_used = used;
            assert!(comes_back(game, None), "{side:?}, {throw:?}");
        }
    }
}

/// How far from the edge the bot has to come back (spec 013, choice 4 and criterion 19): 300 px,
/// the width of the last platform, with its feet level with the top. Read here from the flank to
/// the nearest side of the body.
const RETURN_PX: i32 = 300;

/// Steps of the first and of the last platform, out of the sudden death.
const PLATFORMS: [u32; 2] = [100, 3100];

/// Speed away and downwards that a plain normal strike leaves when the control comes back: the
/// horizontal one kept, 18 steps of gravity.
fn plain_strike_speed() -> (i32, i32) {
    let v = knockback(Strike::Normal, Facing::Right, 1000, 1000);
    (v.x, v.y + GRAVITY * i32::from(KNOCKED_STEPS))
}

/// Slot 0 at the end of `step`, its control just back after a strike.
fn just_back_in_control(
    step: u32,
    side: LedgeSide,
    gap: i32,
    feet: i32,
    speed: (i32, i32),
) -> LastStand {
    let mut game = thrown(step, side, gap, feet, speed);
    game.players[0].hit_at = step - u32::from(KNOCKED_STEPS);
    game
}

// Critère 19, la borne de la spec : de 300 px du bord et de toute distance plus courte, par
// 10 px, des deux côtés, sur la première et la dernière plateformes.
#[test]
fn after_a_plain_strike_the_bot_comes_back_from_300_px() {
    for step in PLATFORMS {
        for side in SIDES {
            for gap in (0..=RETURN_PX).step_by(10) {
                let game = just_back_in_control(step, side, px(gap), 0, plain_strike_speed());
                assert!(comes_back(game, None), "step {step}, {side:?}, {gap} px");
            }
        }
    }
}

// La même borne pour les départs qui ne sont pas pires : pas plus vite vers l'extérieur ni vers le
// bas, pas plus bas ; accroche permise ou déjà utilisée.
#[test]
fn from_an_easier_start_the_bot_comes_back_from_300_px_too() {
    for speed in [
        (0, 0),
        (540, 0),
        (900, -300),
        (450, 660),
        (-540, 0),
        (0, -600),
    ] {
        let speed = (px(speed.0), px(speed.1));
        for step in PLATFORMS {
            for side in SIDES {
                for feet in (-300..=0).step_by(50) {
                    for gap in (0..=RETURN_PX).step_by(10) {
                        for used in [false, true] {
                            let mut game = thrown(step, side, px(gap), px(feet), speed);
                            game.players[0].ledge_used = used;
                            assert!(
                                comes_back(game, None),
                                "step {step}, {side:?}, {speed:?}, feet {feet}, {gap} px"
                            );
                        }
                    }
                }
            }
        }
    }
}

// Témoin (critère 19) : le bot n'est pas parfait, et c'est voulu. Même vitesse, 332 px du bord,
// pieds 20 px sous le dessus : un saut au 8e pas ramène, le sien non, et il tombe.
#[test]
fn farther_away_a_better_timed_jump_comes_back_and_the_bot_falls() {
    for step in PLATFORMS {
        for side in SIDES {
            let start = || just_back_in_control(step, side, px(332), px(20), plain_strike_speed());
            assert!(comes_back(start(), Some(8)), "step {step}, {side:?}");
            assert!(!comes_back(start(), None), "step {step}, {side:?}");
        }
    }
}

/// The bot stands `inside` units from the flank of its side (its box, negative beyond it) and a
/// normal strike of slot 1, Action held during `held` steps, throws it out. The game at the end of
/// the step that gives the control back.
fn struck_at_the_edge(step: u32, side: LedgeSide, inside: i32, held: u32) -> LastStand {
    let mut game = steady(2, 23);
    game.step = step;
    let edge = beside(&game, side, -BODY_WIDTH - inside, 0);
    game.place(0, edge);
    let (behind, facing) = match side {
        LedgeSide::Left => (px(60), Facing::Left),
        _ => (-px(60), Facing::Right),
    };
    game.place(
        1,
        Vec2 {
            x: edge.x + behind,
            ..edge
        },
    );
    game.players[1].body.facing = facing;
    for n in 0..held {
        // The target waits for the strike.
        let action = if n == 0 { PRESS } else { HOLD };
        play(&mut game, &[(1, StepInput { action, ..idle() })]);
    }
    while view(&game, 0).hit_at == 0 {
        play(&mut game, &[]);
    }
    assert_eq!(view(&game, 1).held_steps, held);
    while view(&game, 0).knocked_left > 0 {
        assert_eq!(game.bot_input(0), idle());
        play(&mut game, &[]);
    }
    game
}

// Critère 19, le vrai coup : un coup normal non chargé (Action tenue 6 pas au plus) reçu au bord,
// hors mort subite, ne l'élimine pas, corps entier sur la plateforme ou presque dehors.
#[test]
fn a_plain_strike_at_the_edge_never_eliminates_the_bot() {
    for step in PLATFORMS {
        for side in SIDES {
            for inside in [0, -BODY_WIDTH / 2, 1 - BODY_WIDTH] {
                for held in 1..=PREPARATION_STEPS {
                    let game = struck_at_the_edge(step, side, inside, held);
                    let p = body(&game, 0);
                    assert_eq!((p.vel.x.abs(), p.vel.y), plain_strike_speed());
                    assert!(
                        comes_back(game, None),
                        "step {step}, {side:?}, {inside} units inside, held {held}"
                    );
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Un palier pendant que le bot se sauve.

/// What a change takes off each side, px.
fn shrink_px(change: u32) -> i32 {
    (platform_at(change).min.x - platform_at(change - 1).min.x) / PX
}

// Un palier tombe à n'importe quel pas de son retour en l'air : le bord recule, il revient quand
// même, tant que la distance au nouveau bord reste dans la borne de la spec.
#[test]
fn a_shrink_during_the_flight_back_does_not_lose_the_bot() {
    let mut flying = 0;
    for change in CHANGE_STEPS {
        let farthest = RETURN_PX - shrink_px(change);
        for side in SIDES {
            for before in 1..=60 {
                for gap in (0..=farthest).step_by(10) {
                    let speed = plain_strike_speed();
                    let game = just_back_in_control(change - before, side, px(gap), 0, speed);
                    let mut watched = game.clone();
                    while watched.step() < change && !body(&watched, 0).on_ground {
                        play_bot(&mut watched);
                    }
                    flying += u32::from(watched.step() == change);
                    assert!(
                        comes_back(game, None),
                        "{before} steps before {change}, {side:?}, {gap} px"
                    );
                }
            }
        }
    }
    std::println!("{flying} returns with a shrink in flight");
    assert!(flying > 0);
}

// Un palier tombe sous le bot encore sur la bande annoncée : repris de 1 à 60 pas avant, partout
// sur la bande, immobile ou courant vers le bord, il survit.
#[test]
fn a_shrink_under_the_bot_on_the_announced_band_does_not_lose_it() {
    let mut dropped = 0;
    for change in CHANGE_STEPS {
        for side in SIDES {
            for before in 1..=ANNOUNCE_STEPS {
                for inside in (1..=shrink_px(change)).step_by(8) {
                    for out in [0, 540] {
                        let throw = (px(out), 0);
                        let gap = -px(inside);
                        let mut game = thrown(change - before, side, gap, 0, throw);
                        assert!(body(&game, 0).on_ground);
                        while game.step() < change {
                            play_bot(&mut game);
                        }
                        let p = body(&game, 0);
                        dropped += u32::from(!p.on_ground);
                        assert!(
                            p.on_ground || comes_back(game.clone(), None),
                            "{before} steps before {change}, {side:?}, {inside} px, {out} px/s"
                        );
                    }
                }
            }
        }
    }
    std::println!("{dropped} bots dropped by a shrink");
    assert!(dropped > 0);
}

// ---------------------------------------------------------------------------------------------
// Règle 4 : trop près du bord, bande annoncée comprise.

#[test]
fn too_close_to_the_edge_the_bot_goes_back_towards_the_middle() {
    let margin = px(60);
    for side in SIDES {
        // The middle of the body `inside` units from the edge `half` px from the middle.
        let input = |step: u32, half: i32, inside: i32, up: i32| {
            let mut game = alone_at(step);
            let sign = if side == LedgeSide::Left { -1 } else { 1 };
            let x = MIDDLE_X + sign * (px(half) - inside);
            game.place(
                0,
                Vec2 {
                    x,
                    y: PLATFORM_TOP - up,
                },
            );
            game.bot_input(0)
        };
        // On the ground and in the air above the platform.
        for up in [0, px(80)] {
            assert_eq!(input(100, 700, margin - 1, up), go(towards(side)));
            assert_eq!(input(100, 700, margin, up), idle());
            // The change of step 600 is announced at the end of step 540, not before.
            assert_eq!(input(539, 700, margin, up), idle(), "not announced yet");
            assert_eq!(input(540, 700, margin, up), go(towards(side)));
            assert_eq!(input(540, 595, margin - 1, up), go(towards(side)));
            assert_eq!(input(540, 595, margin, up), idle());
            // The last platform.
            assert_eq!(input(3000, 150, margin - 1, up), go(towards(side)));
            assert_eq!(input(3000, 150, margin, up), idle());
        }
    }
}

// Critère 18 : seul sur la plateforme, il n'en sort jamais pendant 70 s, les cinq rétrécissements
// compris, sur 100 graines, à 2 et à 8 joueurs (toutes les places de départ). Témoin : à la même
// place, l'entrée vide tombe.
#[test]
fn alone_the_bot_never_leaves_the_platform_in_70_s() {
    for players in [2, 8] {
        let mut idle_falls = 0;
        for seed in 0..100 {
            let mut game = LastStand::new(players, seed);
            into_the_sky(&mut game, 1);
            for slot in 2..players {
                above_the_line(&mut game, slot, FIRST_FALL);
            }
            let mut still = game.clone();
            while game.step() < SEVENTY_SECONDS {
                play_bot(&mut game);
                assert!(
                    body(&game, 0).on_ground,
                    "{players} players, seed {seed}, step {}",
                    game.step()
                );
            }
            assert_eq!(game.round_view().in_play, 2, "slots 0 and 1 only");
            assert_eq!(view(&game, 0).left_platform_at, 0);
            while still.step() < SEVENTY_SECONDS && still.round_view().over_at == 0 {
                play(&mut still, &[]);
            }
            idle_falls += u32::from(view(&still, 0).eliminated_at != 0);
        }
        std::println!("{players} players: the empty input falls on {idle_falls} seeds of 100");
        assert!(
            idle_falls > 0,
            "{players} players: the scene proves nothing"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 17 : fonction pure de l'état.

// Sur des manches tirées : deux appels donnent la même entrée, l'état et la somme ne bougent pas,
// et un autre tirage dans le même état donne la même entrée. Le bot agit bien dans ces états.
#[test]
fn the_bot_is_pure_and_does_not_read_the_draw() {
    for players in [2, 3, 5, 8] {
        let mut game = LastStand::new(players, 5);
        let mut rng = Rng::from_seed(91 + u64::try_from(players).unwrap());
        let mut last = vec![idle(); players];
        let mut acts = 0;
        for _ in 0..DRAWN_STEPS {
            drawn_run(&mut game, &mut rng, &mut last, 1);
            let (before, sum) = (game.clone(), game.checksum());
            let mut other_draw = game.clone();
            other_draw.rng = Rng::from_seed(u64::from(game.step()));
            assert_ne!(other_draw, game);
            for slot in 0..players {
                let input = game.bot_input(slot);
                assert_eq!(game.bot_input(slot), input);
                assert_eq!(other_draw.bot_input(slot), input, "slot {slot}");
                acts += u32::from(input != idle());
            }
            assert_eq!(game, before);
            assert_eq!(game.checksum(), sum);
        }
        std::println!("{players} players: over {}, acts {acts}", game.over_at);
        assert!(acts > 0, "{players} players");
    }
}

// Déterminisme : des bots à la moitié des emplacements, l'un frappé hors de la plateforme de
// temps en temps, des entrées tirées aux autres. Deux exécutions donnent les mêmes sommes à
// chaque pas ; une copie prise au pas 300 recalcule les mêmes entrées du bot et finit dans le
// même état (rollback).
#[test]
fn games_with_bots_are_deterministic() {
    type Run = (Vec<u64>, Vec<Vec<StepInput>>);
    fn run(game: &mut LastStand, rng: &mut Rng, last: &mut [StepInput], steps: u32) -> Run {
        let mut out = Run::default();
        for _ in 0..steps {
            // Now and then, slot 0 is struck off the platform, and has to come back.
            if game.step() % 200 == 150 && game.is_active(0) {
                let edge = beside(game, LedgeSide::Right, -BODY_WIDTH, 0);
                game.place(0, edge);
                let velocity = knockback(Strike::Normal, Facing::Right, 1000, 1000);
                let step = game.step();
                game.players[0].knock(velocity, bit(1), step, true);
            }
            for (slot, input) in last.iter_mut().enumerate() {
                *input = if slot % 2 == 0 {
                    game.bot_input(slot)
                } else {
                    draw_input(rng, *input)
                };
            }
            game.advance(last);
            out.0.push(game.checksum());
            out.1.push(last.to_vec());
        }
        out
    }
    let mut jumps = [0; 2];
    for players in [2, 3, 5, 8] {
        let start = || {
            (
                LastStand::new(players, 9),
                Rng::from_seed(31),
                vec![idle(); players],
            )
        };
        let (mut game, mut rng, mut last) = start();
        let first = run(&mut game, &mut rng, &mut last, SAVE_AT);
        let (mut copy, mut copy_rng, mut copy_last) = (game.clone(), rng.clone(), last.clone());
        let second = run(&mut game, &mut rng, &mut last, 1500);
        assert_eq!(run(&mut copy, &mut copy_rng, &mut copy_last, 1500), second);
        assert_eq!(copy, game);

        let (mut again, mut rng, mut last) = start();
        assert_eq!(run(&mut again, &mut rng, &mut last, SAVE_AT), first);
        assert_eq!(run(&mut again, &mut rng, &mut last, 1500), second);
        assert_eq!(again, game);

        // The returns are replayed too, before and after the copy.
        for (part, run) in [&first, &second].into_iter().enumerate() {
            jumps[part] += run.1.iter().filter(|i| i[0].jump.pressed).count();
        }
    }
    std::println!("jumps of slot 0 before and after the copy: {jumps:?}");
    assert!(jumps.iter().all(|&n| n > 0));
}

#[test]
#[should_panic(expected = "index out of bounds")]
fn the_bot_past_the_players_panics() {
    let _ = LastStand::new(3, 1).bot_input(3);
}
