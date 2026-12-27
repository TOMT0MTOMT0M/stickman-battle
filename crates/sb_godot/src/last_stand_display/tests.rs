use super::*;
use sb_sim::{
    Button, ContenderAction, LastStand, LedgeSide, MiniGame, StepInput, Strike, UNITS_PER_PIXEL,
};

const U: i32 = UNITS_PER_PIXEL;

fn contender(place: u8, eliminated_at: u32) -> ContenderView {
    ContenderView {
        eliminated_at,
        left_platform_at: 0,
        pushes: 0,
        place,
        action: ContenderAction::Neutral,
        action_since: 0,
        strike: Strike::Normal,
        held_steps: 0,
        knocked_left: 0,
        hit_at: 0,
        hit_by: 0,
        parried_at: 0,
        ledge_side: LedgeSide::None,
        ledge_since: 0,
    }
}

fn round(steps_left: u16, in_play: u8, over_at: u32, sudden_death: bool) -> RoundView {
    RoundView {
        steps_left,
        in_play,
        over_at,
        sudden_death,
        knockback_permille: 1000,
    }
}

fn platform(
    left: i32,
    right: i32,
    next_left: i32,
    next_right: i32,
    change_at: u32,
) -> PlatformView {
    PlatformView {
        prev_left: left * U,
        prev_right: right * U,
        left: left * U,
        right: right * U,
        top: 560 * U,
        bottom: 576 * U,
        next_left: next_left * U,
        next_right: next_right * U,
        change_at,
    }
}

#[test]
fn the_zoom_fits_the_frame_in_the_screen() {
    // 1 676 px de simulation à 110/96 : 1 920 px à l'écran, à un demi-pixel près.
    assert!((1676.0 * zoom() - 1920.0).abs() < 1.0);
    assert!((943.0 * zoom() - 1080.0).abs() < 1.0);
}

#[test]
fn the_camera_stays_on_the_middle_of_the_frame() {
    let frame = PxRect {
        pos: Px { x: 0.0, y: 0.0 },
        size: Px {
            x: 1676.0,
            y: 943.0,
        },
    };
    assert_eq!(camera_center(frame), Px { x: 838.0, y: 471.5 });
}

#[test]
fn the_platform_is_read_from_the_view_without_a_band_when_nothing_is_announced() {
    let shown = shown_platform(&platform(138, 1538, 138, 1538, 0), 0.5);
    assert_eq!(shown.body.pos, Px { x: 138.0, y: 560.0 });
    assert_eq!(shown.body.size, Px { x: 1400.0, y: 16.0 });
    assert!(shown.bands.is_empty());
}

#[test]
fn the_announced_band_covers_what_is_about_to_disappear_on_both_sides() {
    let shown = shown_platform(&platform(138, 1538, 238, 1438, 600), 1.0);
    assert_eq!(shown.body.size.x, 1400.0);
    assert_eq!(shown.bands.len(), 2);
    assert_eq!(shown.bands[0].pos, Px { x: 138.0, y: 560.0 });
    assert_eq!(shown.bands[0].size, Px { x: 100.0, y: 16.0 });
    assert_eq!(
        shown.bands[1].pos,
        Px {
            x: 1438.0,
            y: 560.0
        }
    );
    assert_eq!(shown.bands[1].size, Px { x: 100.0, y: 16.0 });
}

#[test]
fn the_edges_follow_the_usual_interpolation() {
    let mut p = platform(238, 1438, 238, 1438, 0);
    p.prev_left = 138 * U;
    p.prev_right = 1538 * U;
    assert_eq!(shown_platform(&p, 0.0).body.pos.x, 138.0);
    assert_eq!(shown_platform(&p, 0.5).body.pos.x, 188.0);
    assert_eq!(shown_platform(&p, 1.0).body.pos.x, 238.0);
    // Un alpha hors de [0, 1] est ramené dedans.
    assert_eq!(shown_platform(&p, 7.0).body.pos.x, 238.0);
}

