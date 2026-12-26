//! Le regard pendant la fenêtre de parade (spec 006, critère 16). À chaque pas de la fenêtre,
//! appui compris, une direction gauche ou droite tenue tourne le joueur de ce côté avant que le
//! coup soit jugé, au sol comme en l'air : tourner vers l'attaquant au pas même du contact pare, lui
//! tourner le dos à ce pas fait toucher. Deux exceptions : les 8 pas d'un saut mural, et l'accroche
//! au rebord. Parade pressée au pas 100 : fenêtre aux pas 100 à 113.

use super::ledge::{beside, drop_to};
use super::strikes::{at, duel, play, strike, view};
use super::*;

/// Steps of the contacts tried: the press of the parry itself, inside the window, its last step.
const CONTACTS: [u32; 3] = [100, 107, 113];

/// When slot 1 holds the direction that turns it around.
#[derive(Clone, Copy, Debug)]
enum Turn {
    Never,
    /// At the step of the contact only.
    AtContact,
    /// At the two steps before the contact, released at the contact.
    ThenReleased,
}

fn other(h: Horizontal) -> Horizontal {
    if h == L { R } else { L }
}

fn facing(h: Horizontal) -> Facing {
    if h == L { Facing::Left } else { Facing::Right }
}

/// The parry pressed, `h` held.
fn parry_going(h: Horizontal) -> StepInput {
    StepInput {
        parry: PRESS,
        ..go(h)
    }
}

/// The normal strike of slot 0 lands at step `contact` on slot 1, 50 px away on the side `side`.
/// Slot 1 looks at it or shows its back (`facing_it`) until `turn` makes it hold the other
/// direction; it presses the parry at step 100, on the ground or kept in the air until the
/// contact. The game after the contact.
fn contact_after(
    side: Horizontal,
    airborne: bool,
    contact: u32,
    facing_it: bool,
    turn: Turn,
) -> LastStand {
    let dx = if side == L { -50 } else { 50 };
    let first = if facing_it { other(side) } else { side };
    let mut game = duel(2, 23);
    idle_until(&mut game, 90);
    game.players[0].body.facing = facing(side);
    game.place(1, at(dx, 0));
    game.players[1].body.facing = facing(first);
    while game.step() < contact {
        let step = game.step() + 1;
        if step == contact {
            // Read before the contact: the knockback of a touch takes slot 1 off the ground.
            assert_eq!(body(&game, 1).on_ground, !airborne);
        }
        if airborne {
            game.place(1, at(dx, -20));
        }
        let holds = match turn {
            Turn::Never => false,
            Turn::AtContact => step == contact,
            Turn::ThenReleased => step + 2 == contact || step + 1 == contact,
        };
        let h = if holds { other(first) } else { N };
        let defender = if step == 100 { parry_going(h) } else { go(h) };
        let attacker = if step + 6 == contact {
            strike(Vertical::None)
        } else {
            idle()
        };
        play(&mut game, &[(0, attacker), (1, defender)]);
    }
    assert!(!(airborne && body(&game, 1).on_ground));
    game
}

fn assert_outcome(game: &LastStand, contact: u32, parried: bool, what: &str) {
    let (a, d) = (view(game, 0), view(game, 1));
    if parried {
        assert_eq!((d.parried_at, d.hit_at), (contact, 0), "{what}");
        assert_eq!((a.hit_at, a.hit_by), (contact, 0b10), "{what}");
    } else {
        assert_eq!((d.parried_at, d.hit_at), (0, contact), "{what}");
        assert_eq!((d.hit_by, a.hit_at), (0b01, 0), "{what}");
    }
}

// Des deux côtés, au sol et en l'air, au pas de l'appui, au milieu et au dernier pas de la fenêtre :
// c'est le regard du pas du contact qui décide, direction de ce pas comprise. Dos à l'attaquant, une
// direction vers lui à ce seul pas pare ; face à lui, une direction opposée à ce seul pas fait
// toucher ; relâchée avant le contact, elle laisse le joueur tourné.
#[test]
fn the_direction_held_at_the_contact_turns_the_parry() {
    for side in [L, R] {
        for airborne in [false, true] {
            for contact in CONTACTS {
                for facing_it in [false, true] {
                    for (turn, parried) in [
                        (Turn::Never, facing_it),
                        (Turn::AtContact, !facing_it),
                        (Turn::ThenReleased, !facing_it),
                    ] {
                        let game = contact_after(side, airborne, contact, facing_it, turn);
                        let what = std::format!(
                            "{side:?}, airborne {airborne}, contact {contact}, facing it \
                             {facing_it}, {turn:?}"
                        );
                        assert_outcome(&game, contact, parried, &what);
                    }
                }
            }
        }
    }
}

