//! Tests de la tâche 15 de la spec 006 : le coup chargé (critères 13 et 14, et sa part des
//! critères 7 et 16). Positions posées à la main. Numéros de pas de la convention : Action
//! pressée au pas P et tenue h pas (relâchée au pas P + h), préparation aux pas P à P + 5, charge
//! aux pas P + 6 à P + h - 1, actif aux pas P + h à P + h + 3 (P + 6 à P + 9 si h vaut 6 ou
//! moins), récupération pendant les 12 pas suivants.

use super::ledge::{Script, assert_corrected, beside, drop_to, straight};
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
    type Buttons = fn(u32) -> Button;
    let click: Buttons = |k| if k == 100 { CLICK } else { NONE };
    let click_then_held: Buttons = |k| if k == 100 { CLICK } else { HOLD };
    let click_then_pressed: Buttons = |k| match k {
        100 => CLICK,
        101 => PRESS,
        _ => HOLD,
    };
    let let_go_at_102: Buttons = |k| match k {
        100 | 104 => PRESS,
        102 | 103 => NONE,
        _ => HOLD,
    };
    let again_at_103: Buttons = |k| if k == 100 || k == 103 { PRESS } else { HOLD };
    let again_at_106: Buttons = |k| if k == 100 || k == 106 { PRESS } else { HOLD };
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