#[test]
fn the_band_colour_is_the_danger_tint_at_thirty_percent() {
    assert_eq!(ANNOUNCE_COLOR, [0xFF, 0x5A, 0x1F]);
    assert!((ANNOUNCE_ALPHA - 0.3).abs() < f64::EPSILON);
}

#[test]
fn the_clock_counts_down_to_the_sudden_death() {
    assert_eq!(clock_text(4200), "1:10");
    assert_eq!(clock_text(4141), "1:10");
    assert_eq!(clock_text(4140), "1:09");
    assert_eq!(clock_text(1), "0:01");
    assert_eq!(clock_text(0), "0:00");
}

#[test]
fn the_hud_shows_the_time_before_70_seconds_and_the_sudden_death_after() {
    let cs = [contender(0, 0); 5];
    let before = hud(&round(1, 5, 0, false), &cs);
    assert_eq!(before.clock, "0:01");
    assert!(!before.sudden_death);
    assert_eq!(before.in_play, "5 joueurs en jeu");
    assert!(before.banner.is_empty() && before.ranking.is_empty());
    let after = hud(&round(0, 5, 0, true), &cs);
    assert_eq!(after.clock, "MORT SUBITE");
    assert!(after.sudden_death);
}

#[test]
fn the_sudden_death_needs_several_survivors() {
    let one = hud(&round(0, 1, 0, true), &[contender(1, 0)]);
    assert!(!one.sudden_death && one.clock == "0:00");
    assert_eq!(one.in_play, "1 joueur en jeu");
}

#[test]
fn the_ranking_is_shown_at_the_end_with_the_winner_as_banner() {
    let cs = [contender(3, 900), contender(1, 0), contender(2, 950)];
    let end = hud(&round(2000, 1, 950, false), &cs);
    assert_eq!(end.ranking, vec![(1, 1), (2, 2), (3, 0)]);
    assert_eq!(end.banner, "JOUEUR 2 GAGNE");
    assert_eq!(end.banner_slot, Some(1));
    // Une fois la manche finie, ni temps ni nombre de joueurs au-dessus du gagnant.
    assert_eq!((end.clock.as_str(), end.in_play.as_str()), ("", ""));
    // Pas de place connue : pas de gagnant inventé.
    let none = hud(&round(2000, 1, 950, false), &[contender(0, 0); 3]);
    assert_eq!(none.banner, "FIN DE MANCHE");
    assert_eq!(none.banner_slot, None);
}

#[test]
fn an_eliminated_player_is_not_drawn() {
    assert!(is_drawn(&contender(0, 0)));
    assert!(!is_drawn(&contender(4, 1)));
}

#[test]
fn the_views_of_a_real_round_give_a_platform_that_shrinks_and_an_announcement() {
    for players in [2, 3, 5, 8] {
        let mut game = LastStand::new(players, 1);
        let inputs = vec![StepInput::default(); players];
        let full = shown_platform(&game.platform_view(), 1.0).body.size.x;
        for _ in 0..545 {
            game.advance(&inputs);
        }
        // Dans l'annonce du premier palier : la bande est là, la plateforme n'a pas bougé.
        let announced = shown_platform(&game.platform_view(), 1.0);
        assert_eq!(announced.body.size.x, full, "{players} players");
        assert_eq!(announced.bands.len(), 2, "{players} players");
        assert!(announced.bands.iter().all(|b| b.size.x > 0.0));
        for _ in 0..60 {
            game.advance(&inputs);
        }
        let after = shown_platform(&game.platform_view(), 1.0);
        assert!(after.body.size.x < full, "{players} players");
        assert!(after.bands.is_empty() || game.platform_view().change_at != 0);
    }
}

