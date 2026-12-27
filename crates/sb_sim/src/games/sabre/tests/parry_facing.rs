//! Le regard pendant la fenêtre de parade (spec 005, critères 6 et 6 bis). À chaque pas de la
//! fenêtre, appui compris, une direction gauche ou droite tenue tourne le joueur de ce côté avant
//! que le coup soit jugé, au sol comme en l'air : tourner vers l'attaquant au pas même du contact
//! pare, lui tourner le dos à ce pas fait toucher. Exception : les 8 pas d'un saut mural. Parade
//! pressée au pas 100 : fenêtre aux pas 100 à 113.

use super::*;

/// Steps of the contacts tried: the press of the parry itself, inside the window, its last step.
const CONTACTS: [u32; 3] = [100, 107, 113];

/// When the defender holds the direction that turns it around.
#[derive(Clone, Copy, Debug)]
enum Turn {
    Never,
    /// At the step of the contact only.
    AtContact,
    /// At the two steps before the contact, released at the contact.
    ThenReleased,
}

/// The attacker `a` stands in the middle of the floor and its hit lands at step `contact`. The
/// defender, in reach, looks at it or shows its back (`facing_it`) until `turn` makes it hold the
/// other direction; it presses the parry at step 100, on the ground or kept in the air until the
/// contact. The game after the contact.
fn contact_after(a: usize, airborne: bool, contact: u32, facing_it: bool, turn: Turn) -> Sabre {
    let d = 1 - a;
    let towards = towards_attacker(a);
    let away = if towards == L { R } else { L };
    let turned = if facing_it { away } else { towards };
    let mut game = duel(a, 91, NEAR);
    if !facing_it {
        game.player_mut(d).facing = start_facing(a);
    }
    while game.step() < contact {
        let step = game.step() + 1;
        if airborne {
            let x = MID + ahead(a) * NEAR;
            let y = FLOOR - 40 * PX;
            game.place(d, Vec2 { x, y });
        }
        let holds = match turn {
            Turn::Never => false,
            Turn::AtContact => step == contact,
            Turn::ThenReleased => step + 2 == contact || step + 1 == contact,
        };
        let mut defender = go(if holds { turned } else { N }, Vertical::None);
        if step == 100 {
            defender.parry = PRESS;
        }
        let attacker = if step + 9 == contact {
            attack()
        } else {
            idle()
        };
        game.advance(&pair(a, attacker, defender));
    }
    assert_eq!(body(&game, d).on_ground, !airborne);
    game
}

fn assert_outcome(game: &Sabre, a: usize, contact: u32, parried: bool, what: &str) {
    let d = 1 - a;
    if parried {
        assert_eq!(signals(game, d), (0, contact, 0, 3), "{what}");
        assert_eq!(action_of(game, a), (FighterAction::Stunned, contact + 1));
    } else {
        assert_eq!(signals(game, d), (contact, 0, 0, 2), "{what}");
        assert_eq!(game.match_view().phase, MatchPhase::HitStop, "{what}");
    }
}

// Des deux côtés, au sol et en l'air, au pas de l'appui, au milieu et au dernier pas de la fenêtre :
// c'est le regard du pas du contact qui décide, direction de ce pas comprise. Dos à l'attaquant, une
// direction vers lui à ce seul pas pare ; face à lui, une direction opposée à ce seul pas fait
// toucher ; relâchée avant le contact, elle laisse le joueur tourné.
#[test]
fn the_direction_held_at_the_contact_turns_the_parry() {
    for a in 0..2 {
        for airborne in [false, true] {
            for contact in CONTACTS {
                for facing_it in [false, true] {
                    for (turn, parried) in [
                        (Turn::Never, facing_it),
                        (Turn::AtContact, !facing_it),
                        (Turn::ThenReleased, !facing_it),
                    ] {
                        let game = contact_after(a, airborne, contact, facing_it, turn);
                        let what = std::format!(
                            "attacker {a}, airborne {airborne}, contact {contact}, facing it \
                             {facing_it}, {turn:?}"
                        );
                        assert_outcome(&game, a, contact, parried, &what);
                    }
                }
            }
        }
    }
}

