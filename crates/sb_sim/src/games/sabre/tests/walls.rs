//! Tests de la tâche 2 de la spec 009 (critère 5, Hugo, 20/12, série 2, n° 1 et 2, et 21/12,
//! question 8) : les murs du Sabre se rapprochent. Combat à partir du pas 25 ; sans touche, 1 800
//! pas de combat sans touche à la fin du pas 1 824, les murs avancent aux pas 1 825 à 2 424,
//! symétriquement (P), jusqu'à 400 px entre leurs faces ; une touche les arrête là où ils sont et
//! remet le compte à 0 ; ils repartent après 600 pas de combat (10 s) sans nouvelle touche, depuis
//! la place atteinte (les 1 800 pas ne valent que pour le premier départ) ; une nouvelle manche
//! les remet à leur place de départ. Un mur qui rejoint un joueur le pousse (P).

use super::*;
use crate::player::BODY_WIDTH;

/// Inner faces of the walls at the start.
const LEFT_START: i32 = 16 * PX;
const RIGHT_START: i32 = 1296 * PX;
/// Travel of each wall, 440 px, in units.
const TRAVEL: i32 = 440 * PX;
/// First step of advance when nobody is ever touched: fighting from step 25, 1 800 steps.
const FIRST_MOVE: u32 = 25 + 1800;
/// Last step of advance when nobody is ever touched.
const LAST_MOVE: u32 = FIRST_MOVE + 599;

/// Inner faces of the walls after `n` steps of advance, as the rule says: rounded down from
/// `440 px × n / 600`.
fn faces(n: i32) -> (i32, i32) {
    let offset = TRAVEL * n / 600;
    (LEFT_START + offset, RIGHT_START - offset)
}

fn walls(game: &Sabre) -> WallsView {
    game.walls_view()
}

/// (left, right) of the walls after the last step.
fn at(game: &Sabre) -> (i32, i32) {
    let w = walls(game);
    (w.left, w.right)
}

// Départ à 30 s : le compte ne court qu'en combat (rien pendant le neutre des pas 1 à 24) ; au pas
// 1 824, le 1 800e pas de combat sans touche, les murs n'ont pas bougé ; ils avancent au pas 1 825.
// Les solides du duel suivent les murs.
#[test]
fn walls_start_after_30_s_of_fight_without_a_touch() {
    let mut game = Sabre::new(2, 3);
    idle_until(&mut game, 25);
    assert_eq!(
        walls(&game).quiet_steps,
        0,
        "the neutral phase does not count"
    );
    idle_until(&mut game, FIRST_MOVE);
    let w = walls(&game);
    assert_eq!((w.quiet_steps, w.advance_steps), (1800, 0));
    assert_eq!(at(&game), (LEFT_START, RIGHT_START));
    assert_eq!((w.prev_left, w.prev_right), (LEFT_START, RIGHT_START));
    game.advance(&[idle(); 2]);
    let w = walls(&game);
    assert_eq!(w.advance_steps, 1);
    assert_eq!(at(&game), faces(1));
    assert_eq!((w.prev_left, w.prev_right), (LEFT_START, RIGHT_START));
    assert!(w.left > LEFT_START && w.right < RIGHT_START);
    let solids = game.solids();
    assert_eq!(solids[0].max.x, w.left);
    assert_eq!(solids[1].min.x, w.right);
    assert_eq!(
        solids[0].min.x, 0,
        "the wall reaches from the side of the arena"
    );
    assert_eq!(solids[1].max.x, 1312 * PX);
    assert_eq!(
        &solids[2..],
        &game.arena().solids[2..],
        "ceiling and floor stay"
    );
}