// Sons qui attendent un pas confirmé : une fois, jamais avant, et rien si l'événement disparaît.
#[test]
fn a_settled_mark_plays_once_and_only_when_confirmed() {
    let mut mark = SettledMark::default();
    assert!(!mark.due(0, 500, 500), "no event");
    assert!(!mark.due(600, 541, 535), "seen, not confirmed yet");
    assert!(!mark.due(600, 545, 540));
    assert!(
        mark.due(600, 546, 541),
        "the step where it was seen is confirmed"
    );
    assert!(!mark.due(600, 580, 575), "once");
    // Prédit, puis annulé par une correction avant d'être confirmé : aucun son.
    assert!(!mark.due(1200, 1141, 1136));
    assert!(!mark.due(0, 1142, 1141));
    assert!(!mark.due(0, 1150, 1149));
    // Hors ligne tout est confirmé : tout de suite.
    assert!(mark.due(1200, 1300, u32::MAX));
}

// Un attaquant paré recule (`hit_at`) sans qu'un coup l'ait touché : pas de son de touche. Un
// vrai coup au même pas qu'une parade en garde un.
#[test]
fn a_parried_attacker_is_not_heard_as_hit() {
    let mut cs = [contender(0, 0); 3];
    assert!(!knocked_by_parry(&cs, 0), "never hit");
    cs[0].hit_at = 100;
    cs[0].hit_by = 0b010;
    assert!(!knocked_by_parry(&cs, 0), "hit by J2");
    cs[1].parried_at = 100;
    assert!(knocked_by_parry(&cs, 0), "parried by J2");
    cs[0].hit_by = 0b110;
    assert!(!knocked_by_parry(&cs, 0), "parried by J2, hit by J3");
}

// Pour le flash en ligne, une parade plus récente d'un auteur du recul vaut encore.
#[test]
fn a_later_parry_keeps_the_knockback_a_parry_knockback() {
    let mut cs = [contender(0, 0); 3];
    assert!(!knocked_by_parry_since(&cs, 0), "never hit");
    cs[0].hit_at = 100;
    cs[0].hit_by = 0b010;
    cs[1].parried_at = 90;
    assert!(
        !knocked_by_parry_since(&cs, 0),
        "hit by J2, who parried before"
    );
    cs[1].parried_at = 130;
    assert!(knocked_by_parry_since(&cs, 0), "J2 has parried again");
    assert!(
        !knocked_by_parry(&cs, 0),
        "the sound and offline rule is unchanged"
    );
    // Plusieurs auteurs au même pas : paré par J2, touché par J3, c'est une touche.
    cs[0].hit_by = 0b110;
    for parried_at in [0, 90] {
        cs[2].parried_at = parried_at;
        assert!(!knocked_by_parry_since(&cs, 0), "hit by J3: {parried_at}");
    }
    cs[2].parried_at = 100;
    assert!(knocked_by_parry_since(&cs, 0), "parried by both");
}

/// The slots that flash at each step of a scripted round, as (step, slots).
fn flashes(s: &crate::last_stand_script::Script) -> Vec<(u32, Vec<usize>)> {
    s.frames
        .iter()
        .filter_map(|f| {
            let contenders: Vec<_> = f.players.iter().map(|p| p.1).collect();
            let lit: Vec<usize> = (0..contenders.len())
                .filter(|&slot| hit_flash(&contenders, slot, f.step))
                .collect();
            (!lit.is_empty()).then_some((f.step, lit))
        })
        .collect()
}

/// Each attacker walks to its target, then they all strike at the same step. `pairs` are ranks
/// from left to right at the start; the slots in that order are returned too.
fn strikes(
    players: usize,
    pairs: &[(usize, usize)],
) -> (crate::last_stand_script::Script, Vec<usize>) {
    use crate::last_stand_script::{PRESS, Script, input};
    let mut s = Script::new(players, 1);
    let order = s.left_to_right();
    for &(a, b) in pairs {
        s.walk_to(order[a], s.x(order[b]) - 55.0);
    }
    s.wait(30);
    let press: Vec<_> = pairs
        .iter()
        .map(|&(a, _)| {
            let mut i = input(0, 0);
            i.action = PRESS;
            (order[a], i)
        })
        .collect();
    s.step(&press);
    s.wait(30);
    (s, order)
}