/// Puts slot 0 at `feet`, looking towards `h`, one step before the first active step of a normal
/// strike.
fn strike_next_from(game: &mut LastStand, feet: Vec2, h: Horizontal) {
    game.place(0, feet);
    let step = game.step();
    let c = &mut game.players[0];
    c.body.facing = facing(h);
    c.strike = Strike::Normal;
    c.struck = 0;
    c.action = ContenderAction::Preparation;
    c.action_since = step - 5;
    c.action_end = step;
}

const FLANKS: [LedgeSide; 2] = [LedgeSide::Left, LedgeSide::Right];

/// Horizontal direction from `flank` towards the platform.
fn inwards(flank: LedgeSide) -> Horizontal {
    if flank == LedgeSide::Left { R } else { L }
}

/// Feet beside `flank`: the box `gap` px from it (negative: over the platform), its top `up` px
/// above the top of the platform, out of the zone of the ledge.
fn above_ledge(flank: LedgeSide, gap: i32, up: i32) -> Vec2 {
    beside(&platform_at(100), flank, px(gap), -px(up))
}

/// Slot 1 touches `flank` in the air; at step 100 it presses Jump (a wall jump) and the parry, and
/// holds the direction of the platform from then on. The strike of slot 0, on the platform side
/// (`behind`) or on the other side, lands at step `contact`. The game after the contact.
fn wall_jump_contact(flank: LedgeSide, behind: bool, contact: u32) -> LastStand {
    let mut game = duel(2, 24);
    idle_until(&mut game, 100);
    while game.step() < contact {
        let step = game.step() + 1;
        // Against the 16 px of the flank for the jump, then kept in the air, away from it.
        let (gap, up) = if step == 100 { (0, 90) } else { (40, 110) };
        game.place(1, above_ledge(flank, gap, up));
        if step == contact {
            // 50 px from slot 1, looking at it, feet at the height of the platform.
            let (gap, h) = if behind {
                (gap - 50, other(inwards(flank)))
            } else {
                (gap + 50, inwards(flank))
            };
            strike_next_from(&mut game, above_ledge(flank, gap, 96), h);
        }
        let mut defender = go(inwards(flank));
        if step == 100 {
            (defender.jump, defender.parry) = (PRESS, PRESS);
            // No jump from the ground in the way of the wall jump.
            game.players[1].body.coyote_left = 0;
        }
        play(&mut game, &[(1, defender)]);
        if step == 100 && contact > 100 {
            assert_eq!(body(&game, 1).pose, Pose::WallJump, "{flank:?}");
        }
    }
    game
}

// Exception (tranché par le producteur, (P)) : pendant les 8 pas d'un saut mural (pas 100 à 107
// pour un saut au pas 100), la direction tenue vers la plateforme ne tourne pas le joueur : il lui
// tourne le dos. Un coup venu de ce côté le touche, un coup venu de l'autre côté est paré. Au pas
// 108, la direction le tourne de nouveau, et les deux issues s'inversent.
#[test]
fn a_wall_jump_keeps_the_parry_turned_away_from_the_flank_for_8_steps() {
    for flank in FLANKS {
        for behind in [true, false] {
            for (contact, turned) in [(100, false), (101, false), (107, false), (108, true)] {
                let game = wall_jump_contact(flank, behind, contact);
                let what = std::format!("{flank:?}, behind {behind}, contact {contact}");
                assert_outcome(&game, contact, behind == turned, &what);
            }
        }
    }
}