// Avance régulière et arrêt à 400 px : à chaque pas des pas 1 825 à 2 424, chaque mur avance de
// 187 ou 188 unités (440 px en 600 pas, sans dérive), les deux du même écart, sans jamais
// dépasser 400 px de large ; au pas 2 424, faces à 456 et 856 px, exactement 400 px ; ensuite
// plus rien ne bouge, jusqu'à la fin du chrono (mort subite au pas 2 724, personne n'ayant été
// touché).
#[test]
fn walls_advance_steadily_and_stop_at_400_px() {
    let mut game = Sabre::new(2, 3);
    idle_until(&mut game, FIRST_MOVE);
    for t in FIRST_MOVE..=LAST_MOVE {
        let before = at(&game);
        game.advance(&[idle(); 2]);
        let w = walls(&game);
        let n = i32::try_from(t - FIRST_MOVE + 1).unwrap();
        assert_eq!(i32::from(w.advance_steps), n, "step {t}");
        assert_eq!((w.left, w.right), faces(n), "step {t}");
        assert_eq!((w.prev_left, w.prev_right), before, "step {t}");
        let d = w.left - before.0;
        assert!(d == 187 || d == 188, "step {t}: {d}");
        assert_eq!(before.1 - w.right, d, "step {t}: symmetric");
        assert!(w.right - w.left >= 400 * PX, "step {t}");
    }
    assert_eq!(at(&game), (456 * PX, 856 * PX));
    for t in LAST_MOVE + 1..=2800 {
        game.advance(&[idle(); 2]);
        let w = walls(&game);
        assert_eq!(
            (w.prev_left, w.left, w.prev_right, w.right),
            (456 * PX, 456 * PX, 856 * PX, 856 * PX),
            "step {t}"
        );
        assert_eq!((w.advance_steps, w.quiet_steps), (600, 1800));
    }
    assert!(game.match_view().sudden_death, "a tie on the clock");
}

/// A duel where the attacker `a` touches the defender at step `t` (attack pressed at `t - 9`,
/// both placed close in the middle of the floor at step `t - 9`, between two steps); the game
/// after step `t`.
fn touch_at(game: &mut Sabre, a: usize, t: u32) {
    idle_until(game, t - 9);
    close_in(game, a, NEAR);
    script(
        game,
        t + 1,
        [idle(); 2],
        &[(t - 9, pair(a, attack(), idle()))],
    );
    assert_eq!(game.fighter_view(1 - a).hit_at, t, "{a}: touched at {t}");
}

// Arrêt sur touche et compte qui repart : les murs ont avancé aux pas 1 825 à 1 900 (76 pas,
// celui de la touche compris : ils avancent avant les coups) ; la touche du pas 1 900 remet le
// compte à 0 et les murs restent où ils sont, pendant l'arrêt sur image et ensuite ; le compte
// repart au pas 1 905, le premier pas de combat, et vaut `t - 1 904` après le pas `t`.
#[test]
fn a_touch_stops_the_walls_where_they_are_and_the_count_starts_again() {
    for a in 0..2 {
        let mut game = Sabre::new(2, 3);
        touch_at(&mut game, a, 1900);
        let w = walls(&game);
        assert_eq!((w.advance_steps, w.quiet_steps), (76, 0), "{a}");
        let stopped = faces(76);
        assert_eq!(at(&game), stopped);
        // Quiet steps count from 1 905; 600 of them at the end of step 2 504, the walls move at
        // 2 505 (spec 009 question 8): stopped until then.
        for t in 1901..=2504_u32 {
            game.advance(&[idle(); 2]);
            let w = walls(&game);
            assert_eq!((w.left, w.right), stopped, "{a} step {t}");
            assert_eq!((w.prev_left, w.prev_right), stopped, "{a} step {t}");
            let quiet = t.saturating_sub(1904);
            assert_eq!(u32::from(w.quiet_steps), quiet, "{a} step {t}");
        }
        assert_eq!(walls(&game).quiet_steps, 600, "{a}");
        game.advance(&[idle(); 2]);
        let w = walls(&game);
        assert_eq!(
            w.advance_steps, 77,
            "{a}: from the place reached, no step back"
        );
        assert_eq!((w.prev_left, w.prev_right), stopped, "{a}");
        assert_eq!((w.left, w.right), faces(77), "{a}");
    }
}

/// Plays idle steps until the walls move or `limit` steps have passed; the step of the move.
fn until_walls_move(game: &mut Sabre, limit: u32) -> u32 {
    let before = walls(game).advance_steps;
    for _ in 0..limit {
        game.advance(&[idle(); 2]);
        if walls(game).advance_steps != before {
            return game.step();
        }
    }
    panic!("the walls did not move in {limit} steps");
}

