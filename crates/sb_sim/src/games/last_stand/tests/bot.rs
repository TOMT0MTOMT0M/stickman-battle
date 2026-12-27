//! Tests des tâches 12 et 13 de la spec 013 : le bot de Last Stand survit (choix 4, règles 1 à 4 ;
//! critères 17, 18 et 19), puis attaque (règles 5 et 6 ; critère 20), et ne se fige pas dans une
//! arène à étages (critère 20 bis). Convention : l'entrée du pas 101 se lit dans l'état de la fin du
//! pas 100.
//!
//! « Seul sur la plateforme » : la manche finit quand il reste un joueur, donc un autre reste en
//! jeu, posé 110 000 px au-dessus et 2 000 px à côté du cadre. Il y tombe pendant plus de 70 s
//! (25 px par pas au plus) sans jamais approcher la plateforme. Le bot, lui, l'approche (règle 6) :
//! il court vers le bord de ce côté et s'arrête avant. Le côté compte donc dans ces tests.

use super::strikes::{play, velocity, view};
use super::*;
use crate::movement::GRAVITY;

const SIDES: [LedgeSide; 2] = [LedgeSide::Left, LedgeSide::Right];

/// Steps from the grab of the ledge to the jump of the bot (choice 4, rule 2).
const LEDGE_WAIT: u32 = 12;

/// 70 s (criterion 18).
const SEVENTY_SECONDS: u32 = 4200;

/// No return lasts longer: the bot is back or out well before.
const RETURN_STEPS: u32 = 600;

/// Puts `slot` so high beside the frame, on `side`, that it falls for more than 70 s.
fn into_the_sky(game: &mut LastStand, slot: usize, side: LedgeSide) {
    let x = match side {
        LedgeSide::Left => px(-2_000),
        _ => 2 * MIDDLE_X + px(2_000),
    };
    game.place(slot, Vec2 { x, y: px(-110_000) });
}