// Exception (tranché par le producteur, (P)) : accroché au rebord, le joueur regarde la plateforme,
// quelle que soit la direction tenue. Parade pressée au pas 100, accroche au pas 101, direction
// tenue vers l'extérieur : un coup donné depuis la plateforme est paré, un coup venu de dos touche,
// au pas même de l'accroche (101) comme après, jusqu'au dernier pas de la fenêtre.
#[test]
fn hanging_keeps_the_parry_turned_to_the_platform() {
    for flank in FLANKS {
        for contact in [101, 102, 113] {
            for from_the_platform in [true, false] {
                let what = std::format!("{flank:?} {contact} {from_the_platform}");
                let outwards = other(inwards(flank));
                let mut game = duel(2, 25);
                idle_until(&mut game, 100);
                game.place(1, at(0, -300));
                play(&mut game, &[(1, parry_going(N))]);
                // `drop_to` places slot 0, for a grab at the next step: slot 1 takes its place.
                drop_to(&mut game, flank, 0, -px(16));
                let grab = body(&game, 0).pos;
                game.place(0, at(0, 0));
                game.place(1, grab);
                while game.step() < contact {
                    if game.step() + 1 == contact {
                        let (gap, h) = if from_the_platform {
                            (-60, outwards)
                        } else {
                            (50, inwards(flank))
                        };
                        strike_next_from(&mut game, above_ledge(flank, gap, 96), h);
                    }
                    play(&mut game, &[(1, go(outwards))]);
                    if game.step() < contact {
                        assert_eq!(view(&game, 1).ledge_since, 101, "{what}");
                    }
                }
                assert_outcome(&game, contact, from_the_platform, &what);
            }
        }
    }
}

// Rollback au milieu de la fenêtre (spec 006, critère 16), le cas en ligne : la direction de l'adversaire arrive en
// retard. Coup au dernier pas de la fenêtre (113), direction qui retourne le joueur à ce seul pas.
// État sauvé au milieu de la fenêtre (105) ou juste avant le contact (112), suite jouée avec une
// direction fausse, puis état rechargé et vraies entrées : pas après pas, l'état et la somme de la
// partie jouée d'une traite. Un cas paré (dos tourné, puis vers l'attaquant), un cas touché de dos.
#[test]
fn a_mispredicted_direction_in_the_window_is_corrected_by_the_rollback() {
    const CONTACT: u32 = 113;
    for side in [L, R] {
        for parried in [true, false] {
            let what = std::format!("{side:?}, parried {parried}");
            // Slot 1 stands on the side `side` of slot 0: `side` turns its back to it.
            let (right, wrong) = if parried {
                (other(side), side)
            } else {
                (side, other(side))
            };
            // One step; the wrong direction held from `wrong_from` to the contact, or the right one
            // at the contact only.
            let play_on = |game: &mut LastStand, wrong_from: Option<u32>| {
                let step = game.step() + 1;
                let h = match wrong_from {
                    Some(from) if (from..=CONTACT).contains(&step) => wrong,
                    None if step == CONTACT => right,
                    _ => N,
                };
                let defender = if step == 100 { parry_going(h) } else { go(h) };
                let attacker = if step + 6 == CONTACT {
                    strike(Vertical::None)
                } else {
                    idle()
                };
                play(game, &[(0, attacker), (1, defender)]);
            };
            let mut game = duel(2, 26);
            idle_until(&mut game, 90);
            game.players[0].body.facing = facing(side);
            game.place(1, at(if side == L { -50 } else { 50 }, 0));
            game.players[1].body.facing = facing(wrong);
            // `straight[k]`: the state k steps after `first`, played in one go.
            let first = game.step();
            let mut straight = vec![game.clone()];
            while game.step() < 150 {
                play_on(&mut game, None);
                straight.push(game.clone());
            }
            let after = |step: u32| usize::try_from(step - first).unwrap();
            assert_outcome(&straight[after(CONTACT)], CONTACT, parried, &what);

            for saved_after in [105, 112] {
                let saved = &straight[after(saved_after)];
                assert_eq!(view(saved, 1).action, ContenderAction::Parry, "{what}");
                for wrong_from in [saved_after + 1, CONTACT] {
                    for wrong_until in [CONTACT, CONTACT + 1, 130] {
                        let mut game = saved.clone();
                        while game.step() < wrong_until {
                            play_on(&mut game, Some(wrong_from));
                            if game.step() == CONTACT && wrong_from == CONTACT {
                                assert_outcome(&game, CONTACT, !parried, &what);
                            }
                        }
                        assert_ne!(game, straight[after(wrong_until)], "{what}");
                        game.clone_from(saved);
                        for expected in &straight[after(saved_after) + 1..] {
                            play_on(&mut game, None);
                            assert_eq!(game, *expected, "{what} {saved_after} {wrong_from}");
                            assert_eq!(game.checksum(), expected.checksum(), "{what}");
                        }
                    }
                }
            }
        }
    }
}