// (H) Un nouvel appui pendant la charge, bouton vu tenu à chaque pas, dit qu'il a été relâché : le
// coup part à ce pas, avec les pas tenus jusque-là, exactement comme un relâchement. Il est ignoré
// lui-même, sans mémoire : aucun coup ensuite, Action toujours tenue.
#[test]
fn a_new_press_during_the_charge_is_a_release() {
    for held in [7, 20, 36, 45] {
        let mut game = duel(2, 43);
        game.place(1, at(50, 0));
        idle_until(&mut game, 100);
        let mut released = game.clone();
        for step in 100..=100 + held + 40 {
            let button = if step == 100 || step == 100 + held {
                PRESS
            } else {
                HOLD
            };
            play(&mut game, &[(0, with_action(idle(), button))]);
            let button = held_from(100, held, step);
            play(&mut released, &[(0, with_action(idle(), button))]);
            assert_eq!(game, released, "{held} {step}");
            assert_eq!(action(&game, 0), expected_action(held, step));
        }
        assert_eq!(view(&game, 0).held_steps, held);
        assert_eq!(view(&game, 1).hit_at, 100 + held);
    }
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

// Deux coups chargés dont le premier pas actif est le même, face à face : l'un tenu 36 pas, l'autre
// 20. Chacun est touché, avec la charge de l'autre ; le même résultat quels que soient les
// emplacements.
#[test]
fn two_charged_strikes_at_the_same_step_keep_their_own_charge() {
    for (long, short) in [(0, 1), (1, 0), (2, 7), (7, 2)] {
        let mut game = duel(8, 57);
        game.place(0, at(-500, 0));
        game.place(long, at(0, 0));
        game.place(short, at(50, 0));
        game.players[short].body.facing = Facing::Left;
        let contact = 46;
        while game.step() < contact {
            let step = game.step() + 1;
            let button = |held| with_action(idle(), held_from(contact - held, held, step));
            play(&mut game, &[(long, button(36)), (short, button(20))]);
        }
        for (slot, held, by) in [(long, 36, short), (short, 20, long)] {
            let v = view(&game, slot);
            assert_eq!((v.hit_at, v.hit_by), (contact, bit(by)), "{long} {short}");
            assert_eq!(v.held_steps, held);
            assert_eq!(action(&game, slot), (ContenderAction::Neutral, contact));
        }
        assert_eq!(body(&game, short).vel, velocity(1620, -540));
        assert_eq!(
            body(&game, long).vel,
            Vec2 {
                x: -316_339,
                y: -105_446
            }
        );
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

// Relâchement autour d'un coup reçu au pas 16. Un pas avant, le coup chargé touche au pas 15. Au
// même pas, il touche aussi, comme deux coups croisés, puis il est annulé : rien aux pas suivants.
// Un pas après, il était déjà annulé et ne part jamais.
#[test]
fn a_release_at_the_step_of_a_hit_received_still_strikes() {
    for (held, touched_at) in [(14, 15), (15, 16), (16, 0)] {
        let mut game = duel(3, 58);
        // Slot 1 strikes slot 0 from behind; slot 2 is in reach of slot 0 only.
        game.place(1, at(-50, 0));
        game.place(2, at(80, 0));
        for step in 1..=60 {
            let first = with_action(idle(), held_from(1, held, step));
            let second = if step == 10 {
                strike(Vertical::None)
            } else {
                idle()
            };
            play(&mut game, &[(0, first), (1, second)]);
            if step == touched_at {
                assert_eq!(
                    body(&game, 2).vel,
                    knockback(Strike::Normal, Facing::Right, 1000, charge_permille(held))
                );
            }
            if step == 16 {
                assert_eq!(body(&game, 0).vel, velocity(900, -300), "{held}");
            }
            if step >= 16 {
                assert_eq!(action(&game, 0), (ContenderAction::Neutral, 16), "{held}");
            }
        }
        assert_eq!(view(&game, 0).hit_at, 16, "{held}");
        assert_eq!(view(&game, 2).hit_at, touched_at, "{held}");
        assert_eq!(view(&game, 1).hit_at, 0, "{held}");
    }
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

// (H) Relâchée au pas même de l'accroche, pendant la charge : le coup part à ce pas, avec sa charge.
#[test]
fn a_release_at_the_step_of_a_ledge_grab_strikes() {
    let mut game = duel(2, 52);
    charge_until(&mut game, 9);
    drop_to(&mut game, LedgeSide::Left, px(10), 0);
    play(&mut game, &[]);
    assert_eq!(view(&game, 0).ledge_since, 10);
    assert_eq!(action(&game, 0), (ContenderAction::Active, 10));
    assert_eq!(view(&game, 0).held_steps, 9);
}

/// What ends the hang of `grab_in_preparation`, at which step after the press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HangEnd {
    /// Still hanging long after the preparation.
    None,
    Climb(u32),
    /// The platform shrinks.
    Shrink(u32),
}

/// Slot 0 presses Action at a step P, holds it `held` steps, grabs the ledge at step P + `grab`
/// and leaves it by `end`. Checks each step up to P + 26 against the rule: Action held at step
/// P + 6, the strike is lost if the player hangs then, and charges otherwise; let go before, it
/// leaves at step P + 6 without a charge.
fn grab_in_preparation(side: LedgeSide, grab: u32, end: HangEnd, held: u32) {
    let press = match end {
        HangEnd::Shrink(at) => 600 - at,
        _ => 100,
    };
    let mut game = duel(2, 53);
    idle_until(&mut game, press);
    let lost = held > 6 && end == HangEnd::None;
    for after in 0..=26 {
        let name = std::format!("{side:?} {grab} {end:?} {held} {after}");
        let step = press + after;
        if after == grab {
            drop_to(&mut game, side, px(10), 0);
        }
        let climbs = end == HangEnd::Climb(after);
        let input = with_jump(N, if climbs { PRESS } else { NONE });
        let button = held_from(press, held, step);
        play(&mut game, &[(0, with_action(input, button))]);
        let hangs = after >= grab
            && match end {
                HangEnd::None => true,
                HangEnd::Climb(at) | HangEnd::Shrink(at) => after < at,
            };
        let v = view(&game, 0);
        assert_eq!(
            v.ledge_since,
            if hangs { press + grab } else { 0 },
            "{name}"
        );
        let (expected, since) = if lost && after >= 6 {
            (ContenderAction::Neutral, 106)
        } else {
            expected_action(held, 100 + after)
        };
        assert_eq!(action(&game, 0), (expected, since - 100 + press), "{name}");
        let most = if lost { 7 } else { held };
        assert_eq!(v.held_steps, most.min(after + 1), "{name}");
    }
}

// (H) Accroche à chaque pas de la préparation et au pas P + 6 : Action relâchée à chaque pas, avant
// ou après l'accroche, ou tenue 10 pas ; l'accroche dure, ou finit avant P + 6 ou à ce pas, par une
// remontée ou un palier. (Un lâcher au bout de 60 pas n'arrive jamais pendant une préparation :
// l'appui aurait eu lieu accroché, donc ignoré.)
#[test]
fn a_ledge_grab_during_the_preparation() {
    for side in [LedgeSide::Left, LedgeSide::Right] {
        for grab in 1..=6 {
            let ends = (grab + 1..=6).flat_map(|at| [HangEnd::Climb(at), HangEnd::Shrink(at)]);
            for end in core::iter::once(HangEnd::None).chain(ends) {
                for held in [0, 1, 2, 3, 4, 5, 6, 10] {
                    grab_in_preparation(side, grab, end, held);
                }
            }
        }
    }
}

// Appui au pas même de l'accroche : ignoré. Coup perdu à la fin de la préparation, Action toujours
// tenue : rien ne part au lâcher, 60 pas après l'accroche, ni au relâchement.
#[test]
fn nothing_leaves_at_the_end_of_the_hang() {
    for (grab, neutral_since) in [(1, 0), (4, 7)] {
        let mut game = duel(2, 53);
        for step in 1..=grab + 75 {
            if step == grab {
                drop_to(&mut game, LedgeSide::Left, px(10), 0);
            }
            let button = held_from(1, grab + 70, step);
            play(&mut game, &[(0, with_action(idle(), button))]);
            let hangs = step >= grab && step < grab + 60;
            assert_eq!(view(&game, 0).ledge_since != 0, hangs, "{step}");
            if step >= 7 {
                let expected = (ContenderAction::Neutral, neutral_since);
                assert_eq!(action(&game, 0), expected, "{grab} {step}");
            }
        }
        assert_eq!(view(&game, 0).eliminated_at, 0);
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

/// Slot 0 presses Action at step 1 and holds it `held` steps, with a new press at step `again`
/// (0: none).
fn press_again(held: u32, again: u32, step: u32) -> Vec<(usize, StepInput)> {
    let button = if step == again {
        PRESS
    } else {
        held_from(1, held, step)
    };
    vec![(0, with_action(idle(), button))]
}

// Nouvel appui distant entre deux pas, à P + 3, à P + 6 et pendant la charge : GGRS répète `held` et
// ne prédit jamais `pressed`. Vraie et fausse branche échangées.
#[test]
fn a_mispredicted_new_press_is_corrected_by_the_rollback() {
    let mut start = duel(2, 59);
    start.place(1, at(50, 0));
    let plain = |step| press_again(30, 0, step);
    let without = straight(&start, &plain, 80);
    assert_eq!(view(&without[80], 1).hit_at, 31);
    for (again, contact) in [(4, 7), (7, 7), (20, 20)] {
        let pressed = |step| press_again(30, again, step);
        let with = straight(&start, &pressed, 80);
        assert_eq!(view(&with[80], 1).hit_at, contact, "{again}");
        let until = [again, again + 1, again + 8, 40];
        assert_corrected("press", &start, [&pressed, &plain], again - 1, &until, 80);
    }
}

// Relâchement distant au pas 20, en retard, à travers la fenêtre de parade adverse (pas 16 à 22) :
// parade réussie en vrai ; dans la fausse branche, la charge dure, la fenêtre se ferme et la parade
// est ratée, puis le coup touche. Vraie et fausse branche échangées.
#[test]
fn a_mispredicted_release_across_a_parry_is_corrected_by_the_rollback() {
    let mut start = duel(2, 60);
    start.place(1, at(50, 0));
    start.players[1].body.facing = Facing::Left;
    let script = |held: u32, step: u32| {
        let mut inputs = vec![(0, with_action(idle(), held_from(1, held, step)))];
        if step == 16 {
            inputs.push((1, with_parry(idle())));
        }
        inputs
    };
    let released = |step| script(19, step);
    let held = |step| script(29, step);
    let real = straight(&start, &released, 90);
    let d = view(&real[20], 1);
    assert_eq!((d.parried_at, d.hit_at), (20, 0));
    assert_eq!(view(&real[90], 1).hit_at, 0);
    let wrong = straight(&start, &held, 90);
    assert_eq!(action(&wrong[29], 1), (ContenderAction::ParryMissed, 23));
    let d = view(&wrong[30], 1);
    assert_eq!((d.parried_at, d.hit_at), (0, 30));
    let until = [20, 22, 23, 27, 30, 45];
    assert_corrected("parry", &start, [&released, &held], 19, &until, 90);
}

// Relâchement distant juste avant l'entrée dans la zone du rebord, ou au pas même de l'accroche : le
// coup part en vrai et l'accroche ne l'arrête pas ; dans la fausse branche, encore tenue, la charge
// est perdue. Vraie et fausse branche échangées.
#[test]
fn a_mispredicted_release_before_a_ledge_grab_is_corrected_by_the_rollback() {
    let mut start = duel(2, 61);
    // Beside the left flank, 44 px above the zone: slot 0 falls into it.
    let place = beside(&platform_at(1), LedgeSide::Left, px(10), -px(60));
    start.place(0, place);
    let script = |held: u32, step: u32| vec![(0, with_action(idle(), held_from(1, held, step)))];
    let held = |step| script(40, step);
    let lost = straight(&start, &held, 90);
    let grab = (1..=40)
        .find(|&k| view(&lost[k as usize], 0).ledge_since == k)
        .expect("a grab");
    assert!(grab > 8, "during the charge: {grab}");
    for state in &lost[grab as usize..=59] {
        assert_eq!(action(state, 0), (ContenderAction::Neutral, grab));
    }
    for release in [grab - 1, grab] {
        let released = |step| script(release - 1, step);
        let real = straight(&start, &released, 90);
        assert_eq!(view(&real[grab as usize], 0).ledge_since, grab);
        for k in release..release + 4 {
            let expected = (ContenderAction::Active, release);
            assert_eq!(action(&real[k as usize], 0), expected);
        }
        let until = [release, grab, grab + 5, grab + 30, grab + 62];
        let scripts: [Script; 2] = [&released, &held];
        assert_corrected("ledge", &start, scripts, release - 1, &until, 90);
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 20 avec la charge : parties tirées où touchent des coups chargés ; déterminisme long, et
// reprise depuis une copie prise juste avant l'appui d'un coup chargé qui touche, et deux autres
// prises pendant sa charge.

/// Inputs drawn as in the drawn runs, but for Action: now and then, a press held from 1 to 50
/// steps, sometimes followed at once by a new press, with a vertical direction drawn among the
/// three; recorded for each step.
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