// Le cas qui motive la règle (Hugo, 21/12, question 8) : une touche au pas 900, les murs n'ont
// jamais bougé ; le compte repart au pas 905, les murs partent au pas 1 505 (600 pas sans
// touche), et non à 2 705 (30 s) : ils ont fini d'avancer au pas 2 104, avant la fin du chrono.
#[test]
fn a_touch_at_900_lets_the_walls_start_at_1500() {
    for a in 0..2 {
        let mut game = Sabre::new(2, 3);
        touch_at(&mut game, a, 900);
        assert_eq!(walls(&game).advance_steps, 0, "{a}");
        assert_eq!(until_walls_move(&mut game, 1000), 1505, "{a}");
        assert_eq!(at(&game), faces(1), "{a}");
        idle_until(&mut game, 2105);
        let w = walls(&game);
        assert_eq!(
            (w.advance_steps, w.left, w.right),
            (600, 456 * PX, 856 * PX)
        );
        assert_eq!(
            walls(&game).quiet_steps,
            600 + (2104 - 1504),
            "{a}: the count goes on while the walls move"
        );
    }
}

// Une touche pendant la reprise arrête de nouveau les murs : première touche au pas 1 900 (76 pas
// d'avance), reprise au pas 2 505, nouvelle touche au pas 2 600 (la réponse de l'invincible,
// 172 pas d'avance au pas de la touche) ; les murs ne bougent plus pendant 600 pas sans touche,
// puis repartent de 172.
#[test]
fn a_touch_while_the_walls_start_again_stops_them_again() {
    for a in 0..2 {
        let d = 1 - a;
        let mut game = Sabre::new(2, 3);
        touch_at(&mut game, a, 1900);
        script(
            &mut game,
            2601,
            [idle(); 2],
            &[(2591, pair(d, attack(), idle()))],
        );
        assert_eq!(game.fighter_view(a).hit_at, 2600, "{a}");
        let w = walls(&game);
        assert_eq!((w.advance_steps, w.quiet_steps), (172, 0), "{a}");
        let stopped = faces(172);
        assert_eq!(at(&game), stopped);
        let mut steps = 0;
        loop {
            game.advance(&[idle(); 2]);
            if walls(&game).advance_steps != 172 {
                break;
            }
            assert_eq!(at(&game), stopped, "{a}");
            steps += 1;
            assert!(steps < 700, "{a}: the walls never moved");
        }
        let w = walls(&game);
        assert_eq!(w.advance_steps, 173, "{a}");
        assert_eq!((w.prev_left, w.prev_right), stopped, "{a}");
        assert_eq!(
            steps,
            4 + 600,
            "{a}: stop on the image, then 600 quiet steps"
        );
    }
}

// Mort subite : une touche du camp adverse au pas 2 400 (égalité, une touche chacun) arrête les
// murs à 76 pas d'avance ; le chrono finit à l'égalité avant la reprise (pas 2 740 environ), les
// murs repartent en mort subite après 600 pas sans touche, au pas 3 005, et vont à 400 px.
#[test]
fn the_walls_start_again_in_sudden_death_after_600_steps() {
    for a in 0..2 {
        let d = 1 - a;
        let mut game = Sabre::new(2, 3);
        touch_at(&mut game, a, 1900);
        script(
            &mut game,
            2401,
            [idle(); 2],
            &[(2391, pair(d, attack(), idle()))],
        );
        assert_eq!(game.fighter_view(a).hit_at, 2400, "{a}");
        assert!(!game.match_view().sudden_death);
        idle_until(&mut game, 3005);
        assert!(game.match_view().sudden_death, "{a}: a tie on the clock");
        let w = walls(&game);
        assert_eq!(w.quiet_steps, 600, "{a}");
        let advanced = w.advance_steps;
        assert!(advanced > 0 && advanced < 600, "{a}: {advanced}");
        game.advance(&[idle(); 2]);
        assert_eq!(walls(&game).advance_steps, advanced + 1, "{a}");
        idle_until(&mut game, 3005 + 600 - u32::from(advanced));
        assert_eq!(at(&game), (456 * PX, 856 * PX), "{a}");
    }
}