#[test]
fn a_hit_player_flashes_for_the_step_of_the_hit_only() {
    let (s, order) = strikes(2, &[(0, 1)]);
    let target = order[1];
    let lit = flashes(&s);
    assert_eq!(lit.len(), 1, "{lit:?}");
    assert_eq!(lit[0].1, [target]);
    let hit = s.frames.iter().find(|f| f.step == lit[0].0).expect("frame");
    assert_eq!(hit.players[target].1.hit_at, hit.step);
}

#[test]
fn several_players_hit_at_the_same_step_all_flash() {
    let (s, order) = strikes(8, &[(1, 2), (5, 6)]);
    let lit = flashes(&s);
    assert_eq!(lit.len(), 1, "{lit:?}");
    let mut slots = [order[2], order[6]];
    slots.sort_unstable();
    assert_eq!(lit[0].1, slots);
}

#[test]
fn a_parried_strike_flashes_nobody() {
    // The melee opens with a parried strike: the attacker is sent back (`hit_at`), no flash.
    let s = crate::last_stand_script::melee();
    let parry = s
        .frames
        .iter()
        .find(|f| f.players.iter().any(|p| p.1.parried_at == f.step))
        .expect("the parry");
    assert!(parry.players.iter().any(|p| p.1.hit_at == parry.step));
    let lit = flashes(&s);
    assert!(lit.iter().all(|f| f.0 != parry.step), "{lit:?}");
    // The two strikes that touch after it flash.
    assert_eq!(lit.len(), 2, "{lit:?}");
}

#[test]
fn a_player_struck_and_parrying_back_in_the_same_step_flashes() {
    let mut hit = contender(0, 0);
    let mut parrier = contender(0, 0);
    let striker = contender(0, 0);
    hit.hit_at = 50;
    hit.hit_by = 0b110;
    parrier.parried_at = 50;
    // Sent back by a parry and struck by a third player: that strike is a touch.
    assert!(hit_flash(&[hit, parrier, striker], 0, 50));
    assert!(!hit_flash(&[hit, parrier, striker], 0, 51));
    hit.hit_by = 0b010;
    assert!(!hit_flash(&[hit, parrier, striker], 0, 50));
    assert!(!hit_flash(&[hit], 3, 50), "unknown slot");
}

// L'hypothèse de `knocked_by_parry_since`, mesurée sur la simulation : l'attaquant presse la
// parade à chaque pas depuis sa frappe.
#[test]
fn no_parry_before_a_hit_is_discovered() {
    let mut game = LastStand::new(2, 1);
    let press = Button {
        pressed: true,
        held: false,
    };
    let (mut last_active, mut parry) = (0, 0);
    for _ in 0..100 {
        let input = StepInput {
            action: if game.step() == 0 {
                press
            } else {
                Button::default()
            },
            parry: if game.step() == 0 {
                Button::default()
            } else {
                press
            },
            ..StepInput::default()
        };
        game.advance(&[input, StepInput::default()]);
        match game.contender_view(0).action {
            ContenderAction::Active => last_active = game.step(),
            ContenderAction::Parry => {
                parry = game.step();
                break;
            }
            _ => {}
        }
    }
    assert!(
        last_active > 0 && parry > last_active,
        "struck then parried"
    );
    let discovered_at_most =
        sb_net::MAX_PREDICTION as u32 - 1 + crate::view::StepClock::MAX_STEPS_PER_FRAME;
    assert!(
        parry - last_active > discovered_at_most,
        "a parry {} steps after a hit, discovered up to {discovered_at_most} steps after it",
        parry - last_active
    );
}

