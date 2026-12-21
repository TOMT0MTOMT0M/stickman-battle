//! Tests de la tâche 15 de la spec 006 : le coup chargé (critères 13 et 14, et sa part des
//! critères 7 et 16). Positions posées à la main. Numéros de pas de la convention : Action
//! pressée au pas P et tenue h pas (relâchée au pas P + h), préparation aux pas P à P + 5, charge
//! aux pas P + 6 à P + h - 1, actif aux pas P + h à P + h + 3 (P + 6 à P + 9 si h vaut 6 ou
//! moins), récupération pendant les 12 pas suivants.

use super::ledge::drop_to;
use super::strikes::{at, duel, play, strike, velocity, view};
use super::*;

/// Pressed and let go between two steps.
const CLICK: Button = Button {
    pressed: true,
    held: false,
};

/// Half of the running speed (criterion 14), in units per second.
const HALF: i32 = 270 * PX;

/// Speeds of a run at 540 px/s at the first steps of a charge on the ground, direction held: the
/// excess above 270 px/s falls by 4 000 px/s² (17 067 units per step).
const GROUND_BRAKING: [i32; 5] = [121_173, 104_106, 87_039, 69_972, HALF];

/// `input` with the state `action` of Action.
fn with_action(input: StepInput, action: Button) -> StepInput {
    StepInput { action, ..input }
}

/// Action held, nothing else.
fn hold() -> StepInput {
    with_action(idle(), HOLD)
}

fn with_parry(input: StepInput) -> StepInput {
    StepInput {
        parry: PRESS,
        ..input
    }
}

/// Action at `step` for a press at step `press`, held `held` steps.
fn held_from(press: u32, held: u32, step: u32) -> Button {
    match step.checked_sub(press) {
        Some(0) => Button {
            pressed: true,
            held: held > 0,
        },
        Some(k) if k < held => HOLD,
        _ => NONE,
    }
}

fn action(game: &LastStand, slot: usize) -> (ContenderAction, u32) {
    let v = view(game, slot);
    (v.action, v.action_since)
}