// Redépart après 10 s sans nouvelle touche : touche au pas 1 900 (murs arrêtés à 76 pas), puis
// l'invincible répond et touche au pas 1 959 : une touche chacun, égalité, donc mort subite à la
// fin du chrono (pas 2 732, avec les deux arrêts sur image) ; le compte repart au pas 1 964, les
// murs repartent au pas 2 564 (600 pas de combat plus tard) d'où ils s'étaient arrêtés, au même
// rythme, et s'arrêtent à 400 px au pas 3 087 (524 pas de plus), en mort subite.
#[test]
fn stopped_walls_start_again_after_10_s_without_a_new_touch() {
    for a in 0..2 {
        let d = 1 - a;
        let mut game = Sabre::new(2, 3);
        touch_at(&mut game, a, 1900);
        // The touched one, invincible, attacks and loses its invincibility; its hit lands at 1959.
        script(
            &mut game,
            1960,
            [idle(); 2],
            &[(1950, pair(d, attack(), idle()))],
        );
        assert_eq!(game.fighter_view(a).hit_at, 1959, "{a}");
        assert_eq!(walls(&game).advance_steps, 76);
        idle_until(&mut game, 2564);
        assert!(
            !game.match_view().sudden_death,
            "{a}: before the end of the clock"
        );
        let w = walls(&game);
        assert_eq!((w.advance_steps, w.quiet_steps), (76, 600), "{a}");
        assert_eq!(at(&game), faces(76));
        game.advance(&[idle(); 2]);
        assert_eq!(walls(&game).advance_steps, 77, "{a}: moving again at 2564");
        assert_eq!(at(&game), faces(77));
        idle_until(&mut game, 3087);
        assert!(game.match_view().sudden_death, "{a}: one touch each");
        assert_eq!(walls(&game).advance_steps, 599);
        game.advance(&[idle(); 2]);
        assert_eq!(walls(&game).advance_steps, 600);
        assert_eq!(at(&game), (456 * PX, 856 * PX));
        game.advance(&[idle(); 2]);
        assert_eq!(at(&game), (456 * PX, 856 * PX), "{a}: stopped");
    }
}

// Fin à 45 s : une touche au pas 100 donne un meneur ; les murs avancent aux pas 705 à 1 304 (600
// pas sans touche) et sont à 400 px bien avant le dernier pas du chrono (2 728 : 2 700 pas de
// combat et l'arrêt sur image) ; au pas 2 729, la manche est comptée, les joueurs et les murs
// reviennent à leur place, sans interpolation des murs, et le compte repart de 0 avec le seuil
// de 1 800 pas du premier départ.
#[test]
fn the_round_ends_at_45_s_and_brings_the_walls_back() {
    for a in 0..2 {
        let mut game = Sabre::new(2, 3);
        touch_at(&mut game, a, 100);
        idle_until(&mut game, 705);
        assert_eq!(walls(&game).advance_steps, 0, "{a}");
        game.advance(&[idle(); 2]);
        assert_eq!(walls(&game).advance_steps, 1, "{a}: moving at 705");
        idle_until(&mut game, 2729);
        assert_eq!(at(&game), (456 * PX, 856 * PX), "{a}");
        assert_eq!(game.match_view().round_steps_left, 0);
        assert_eq!(game.match_view().round, 1);
        assert_eq!(at(&game), (456 * PX, 856 * PX), "{a}");
        game.advance(&[idle(); 2]);
        let m = game.match_view();
        let winner = u8::try_from(a).unwrap();
        assert_eq!(
            (m.round, m.phase, m.last_round_winner),
            (2, MatchPhase::Neutral, winner)
        );
        let w = walls(&game);
        assert_eq!(
            w,
            WallsView {
                prev_left: LEFT_START,
                prev_right: RIGHT_START,
                left: LEFT_START,
                right: RIGHT_START,
                quiet_steps: 0,
                advance_steps: 0,
            },
            "{a}"
        );
        assert_eq!(game.solids().as_slice(), game.arena().solids);
    }
}