/// Slot 1 touches the wall `wall` in the air; at step 100 it presses Jump (a wall jump) and the
/// parry, and holds the direction of the wall from then on. The hit of slot 0, which stands
/// between the wall and slot 1 (`behind`) or on its other side, lands at step `contact`. The game
/// after the contact.
fn wall_jump_contact(wall: Horizontal, behind: bool, contact: u32) -> Sabre {
    let (out, face) = if wall == L {
        (1, SABRE_INNER_LEFT_PX * PX)
    } else {
        (-1, SABRE_INNER_RIGHT_PX * PX)
    };
    let touching = face + out * 14 * PX;
    let side = if behind { -out } else { out };
    let mut game = fighting_at(91);
    while game.step() < contact {
        let step = game.step() + 1;
        // Kept in the air: against the wall until the jump, then well away from it.
        let (x, attacker_x) = if step > 100 {
            let x = touching + out * 200 * PX;
            (x, x + side * NEAR)
        } else if behind {
            // No room between them: at the same x, the jump then moves slot 1 away.
            (touching, touching)
        } else {
            (touching, touching + side * NEAR)
        };
        let y = FLOOR - 40 * PX;
        game.place(1, Vec2 { x, y });
        game.place(
            0,
            Vec2 {
                x: attacker_x,
                y: FLOOR,
            },
        );
        game.player_mut(0).facing = if side == 1 {
            Facing::Left
        } else {
            Facing::Right
        };
        let mut defender = idle();
        if step >= 100 {
            defender = go(wall, Vertical::None);
        }
        if step == 100 {
            (defender.jump, defender.parry) = (PRESS, PRESS);
            // No jump from the ground in the way of the wall jump.
            game.player_mut(1).coyote_left = 0;
        }
        let attacker = if step + 9 == contact {
            attack()
        } else {
            idle()
        };
        game.advance(&[attacker, defender]);
        if step == 100 {
            assert_eq!(body(&game, 1).pose, Pose::WallJump, "{wall:?}");
        }
    }
    game
}

// Exception (tranché par le producteur, (P)) : pendant les 8 pas d'un saut mural (pas 100 à 107
// pour un saut au pas 100), la direction tenue vers le mur ne tourne pas le joueur : il garde le dos
// au mur. Un coup venu du côté du mur le touche, un coup venu de l'autre côté est paré. Au pas 108,
// la direction le tourne de nouveau, et les deux issues s'inversent.
#[test]
fn a_wall_jump_keeps_the_parry_turned_away_from_the_wall_for_8_steps() {
    for wall in [L, R] {
        for behind in [true, false] {
            for (contact, turned) in [(100, false), (101, false), (107, false), (108, true)] {
                let game = wall_jump_contact(wall, behind, contact);
                let what = std::format!("{wall:?}, behind {behind}, contact {contact}");
                assert_outcome(&game, 0, contact, behind == turned, &what);
            }
        }
    }
}