/// Slot 0 presses Action at the next step and holds it up to the end of step `last`.
fn charge_until(game: &mut LastStand, last: u32) {
    let press = game.step() + 1;
    for step in press..=last {
        play(
            game,
            &[(0, with_action(idle(), held_from(press, u32::MAX, step)))],
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 13 : phases et multiplicateur.

/// The action of a strike pressed at step 100 and held `held` steps, at the end of `step`, and
/// the step at which it started.
fn expected_action(held: u32, step: u32) -> (ContenderAction, u32) {
    let active = 100 + held.max(6);
    if step < 106 {
        (ContenderAction::Preparation, 100)
    } else if step < active {
        (ContenderAction::Charging, 106)
    } else if step < active + 4 {
        (ContenderAction::Active, active)
    } else if step < active + 16 {
        (ContenderAction::Recovery, active + 4)
    } else {
        (ContenderAction::Neutral, active + 16)
    }
}

// Appui au pas 100, tenu h pas : chaque pas de chaque phase, le nombre de pas tenus dans la vue,
// et la projection de la cible au premier pas actif. À 20 pas tenus, l'exemple de la spec : charge
// aux pas 106 à 119, actif aux pas 120 à 123, récupération aux pas 124 à 135 ; à 50, actif aux pas
// 150 à 153, à pleine charge. La cible est dans la zone depuis l'appui : rien ne la touche avant.
#[test]
fn each_phase_and_the_multiplier_by_the_steps_held() {
    for (held, permille) in [
        (0, 1000),
        (1, 1000),
        (5, 1000),
        (6, 1000),
        (7, 1026),
        (20, 1373),
        (35, 1773),
        (36, 1800),
        (37, 1800),
        (50, 1800),
    ] {
        assert_eq!(charge_permille(held), permille, "{held}");
        let mut game = duel(2, 41);
        game.place(1, at(50, 0));
        idle_until(&mut game, 100);
        let active = 100 + held.max(6);
        for step in 100..=active + 20 {
            let button = held_from(100, held, step);
            play(&mut game, &[(0, with_action(idle(), button))]);
            assert_eq!(
                action(&game, 0),
                expected_action(held, step),
                "{held} {step}"
            );
            assert_eq!(
                view(&game, 0).held_steps,
                held.min(step - 99),
                "{held} {step}"
            );
            let hit_at = if step < active { 0 } else { active };
            assert_eq!(view(&game, 1).hit_at, hit_at, "{held} {step}");
            if step == active {
                assert_eq!(
                    body(&game, 1).vel,
                    knockback(Strike::Normal, Facing::Right, 1000, permille),
                    "{held}"
                );
            }
        }
    }
    assert_eq!(expected_action(20, 119), (ContenderAction::Charging, 106));
    assert_eq!(expected_action(20, 120), (ContenderAction::Active, 120));
    assert_eq!(expected_action(20, 135), (ContenderAction::Recovery, 124));
    assert_eq!(expected_action(20, 136), (ContenderAction::Neutral, 136));
    assert_eq!(charge_permille(u32::MAX), 1800);
}

// Le coup ne part jamais tout seul : 600 pas tenus, toujours en charge ; il part au pas du
// relâchement, à pleine charge.
#[test]
fn the_strike_never_leaves_by_itself() {
    let mut game = duel(2, 42);
    game.place(1, at(50, 0));
    charge_until(&mut game, 600);
    assert_eq!(action(&game, 0), (ContenderAction::Charging, 7));
    assert_eq!(view(&game, 0).held_steps, 600);
    assert_eq!(view(&game, 1).hit_at, 0);
    play(&mut game, &[]);
    assert_eq!(action(&game, 0), (ContenderAction::Active, 601));
    assert_eq!(view(&game, 1).hit_at, 601);
    assert_eq!(body(&game, 1).vel, velocity(1620, -540));
}

// Tenue sans interruption depuis l'appui, sinon le coup part sans charge au pas 106 : `pressed`
// sans `held`, même suivi d'Action tenue ; (H) relâchée puis pressée de nouveau pendant la
// préparation, à deux pas différents ou entre deux pas, jusqu'au pas 106 compris. Le nouvel appui
// n'est pas gardé en mémoire : aucun coup après la récupération, Action toujours tenue.
#[test]
fn a_release_during_the_preparation_counts() {
    // Action at each step.
    type Script = fn(u32) -> Button;
    let click: Script = |k| if k == 100 { CLICK } else { NONE };
    let click_then_held: Script = |k| if k == 100 { CLICK } else { HOLD };
    let click_then_pressed: Script = |k| match k {
        100 => CLICK,
        101 => PRESS,
        _ => HOLD,
    };
    let let_go_at_102: Script = |k| match k {
        100 | 104 => PRESS,
        102 | 103 => NONE,
        _ => HOLD,
    };
    let again_at_103: Script = |k| if k == 100 || k == 103 { PRESS } else { HOLD };
    let again_at_106: Script = |k| if k == 100 || k == 106 { PRESS } else { HOLD };
    // Name, script, steps held without a break.
    let cases = [
        ("click", click, 0),
        ("click, then held", click_then_held, 0),
        ("click, then pressed and held", click_then_pressed, 0),
        ("let go at 102, pressed at 104", let_go_at_102, 2),
        ("pressed again between 102 and 103", again_at_103, 3),
        ("pressed again between 105 and 106", again_at_106, 6),
    ];
    for (name, button, held) in cases {
        let mut game = duel(2, 43);
        game.place(1, at(50, 0));
        idle_until(&mut game, 100);
        for step in 100..=160 {
            play(&mut game, &[(0, with_action(idle(), button(step)))]);
            assert_eq!(action(&game, 0), expected_action(0, step), "{name} {step}");
            if step == 106 {
                assert_eq!(body(&game, 1).vel, velocity(900, -300), "{name}");
            }
        }
        assert_eq!(view(&game, 0).held_steps, held, "{name}");
        assert_eq!(view(&game, 1).hit_at, 106, "{name}");
    }
}

// Pendant la charge, seul `held` compte : un nouvel appui, bouton tenu à chaque pas, ne lâche pas
// le coup et ne remet pas la charge à zéro.
#[test]
fn a_press_during_the_charge_changes_nothing() {
    let mut game = duel(2, 43);
    charge_until(&mut game, 10);
    let mut pressed = game.clone();
    play(&mut game, &[(0, hold())]);
    play(&mut pressed, &[(0, with_action(idle(), PRESS))]);
    assert_eq!(pressed, game);
    assert_eq!(action(&game, 0), (ContenderAction::Charging, 7));
    assert_eq!(view(&game, 0).held_steps, 11);
}

// (H) La direction reste celle de l'appui : un coup vers le bas chargé en l'air est encore un coup
// vers le bas quand il est relâché au sol ; les directions tenues pendant la charge ne comptent
// pas.
#[test]
fn the_direction_of_the_press_is_kept_through_the_charge() {
    let mut game = duel(2, 44);
    game.place(0, at(0, -60));
    play(&mut game, &[(0, strike(Vertical::Down))]);
    let up = with_action(strike(Vertical::Up), HOLD);
    for _ in 2..=30 {
        play(&mut game, &[(0, up)]);
    }
    assert!(body(&game, 0).on_ground);
    play(&mut game, &[]);
    assert_eq!(action(&game, 0), (ContenderAction::Active, 31));
    assert_eq!(view(&game, 0).strike, Strike::Down);
}

// ---------------------------------------------------------------------------------------------
// Critères 7, 13 et 16 : projection des trois coups chargés, mort subite et parade comprises.

/// A strike and where the players stand at its contact.
#[derive(Clone, Copy, Debug)]
struct Blow {
    vertical: Vertical,
    facing: Facing,
    attacker: Vec2,
    target: Vec2,
}

/// Slot 0 presses the strike `blow`, Action held `held` steps (6 or more), its first active step
/// at `contact`. It is put at `blow.attacker` at the press and just before the contact, slot 1 at
/// `blow.target` just before the contact, facing slot 0. With `parry`, slot 1 pressed the parry
/// two steps before the contact. Returns the game after the contact.
fn charged_contact(contact: u32, held: u32, blow: Blow, parry: bool) -> LastStand {
    let mut game = duel(2, 45);
    game.place(1, at(50, 0));
    let press = contact - held;
    idle_until(&mut game, press);
    game.place(0, blow.attacker);
    game.players[0].body.facing = blow.facing;
    for step in press..=contact {
        if step == contact {
            game.place(0, blow.attacker);
            game.place(1, blow.target);
            game.players[1].body.facing = match blow.facing {
                Facing::Left => Facing::Right,
                Facing::Right => Facing::Left,
            };
        }
        let first = if step == press {
            strike(blow.vertical)
        } else {
            with_action(idle(), held_from(press, held, step))
        };
        let second = if parry && step + 2 == contact {
            with_parry(idle())
        } else {
            idle()
        };
        play(&mut game, &[(0, first), (1, second)]);
    }
    assert_eq!(action(&game, 0), (ContenderAction::Active, contact));
    assert_eq!(view(&game, 0).held_steps, held);
    game
}

/// Knockbacks (outwards, vertical) of the strikes normal, up and down, in units.
type Knockbacks = [(i32, i32); 3];

/// Contact, steps held, then the knockbacks (outwards, vertical) of the strikes normal, up and
/// down, in units: 1 373 and 1 800 thousandths, times 1, 1.5 and 10.
const CHARGED_KNOCKBACKS: [(u32, u32, Knockbacks); 6] = [
    (
        100,
        20,
        [(316_339, -105_446), (70_298, -351_488), (0, 281_190)],
    ),
    (
        100,
        36,
        [(414_720, -138_240), (92_160, -460_800), (0, 368_640)],
    ),
    (
        4200,
        20,
        [(474_509, -158_170), (105_446, -527_232), (0, 421_786)],
    ),
    (
        4200,
        36,
        [(622_080, -207_360), (138_240, -691_200), (0, 552_960)],
    ),
    (
        14_400,
        20,
        [
            (3_163_392, -1_054_464),
            (702_976, -3_514_880),
            (0, 2_811_904),
        ],
    ),
    (
        14_400,
        36,
        [
            (16_200 * PX, -5_400 * PX),
            (3_600 * PX, -18_000 * PX),
            (0, 14_400 * PX),
        ],
    ),
];

// Valeurs exactes de la projection, hors de la mort subite (contact au pas 100), à ×1,5 (pas
// 4 200) et à ×10 (pas 14 400), des deux côtés. Paré, le coup chargé renvoie la même projection à
// son auteur, l'horizontale inversée, et va au bout de sa récupération ; la victime n'a rien.
#[test]
fn knockbacks_of_the_three_charged_strikes_touching_and_parried() {
    for (contact, held, strikes) in CHARGED_KNOCKBACKS {
        for (facing, sign) in [(Facing::Right, 1), (Facing::Left, -1)] {
            let places = [
                (Vertical::None, at(0, 0), at(sign * 50, 0)),
                (Vertical::Up, at(0, 0), at(sign * 30, -120)),
                (Vertical::Down, at(-900, -400), at(-900 + sign * 30, -350)),
            ];
            for ((vertical, attacker, target), (out, up)) in places.into_iter().zip(strikes) {
                let blow = Blow {
                    vertical,
                    facing,
                    attacker,
                    target,
                };
                let name = std::format!("{contact} {held} {vertical:?} {facing:?}");
                let touched = charged_contact(contact, held, blow, false);
                assert_eq!(view(&touched, 1).hit_at, contact, "{name}");
                let sent = Vec2 {
                    x: sign * out,
                    y: up,
                };
                assert_eq!(body(&touched, 1).vel, sent, "{name}");

                let mut parried = charged_contact(contact, held, blow, true);
                let (a, d) = (view(&parried, 0), view(&parried, 1));
                assert_eq!((d.parried_at, d.hit_at), (contact, 0), "{name}");
                assert_eq!((a.hit_at, a.hit_by), (contact, 0b10), "{name}");
                assert_eq!(body(&parried, 0).vel, sent_back(sent), "{name}");
                if contact != 100 || vertical != Vertical::None {
                    continue;
                }
                for after in 1..=16 {
                    play(&mut parried, &[]);
                    let expected = match after {
                        1..=3 => (ContenderAction::Active, contact),
                        4..=15 => (ContenderAction::Recovery, contact + 4),
                        _ => (ContenderAction::Neutral, contact + 16),
                    };
                    assert_eq!(action(&parried, 0), expected, "{name} {after}");
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 14 : demi-vitesse pendant la charge.

/// Horizontal speed of slot 0 at the end of each step from 100 to 125: Action pressed at step 100
/// and held 20 steps, the direction `held` all along. Slot 0 is put at `place` before step 100,
/// still, and again after step 105, the last one of the preparation, with the speed `speed`.
fn charge_speeds(place: Vec2, speed: i32, held: Horizontal) -> Vec<i32> {
    let mut game = duel(2, 46);
    idle_until(&mut game, 100);
    game.place(0, place);
    let mut speeds = Vec::new();
    for step in 100..=125 {
        if step == 106 {
            game.place(0, place);
            game.players[0].body.vel.x = speed;
        }
        let button = held_from(100, 20, step);
        play(&mut game, &[(0, with_action(go(held), button))]);
        speeds.push(body(&game, 0).vel.x);
    }
    speeds
}

/// A place high in the air, far from the platform.
fn high() -> Vec2 {
    at(-900, -2000)
}

// La préparation (pas 100 à 105) garde la vitesse de course ; la charge (106 à 119) mène à
// 270 px/s au plus, depuis l'arrêt comme depuis la course, au sol comme en l'air ; la vitesse
// normale revient au pas du relâchement (120).
#[test]
fn half_speed_during_the_charge_on_the_ground_and_in_the_air() {
    for (h, s) in [(R, 1), (L, -1)] {
        // Ground: 180 px/s per step, the excess braked by the kit.
        let speeds = charge_speeds(at(0, 0), s * RUN_SPEED, h);
        assert_eq!(
            speeds[..6],
            [180, 360, 540, 540, 540, 540].map(|v| s * px(v))
        );
        assert_eq!(speeds[6..11], GROUND_BRAKING.map(|v| s * v));
        assert!(speeds[10..20].iter().all(|&v| v == s * HALF));
        assert_eq!(speeds[20..23], [450, 540, 540].map(|v| s * px(v)));
        let speeds = charge_speeds(at(0, 0), 0, h);
        assert_eq!(speeds[6..9], [180, 270, 270].map(|v| s * px(v)));

        // Air: 135 px/s per step, up and down.
        let speeds = charge_speeds(high(), s * RUN_SPEED, h);
        assert_eq!(
            speeds[..6],
            [135, 270, 405, 540, 540, 540].map(|v| s * px(v))
        );
        assert_eq!(speeds[6..9], [405, 270, 270].map(|v| s * px(v)));
        assert!(speeds[7..20].iter().all(|&v| v == s * HALF));
        assert_eq!(speeds[20..23], [405, 540, 540].map(|v| s * px(v)));
        let speeds = charge_speeds(high(), 0, h);
        assert_eq!(speeds[6..9], [135, 270, 270].map(|v| s * px(v)));
    }
}

// En l'air, une vitesse au-dessus de 864 px/s (projection reçue avant la charge) freine du même
// pas ; la direction opposée et l'absence de direction freinent comme d'habitude.
#[test]
fn any_speed_is_braked_to_half_speed_in_the_air() {
    for (h, s) in [(R, 1), (L, -1)] {
        let speeds = charge_speeds(high(), s * px(1000), h);
        assert_eq!(
            speeds[6..13],
            [865, 730, 595, 460, 325, 270, 270].map(|v| s * px(v))
        );
        let speeds = charge_speeds(high(), -s * RUN_SPEED, h);
        assert_eq!(
            speeds[6..13],
            [-405, -270, -135, 0, 135, 270, 270].map(|v| s * px(v))
        );
        let speeds = charge_speeds(high(), s * RUN_SPEED, N);
        assert_eq!(speeds[6..11], [405, 270, 135, 0, 0].map(|v| s * px(v)));
    }
}

// (H) Le saut mural part à 600 px/s et freine dès son pas ; ses 8 images ignorent toujours les
// directions. Sa vitesse verticale est celle du même saut sans charge.
#[test]
fn a_wall_jump_during_the_charge_is_braked_at_once() {
    let mut game = duel(2, 47);
    let mut free = game.clone();
    charge_until(&mut game, 9);
    idle_until(&mut free, 10);
    // Left flank of the platform, the head 50 px above its top: out of the ledge zone.
    for g in [&mut game, &mut free] {
        g.place(0, at(-714, 46));
        assert!(body(g, 0).wall_right);
    }
    let mut speeds = Vec::new();
    for step in 10..=18 {
        let input = with_jump(R, if step == 10 { PRESS } else { NONE });
        play(&mut game, &[(0, with_action(input, HOLD))]);
        play(&mut free, &[(0, input)]);
        let (a, b) = (body(&game, 0), body(&free, 0));
        speeds.push(a.vel.x);
        assert_eq!((a.pos.y, a.vel.y), (b.pos.y, b.vel.y), "{step}");
        if step <= 17 {
            assert_eq!(b.vel.x, px(-600), "{step}");
        }
    }
    // Steps 10 to 17: the 8 images. The direction, to the right, is read again at step 18.
    assert_eq!(
        speeds,
        [-465, -330, -270, -270, -270, -270, -270, -270, -135].map(px)
    );
}

// Le saut garde sa hauteur : saut tenu puis double saut, depuis l'arrêt ou en courant, avec et sans
// charge : la même position et la même vitesse verticales à chaque pas, jusqu'à l'atterrissage.
#[test]
fn the_charge_keeps_the_jump_height() {
    for (h, from) in [(N, 0), (R, -400), (L, 400)] {
        let mut game = duel(2, 48);
        game.place(0, at(from, 0));
        let mut free = game.clone();
        let mut top = 0;
        for step in 1..=100 {
            let jump = match step {
                10 | 32 => PRESS,
                11..=60 => HOLD,
                _ => NONE,
            };
            let input = with_jump(h, jump);
            let button = held_from(1, u32::MAX, step);
            play(&mut game, &[(0, with_action(input, button))]);
            play(&mut free, &[(0, input)]);
            let (a, b) = (body(&game, 0), body(&free, 0));
            assert_eq!((a.pos.y, a.vel.y), (b.pos.y, b.vel.y), "{h:?} {step}");
            assert_eq!(a.on_ground, b.on_ground, "{h:?} {step}");
            top = top.max(PLATFORM_TOP - a.pos.y);
        }
        assert!(top > px(300), "the jump and the double jump: {top}");
        assert!(body(&game, 0).on_ground);
        assert_eq!(view(&game, 0).action, ContenderAction::Charging);
        assert_eq!(body(&game, 0).pos == body(&free, 0).pos, h == N);
    }
}

// Aucune glissade ne commence pendant la charge, même à 540 px/s à son premier pas, où la même
// course sans charge glisse. (H) Une glissade commencée pendant la préparation finit au premier
// pas de la charge : le joueur se relève et freine comme en courant ; Saut pressé à ce pas est un
// saut ordinaire, sans le + 15 % de la glissade.
#[test]
fn no_ground_slide_during_the_charge() {
    for (h, s) in [(R, 1), (L, -1)] {
        // Step from which Down is held; Action is pressed at step 100.
        for down_from in [106, 103] {
            let input = |step: u32| {
                let mut input = go(h);
                if step >= down_from {
                    input.direction.vertical = Vertical::Down;
                }
                input
            };
            let mut game = duel(2, 49);
            idle_until(&mut game, 90);
            for step in 90..=105 {
                let button = held_from(100, 20, step);
                play(&mut game, &[(0, with_action(input(step), button))]);
            }
            assert_eq!(body(&game, 0).vel.x, s * RUN_SPEED);
            assert_eq!(body(&game, 0).sliding, down_from == 103);

            let mut free = game.clone();
            play(&mut free, &[(0, input(106))]);
            assert!(body(&free, 0).sliding, "no charge: the kit slides");

            let mut jumps = game.clone();
            let jump = StepInput {
                jump: PRESS,
                ..with_action(input(106), HOLD)
            };
            play(&mut jumps, &[(0, jump)]);
            assert!(!body(&jumps, 0).on_ground);
            assert_eq!(body(&jumps, 0).vel.x, s * px(405));

            for (k, step) in (106..120).enumerate() {
                play(&mut game, &[(0, with_action(input(step), HOLD))]);
                let p = body(&game, 0);
                assert!(!p.sliding && !p.low_box && p.pose == Pose::Run, "{step}");
                let speed = GROUND_BRAKING.get(k).copied().unwrap_or(HALF);
                assert_eq!(p.vel.x, s * speed, "{down_from} {step}");
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Ce qui arrête la charge, ou pas.

// Un vrai coup reçu annule la charge ; Action toujours tenue pendant et après la perte de
// contrôle, puis relâchée : aucun coup.
#[test]
fn a_hit_received_cancels_the_charge() {
    let mut game = duel(2, 50);
    game.place(1, at(-50, 0));
    charge_until(&mut game, 9);
    play(&mut game, &[(0, hold()), (1, strike(Vertical::None))]);
    for step in 11..=60 {
        play(&mut game, &[(0, if step < 50 { hold() } else { idle() })]);
        let expected = if step < 16 {
            (ContenderAction::Charging, 7)
        } else {
            (ContenderAction::Neutral, 16)
        };
        assert_eq!(action(&game, 0), expected, "{step}");
    }
    let (t, a) = (view(&game, 0), view(&game, 1));
    assert_eq!((t.hit_at, t.hit_by, a.hit_at), (16, 0b10, 0));
}

// Éliminé pendant sa charge : tout s'arrête avec lui, le relâchement ne fait rien.
#[test]
fn a_player_eliminated_during_its_charge_stops_there() {
    let mut game = duel(3, 51);
    charge_until(&mut game, 9);
    above_the_line(&mut game, 0, FIRST_FALL);
    play(&mut game, &[(0, hold())]);
    assert_eq!(view(&game, 0).eliminated_at, 10);
    let mut held = game.clone();
    for step in 11..=40 {
        play(&mut game, &[]);
        play(&mut held, &[(0, hold())]);
        assert_eq!(game, held, "{step}");
        assert_eq!(action(&game, 0), (ContenderAction::Charging, 7));
        assert_eq!(view(&game, 0).held_steps, 10);
    }
}

// (H) Accroché au rebord pendant sa charge : elle est perdue, sans coup, même Action toujours
// tenue puis relâchée ; un nouvel appui après la remontée charge comme d'habitude.
#[test]
fn a_ledge_grab_during_the_charge_loses_it() {
    for side in [LedgeSide::Left, LedgeSide::Right] {
        let mut game = duel(2, 52);
        charge_until(&mut game, 9);
        drop_to(&mut game, side, px(10), 0);
        play(&mut game, &[(0, hold())]);
        assert_eq!(view(&game, 0).ledge_since, 10);
        for step in 11..=30 {
            assert_eq!(action(&game, 0), (ContenderAction::Neutral, 10), "{step}");
            play(&mut game, &[(0, if step < 20 { hold() } else { idle() })]);
        }
        play(&mut game, &[(0, with_jump(N, PRESS))]);
        assert_eq!(view(&game, 0).ledge_since, 0, "climbs at step 31");
        assert_eq!(action(&game, 0), (ContenderAction::Neutral, 10));
        charge_until(&mut game, 40);
        assert_eq!(action(&game, 0), (ContenderAction::Charging, 38));
        assert_eq!(view(&game, 0).held_steps, 9);
    }
}

// (H) Accroché pendant sa préparation : elle va à son terme et le coup part au pas 7, sans charge,
// même Action toujours tenue, car elle est ignorée pendant l'accroche ; aussi quand l'accroche a
// lieu au pas 7, ou quand le joueur remonte avant ce pas ou à ce pas.
#[test]
fn a_ledge_grab_during_the_preparation_gives_an_uncharged_strike() {
    // Step of the grab, step of the climb (0: none).
    for (grab, climb) in [(3, 0), (3, 5), (6, 0), (6, 7), (7, 0)] {
        let mut game = duel(2, 53);
        for step in 1..=40 {
            if step == grab {
                drop_to(&mut game, LedgeSide::Left, px(10), 0);
            }
            let input = with_jump(N, if step == climb { PRESS } else { NONE });
            let button = held_from(1, u32::MAX, step);
            play(&mut game, &[(0, with_action(input, button))]);
            if step == grab {
                assert_eq!(view(&game, 0).ledge_since, grab);
            }
            let expected = match step {
                ..=6 => (ContenderAction::Preparation, 1),
                7..=10 => (ContenderAction::Active, 7),
                11..=22 => (ContenderAction::Recovery, 11),
                _ => (ContenderAction::Neutral, 23),
            };
            assert_eq!(action(&game, 0), expected, "{grab} {climb} {step}");
        }
        assert_eq!(view(&game, 0).held_steps, grab - 1, "6 at most: uncharged");
    }
}

// Un rétrécissement pendant la charge : le sol disparaît, la charge continue en l'air et le coup
// part au relâchement.
#[test]
fn a_shrink_does_not_stop_the_charge() {
    let mut game = duel(2, 54);
    game.place(0, at(-680, 0));
    idle_until(&mut game, 590);
    charge_until(&mut game, 609);
    assert_eq!(view(&game, 0).left_platform_at, 600);
    assert!(!body(&game, 0).on_ground);
    assert_eq!(action(&game, 0), (ContenderAction::Charging, 596));
    play(&mut game, &[]);
    assert_eq!(action(&game, 0), (ContenderAction::Active, 610));
    assert_eq!(view(&game, 0).held_steps, 20);
}

// (H) Une parade pressée pendant la charge, ou au pas du relâchement, est ignorée, sans mémoire :
// la partie est la même que sans elle.
#[test]
fn a_parry_during_the_charge_is_ignored() {
    let mut game = duel(2, 55);
    let mut parries = game.clone();
    for step in 1..=50 {
        let input = with_action(idle(), held_from(1, 20, step));
        play(&mut game, &[(0, input)]);
        let input = if (7..=21).contains(&step) {
            with_parry(input)
        } else {
            input
        };
        play(&mut parries, &[(0, input)]);
        assert_eq!(parries, game, "{step}");
    }
    assert_eq!(action(&game, 0), (ContenderAction::Neutral, 37));
}

// ---------------------------------------------------------------------------------------------
// Rollback : une prédiction fausse, puis l'état rechargé et les vraies entrées rejouées.

/// The real inputs of slot 0: it runs to the right, Action pressed at step 5 and held `held`
/// steps.
fn real_input(held: u32, step: u32) -> StepInput {
    with_action(go(R), held_from(5, held, step))
}

/// What GGRS predicts after `last`: the buttons held and the direction repeated, nothing pressed.
fn predicted(last: StepInput) -> StepInput {
    with_action(
        last,
        Button {
            pressed: false,
            ..last.action
        },
    )
}

// Le vrai cas en ligne : l'attaquant est distant. Relâchement en retard : GGRS répète `held`, la
// branche prédite charge encore quand le vrai coup touche. Appui en retard : la branche prédite
// n'a pas de coup du tout. Relâchement cru en avance : le coup part trop tôt, sans toute sa
// charge. L'état rechargé par `clone_from` puis les vraies entrées redonnent, pas après pas,
// l'état et la somme de la partie jouée d'une traite.
#[test]
fn a_mispredicted_release_is_corrected_by_the_rollback() {
    for held in [3, 6, 7, 20, 40] {
        let contact = 5 + held.max(6);
        let mut start = duel(2, 56);
        start.place(0, at(-300, 0));
        // The target stands 40 px ahead of where the attacker is at the contact.
        let mut dry = start.clone();
        while dry.step() < contact {
            let input = real_input(held, dry.step() + 1);
            play(&mut dry, &[(0, input)]);
        }
        let arrival = body(&dry, 0).pos;
        start.place(
            1,
            Vec2 {
                x: arrival.x + px(40),
                y: arrival.y,
            },
        );
        // `straight[k]`: the state at the end of step k, played in one go.
        let mut game = start.clone();
        let mut straight = vec![game.clone()];
        for step in 1..=contact + 40 {
            play(&mut game, &[(0, real_input(held, step))]);
            straight.push(game.clone());
        }
        let hit = &straight[contact as usize];
        assert_eq!(view(hit, 1).hit_at, contact);
        assert_eq!(
            body(hit, 1).vel,
            knockback(Strike::Normal, Facing::Right, 1000, charge_permille(held))
        );

        // Wrong branches, at least two steps past the real contact, where the release has not
        // come yet, and where it came too early.
        let (mut late, mut early) = (0, 0);
        for saved_at in 1..contact {
            let saved = &straight[saved_at as usize];
            for wrong in [predicted(real_input(held, saved_at)), go(R)] {
                for wrong_until in [saved_at + 1, saved_at + 8, contact + 2] {
                    let mut game = saved.clone();
                    while game.step() < wrong_until {
                        play(&mut game, &[(0, wrong)]);
                    }
                    if wrong_until == contact + 2 && saved_at >= 5 {
                        let v = view(&game, 0);
                        if v.action == ContenderAction::Charging {
                            assert_eq!(view(&game, 1).hit_at, 0, "{held} {saved_at}");
                            late += 1;
                        } else if v.held_steps < held {
                            early += 1;
                        }
                    }
                    game.clone_from(saved);
                    assert_eq!(game.step(), saved_at);
                    for expected in &straight[saved_at as usize + 1..] {
                        let input = real_input(held, game.step() + 1);
                        play(&mut game, &[(0, input)]);
                        assert_eq!(game, *expected, "{held} {saved_at} {wrong_until}");
                        assert_eq!(game.checksum(), expected.checksum());
                    }
                }
            }
        }
        assert!(late > 0, "{held}: a release predicted late");
        assert!(early > 0, "{held}: a release predicted early");
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 20 avec la charge : parties tirées où touchent des coups chargés ; déterminisme long, et
// reprise depuis une copie prise juste avant l'appui d'un coup chargé qui touche, et deux autres
// prises pendant sa charge.

/// Inputs drawn as in the drawn runs, but for Action: now and then, a press held from 1 to 50
/// steps (longer when a new press follows at once: the button is never seen up), with a vertical
/// direction drawn among the three; recorded for each step.
fn record_charges(players: usize, seed: u64, steps: u32) -> Vec<Vec<StepInput>> {
    let mut game = LastStand::new(players, seed);
    let mut rng = Rng::from_seed(seed + 300);
    let mut last = vec![StepInput::default(); players];
    // Steps during which each player still holds Action.
    let mut left = vec![0u32; players];
    let mut all = Vec::new();
    for _ in 0..steps {
        for (slot, input) in last.iter_mut().enumerate() {
            *input = draw_input(&mut rng, *input);
            input.action = NONE;
            if left[slot] > 0 {
                left[slot] -= 1;
                input.action = HOLD;
            } else if rng.below(12) == 0 {
                left[slot] = rng.below(50);
                input.action = PRESS;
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

/// A charged strike that touched someone: its author, the step of its press, the steps held, and
/// the step of the contact.
#[derive(Clone, Copy, Debug)]
struct ChargedHit {
    author: usize,
    press: u32,
    held: u32,
    contact: u32,
}

/// A drawn run: its inputs, the state at the end of each step (`states[k]` after step k), and its
/// charged hits.
struct ChargeRun {
    seed: u64,
    inputs: Vec<Vec<StepInput>>,
    states: Vec<LastStand>,
    hits: Vec<ChargedHit>,
}

fn drawn_charges(players: usize, seed: u64) -> ChargeRun {
    let inputs = record_charges(players, seed, DRAWN_STEPS);
    let mut game = LastStand::new(players, seed);
    let mut states = vec![game.clone()];
    let mut hits = Vec::new();
    for i in &inputs {
        game.advance(i);
        let contact = game.step();
        for t in 0..players {
            let target = view(&game, t);
            if target.hit_at != contact {
                continue;
            }
            for author in (0..players).filter(|&a| target.hit_by & bit(a) != 0) {
                let v = view(&game, author);
                // An author that parried struck nobody. A strike cancelled at this very step by
                // another one is left out: its first active step is lost.
                if v.parried_at != contact
                    && v.action == ContenderAction::Active
                    && v.held_steps > PREPARATION_STEPS
                {
                    hits.push(ChargedHit {
                        author,
                        press: v.action_since - v.held_steps,
                        held: v.held_steps,
                        contact,
                    });
                }
            }
        }
        states.push(game.clone());
    }
    ChargeRun {
        seed,
        inputs,
        states,
        hits,
    }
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
fn charges_replay_the_same_from_copies_before_and_during_a_charge() {
    for players in [2, 3, 5, 8] {
        // The first seed whose run has two charged hits at two different steps.
        let ChargeRun {
            seed,
            inputs,
            states,
            hits,
        } = (1..120)
            .map(|seed| drawn_charges(players, seed))
            .find(|run| match (run.hits.first(), run.hits.last()) {
                (Some(first), Some(last)) => first.press >= 2 && last.contact > first.contact,
                _ => false,
            })
            .expect("a seed with charged hits");
        let end = states.last().unwrap().clone();
        let first = hits[0];
        std::println!(
            "{players} players, seed {seed}: {} charged hits, {first:?}, over at {}",
            hits.len(),
            end.round_view().over_at
        );

        let a = replay_sums(&mut LastStand::new(players, seed), &inputs);
        let b = replay_sums(&mut LastStand::new(players, seed), &inputs);
        assert_eq!(a.len(), 3600);
        assert_eq!(a, b, "{players} players");
        // Just before the press, at the first step of the charge, at its last one.
        for (copy_step, charging) in [
            (first.press - 1, false),
            (first.press + PREPARATION_STEPS, true),
            (first.press + first.held - 1, true),
        ] {
            let k = usize::try_from(copy_step).unwrap();
            let copy = states[k].clone();
            assert_eq!(copy.step(), copy_step);
            let v = view(&copy, first.author);
            assert_eq!(v.action == ContenderAction::Charging, charging);
            if charging {
                assert_eq!(v.held_steps, copy_step + 1 - first.press);
            }
            assert!(first.contact > copy_step, "it touches after the copy");
            let mut resumed = copy.clone();
            let tail = replay_sums(&mut resumed, &inputs[k..]);
            assert_eq!(tail, a[k..], "{players} players, copy at {copy_step}");
            assert_eq!(resumed, end);
        }
    }
}