// Un mur pousse le joueur qu'il rejoint (P, question 5 bis), et c'est le cas des places de
// départ : à 400 px de large, chaque mur tombe pile sur un départ (x = 456 et 856). Les joueurs qui
// ne bougent pas sont poussés vers le centre, un pas après l'autre, la boîte toujours contre la
// face du mur, toujours au sol, avec une interpolation qui suit (`prev_pos` avant la poussée) ; au
// pas 2 424, les pieds sont à 14 px des faces (470 et 842 px). Le joueur poussé garde le contrôle :
// il saute.
#[test]
fn a_wall_pushes_a_fighter_it_reaches() {
    let half = BODY_WIDTH / 2;
    let mut game = Sabre::new(2, 3);
    idle_until(&mut game, FIRST_MOVE);
    let mut pushed = [0u32; 2];
    for t in FIRST_MOVE..=LAST_MOVE {
        game.advance(&[idle(); 2]);
        let (left, right) = at(&game);
        for (slot, count) in pushed.iter_mut().enumerate() {
            let p = body(&game, slot);
            let b = p.body_box();
            assert!(b.min.x >= left && b.max.x <= right, "{slot} step {t}");
            assert!(p.on_ground, "{slot} step {t}");
            if p.pos != p.prev_pos {
                *count += 1;
                let face = if slot == 0 { b.min.x } else { b.max.x };
                assert_eq!(face, if slot == 0 { left } else { right }, "{slot} {t}");
            }
        }
    }
    assert!(pushed.iter().all(|&n| n > 0), "{pushed:?}");
    assert_eq!(body(&game, 0).pos.x, 456 * PX + half);
    assert_eq!(body(&game, 1).pos.x, 856 * PX - half);
    // Pushed, it still jumps.
    game.advance(&[with_jump(N, PRESS), idle()]);
    assert!(body(&game, 0).vel.y < 0, "it jumps");
}

// Un joueur qui court vers un mur qui avance : le kit l'arrête contre le mur du pas précédent,
// puis le mur le pousse ; il ne passe jamais dans le mur, sa vitesse vers le mur retombe à 0.
#[test]
fn a_fighter_running_into_a_moving_wall_never_enters_it() {
    let mut game = Sabre::new(2, 3);
    idle_until(&mut game, FIRST_MOVE);
    for t in FIRST_MOVE..=FIRST_MOVE + 200 {
        game.advance(&[go(L, Vertical::None), go(R, Vertical::None)]);
        let (left, right) = at(&game);
        assert!(body(&game, 0).body_box().min.x >= left, "step {t}");
        assert!(body(&game, 1).body_box().max.x <= right, "step {t}");
    }
    assert_eq!(body(&game, 0).body_box().min.x, at(&game).0);
    assert_eq!(body(&game, 1).body_box().max.x, at(&game).1);
}

// Un mur arrête la glissade du choc, à sa place du moment.
#[test]
fn a_moved_wall_stops_the_clash_slide() {
    let mut game = Sabre::new(2, 3);
    idle_until(&mut game, 2400);
    let (left, _) = at(&game);
    // Slot 0 faces right 60 px from the left wall, slot 1 faces it: both attack at step 2400.
    game.place(
        0,
        Vec2 {
            x: left + 60 * PX,
            y: FLOOR,
        },
    );
    game.place(
        1,
        Vec2 {
            x: left + 120 * PX,
            y: FLOOR,
        },
    );
    game.advance(&[attack(); 2]);
    idle_until(&mut game, 2410);
    assert_eq!(game.fighter_view(0).clashed_at, 2409);
    idle_until(&mut game, 2421);
    let p = body(&game, 0);
    assert_eq!(p.body_box().min.x, at(&game).0, "stopped against the wall");
    assert_eq!(game.fighters[0].recoil_left, 0);
}

// Un mur qui arrive pile au contact d'un joueur, sans le chevaucher, le touche dès la fin du pas
// (contacts relus) : en l'air, un saut au pas suivant est un saut mural, pas un double saut.
#[test]
fn a_wall_that_just_reaches_a_fighter_touches_it() {
    let half = BODY_WIDTH / 2;
    let mut game = Sabre::new(2, 3);
    idle_until(&mut game, FIRST_MOVE + 100);
    let n = walls(&game).advance_steps;
    let (now, _) = wall_faces(SabreArenaId::Flat, n);
    let (next, _) = wall_faces(SabreArenaId::Flat, n + 1);
    assert!(next > now);
    // In the air, at rest, exactly `next - now` units from the wall.
    game.place(
        0,
        Vec2 {
            x: now + (next - now) + half,
            y: FLOOR - 100 * PX,
        },
    );
    assert!(!body(&game, 0).wall_left);
    game.advance(&[idle(); 2]);
    let p = body(&game, 0);
    assert_eq!(at(&game).0, next);
    assert_eq!(p.body_box().min.x, next, "exactly in contact, not pushed");
    assert!(p.wall_left && !p.on_ground, "the wall touches it");
    game.advance(&[with_jump(N, PRESS), idle()]);
    let p = body(&game, 0);
    // 8 at the wall jump, 7 at the end of its step.
    assert_eq!(p.wall_jump_left, WALL_JUMP_STEPS - 1, "a wall jump");
    assert!(p.vel.x > 0 && p.vel.y < 0);
    assert_eq!(p.facing, Facing::Right);
}