// Spec 016, critères 12 et 20 : les sols et les bandes montrés sont ceux de la simulation, à
// chaque palier et à chaque annonce, sur chaque arène. L'arène plate n'a que sa plateforme.
#[test]
fn the_shown_floors_and_bands_are_the_ones_of_the_simulation() {
    use sb_sim::LastStandArenaId;

    for arena in LastStandArenaId::ALL {
        let mut game = LastStand::in_arena(8, 1, arena);
        let inputs = vec![StepInput::default(); 8];
        let data = arena.data();
        let mut step = 0;
        // Départ, puis chaque palier : dans son annonce et juste après.
        let mut steps = vec![0_usize];
        for change in 1..6 {
            steps.extend([change * 600 - 30, change * 600 + 1]);
        }
        for target in steps {
            while step < target {
                game.advance(&inputs);
                step += 1;
            }
            let shown = shown_floors(&game, 1.0);
            let stage = step / 600;
            let now = data.floors[stage.min(5)];
            assert_eq!(shown.len(), now.len(), "{arena:?}, step {step}");
            let announced = game.platform_view().change_at != 0;
            assert_eq!(announced, step % 600 == 570, "{arena:?}, step {step}");
            for (number, (floor, rect)) in shown.iter().zip(now).enumerate() {
                let body = floor.body;
                assert_eq!(
                    body,
                    crate::view::rect_to_px(*rect),
                    "{arena:?}, step {step}"
                );
                if !announced {
                    assert!(floor.bands.is_empty(), "{arena:?}, step {step}");
                    continue;
                }
                assert_eq!(floor.bands.len(), 2, "{arena:?}, step {step}");
                let (left, right) = (floor.bands[0], floor.bands[1]);
                assert_eq!(left.pos, body.pos);
                assert_eq!(right.pos.x + right.size.x, body.pos.x + body.size.x);
                match data.floors[stage + 1].get(number) {
                    // Entre les deux bandes : exactement ce qui reste.
                    Some(next) => {
                        let next = crate::view::rect_to_px(*next);
                        assert_eq!(left.pos.x + left.size.x, next.pos.x);
                        assert_eq!(right.pos.x, next.pos.x + next.size.x);
                    }
                    // Le toit qui disparaît : couvert en entier, sans recouvrement.
                    None => assert_eq!(left.pos.x + left.size.x, right.pos.x),
                }
            }
        }
        assert_eq!(shown_floors(&game, 1.0).len(), 1, "{arena:?}: flat at 50 s");
    }
}

// Spec 012 : ce que les lectures des sons rendent sur des vues figées par la simulation. Les vraies
// parties sont dans `host/last_stand_sound_tests.rs`.
#[test]
fn a_frozen_charge_is_not_a_charge() {
    let running = round(3000, 3, 0, false);
    let over = round(3000, 1, 160, false);
    let mut c = contender(0, 0);
    (c.action, c.action_since) = (ContenderAction::Charging, 106);
    for (held, charge, full) in [(9, 0, 0), (10, 106, 0), (35, 106, 0), (36, 106, 135)] {
        c.held_steps = held;
        let heard = (
            charge_signal(&c, &running),
            full_charge_signal(&c, &running),
        );
        assert_eq!(heard, (charge, full), "{held} steps held");
    }
    // Le numéro du cran ne suit pas le pas courant : tenue 5 s, c'est toujours le même.
    c.held_steps = 300;
    assert_eq!(full_charge_signal(&c, &running), 135);
    assert!(is_charging(&c, &running) && !is_charging(&c, &over));
    assert_eq!(charge_signal(&c, &over) + full_charge_signal(&c, &over), 0);
    c.eliminated_at = 150;
    assert!(!is_charging(&c, &running));
    assert_eq!(
        charge_signal(&c, &running) + full_charge_signal(&c, &running),
        0
    );
}

#[test]
fn only_a_hit_of_the_last_three_seconds_makes_a_ding() {
    let mut c = contender(2, 0);
    c.hit_at = 100;
    assert!(!eliminated_by_hit(&c), "still in play");
    for (at, ding) in [(100, true), (280, true), (281, false)] {
        c.eliminated_at = at;
        assert_eq!(eliminated_by_hit(&c), ding, "eliminated at {at}");
    }
    c.hit_at = 0;
    c.eliminated_at = 100;
    assert!(!eliminated_by_hit(&c), "never hit");
}