// Rollback au milieu de la fenêtre (spec 005, critère 6 bis), le cas en ligne : la direction de l'adversaire arrive en
// retard. Coup au dernier pas de la fenêtre (113), direction qui retourne le joueur à ce seul pas.
// État sauvé au milieu de la fenêtre (105) ou juste avant le contact (112), suite jouée avec une
// direction fausse, puis état rechargé et vraies entrées : pas après pas, l'état et la somme de la
// partie jouée d'une traite. Un cas paré (dos tourné, puis vers l'attaquant), un cas touché de dos.
#[test]
fn a_mispredicted_direction_in_the_window_is_corrected_by_the_rollback() {
    const CONTACT: u32 = 113;
    for a in 0..2 {
        let d = 1 - a;
        let towards = towards_attacker(a);
        let away = if towards == L { R } else { L };
        for parried in [true, false] {
            let what = std::format!("attacker {a}, parried {parried}");
            let (right, wrong) = if parried {
                (towards, away)
            } else {
                (away, towards)
            };
            // One step; the wrong direction held from `wrong_from` to the contact, or the right one
            // at the contact only.
            let play_on = |game: &mut Sabre, wrong_from: Option<u32>| {
                let step = game.step() + 1;
                let h = match wrong_from {
                    Some(from) if (from..=CONTACT).contains(&step) => wrong,
                    None if step == CONTACT => right,
                    _ => N,
                };
                let mut defender = go(h, Vertical::None);
                if step == 100 {
                    defender.parry = PRESS;
                }
                let attacker = if step + 9 == CONTACT {
                    attack()
                } else {
                    idle()
                };
                game.advance(&pair(a, attacker, defender));
            };
            let mut game = duel(a, 100, NEAR);
            if parried {
                game.player_mut(d).facing = start_facing(a);
            }
            // `straight[k]`: the state k steps after `first`, played in one go.
            let first = game.step();
            let mut straight = vec![game.clone()];
            while game.step() < 150 {
                play_on(&mut game, None);
                straight.push(game.clone());
            }
            let after = |step: u32| usize::try_from(step - first).unwrap();
            assert_outcome(&straight[after(CONTACT)], a, CONTACT, parried, &what);

            for saved_after in [105, 112] {
                let saved = &straight[after(saved_after)];
                assert_eq!(action_of(saved, d), (FighterAction::Parry, 100), "{what}");
                for wrong_from in [saved_after + 1, CONTACT] {
                    for wrong_until in [CONTACT, CONTACT + 1, 130] {
                        let mut game = saved.clone();
                        while game.step() < wrong_until {
                            play_on(&mut game, Some(wrong_from));
                            if game.step() == CONTACT && wrong_from == CONTACT {
                                assert_outcome(&game, a, CONTACT, !parried, &what);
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

// Rollback sur un dash-saut du pareur, lancé dans la fenêtre et appris en retard (spec 005, critère
// 6 bis, (P)) : parade au pas 100, dash-saut au pas 101, temps mort aux pas 102 à 107. État sauvé
// avant le dash, suite jouée sans lui (tout contact est paré), puis état rechargé et vraies entrées :
// pas après pas, l'état et la somme de la partie jouée d'une traite, touchée pendant le temps mort
// (102, 107), parée après (108, 113).
#[test]
fn a_dash_in_the_window_learned_late_is_corrected_by_the_rollback() {
    for a in 0..2 {
        let d = 1 - a;
        for (contact, parried) in [(102, false), (107, false), (108, true), (113, true)] {
            let what = std::format!("attacker {a}, contact {contact}");
            // One step, with the dash-jump or without it.
            let play_on = |game: &mut Sabre, dashes: bool| {
                let step = game.step() + 1;
                if step == 102 {
                    // Back in reach, still, in every branch (the dash-jump took it away).
                    close_in(game, a, NEAR);
                }
                let defender = match step {
                    100 => parry(HIGH),
                    101 if dashes => StepInput {
                        jump: PRESS,
                        ..defense(towards_attacker(a), Vertical::None)
                    },
                    _ => idle(),
                };
                let attacker = if step + 9 == contact {
                    attack()
                } else {
                    idle()
                };
                game.advance(&pair(a, attacker, defender));
            };
            let mut game = duel(a, 93, NEAR);
            // `straight[k]`: the state k steps after `first`, played in one go.
            let first = game.step();
            let mut straight = vec![game.clone()];
            while game.step() < 150 {
                play_on(&mut game, true);
                straight.push(game.clone());
            }
            let after = |step: u32| usize::try_from(step - first).unwrap();
            assert_eq!(straight[after(102)].fighter_view(d).dash_rest_left, 5);
            assert_outcome(&straight[after(contact)], a, contact, parried, &what);

            // Before the press of the parry, then inside the window.
            for saved_after in [99, 100] {
                let saved = &straight[after(saved_after)];
                for wrong_until in [101, contact, contact + 1, 130] {
                    let mut game = saved.clone();
                    while game.step() < wrong_until {
                        play_on(&mut game, false);
                        if game.step() == contact {
                            assert_outcome(&game, a, contact, true, &what);
                        }
                    }
                    assert_ne!(game, straight[after(wrong_until)], "{what}");
                    game.clone_from(saved);
                    for expected in &straight[after(saved_after) + 1..] {
                        play_on(&mut game, true);
                        assert_eq!(game, *expected, "{what} {saved_after} {wrong_until}");
                        assert_eq!(game.checksum(), expected.checksum(), "{what}");
                    }
                }
            }
        }
    }
}