// Seule une touche arrête les murs : une parade réussie (pas 1 900) et un choc (pas 1 959) pendant
// leur avance ne remettent pas le compte à 0, les murs avancent d'un pas à chacun des pas 1 891 à
// 1 970.
#[test]
fn a_parry_or_a_clash_does_not_stop_the_walls() {
    for a in 0..2 {
        let d = 1 - a;
        let mut game = Sabre::new(2, 3);
        idle_until(&mut game, 1891);
        close_in(&mut game, a, NEAR);
        for t in 1891..=1970_u32 {
            let inputs = match t {
                1891 => pair(a, attack(), idle()),
                1897 => pair(a, idle(), parry(HIGH)),
                1950 => [attack(); 2],
                _ => [idle(); 2],
            };
            game.advance(&inputs);
            let w = walls(&game);
            assert_eq!(u32::from(w.advance_steps), t - 1824, "{a} step {t}");
            assert_eq!(w.quiet_steps, 1800, "{a} step {t}");
        }
        assert_eq!(game.fighter_view(d).parried_at, 1900, "{a}: parried");
        assert_eq!(game.fighter_view(a).clashed_at, 1959, "{a}: clash");
        assert_eq!(signals(&game, a).3, 3);
        assert_eq!(signals(&game, d).3, 3);
    }
}

/// Movement inputs drawn from `rng`, with no attack and no parry, so that nobody is touched and
/// the walls go to the end: runs, jumps, dashes, slides.
fn wander(rng: &mut Rng, last: [StepInput; 2]) -> [StepInput; 2] {
    let mut next = last;
    for input in &mut next {
        input.jump.pressed = false;
        input.defense = Button::default();
        if rng.below(15) == 0 {
            input.direction.horizontal = [N, L, R][rng.below(3) as usize];
        }
        if rng.below(30) == 0 {
            input.direction.vertical = VERTICALS[rng.below(3) as usize];
        }
        if rng.below(10) == 0 {
            let down = !input.jump.held;
            input.jump = Button {
                pressed: down,
                held: down,
            };
        }
        if rng.below(50) == 0 {
            input.defense = PRESS;
        }
    }
    next
}

/// The inputs of `wander` from `seed`, one per step, for `steps` steps.
fn wandering(seed: u64, steps: u32) -> Vec<[StepInput; 2]> {
    let mut rng = Rng::from_seed(seed);
    let mut last = [idle(); 2];
    (0..steps)
        .map(|_| {
            last = wander(&mut rng, last);
            last
        })
        .collect()
}

/// Plays `inputs` from a new game of seed 11; checksum after each step.
fn play_from_start(inputs: &[[StepInput; 2]]) -> (Sabre, Vec<u64>) {
    let mut game = Sabre::new(2, 11);
    let sums = inputs
        .iter()
        .map(|step| {
            game.advance(step);
            game.checksum()
        })
        .collect();
    (game, sums)
}

// Déterminisme et rollback : même graine et mêmes entrées, deux exécutions donnent les mêmes
// sommes pas après pas, à travers l'avance des murs et leurs poussées. Rollback pendant l'avance
// (sauvegarde après le pas 2 000) : autre branche de 60 pas, où une touche arrête les murs,
// restauration, reprise à l'identique.
#[test]
fn moving_walls_are_deterministic_and_survive_a_rollback() {
    let inputs = wandering(42, 2600);
    let (first, sums) = play_from_start(&inputs);
    let (second, sums_again) = play_from_start(&inputs);
    assert_eq!(sums, sums_again);
    assert_eq!(first, second);
    assert_eq!(
        walls(&first).advance_steps,
        600,
        "the walls went to the end"
    );

    let mut game = Sabre::new(2, 11);
    for step in &inputs[..2000] {
        game.advance(step);
    }
    let w = walls(&game);
    assert!(w.advance_steps > 0 && w.advance_steps < 600, "{w:?}");
    let saved = game.clone();
    // Another branch: fresh bodies close to each other, and a touch that stops the walls.
    for slot in 0..2 {
        game.fighters[slot].body = start_body(slot, game.step(), SabreArenaId::Flat);
        game.fighters[slot].dash_rest_left = 0;
    }
    close_in(&mut game, 0, NEAR);
    game.advance(&[attack(), idle()]);
    for _ in 0..59 {
        game.advance(&[idle(); 2]);
    }
    assert_eq!(
        walls(&game).quiet_steps,
        60 - 10 - 4,
        "a touch in the other branch"
    );
    game = saved;
    let rest: Vec<u64> = inputs[2000..]
        .iter()
        .map(|step| {
            game.advance(step);
            game.checksum()
        })
        .collect();
    assert_eq!(rest, sums[2000..]);
    assert_eq!(game, first);
}