/// Two players at the end of `step`, slot 1 in the sky on the left. Slot 0 is left to the test.
fn alone_at(step: u32) -> LastStand {
    let mut game = steady(2, 21);
    game.step = step;
    into_the_sky(&mut game, 1, LedgeSide::Left);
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

// Parade pressée au pas 100 (critère 15 de la spec 006) : ratée aux pas 114 à 131, dont les
// entrées se lisent à la fin des pas 113 à 130 ; à la fin du pas 131, le bot joue déjà le pas 132,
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
    while game.step() < 137 {
        let missed = (113..=130).contains(&game.step());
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

/// Enough steps for a still bot to run out of the widest announced band, 130 px.
const LEAVE_THE_BAND: u32 = 16;

// Un palier tombe sous le bot encore sur la bande annoncée : repris de 1 à 60 pas avant, partout
// sur la bande, immobile ou courant vers le bord, il survit ; immobile et repris assez tôt, il l'a
// déjà quittée et ne perd pas le sol. L'adversaire est du côté de la bande : seule la règle 4 l'en fait sortir.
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
                        into_the_sky(&mut game, 1, side);
                        assert!(body(&game, 0).on_ground);
                        while game.step() < change {
                            play_bot(&mut game);
                        }
                        let p = body(&game, 0);
                        dropped += u32::from(!p.on_ground);
                        assert!(
                            p.on_ground || out != 0 || before < LEAVE_THE_BAND,
                            "{before} steps before {change}, {side:?}, {inside} px, {out} px/s"
                        );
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

// L'adversaire est du côté de ce bord : la règle 6 y mène, et doit s'arrêter avant la marge. Au
// bord de celle-ci, le bot ne fait donc rien, au lieu d'alterner entre les deux règles.
#[test]
fn too_close_to_the_edge_the_bot_goes_back_towards_the_middle() {
    let margin = px(60);
    for side in SIDES {
        // The middle of the body `inside` units from the edge `half` px from the middle.
        let input = |step: u32, half: i32, inside: i32, up: i32| {
            let mut game = alone_at(step);
            into_the_sky(&mut game, 1, side);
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
// compris, sur 100 graines, à 2 et à 8 joueurs (toutes les places de départ). L'autre, dans le ciel
// à gauche ou à droite selon la graine, l'attire vers un bord (règle 6). Témoin : à la même place,
// l'entrée vide tombe.
#[test]
fn alone_the_bot_never_leaves_the_platform_in_70_s() {
    for players in [2, 8] {
        let mut idle_falls = 0;
        for seed in 0..100 {
            let mut game = LastStand::new(players, seed);
            into_the_sky(&mut game, 1, SIDES[(seed % 2) as usize]);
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
// Tâche 13, règles 5 et 6 : attaquer (critère 20).

/// Half a body, and the reach of a strike from the middle of the body: 90 px.
const HALF_BODY: i32 = BODY_WIDTH / 2;
const REACH: i32 = 90 * PX;

/// 10 s (criterion 20).
const TEN_SECONDS: u32 = 600;

/// The least number of steps between two strikes of the bot (criterion 20).
const CADENCE: u32 = 30;

/// Slot 0 at `x` and slot 1 at `other`, on the platform of the end of `step`, slot 0 facing
/// `facing`, neutral for long.
fn face_to_face(step: u32, x: i32, facing: Facing, other: i32) -> LastStand {
    let mut game = steady(2, 24);
    game.step = step;
    for (slot, x) in [(0, x), (1, other)] {
        game.place(slot, Vec2 { x, y: PLATFORM_TOP });
    }
    game.players[0].body.facing = facing;
    game
}

fn plain_strike() -> StepInput {
    StepInput {
        action: PRESS,
        ..idle()
    }
}

/// `towards` a side as a facing.
fn facing_to(side: LedgeSide) -> Facing {
    match side {
        LedgeSide::Left => Facing::Left,
        _ => Facing::Right,
    }
}

fn away(side: LedgeSide) -> Horizontal {
    if side == LedgeSide::Left { L } else { R }
}

// Règle 5 : à portée devant lui, un coup normal. La portée est celle du coup : 90 px du milieu du
// corps, le corps de l'adversaire effleuré non compris. De dos, il se tourne d'abord.
#[test]
fn an_opponent_in_reach_in_front_is_struck() {
    let reach = REACH + HALF_BODY;
    for side in SIDES {
        let sign = if side == LedgeSide::Left { -1 } else { 1 };
        let input = |distance: i32, up: i32| {
            let mut game = face_to_face(200, MIDDLE_X, facing_to(side), MIDDLE_X + sign * distance);
            let pos = body(&game, 1).pos;
            game.place(
                1,
                Vec2 {
                    y: pos.y - up,
                    ..pos
                },
            );
            game.bot_input(0)
        };
        assert_eq!(input(reach - 1, 0), plain_strike(), "{side:?}");
        assert_eq!(input(reach, 0), go(away(side)));
        assert_eq!(input(0, 0), plain_strike());
        assert_eq!(input(1 - HALF_BODY, 0), plain_strike(), "bodies overlap");
        assert_eq!(input(-HALF_BODY, 0), go(towards(side)), "behind: turns");
        // Above the head or under the feet, the normal strike does not reach: it waits there.
        assert_eq!(input(px(50), BODY_HEIGHT - 1), plain_strike());
        assert_eq!(input(px(50), BODY_HEIGHT), idle());
        assert_eq!(input(px(50), -BODY_HEIGHT), idle());
    }
}

// Règle 6 : vers le plus proche en jeu ; à égalité, le plus petit emplacement ; un éliminé, même
// plus proche, ne compte pas.
#[test]
fn the_bot_goes_towards_the_nearest_opponent_in_play() {
    let input = |others: [i32; 3], out: Option<usize>| {
        let mut game = steady(4, 25);
        for (slot, dx) in (1..).zip(others) {
            game.place(
                slot,
                Vec2 {
                    x: MIDDLE_X + px(dx),
                    y: PLATFORM_TOP,
                },
            );
        }
        if let Some(slot) = out {
            game.players[slot].eliminated_at = 1;
        }
        game.bot_input(0)
    };
    assert_eq!(input([300, -299, 400], None), go(L));
    assert_eq!(input([-300, 299, -400], None), go(R));
    assert_eq!(input([300, -300, -300], None), go(R), "tie: slot 1");
    assert_eq!(input([-300, 300, 300], None), go(L), "tie: slot 1");
    assert_eq!(input([400, -300, 300], None), go(L), "tie: slot 2");
    assert_eq!(input([-200, 300, 400], Some(1)), go(R));
}

// La survie passe avant l'attaque : trop près du bord, un adversaire à portée devant lui, il
// revient d'abord vers le centre.
#[test]
fn too_close_to_the_edge_the_bot_does_not_strike() {
    for side in SIDES {
        let edge = beside(&face_to_face(200, 0, Facing::Left, 0), side, -HALF_BODY, 0).x;
        let sign = if side == LedgeSide::Left { 1 } else { -1 };
        let input = |inside: i32| {
            let x = edge + sign * inside;
            face_to_face(200, x, facing_to(side), x - sign * px(30)).bot_input(0)
        };
        assert_eq!(input(px(60) - 1), go(towards(side)), "{side:?}");
        assert_eq!(input(px(60)), plain_strike(), "{side:?}");
    }
}

// Critère 20 : un adversaire immobile est touché en moins de 10 s, où qu'il se tienne sur la
// plateforme (jusqu'à n'y poser qu'un pixel), d'où que parte le bot, de face comme de dos, juste
// après chacun des paliers (un palier qui tombe pendant l'essai emporterait l'immobile).
#[test]
fn a_still_opponent_is_touched_within_10_s_wherever_it_stands() {
    let mut slowest = 0;
    for step in [100, 600, 1200, 1800, 2400, 3100] {
        let platform = platform_at(step);
        let (left, right) = (platform.min.x, platform.max.x);
        let mut others = vec![left - HALF_BODY + PX, right + HALF_BODY - PX];
        others.extend((left..=right).step_by(47 * 256));
        let mut starts = vec![left, right];
        for x in 59..=65 {
            starts.extend([left + px(x), right - px(x)]);
        }
        starts.extend((left..=right).step_by(61 * 256));
        for &other in &others {
            for &x in &starts {
                for facing in [Facing::Left, Facing::Right] {
                    let mut game = face_to_face(step, x, facing, other);
                    while view(&game, 1).hit_at == 0 {
                        assert!(
                            game.step() - step < TEN_SECONDS,
                            "step {step}, from {x} {facing:?}, opponent at {other}"
                        );
                        play_bot(&mut game);
                    }
                    assert_eq!(view(&game, 1).hit_by, bit(0));
                    slowest = slowest.max(game.step() - step);
                }
            }
        }
    }
    std::println!("slowest touch of a still opponent: {slowest} steps");
}

// Critère 20, depuis les vraies places de départ : contre un à sept immobiles, 50 graines.
#[test]
fn from_the_starts_a_still_opponent_is_touched_within_10_s() {
    for players in 2..=8 {
        let mut slowest = 0;
        for seed in 0..50 {
            let mut game = LastStand::new(players, seed);
            while (1..players).all(|slot| view(&game, slot).hit_at == 0) {
                assert!(game.step() < TEN_SECONDS, "{players} players, seed {seed}");
                play_bot(&mut game);
            }
            slowest = slowest.max(game.step());
        }
        std::println!("{players} players: slowest first touch at step {slowest}");
    }
}

/// Plays the bot of slot 0 until the step of its next strike, slot 1 put back 50 px in front of
/// it before each step. That step.
fn next_strike(game: &mut LastStand) -> u32 {
    for _ in 0..200 {
        let p = body(game, 0);
        let sign = if p.facing == Facing::Left { -1 } else { 1 };
        let pos = Vec2 {
            x: p.pos.x + sign * px(50),
            y: PLATFORM_TOP,
        };
        game.place(1, pos);
        let pressed = game.bot_input(0).action.pressed;
        play_bot(game);
        if pressed {
            let v = view(game, 0);
            assert_eq!(
                (v.action, v.action_since, v.strike),
                (ContenderAction::Preparation, game.step(), Strike::Normal),
                "a press is a strike"
            );
            return game.step();
        }
    }
    panic!("no strike in 200 steps");
}

// Critère 20, la cadence : un coup pressé au pas 200 occupe les pas 200 à 221 ; le suivant part
// au pas 253, après 31 pas sans attaque. Toujours pareil, l'adversaire restant à portée.
#[test]
fn a_bot_strikes_every_53_steps_at_most() {
    let mut game = face_to_face(199, MIDDLE_X, Facing::Right, MIDDLE_X + px(50));
    let mut last = next_strike(&mut game);
    assert_eq!(last, 200);
    for _ in 0..20 {
        let next = next_strike(&mut game);
        assert_eq!(next - last, 53);
        last = next;
    }
}

// La cadence se lit dans l'état : le coup de l'humain remplacé compte, un coup reçu ne la rallonge
// ni ne la raccourcit. Coup pressé au pas 200, touché au pas `hit` (sans être déplacé).
#[test]
fn a_hit_received_does_not_break_the_cadence() {
    let next = |hit: Option<u32>| {
        let mut game = face_to_face(199, MIDDLE_X, Facing::Right, MIDDLE_X + px(500));
        play(&mut game, &[(0, plain_strike())]);
        while let Some(hit) = hit
            && game.step() < hit
        {
            play(&mut game, &[]);
        }
        if let Some(hit) = hit {
            game.players[0].knock(Vec2::default(), bit(1), hit, true);
        }
        next_strike(&mut game)
    };
    assert_eq!(next(None), 253);
    // The strike is cancelled, in its preparation, active or in its recovery: the bot counts from
    // the hit, and 30 steps go by between them.
    for hit in [201, 205, 206, 209, 210, 221] {
        assert_eq!(next(Some(hit)), hit + CADENCE + 1, "hit at {hit}");
    }
    // Already neutral: only the 18 steps of loss of control can delay the strike.
    for (hit, strike) in [(222, 253), (230, 253), (234, 253), (235, 254), (252, 271)] {
        assert_eq!(next(Some(hit)), strike, "hit at {hit}");
    }
}

// Parade réussie de l'humain, puis reprise : `action_since` est un pas en avance sur le pas
// courant. Ni panique ni coup immédiat ; le bot compte depuis ce pas.
#[test]
fn a_successful_parry_does_not_break_the_cadence() {
    let mut game = face_to_face(199, MIDDLE_X, Facing::Right, MIDDLE_X + px(50));
    game.players[1].body.facing = Facing::Left;
    play(&mut game, &[(1, plain_strike())]);
    for _ in 201..=204 {
        play(&mut game, &[]);
    }
    let parry = StepInput {
        parry: PRESS,
        ..idle()
    };
    play(&mut game, &[(0, parry)]);
    play(&mut game, &[]);
    let v = view(&game, 0);
    assert_eq!(game.step(), 206);
    assert_eq!((v.parried_at, v.action_since), (206, 207));
    assert_eq!(v.action, ContenderAction::Neutral);
    assert!(!game.bot_input(0).action.pressed);
    assert_eq!(next_strike(&mut game), 207 + CADENCE + 1);
}

// Le coup du bot paré par l'adversaire : renvoyé, il va au bout de sa récupération, et la cadence
// est la même.
#[test]
fn a_parried_strike_does_not_break_the_cadence() {
    let mut game = face_to_face(199, MIDDLE_X, Facing::Right, MIDDLE_X + px(50));
    game.players[1].body.facing = Facing::Left;
    assert_eq!(game.bot_input(0), plain_strike());
    let parry = StepInput {
        parry: PRESS,
        ..idle()
    };
    for step in 200..=206 {
        let input = game.bot_input(0);
        let other = if step == 204 { parry } else { idle() };
        play(&mut game, &[(0, input), (1, other)]);
    }
    assert_eq!(view(&game, 1).parried_at, 206);
    assert_eq!(view(&game, 0).hit_at, 206);
    assert_eq!(next_strike(&mut game), 253);
}

// Critère 20 : ni charge ni parade, ni aucun autre bouton. Des bots contre des entrées tirées et
// entre eux : au moins 30 pas entre la fin d'un coup et l'appui suivant, tous des coups normaux.
#[test]
fn bots_only_strike_plainly_and_wait_30_steps() {
    let mut strikes = 0;
    let mut shortest = u32::MAX;
    for players in [2, 3, 5, 8] {
        for seed in 0..40 {
            let mut game = LastStand::new(players, seed);
            let mut rng = Rng::from_seed(seed);
            let mut last = vec![idle(); players];
            let mut pressed_at = [0; MAX_PLAYERS];
            let mut busy_at = [0; MAX_PLAYERS];
            // Even seeds: bots only. Odd ones: one slot in two is drawn.
            let is_bot = |slot: usize| seed % 2 == 0 || slot.is_multiple_of(2);
            while game.step() < 4200 && game.round_view().over_at == 0 {
                for (slot, input) in last.iter_mut().enumerate() {
                    if is_bot(slot) {
                        *input = game.bot_input(slot);
                        assert_eq!((input.parry, input.defense), (NONE, NONE));
                        assert_eq!(input.direction.vertical, Vertical::None);
                        assert!([PRESS, NONE].contains(&input.action));
                    } else {
                        *input = draw_input(&mut rng, *input);
                    }
                }
                game.advance(&last);
                let step = game.step();
                for slot in (0..players).filter(|&slot| is_bot(slot)) {
                    let v = view(&game, slot);
                    if last[slot].action.pressed && v.eliminated_at != step {
                        // Pressed only when it can go: only a hit at this very step cancels it.
                        assert!(v.action == ContenderAction::Preparation || v.hit_at == step);
                        strikes += 1;
                        if pressed_at[slot] != 0 {
                            let free = step - busy_at[slot] - 1;
                            assert!(free >= CADENCE, "{free} steps between two strikes");
                            shortest = shortest.min(step - pressed_at[slot]);
                        }
                        pressed_at[slot] = step;
                    }
                    // A strike cancelled by a hit still took this step.
                    let cancelled = v.hit_at == step && v.action_since == step;
                    if v.action != ContenderAction::Neutral || cancelled {
                        busy_at[slot] = step;
                    }
                    assert_ne!(v.action, ContenderAction::Charging);
                    assert_ne!(v.action, ContenderAction::Parry);
                    assert_eq!(v.strike, Strike::Normal);
                    assert!(v.held_steps <= 1);
                }
            }
        }
    }
    std::println!("{strikes} strikes, {shortest} steps at least from a press to the next one");
    assert!(strikes > 1000);
    assert!(shortest >= CADENCE);
}

// L'exception au « ne charge pas » : l'humain remplacé tenait Action. Le bot ne la tient pas, donc
// le coup part au premier pas du bot, avec la charge de l'humain (critère 13 de la spec 006), et
// celle-ci n'augmente plus. Le coup suivant, celui du bot, n'est pas chargé.
#[test]
fn a_charge_begun_by_the_replaced_player_goes_at_the_first_step_of_the_bot() {
    for held in [1, 5, 6, 7, 20, 50] {
        let mut game = face_to_face(199, MIDDLE_X, Facing::Right, MIDDLE_X + px(50));
        for n in 0..held {
            let action = if n == 0 { PRESS } else { HOLD };
            play(&mut game, &[(0, StepInput { action, ..idle() })]);
        }
        let charging = held > PREPARATION_STEPS;
        let action = view(&game, 0).action;
        assert_eq!(action == ContenderAction::Charging, charging, "held {held}");
        let first = game.step() + 1;
        assert_eq!(game.bot_input(0).action, NONE);
        while view(&game, 0).action != ContenderAction::Active {
            play_bot(&mut game);
        }
        // Active at the first step of the bot, or at the end of the preparation.
        assert_eq!(game.step(), first.max(206), "held {held}");
        let v = view(&game, 0);
        assert_eq!(v.held_steps, held);
        assert_eq!(charge_permille(v.held_steps) > 1000, charging);
        assert_eq!(view(&game, 1).hit_at, game.step());
        assert_eq!(next_strike(&mut game), first.max(206) + 16 + CADENCE + 1);
        assert!(view(&game, 0).held_steps <= 1);
    }
}

// Règle 6, l'arrêt avant le bord : il ne court vers lui que s'il peut encore s'arrêter avant la
// marge de 60 px, soit 27 px de plus à pleine vitesse, bande annoncée comprise. Un adversaire posé
// sur cette bande ou au-delà n'y change rien.
#[test]
fn the_bot_stops_its_approach_before_the_margin() {
    for side in SIDES {
        let sign = if side == LedgeSide::Left { -1 } else { 1 };
        let input = |step: u32, half: i32, inside: i32| {
            let x = MIDDLE_X + sign * (px(half) - inside);
            face_to_face(step, x, facing_to(side), MIDDLE_X + sign * px(half + 60)).bot_input(0)
        };
        // Announced at the end of step 540: 700 px, then 595 px from the middle.
        for (step, half) in [(200, 700), (539, 700), (540, 595), (3000, 150)] {
            assert_eq!(
                input(step, half, px(87)),
                go(away(side)),
                "{side:?}, {step}"
            );
            assert_eq!(input(step, half, px(87) - 1), idle(), "{side:?}, {step}");
        }
    }
}

// La survie passe avant l'attaque : un adversaire qui change de bord toutes les 100 images, posé au
// bord même ou juste à côté, fait courir le bot d'un bord à l'autre pendant 70 s, paliers compris.
// Il n'en sort jamais, et il le touche.
#[test]
fn lured_to_the_edges_the_bot_never_leaves_the_platform() {
    for gap in [-20, 10, 40] {
        let mut game = face_to_face(1, MIDDLE_X, Facing::Left, MIDDLE_X);
        let mut touched = 0;
        while game.step() < SEVENTY_SECONDS {
            let side = SIDES[(game.step() / 100 % 2) as usize];
            let at = beside(&game, side, px(gap), 0);
            game.place(1, at);
            play_bot(&mut game);
            assert!(body(&game, 0).on_ground, "{gap} px, step {}", game.step());
            touched += u32::from(view(&game, 1).hit_at == game.step());
        }
        assert_eq!(view(&game, 0).left_platform_at, 0);
        std::println!("{gap} px outside the edge: touched {touched} times");
        assert!(gap > 0 || touched > 20);
    }
}

// Pas de tremblement : devant un adversaire qui ne bouge pas, où qu'il soit (sur la plateforme, au
// bord, à côté, au-dessus, accroché plus bas), le bot s'arrête pour de bon, à plus de 60 px du
// bord, tourné vers lui s'il est à portée, et n'en repart plus. En chemin, il ne change de sens
// qu'une fois au plus.
#[test]
fn before_a_still_opponent_the_bot_does_not_tremble() {
    let mut most = 0;
    for step in [3100, 1200] {
        let platform = platform_at(step);
        let (left, right) = (platform.min.x, platform.max.x);
        let mut others: Vec<(i32, i32)> = Vec::new();
        for up in [0, 300, -120] {
            for x in [-300, -40, -13, 10, 40, 55, 75, 100, 150] {
                others.extend([(left + px(x), px(up)), (right - px(x), px(up))]);
            }
        }
        // Finer around the 60 px of the margin.
        let mut starts = vec![left, right];
        for x in (15..=135)
            .step_by(15)
            .map(px)
            .chain((px(59)..px(66)).step_by(90))
        {
            starts.extend([left + x, right - x]);
        }
        for &(other, up) in &others {
            for &x in &starts {
                for facing in [Facing::Left, Facing::Right] {
                    let mut game = face_to_face(step, x, facing, MIDDLE_X);
                    let at = Vec2 {
                        x: other,
                        y: PLATFORM_TOP - up,
                    };
                    let case = std::format!("step {step}, {x} {facing:?}, opponent {at:?}");
                    let mut steers = Vec::new();
                    let mut last_steer = 0;
                    for n in 1..=200 {
                        game.place(1, at);
                        let input = game.bot_input(0);
                        play(&mut game, &[(0, input)]);
                        let h = input.direction.horizontal;
                        if h != N {
                            last_steer = n;
                            if steers.last() != Some(&h) {
                                steers.push(h);
                            }
                        }
                    }
                    assert!(last_steer < 120, "{case}: still steering");
                    assert!(steers.len() <= 2, "{case}: {steers:?}");
                    most = most.max(steers.len());
                    let p = body(&game, 0);
                    assert!(p.on_ground && p.vel.x == 0, "{case}");
                    let inside = (p.pos.x - left).min(right - p.pos.x);
                    assert!(inside >= px(60), "{case}: {inside} units from the edge");
                    let dx = other - p.pos.x;
                    if dx.abs() < REACH + HALF_BODY && dx.abs() >= HALF_BODY {
                        assert_eq!(p.facing == Facing::Right, dx > 0, "{case}");
                    }
                }
            }
        }
    }
    std::println!("{most} runs at most, one way then the other");
}

/// Every arena with each of these numbers of players.
fn in_each_arena<const C: usize>(counts: [usize; C]) -> Vec<(LastStandArenaId, usize)> {
    let arenas = LastStandArenaId::ALL.into_iter();
    arenas.flat_map(|id| counts.map(|n| (id, n))).collect()
}

/// Every 100 steps, slot 0 or 1 in turn is put on the roof, where there is one.
fn perch(game: &mut LastStand) {
    if game.step() % 100 == 20 && game.upper_floor_view(0).is_some() {
        let slot = (game.step() / 100 % 2) as usize;
        if game.is_active(slot) {
            game.place(slot, on_the_roof(MIDDLE_X - px(30)));
        }
    }
}

// Ce que le bot lit des adversaires : leur position, et s'ils sont en jeu. Le reste peut changer
// sans changer son entrée : vitesse, perte de contrôle, dernier coup, double saut, charge. Dans
// chaque arène.
#[test]
fn the_bot_only_reads_what_a_player_sees_of_its_opponents() {
    let changes: [Change<Contender>; 12] = [
        ("vel", |c| c.body.vel = velocity(300, -400)),
        ("rem_x", |c| c.body.rem_x = 7),
        ("double_jump_ready", |c| c.body.double_jump_ready ^= true),
        ("buffer_left", |c| c.body.buffer_left = 3),
        ("coyote_left", |c| c.body.coyote_left = 3),
        ("knocked_left", |c| c.knocked_left = 9),
        ("hit_at", |c| (c.hit_at, c.hit_by) = (3, 0b101)),
        ("pushes", |c| c.pushes = 5),
        ("left_platform_at", |c| c.left_platform_at = 9),
        ("action_end", |c| c.action_end = 999),
        ("struck", |c| (c.struck, c.held_steps) = (0b11, 30)),
        ("ledge_used", |c| c.ledge_used ^= true),
    ];
    for (arena, players) in in_each_arena([2, 3, 5, 8]) {
        let mut game = LastStand::in_arena(players, 6, arena);
        let mut rng = Rng::from_seed(77);
        let mut last = vec![idle(); players];
        for n in 0..300 {
            perch(&mut game);
            drawn_run(&mut game, &mut rng, &mut last, 1);
            let input = game.bot_input(0);
            for (name, change) in changes {
                let mut other = game.clone();
                for c in &mut other.players[1..] {
                    change(c);
                }
                assert!(n != 0 || other != game, "{name} changes nothing");
                assert_eq!(other.bot_input(0), input, "{name}, step {}", game.step());
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 20 bis : l'arène à étages. Le Toit suspendu, le toit 180 px au-dessus de la plateforme.

/// Top of the hanging roof.
const ROOF_TOP: i32 = 380 * PX;

/// A step of each stage where the roof is there, far from the changes.
const ROOF_STAGES: [u32; 5] = [100, 650, 1250, 1850, 2450];

/// The game of the hanging roof at the end of `step`, a still player at each place.
fn under_the_roof(step: u32, places: &[Vec2]) -> LastStand {
    let mut game = LastStand::in_arena(places.len(), 26, LastStandArenaId::HangingRoof);
    game.step = step;
    for (slot, &place) in places.iter().enumerate() {
        game.place(slot, place);
    }
    game
}

fn on_the_roof(x: i32) -> Vec2 {
    Vec2 { x, y: ROOF_TOP }
}

fn on_the_floor(x: i32) -> Vec2 {
    Vec2 { x, y: PLATFORM_TOP }
}

/// Places where a body stands on the roof of `game`, from an end to the other: a pixel on it at
/// both ends, and every 7 px.
fn roof_places(game: &LastStand) -> Vec<i32> {
    let roof = game.upper_floor_view(0).expect("a roof");
    let (first, last) = (roof.left - HALF_BODY + PX, roof.right + HALF_BODY - PX);
    (first..last).step_by(7 * 256).chain([last]).collect()
}

/// Plays the bot of slot 0, which starts at the height of the roof or on it, until it stands on
/// the platform. It keeps the side of its first run as long as it stands on the roof, does not
/// stand on it again once it has left it, and never goes under the top of the platform. The
/// number of steps.
fn comes_down(game: &mut LastStand, case: &str) -> u32 {
    let mut side = None;
    let mut left_the_roof = !body(game, 0).on_ground;
    for n in 1..=200 {
        let on_roof = body(game, 0).on_ground;
        let h = game.bot_input(0).direction.horizontal;
        if on_roof {
            assert_ne!(h, N, "{case}: still on the roof after {n} steps");
            assert_eq!(*side.get_or_insert(h), h, "{case}: turns on the roof");
        }
        play_bot(game);
        let p = body(game, 0);
        assert!(p.pos.y <= PLATFORM_TOP, "{case}: falls beside");
        if p.on_ground && p.pos.y == PLATFORM_TOP {
            return n;
        }
        assert!(!(p.on_ground && left_the_roof), "{case}: back on the roof");
        left_the_roof |= !p.on_ground;
    }
    panic!("{case}: does not come down");
}

// Le bot est sur le toit, l'adversaire dessous, à l'aplomb ou non : il descend par le côté où il
// est, sans changer de sens ni reprendre le toit, ne tombe pas à côté de la plateforme, et touche
// l'adversaire en moins de 10 s. À chaque palier où le toit existe, de tout point du toit.
#[test]
fn a_bot_on_the_roof_comes_down_to_an_opponent_below() {
    let mut slowest = 0;
    for step in ROOF_STAGES {
        let mut sides = [0; 2];
        for x in roof_places(&under_the_roof(step, &[on_the_floor(MIDDLE_X); 2])) {
            for facing in [Facing::Left, Facing::Right] {
                // Inside the last platform: no change drops the still opponent.
                for other in [-130, -60, -14, 0, 14, 60, 130] {
                    let other = MIDDLE_X + px(other);
                    let mut game = under_the_roof(step, &[on_the_roof(x), on_the_floor(other)]);
                    game.players[0].body.facing = facing;
                    let case = std::format!("step {step}, {x} {facing:?}, opponent at {other}");
                    let out = if x < MIDDLE_X { L } else { R };
                    assert_eq!(game.bot_input(0), go(out), "{case}");
                    sides[usize::from(out == R)] += 1;
                    slowest = slowest.max(comes_down(&mut game, &case));
                    while view(&game, 1).hit_at == 0 {
                        assert!(game.step() - step < TEN_SECONDS, "{case}: no touch");
                        play_bot(&mut game);
                        assert_eq!(body(&game, 0).pos.y, PLATFORM_TOP, "{case}");
                    }
                }
            }
        }
        assert!(sides.iter().all(|&n| n > 0));
    }
    std::println!("slowest way down: {slowest} steps");
}

// Un palier tombe pendant qu'il descend, à n'importe quel pas : de l'annonce jusqu'au rétrécissement,
// y compris le dernier, où le toit disparaît sous lui. Il finit sur la plateforme.
#[test]
fn a_shrink_during_the_way_down_does_not_lose_the_bot() {
    let mut dropped = 0;
    for change in CHANGE_STEPS {
        for before in 1..=ANNOUNCE_STEPS + 5 {
            let step = change - before;
            for x in roof_places(&under_the_roof(step, &[on_the_floor(MIDDLE_X); 2])) {
                for other in [-130, 0, 130] {
                    let other = on_the_floor(MIDDLE_X + px(other));
                    let mut game = under_the_roof(step, &[on_the_roof(x), other]);
                    let case = std::format!("{before} steps before {change}, {x}, {other:?}");
                    comes_down(&mut game, &case);
                    dropped += u32::from(view(&game, 0).left_platform_at == change);
                }
            }
        }
    }
    std::println!("{dropped} bots dropped by a shrink of the roof");
    assert!(dropped > 0);
}

// Dernière plateforme et mort subite : plus de toit. Lâché à sa hauteur, lancé vers l'un ou l'autre
// côté à la vitesse de la course, le bot retombe sur les 300 px qui restent.
#[test]
fn without_the_roof_any_more_the_bot_lands_on_the_last_platform() {
    for step in [3000, 3100, SUDDEN_DEATH_STEP - 10, SUDDEN_DEATH_STEP, 5000] {
        for x in (-70..=70).step_by(5) {
            for speed in [-540, 0, 540] {
                for other in [-130, 0, 130] {
                    let places = [
                        on_the_roof(MIDDLE_X + px(x)),
                        on_the_floor(MIDDLE_X + px(other)),
                    ];
                    let mut game = under_the_roof(step, &places);
                    assert_eq!(game.upper_floor_view(0), None);
                    game.players[0].body.vel.x = px(speed);
                    let case = std::format!("step {step}, {x} px, {speed} px/s, {other} px");
                    comes_down(&mut game, &case);
                }
            }
        }
    }
}

// Deux bots l'un au-dessus de l'autre : celui du toit descend, et l'un des deux touche l'autre en
// moins de 10 s, au lieu de rester figés tous les deux.
#[test]
fn two_bots_one_above_the_other_fight() {
    let mut slowest = 0;
    for step in ROOF_STAGES {
        for x in roof_places(&under_the_roof(step, &[on_the_floor(MIDDLE_X); 2])) {
            for apart in [-100, -50, 0, 50, 100] {
                for perched in [0, 1] {
                    let mut places = [on_the_floor(x + px(apart)); 2];
                    places[perched] = on_the_roof(x);
                    let mut game = under_the_roof(step, &places);
                    while (0..2).all(|slot| view(&game, slot).hit_at == 0) {
                        let inputs = [game.bot_input(0), game.bot_input(1)];
                        game.advance(&inputs);
                        assert!(
                            game.step() - step < TEN_SECONDS,
                            "step {step}, {x}, {apart} px apart, slot {perched} above"
                        );
                    }
                    slowest = slowest.max(game.step() - step);
                }
            }
        }
    }
    std::println!("two bots: slowest first touch after {slowest} steps");
}

// Un adversaire perché au-dessus de lui, un autre au sol plus loin : il va vers celui qu'il peut
// atteindre, de face comme de dos, et le touche. Pareil sur le toit : celui du toit d'abord.
#[test]
fn an_opponent_at_its_level_goes_before_a_nearer_one_above_or_below() {
    for step in ROOF_STAGES {
        for side in SIDES {
            let sign = if side == LedgeSide::Left { -1 } else { 1 };
            for facing in [Facing::Left, Facing::Right] {
                for level_slot in [1, 2] {
                    let mut places = [on_the_floor(MIDDLE_X); 3];
                    places[3 - level_slot] = on_the_roof(MIDDLE_X);
                    places[level_slot] = on_the_floor(MIDDLE_X + sign * px(240));
                    let mut game = under_the_roof(step, &places);
                    game.players[0].body.facing = facing;
                    let case = std::format!("step {step}, {side:?}, {facing:?}, {level_slot}");
                    assert_eq!(game.bot_input(0), go(away(side)), "{case}");
                    while view(&game, level_slot).hit_at == 0 {
                        assert!(game.step() - step < 150, "{case}: no touch");
                        play_bot(&mut game);
                    }
                    assert_eq!(view(&game, 3 - level_slot).hit_at, 0, "{case}");
                }
            }
        }
    }
    // On the roof, 200 px wide or more: the one below is nearer, the other is on the roof.
    for (from, other, towards) in [(-190, 190, R), (190, -190, L)] {
        let places = [
            on_the_roof(MIDDLE_X + px(from)),
            on_the_floor(MIDDLE_X + px(from)),
            on_the_roof(MIDDLE_X + px(other)),
        ];
        assert_eq!(under_the_roof(100, &places).bot_input(0), go(towards));
    }
}

// Personne à son niveau : le plus proche, comme avant. Le niveau d'un joueur est l'étage sous ses
// pieds, à l'aplomb de son corps, à quelque hauteur qu'il soit au-dessus.
#[test]
fn without_anyone_at_its_level_the_bot_aims_at_the_nearest() {
    let input = |places: &[Vec2]| under_the_roof(100, places).bot_input(0);
    let x = |dx: i32| MIDDLE_X + px(dx);
    // Both above.
    let both = |left: i32, right: i32| {
        input(&[
            on_the_floor(x(0)),
            on_the_roof(x(left)),
            on_the_roof(x(right)),
        ])
    };
    assert_eq!(both(-110, 150), go(L));
    assert_eq!(both(-150, 110), go(R));
    // On the roof, left of its middle: a lone opponent on the right, `over` units over its end.
    let end = 210 * PX + HALF_BODY;
    let input = |over: i32, up: i32| {
        input(&[
            on_the_roof(x(-10)),
            Vec2 {
                x: MIDDLE_X + end - over,
                y: ROOF_TOP - up,
            },
        ])
    };
    for up in [0, 1, px(50), px(200)] {
        assert_eq!(input(1, up), go(R), "{up}: its floor is the roof");
        assert_eq!(input(0, up), go(L), "{up}: beside the roof, outwards");
    }
    assert_eq!(input(1, -1), go(L), "under the top of the roof");
    assert_eq!(input(end, px(200)), idle(), "right above the bot");
}

/// Slot `slot` jumps on the spot again and again, as high as the first jump goes.
fn hop(game: &LastStand, slot: usize) -> StepInput {
    let on_ground = body(game, slot).on_ground;
    with_jump(N, if on_ground { PRESS } else { HOLD })
}

/// The bot in slot 0 against slot 1, which jumps on the spot, and slot 2, held at its place, until
/// one of them is hit or `steps` have gone by: the runs of the bot, one after the other.
fn runs_before_a_hopper(game: &mut LastStand, steps: u32) -> Vec<Horizontal> {
    let mut runs = Vec::new();
    let still = body(game, 2).pos;
    for _ in 0..steps {
        game.place(2, still);
        let inputs = [game.bot_input(0), hop(game, 1), idle()];
        let h = inputs[0].direction.horizontal;
        if h != N && runs.last() != Some(&h) {
            runs.push(h);
        }
        game.advance(&inputs);
        if (1..3).any(|slot| view(game, slot).hit_at != 0) {
            break;
        }
    }
    runs
}

// Un saut sur place ne change pas le niveau d'un joueur, au sol comme sur le toit : le bot ne lui
// tourne pas le dos pour un autre plus loin ou plus bas. Il va vers lui et le touche.
#[test]
fn a_jump_on_the_spot_does_not_turn_the_bot_away() {
    for sign in [-1, 1] {
        let towards = if sign < 0 { L } else { R };
        let x = |dx: i32| MIDDLE_X + sign * px(dx);
        for (name, places) in [
            // Under the roof, the head of the opponent meets it: a low jump.
            (
                "under",
                [
                    on_the_floor(x(0)),
                    on_the_floor(x(150)),
                    on_the_floor(x(-600)),
                ],
            ),
            (
                "beside",
                [
                    on_the_floor(x(100)),
                    on_the_floor(x(250)),
                    on_the_floor(x(-500)),
                ],
            ),
            (
                "on",
                [
                    on_the_roof(x(-100)),
                    on_the_roof(x(60)),
                    on_the_floor(x(-100)),
                ],
            ),
        ] {
            let mut game = under_the_roof(100, &places);
            let runs = runs_before_a_hopper(&mut game, 200);
            assert_eq!(runs, [towards], "{name}, {sign}");
            assert_ne!(view(&game, 1).hit_at, 0, "{name}, {sign}: no touch");
        }
    }
}

// Pas de tremblement près d'un bout du toit, à chaque palier et pendant chaque annonce jusqu'au
// rétrécissement : l'adversaire saute sur place, posé de part et d'autre du bout, au sol ou sur le
// toit ; le bot part du sol ou du toit. Un autre, au niveau du sol, est tenu trop loin pour être
// jamais le plus proche : seul un changement de niveau pourrait tourner le bot vers lui. Parti du
// niveau de l'adversaire et sans palier pendant l'essai, il ne court que vers lui, et le touche.
#[test]
fn near_an_end_of_the_roof_a_hopper_does_not_make_the_bot_tremble() {
    /// Steps of each scene.
    const ESSAY: u32 = 300;
    let mut count = [0; 6];
    let (mut strict, mut wrong) = (0, Vec::new());
    let steps = ROOF_STAGES.into_iter().chain(
        CHANGE_STEPS
            .into_iter()
            .flat_map(|at| [at - 60, at - 40, at - 20, at - 5]),
    );
    for step in steps {
        let roof = under_the_roof(step, &[on_the_floor(MIDDLE_X); 2])
            .upper_floor_view(0)
            .unwrap();
        for side in SIDES {
            let (end, sign) = match side {
                LedgeSide::Left => (roof.left, -1),
                _ => (roof.right, 1),
            };
            for over in (-40..=40).step_by(4) {
                let hopper = Vec2 {
                    x: end - sign * px(over),
                    y: 0,
                };
                for hopper_y in [ROOF_TOP, PLATFORM_TOP] {
                    if hopper_y == ROOF_TOP && px(over) <= -HALF_BODY {
                        continue;
                    }
                    for from in [-200, -110, -40, 0, 40, 110, 200] {
                        for bot_y in [ROOF_TOP, PLATFORM_TOP] {
                            let x = hopper.x + px(from);
                            let on = x > roof.left - HALF_BODY && x < roof.right + HALF_BODY;
                            if bot_y == ROOF_TOP && !on {
                                continue;
                            }
                            let places = [
                                Vec2 { x, y: bot_y },
                                Vec2 {
                                    y: hopper_y,
                                    ..hopper
                                },
                                on_the_floor(MIDDLE_X - sign * px(3000)),
                            ];
                            let mut game = under_the_roof(step, &places);
                            let runs = runs_before_a_hopper(&mut game, ESSAY);
                            count[runs.len().min(5)] += 1;
                            let shrinks = CHANGE_STEPS
                                .iter()
                                .any(|&at| step < at && at <= step + ESSAY);
                            let case =
                                || std::format!("step {step}, {side:?}, {places:?}: {runs:?}");
                            if bot_y == hopper_y && !shrinks {
                                strict += 1;
                                let touched = view(&game, 1).hit_at != 0;
                                if runs.len() > 1 || !touched {
                                    wrong.push(std::format!("{}, touched {touched}", case()));
                                }
                            }
                            assert!(runs.len() <= 3, "{}", case());
                        }
                    }
                }
            }
        }
    }
    std::println!("games by number of runs: {count:?}; {strict} from the same level");
    assert!(strict > 1000);
    assert!(
        wrong.is_empty(),
        "{} wrong, first {:?}",
        wrong.len(),
        wrong.first()
    );
}

// Le milieu exact de la plateforme choisit la droite, une unité avant, la gauche. Repris lancé vers
// le milieu, le bot le passe en freinant : un demi-tour au plus, puis il descend de l'autre côté.
#[test]
fn from_the_middle_of_the_roof_the_bot_turns_once_at_most() {
    let input =
        |x: i32| under_the_roof(100, &[on_the_roof(x), on_the_floor(MIDDLE_X)]).bot_input(0);
    assert_eq!(input(MIDDLE_X - 1), go(L));
    assert_eq!(input(MIDDLE_X), go(R));
    let mut turned = 0;
    for step in ROOF_STAGES {
        for (sign, out) in [(1, R), (-1, L)] {
            for before in 0..=30 {
                let places = [
                    on_the_roof(MIDDLE_X - sign * px(before)),
                    on_the_floor(MIDDLE_X),
                ];
                let mut game = under_the_roof(step, &places);
                game.players[0].body.vel.x = sign * px(540);
                let mut runs = Vec::new();
                while body(&game, 0).on_ground {
                    let h = game.bot_input(0).direction.horizontal;
                    if runs.last() != Some(&h) {
                        runs.push(h);
                    }
                    assert!(game.step() - step < 100, "{step}, {sign}, {before}");
                    play_bot(&mut game);
                }
                assert!(runs.len() <= 2 && !runs.contains(&N), "{before}: {runs:?}");
                turned += u32::from(runs.len() == 2);
                if before == 5 {
                    assert_eq!(runs.last(), Some(&out), "carried past the middle");
                }
            }
        }
    }
    assert!(turned > 0);
}

// Accepté (P) : seul sous un joueur perché, le bot l'attend dessous ; il ne sait pas monter.
#[test]
fn alone_under_a_perched_opponent_the_bot_waits() {
    let mut game = under_the_roof(100, &[on_the_floor(px(400)), on_the_roof(MIDDLE_X)]);
    for _ in 0..200 {
        play_bot(&mut game);
    }
    for _ in 0..200 {
        assert_eq!(game.bot_input(0), idle());
        play_bot(&mut game);
    }
    assert!((body(&game, 0).pos.x - MIDDLE_X).abs() < REACH + HALF_BODY);
}

// Sans étage au-dessus, rien ne change : le plus proche compte, à quelque hauteur qu'il soit. C'est
// le cas de l'arène plate, et du Toit suspendu quand le toit a disparu.
#[test]
fn without_an_upper_floor_the_nearest_counts_whatever_its_height() {
    let places = [
        on_the_floor(MIDDLE_X),
        // 216 px away, at the height of the roof, then 230 px away at its level.
        on_the_roof(MIDDLE_X - px(120)),
        on_the_floor(MIDDLE_X + px(230)),
    ];
    let mut flat = steady(3, 26);
    for (slot, place) in places.into_iter().enumerate() {
        flat.place(slot, place);
    }
    assert_eq!(flat.bot_input(0), go(L));
    assert_eq!(under_the_roof(100, &places).bot_input(0), go(R));
    // At the very step where the roof goes: 1 px on it, 209 px away, against 215 px at its level.
    let places = [
        on_the_floor(MIDDLE_X + px(52)),
        on_the_roof(MIDDLE_X - px(55)),
        on_the_floor(MIDDLE_X + px(267)),
    ];
    assert_eq!(under_the_roof(2999, &places).bot_input(0), go(R));
    assert_eq!(under_the_roof(3000, &places).bot_input(0), go(L));
}

// Déterminisme sur Le Toit suspendu : des bots partout, l'un remis sur le toit de temps en temps,
// un emplacement sur deux tiré. Deux exécutions donnent la même somme à chaque pas, et une copie prise
// pendant une descente du bot finit dans le même état avec les mêmes entrées.
#[test]
fn games_with_bots_under_the_roof_are_deterministic() {
    /// The bot of slot 0 runs on the roof, to come down.
    fn runs_off(game: &LastStand) -> bool {
        let p = body(game, 0);
        let on_roof = p.on_ground && p.pos.y == ROOF_TOP;
        on_roof && game.is_active(0) && game.bot_input(0).direction.horizontal != N
    }
    type Run = (Vec<u64>, u32);
    fn run(game: &mut LastStand, rng: &mut Rng, last: &mut [StepInput], steps: u32) -> Run {
        let (mut sums, mut downs) = (Vec::new(), 0);
        for _ in 0..steps {
            if game.step() % 150 == 100 && game.is_active(0) && game.upper_floor_view(0).is_some() {
                game.place(0, on_the_roof(MIDDLE_X));
            }
            for (slot, input) in last.iter_mut().enumerate() {
                *input = if slot % 2 == 0 {
                    game.bot_input(slot)
                } else {
                    draw_input(rng, *input)
                };
            }
            let ran = runs_off(game);
            game.advance(last);
            downs += u32::from(ran && !body(game, 0).on_ground);
            sums.push(game.checksum());
        }
        (sums, downs)
    }
    for players in [2, 3, 5, 8] {
        let start = || {
            (
                LastStand::in_arena(players, 9, LastStandArenaId::HangingRoof),
                Rng::from_seed(33),
                vec![idle(); players],
            )
        };
        // The copy is made once the bot has begun to come down.
        let (mut game, mut rng, mut last) = start();
        let mut save_at = 0;
        while !runs_off(&game) {
            run(&mut game, &mut rng, &mut last, 1);
            save_at += 1;
            assert!(save_at < 2000, "{players} players: no way down");
        }
        let (mut game, mut rng, mut last) = start();
        let first = run(&mut game, &mut rng, &mut last, save_at);
        let (mut copy, mut copy_rng, mut copy_last) = (game.clone(), rng.clone(), last.clone());
        let second = run(&mut game, &mut rng, &mut last, 3000);
        assert_eq!(run(&mut copy, &mut copy_rng, &mut copy_last, 3000), second);
        assert_eq!(copy, game);
        let (mut again, mut rng, mut last) = start();
        assert_eq!(run(&mut again, &mut rng, &mut last, save_at), first);
        assert_eq!(run(&mut again, &mut rng, &mut last, 3000), second);
        assert_eq!(again, game);
        std::println!(
            "{players} players: copy at {save_at}, then {} ways down",
            second.1
        );
        assert!(second.1 > 0, "{players} players: no way down ended");
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 17 : fonction pure de l'état.

// Sur des manches tirées : deux appels donnent la même entrée, l'état et la somme ne bougent pas,
// et un autre tirage dans le même état donne la même entrée. Le bot agit bien dans ces états.
#[test]
fn the_bot_is_pure_and_does_not_read_the_draw() {
    for (arena, players) in in_each_arena([2, 3, 5, 8]) {
        let mut game = LastStand::in_arena(players, 5, arena);
        let mut rng = Rng::from_seed(91 + u64::try_from(players).unwrap());
        let mut last = vec![idle(); players];
        let mut acts = 0;
        for _ in 0..DRAWN_STEPS {
            perch(&mut game);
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
        std::println!(
            "{arena:?}, {players} players: over {}, acts {acts}",
            game.over_at
        );
        assert!(acts > 0, "{arena:?}, {players} players");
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
    let (mut jumps, mut strikes) = ([0; 2], [0; 2]);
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

        // The returns and the strikes are replayed too, before and after the copy.
        for (part, run) in [&first, &second].into_iter().enumerate() {
            jumps[part] += run.1.iter().filter(|i| i[0].jump.pressed).count();
            strikes[part] += run.1.iter().filter(|i| i[0].action.pressed).count();
        }
    }
    std::println!("jumps of slot 0 before and after the copy: {jumps:?}");
    std::println!("strikes of slot 0 before and after the copy: {strikes:?}");
    assert!(jumps.iter().chain(&strikes).all(|&n| n > 0));
}

/// Drawn inputs that stay on the platform for a while: now and then, a turn towards the middle.
fn drawn_human(rng: &mut Rng, last: StepInput, x: i32) -> StepInput {
    let mut input = draw_input(rng, last);
    if rng.below(BACK_ODDS) == 0 {
        input.direction.horizontal = if x < MIDDLE_X { R } else { L };
    }
    input
}

/// What the returns of `rollbacks` go through.
#[derive(Default, Debug)]
struct Returns {
    across: u32,
    in_a_strike: u32,
    in_the_wait: u32,
    /// The steps played ahead had gone wrong, and among these returns, the ones back to a step
    /// where the bot is coming down from the roof, over a shrink, and over a hit on the bot.
    wrong: u32,
    wrong_on_the_way_down: u32,
    wrong_over_a_shrink: u32,
    wrong_over_a_hit: u32,
}

/// Retour en arrière (ADR 0021) : l'humain de l'emplacement 0 joue jusqu'au pas `left`, le bot
/// ensuite, jusqu'au pas `until`. La partie avance de 1 à 8 pas sur de fausses entrées des autres,
/// le bot y répondant, puis revient et rejoue les vraies, le bot recalculé depuis l'état. Elle
/// donne à chaque pas la somme et l'entrée du bot de la partie jouée d'une traite.
fn rollbacks(start: &LastStand, left: u32, until: u32, rng: &mut Rng, returns: &mut Returns) {
    let (players, first) = (start.player_count(), start.step());
    // In one go: the inputs of each step, and the sum at its end; whether the bot is coming down
    // before it, and is hit at it.
    let mut whole = start.clone();
    let mut inputs: Vec<Vec<StepInput>> = Vec::new();
    let mut sums = Vec::new();
    let (mut down, mut hit) = (Vec::new(), Vec::new());
    let mut last = vec![idle(); players];
    while whole.step() < until && whole.is_active(0) {
        for (slot, input) in last.iter_mut().enumerate() {
            *input = if slot == 0 && whole.step() >= left {
                whole.bot_input(0)
            } else {
                drawn_human(rng, *input, body(&whole, slot).pos.x)
            };
        }
        // From its first run on the roof, nobody else up there, until it lands.
        let p = body(&whole, 0);
        let alone = (1..players).all(|slot| body(&whole, slot).pos.y > ROOF_TOP);
        let runs = whole.step() >= left && last[0].direction.horizontal != N;
        down.push(match p.on_ground {
            true => p.pos.y == ROOF_TOP && alone && runs,
            false => down.last() == Some(&true),
        });
        whole.advance(&last);
        inputs.push(last.clone());
        sums.push(whole.checksum());
        hit.push(whole.step() > left && view(&whole, 0).hit_at == whole.step());
    }

    let mut game = start.clone();
    while game.step() < whole.step() {
        let from = game.step();
        let to = (from + 1 + rng.below(8)).min(whole.step());
        let saved = game.clone();
        let (i, end) = ((from - first) as usize, (to - first) as usize);
        // Ahead: the last inputs received go on (what GGRS predicts), or others are drawn.
        let mut guess = i
            .checked_sub(1)
            .map_or_else(|| vec![idle(); players], |i| inputs[i].clone());
        let drawn = rng.below(2) == 0;
        while game.step() < to {
            for (slot, input) in guess.iter_mut().enumerate() {
                if slot == 0 && game.step() >= left {
                    *input = game.bot_input(0);
                } else if drawn {
                    *input = draw_input(rng, *input);
                }
            }
            game.advance(&guess);
        }
        if game.checksum() != sums[end - 1] {
            returns.wrong += 1;
            returns.wrong_on_the_way_down += u32::from(down[i]);
            let shrinks = CHANGE_STEPS.iter().any(|&at| from < at && at <= to);
            returns.wrong_over_a_shrink += u32::from(from >= left && shrinks);
            returns.wrong_over_a_hit += u32::from(hit[i..end].contains(&true));
        }
        // Back, then the right inputs.
        game = saved;
        returns.across += u32::from(from < left && to > left);
        if from > left {
            let v = view(&game, 0);
            let struck_since = inputs[(left - first) as usize..i]
                .iter()
                .any(|i| i[0].action.pressed);
            let neutral = v.action == ContenderAction::Neutral;
            returns.in_a_strike += u32::from(struck_since && !neutral);
            let waits = neutral && from.saturating_sub(v.action_since) < CADENCE;
            returns.in_the_wait += u32::from(struck_since && waits);
        }
        while game.step() < to {
            let n = (game.step() - first) as usize;
            let mut right = inputs[n].clone();
            if game.step() >= left {
                right[0] = game.bot_input(0);
            }
            assert_eq!(right, inputs[n], "{players} players, step {}", game.step());
            game.advance(&right);
            assert_eq!(game.checksum(), sums[n], "{players} players");
        }
    }
    assert_eq!(game, whole);
}

// Sur l'arène plate : des retours tombent avant la reprise, pendant un coup du bot et pendant son
// attente de 30 pas.
#[test]
fn a_rollback_across_the_takeover_gives_the_same_game() {
    let mut returns = Returns::default();
    for players in [2, 3, 5, 8] {
        for seed in 0..12 {
            let mut rng = Rng::from_seed(500 + seed);
            let left = 40 + rng.below(120);
            let start = LastStand::new(players, seed);
            rollbacks(&start, left, 700, &mut rng, &mut returns);
        }
    }
    std::println!("{returns:?}");
    assert!(returns.across > 20 && returns.in_a_strike > 50);
    assert!(returns.in_the_wait > 50 && returns.wrong > 200);
}

// Sur Le Toit suspendu : l'humain quitte sur le toit, autour de chaque rétrécissement. Des retours
// après une prédiction fausse tombent pendant la descente du bot, sur un rétrécissement et sur un
// coup qu'il reçoit.
#[test]
fn a_rollback_under_the_roof_gives_the_same_game() {
    let mut returns = Returns::default();
    for players in [2, 3, 5, 8] {
        for change in CHANGE_STEPS {
            for seed in 0..12 {
                let mut rng = Rng::from_seed(900 + seed);
                let step = change - 60 + rng.below(50);
                let platform = platform_at(step);
                let part = (platform.max.x - platform.min.x) / i32::try_from(players).unwrap();
                let places: Vec<Vec2> = (0..)
                    .take(players)
                    .map(|i| match i {
                        0 => on_the_roof(MIDDLE_X),
                        _ => on_the_floor(platform.min.x + i * part),
                    })
                    .collect();
                let start = under_the_roof(step, &places);
                let left = step + rng.below(20);
                rollbacks(&start, left, step + 300, &mut rng, &mut returns);
            }
        }
    }
    std::println!("{returns:?}");
    assert!(returns.across > 100);
    assert!(returns.wrong_on_the_way_down > 50, "{returns:?}");
    assert!(returns.wrong_over_a_shrink > 50, "{returns:?}");
    assert!(returns.wrong_over_a_hit > 50, "{returns:?}");
}

#[test]
#[should_panic(expected = "index out of bounds")]
fn the_bot_past_the_players_panics() {
    let _ = LastStand::new(3, 1).bot_input(3);
}