// Rollback pendant la reprise (Hugo, 21/12, question 8) : touche au pas 900, les murs repartent au
// pas 1 505 ; sauvegarde après le pas 1 800 (en route, `touched_in_round` à vrai), autre branche
// où une nouvelle touche les arrête, restauration, reprise à l'identique ; deux exécutions des
// mêmes entrées donnent les mêmes sommes.
#[test]
fn the_resumed_walls_are_deterministic_and_survive_a_rollback() {
    let run = || {
        let mut game = Sabre::new(2, 5);
        touch_at(&mut game, 0, 900);
        game
    };
    let mut game = run();
    let mut again = run();
    assert_eq!(game, again);
    idle_until(&mut game, 1801);
    idle_until(&mut again, 1801);
    let saved = game.clone();
    let w = walls(&saved);
    assert!(w.advance_steps > 0 && w.advance_steps < 600, "{w:?}");
    let rest = |game: &mut Sabre| -> Vec<u64> {
        (0..400)
            .map(|_| {
                game.advance(&[idle(); 2]);
                game.checksum()
            })
            .collect()
    };
    let expected = rest(&mut again);
    // Another branch: a touch stops the walls.
    close_in(&mut game, 1, NEAR);
    game.advance(&[idle(), attack()]);
    for _ in 0..30 {
        game.advance(&[idle(); 2]);
    }
    assert!(walls(&game).quiet_steps < 30, "a touch in the other branch");
    game = saved;
    assert_eq!(rest(&mut game), expected);
    assert_eq!(game, again);
    assert_eq!(walls(&game).advance_steps, 600);
}

// Spec 016, critères 7 et 10 : Les Corniches avec les murs mobiles, par le vrai jeu.
#[test]
fn the_ledges_with_moving_walls_never_hold_a_body_in_a_solid() {
    let mut on_a_ledge = 0u32;
    for seed in 0..200 {
        let mut game = Sabre::in_arena(2, 11, SabreArenaId::Ledges);
        let mut again = game.clone();
        for input in wandering(seed, 2600) {
            game.advance(&input);
            again.advance(&input);
            assert_eq!(game.checksum(), again.checksum(), "seed {seed}");
            let frame = game.arena().frame;
            let advance = walls(&game).advance_steps;
            for slot in 0..2 {
                let p = &game.fighters[slot].body;
                let b = p.body_box();
                for solid in game.solids().iter().chain(game.inner_solids()) {
                    assert!(!b.overlaps(solid), "seed {seed}, step {}", game.step());
                }
                assert!(
                    b.min.x >= frame.min.x
                        && b.max.x <= frame.max.x
                        && b.min.y >= frame.min.y
                        && b.max.y <= frame.max.y
                );
                on_a_ledge +=
                    u32::from(p.on_ground && p.pos.y == 440 * PX && (1..=272).contains(&advance));
            }
            // Nobody stays stuck: from here, a fixed script brings each one to the floor.
            if game.step().is_multiple_of(130) {
                let mut probe = game.clone();
                let mut floored = [false; 2];
                for t in 0..180 {
                    let h = if t < 90 { R } else { L };
                    probe.advance(&[go(h, Vertical::None); 2]);
                    for (slot, done) in floored.iter_mut().enumerate() {
                        let p = &probe.fighters[slot].body;
                        *done |= p.on_ground && p.pos.y == SABRE_FLOOR_TOP_PX * PX;
                    }
                }
                assert_eq!(floored, [true; 2], "seed {seed}, step {}", game.step());
            }
        }
        assert_eq!(walls(&game).advance_steps, 600, "seed {seed}");
    }
    std::println!("steps on a ledge while the walls close in: {on_a_ledge}");
    assert!(on_a_ledge > 0);
}
