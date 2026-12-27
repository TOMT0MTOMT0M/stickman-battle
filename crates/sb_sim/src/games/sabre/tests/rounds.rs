//! Tests de la tâche 4 de la spec 003 (critères 25 à 27) : manches, chrono, mort subite, manche
//! nulle, fin du match et classement, et le cas limite « coup qui touche au dernier pas du
//! chrono ». Numéros de pas de la convention : touche au pas 100, arrêt sur image aux pas 101 à
//! 104, manche comptée et replacement au pas 105, neutre aux pas 105 à 128, combat au pas 129 (ou
//! `Over` au pas 105) ; chrono à 0 à la fin du pas 100 avec un gagnant, manche comptée et
//! replacement au pas 101, neutre aux pas 101 à 124, combat au pas 125 (ou `Over` au pas 101).
//!
//! Dans chaque test d'un cas qui concerne les deux joueurs, échanger les deux emplacements
//! (états, positions, entrées, et le gagnant de la dernière manche) donne le résultat échangé,
//! classement compris.

use super::*;

/// Clock at the end of step 100 when the fight started at step 25: 76 fighting steps.
const CLOCK_AT_100: u16 = 2700 - 76;

fn mv(
    phase: MatchPhase,
    phase_since: u32,
    round: u8,
    round_steps_left: u16,
    sudden_death: bool,
    last_round_winner: u8,
) -> MatchView {
    MatchView {
        phase,
        phase_since,
        round,
        round_steps_left,
        sudden_death,
        last_round_winner,
    }
}

/// (touches_left, rounds_won) of both slots.
fn score(game: &Sabre) -> [(u8, u8); 2] {
    core::array::from_fn(|slot| {
        let v = game.fighter_view(slot);
        (v.touches_left, v.rounds_won)
    })
}

fn slot_u8(slot: usize) -> u8 {
    u8::try_from(slot).unwrap()
}

/// The same game with the two slots exchanged: states, positions, and the winner of the last
/// round.
fn exchanged(game: &Sabre) -> Sabre {
    let mut other = swapped(game);
    other.last_round_winner = match game.last_round_winner {
        0 => 1,
        1 => 0,
        none => none,
    };
    other
}

/// `exchanged(game)` after a replacement: the starts belong to the slots, so each body stays at
/// the start of its slot, the rest is exchanged.
fn exchanged_after_restart(game: &Sabre) -> Sabre {
    let mut other = exchanged(game);
    for (fighter, own) in other.fighters.iter_mut().zip(&game.fighters) {
        fighter.body = own.body.clone();
    }
    other
}

/// Plays `presses` from `start` (inputs of `hold` at the other steps) until `next` is the next
/// step, and the same with the slots exchanged from `start` exchanged: the second result is the
/// first one exchanged, ranking included. Returns the first one.
fn assert_exchanged(
    start: &Sabre,
    next: u32,
    hold: [StepInput; 2],
    presses: &[(u32, [StepInput; 2])],
) -> Sabre {
    let mut game = start.clone();
    script(&mut game, next, hold, presses);
    let mut other = exchanged(start);
    let presses: Vec<(u32, [StepInput; 2])> = presses
        .iter()
        .map(|&(at, inputs)| (at, swap_inputs(inputs)))
        .collect();
    script(&mut other, next, swap_inputs(hold), &presses);
    assert_eq!(other, exchanged(&game), "exchanged slots");
    let mut ranking = game.ranking();
    ranking.reverse();
    assert_eq!(other.ranking(), ranking, "exchanged ranking");
    game
}

/// A duel whose next step is 91: the attacker `a` close to the defender, with these touches
/// left and rounds won, by slot.
fn duel_with(a: usize, touches: [u8; 2], won: [u8; 2]) -> Sabre {
    let mut game = duel(a, 91, NEAR);
    for (slot, fighter) in game.fighters.iter_mut().enumerate() {
        fighter.touches_left = touches[slot];
        fighter.rounds_won = won[slot];
    }
    game
}

/// The attacker `a` of `start` (next step 91) touches the defender at step 100: attack pressed
/// at step 91, the defender stands there (no block since spec 005). Checks the exchanged slots;
/// returns the game after step 100.
fn touch_at_100(start: &Sabre, a: usize) -> Sabre {
    assert_eq!(start.step() + 1, 91);
    let game = assert_exchanged(start, 101, [idle(); 2], &[(91, pair(a, attack(), idle()))]);
    assert_eq!(game.fighter_view(1 - a).hit_at, 100);
    game
}

/// Both fighters of `start` (next step 91, slot 0 close to slot 1) touched at step 100. Since
/// spec 005 (a single guard), two live hits are always a clash: two touches at the same step can
/// no longer happen in play, and the rules that follow them (criterion 27) are checked from a
/// state set by hand: the touch of slot 0 on slot 1 at step 100, then slot 0 marked as touched
/// at the same step, and the invincibility of the touched ones given again for both (spec 005).
/// The exchanged slots give the exchanged result.
fn double_touch_at_100(start: &Sabre) -> Sabre {
    let mark = |game: &mut Sabre, slot: usize| {
        let f = &mut game.fighters[slot];
        f.touches_left = f.touches_left.saturating_sub(1);
        f.hit_at = 100;
    };
    // The end of step 100 that follows the touches: the invincibility of the touched ones.
    let mut game = touch_at_100(start, 0);
    mark(&mut game, 0);
    game.protect_touched(100);
    let mut other = touch_at_100(&exchanged(start), 1);
    mark(&mut other, 1);
    other.protect_touched(100);
    assert_eq!(other, exchanged(&game), "exchanged slots");
    game
}

/// Plays the steps `first` to `last` of a pause (hit stop, neutral or over) with wild inputs:
/// they are ignored, the state is that of a game given the empty inputs.
fn pause(game: &mut Sabre, first: u32, last: u32) {
    assert_eq!(game.step() + 1, first);
    for t in first..=last {
        let mut quiet = game.clone();
        quiet.advance(&[idle(); 2]);
        game.advance(&[wild(R), wild(L)]);
        assert_eq!(*game, quiet, "step {t}: the inputs are ignored");
    }
}

/// The fighters after a replacement at `step`: fresh bodies at their starts, neutral actions
/// since `neutral_since`, no rest after a dash, nobody invincible (spec 005 criterion 18). The
/// touches are checked by `score`.
fn assert_replaced(game: &Sabre, step: u32, neutral_since: u32) {
    for slot in 0..2 {
        assert_eq!(
            body(game, slot),
            &start_body(slot, step, SabreArenaId::Flat),
            "slot {slot}"
        );
        let v = game.fighter_view(slot);
        assert_eq!(
            (v.action, v.action_since),
            (FighterAction::Neutral, neutral_since)
        );
        assert_eq!(v.dash_rest_left, 0, "slot {slot}");
        assert_eq!(v.invincible_left, 0, "slot {slot}");
    }
}

/// After a step of `Over`: playing on only raises the step, whatever the inputs (criterion
/// 25, H). Plays `steps` steps.
fn assert_frozen(game: &mut Sabre, steps: u32) {
    let ranking = game.ranking();
    let mut expected = game.clone();
    for _ in 0..steps {
        game.advance(&[wild(R), wild(L)]);
        expected.step += 1;
        assert_eq!(*game, expected);
        assert_eq!(game.ranking(), ranking);
    }
}

/// Waits for the fight and for the end of every invincibility (spec 005 criterion 16), puts the
/// attacker `a` close to the defender and touches it: attack pressed at the next step, touch 9
/// steps later. Returns the step of the touch.
fn touch_now(game: &mut Sabre, a: usize) -> u32 {
    while game.match_view().phase != MatchPhase::Fighting
        || (0..2).any(|slot| game.fighter_view(slot).invincible_left > 0)
    {
        game.advance(&[idle(); 2]);
    }
    close_in(game, a, NEAR);
    for slot in 0..2 {
        game.player_mut(slot).facing = start_facing(slot);
    }
    game.advance(&pair(a, attack(), idle()));
    for _ in 0..9 {
        game.advance(&[idle(); 2]);
    }
    assert_eq!(game.fighter_view(1 - a).hit_at, game.step());
    game.step()
}

// ---------------------------------------------------------------------------------------------
// Critère 25 : une manche se gagne en retirant ses 3 touches à l'adversaire ; le match va au
// premier à 3 manches.

// Touche au pas 100 qui finit la manche : arrêt sur image aux pas 101 à 104 (touches à 0
// visibles, rien de compté), au pas 105 la manche est comptée, les touches reviennent à 3, le
// chrono à 2 700, `round` augmente, les joueurs sont replacés ; neutre aux pas 105 à 128, combat
// au pas 129.
#[test]
fn a_touch_that_ends_the_round_follows_the_convention() {
    for a in 0..2 {
        let d = 1 - a;
        let mut touches = [3; 2];
        touches[d] = 1;
        let mut game = touch_at_100(&duel_with(a, touches, [0; 2]), a);
        let mut expected_score = [(3, 0); 2];
        expected_score[d] = (0, 0);
        assert_eq!(score(&game), expected_score, "{a}");
        let hit_stop = mv(MatchPhase::HitStop, 101, 1, CLOCK_AT_100, false, 255);
        assert_eq!(game.match_view(), hit_stop);
        assert!(game.ranking().is_empty());

        // Last image of the hit stop: nothing counted yet, the clock does not run.
        pause(&mut game, 101, 104);
        assert_eq!(game.match_view(), hit_stop);
        assert_eq!(score(&game), expected_score);

        // Step 105: the round is counted.
        let before = game.clone();
        game.advance(&[wild(R), wild(L)]);
        let mut won = [(3, 0); 2];
        won[a] = (3, 1);
        assert_eq!(score(&game), won, "{a}");
        let neutral = mv(MatchPhase::Neutral, 105, 2, 2700, false, slot_u8(a));
        assert_eq!(game.match_view(), neutral);
        assert_replaced(&game, 105, 100);
        assert_eq!(game.fighter_view(d).hit_at, 100);
        assert!(game.ranking().is_empty());
        // The same step with the slots exchanged.
        let mut other = exchanged(&before);
        other.advance(&[wild(L), wild(R)]);
        assert_eq!(other, exchanged_after_restart(&game));

        // Neutral until step 128, fighting at step 129: the clock runs again.
        pause(&mut game, 106, 128);
        assert_eq!(game.match_view(), neutral);
        game.advance(&pair(a, attack(), idle()));
        assert_eq!(
            game.match_view(),
            mv(MatchPhase::Fighting, 129, 2, 2699, false, slot_u8(a))
        );
        assert_eq!(action_of(&game, a), (FighterAction::Preparation, 129));
    }
}

// Touche au pas 100 qui finit le match : même arrêt sur image ; au pas 105, la phase passe à
// `Over` et `ranking()` se remplit ; avant, il est vide. (H) En `Over`, rien n'est remis à neuf :
// touches, manche, chrono et corps restent ceux de la fin de la manche, et `last_round_winner`
// est le gagnant du match. Ensuite, `advance` ne fait qu'augmenter le pas.
#[test]
fn a_touch_that_ends_the_match_follows_the_convention() {
    for a in 0..2 {
        let d = 1 - a;
        let mut touches = [2; 2];
        touches[d] = 1;
        let mut won = [2; 2];
        won[d] = 1;
        let mut start = duel_with(a, touches, won);
        (start.round, start.last_round_winner) = (4, slot_u8(d));
        let mut game = touch_at_100(&start, a);
        pause(&mut game, 101, 104);
        let hit_stop = mv(MatchPhase::HitStop, 101, 4, CLOCK_AT_100, false, slot_u8(d));
        assert_eq!(game.match_view(), hit_stop);
        assert!(game.ranking().is_empty(), "{a}: empty until the end");
        let at_touch = [body(&game, 0).pos, body(&game, 1).pos];

        let before = game.clone();
        game.advance(&[wild(R), wild(L)]);
        let over = mv(MatchPhase::Over, 105, 4, CLOCK_AT_100, false, slot_u8(a));
        assert_eq!(game.match_view(), over, "{a}");
        let mut expected = [(2, 3); 2];
        expected[d] = (0, 1);
        assert_eq!(score(&game), expected);
        let ranking = if a == 0 { vec![1, 2] } else { vec![2, 1] };
        assert_eq!(game.ranking(), ranking);
        for (slot, &at) in at_touch.iter().enumerate() {
            // Nobody is replaced; nothing to interpolate.
            let p = body(&game, slot);
            assert_eq!((p.pos, p.prev_pos), (at, at));
            assert_eq!(action_of(&game, slot), (FighterAction::Neutral, 100));
        }
        let mut other = exchanged(&before);
        other.advance(&[wild(L), wild(R)]);
        assert_eq!(other, exchanged(&game));
        let mut reversed = ranking.clone();
        reversed.reverse();
        assert_eq!(other.ranking(), reversed);

        assert_frozen(&mut game, 300);
        assert_eq!(game.match_view(), over);
    }
}

// Un match entier, sans rien placer à la main que les combattants : le premier à 3 manches
// gagne, chaque manche en 3 touches ; le score, la manche et le gagnant de la dernière manche
// suivent ; le classement reste vide jusqu'à la fin.
#[test]
fn the_match_goes_to_the_first_to_3_rounds() {
    for a in 0..2 {
        let d = 1 - a;
        let mut game = fighting_at(100);
        // Rounds won by a, d, a, d, a: 3 to 2.
        let winners = [a, d, a, d, a];
        for (i, &w) in winners.iter().enumerate() {
            let round = u8::try_from(i + 1).unwrap();
            assert_eq!(game.match_view().round, round);
            for left in [2, 1, 0] {
                let at = touch_now(&mut game, w);
                assert_eq!(game.fighter_view(1 - w).touches_left, left);
                assert_eq!(game.match_view().phase, MatchPhase::HitStop);
                idle_until(&mut game, at + 5);
                assert!(game.ranking().is_empty(), "{a} round {round}");
            }
            // Step of the touch + 5: counted.
            game.advance(&[idle(); 2]);
            let won = |slot: usize| winners[..=i].iter().filter(|&&x| x == slot).count();
            for slot in 0..2 {
                assert_eq!(
                    usize::from(game.fighter_view(slot).rounds_won),
                    won(slot),
                    "{a} round {round} slot {slot}"
                );
            }
            let m = game.match_view();
            assert_eq!(m.last_round_winner, slot_u8(w));
            if i + 1 < winners.len() {
                assert_eq!((m.phase, m.round), (MatchPhase::Neutral, round + 1));
                assert!(game.ranking().is_empty());
            } else {
                assert_eq!((m.phase, m.round), (MatchPhase::Over, round));
            }
        }
        let ranking = if a == 0 { vec![1, 2] } else { vec![2, 1] };
        assert_eq!(game.ranking(), ranking);
        assert_frozen(&mut game, 60);
    }
}

// ---------------------------------------------------------------------------------------------
// Spec 005, critère 18 et cas limites « touche en mort subite ou dernière touche d'une manche » :
// la manche finit comme avant, sans invincibilité ; la manche suivante part des places de départ,
// avec le neutre de 24 pas, et personne n'est invincible. Touche au pas 100 portée par un
// attaquant qui était invincible (elle compte ; son attaque a mis fin à son invincibilité, spec
// 009 critère 3, cas limite de la spec 005) : arrêt sur image aux pas 101 à 104, manche comptée et
// replacement au pas 105, neutre aux pas 105 à 128, combat au pas 129 ; le match fini (`Over` au
// pas 105) ne laisse personne invincible non plus.
#[test]
fn a_new_round_starts_at_the_starts_with_no_invincibility() {
    for a in 0..2 {
        let d = 1 - a;
        // (touches of a, touches of d, sudden death, rounds won by a): the last touch of a
        // round, a touch in sudden death, the last touch of the match.
        for (ta, td, sudden, won_a) in [(3, 1, false, 0), (2, 2, true, 0), (3, 1, false, 2)] {
            let case = (a, ta, td, sudden, won_a);
            let mut touches = [0; 2];
            (touches[a], touches[d]) = (ta, td);
            let mut won = [0; 2];
            won[a] = won_a;
            let mut start = duel_with(a, touches, won);
            start.sudden_death = sudden;
            start.fighters[a].invincible_left = 40;
            let mut game = touch_at_100(&start, a);
            assert_eq!(
                game.fighter_view(d).hit_at,
                100,
                "{case:?}: the touch counts"
            );
            assert_eq!(
                game.fighter_view(a).invincible_left,
                0,
                "{case:?}: it attacked"
            );
            assert_eq!(game.fighter_view(d).invincible_left, 0, "{case:?}");
            pause(&mut game, 101, 105);
            let m = game.match_view();
            for slot in 0..2 {
                assert_eq!(
                    game.fighter_view(slot).invincible_left,
                    0,
                    "{case:?} {slot}"
                );
            }
            if won_a == 2 {
                assert_eq!(
                    (m.phase, m.phase_since),
                    (MatchPhase::Over, 105),
                    "{case:?}"
                );
                assert_frozen(&mut game, 10);
                continue;
            }
            assert_eq!(
                (m.phase, m.phase_since),
                (MatchPhase::Neutral, 105),
                "{case:?}"
            );
            assert_replaced(&game, 105, 100);
            pause(&mut game, 106, 128);
            game.advance(&[idle(); 2]);
            let m = game.match_view();
            assert_eq!(
                (m.phase, m.phase_since),
                (MatchPhase::Fighting, 129),
                "{case:?}"
            );
        }
    }
}

// Critère 18, début du match : les places de départ, le neutre aux pas 1 à 24, personne
// d'invincible ; puis toute la première manche gagnée aux touches sans rien placer à la main.
#[test]
fn the_match_starts_at_the_starts_with_no_invincibility() {
    let mut game = Sabre::new(2, 11);
    for t in 1..=24 {
        game.advance(&[wild(R), wild(L)]);
        assert_eq!(game.match_view().phase, MatchPhase::Neutral, "step {t}");
        for slot in 0..2 {
            assert_eq!(
                body(&game, slot),
                &start_body(slot, 0, SabreArenaId::Flat),
                "step {t} slot {slot}"
            );
            assert_eq!(game.fighter_view(slot).invincible_left, 0);
        }
    }
    for _ in 0..3 {
        touch_now(&mut game, 0);
    }
    while game.match_view().round == 1 {
        game.advance(&[idle(); 2]);
    }
    assert_eq!(game.match_view().phase, MatchPhase::Neutral);
    assert_replaced(&game, game.step(), game.fighter_view(1).hit_at);
}

// ---------------------------------------------------------------------------------------------
// Critère 26 : chrono de 2 700 pas, décompté seulement en combat ; à zéro, le plus de touches
// restantes gagne la manche ; à égalité, mort subite.

// Le chrono ne baisse qu'en combat : pas pendant le neutre du début (pas 1 à 24), ni pendant
// l'arrêt sur image d'une touche (pas 101 à 104) ; il reprend au pas 105 (spec 005, critère 15).
#[test]
fn the_clock_runs_in_the_fighting_phase_only() {
    let mut game = Sabre::new(2, 3);
    for t in 1..=24 {
        game.advance(&[wild(R), wild(L)]);
        assert_eq!(game.match_view().round_steps_left, 2700, "step {t}");
    }
    game.advance(&[idle(); 2]);
    assert_eq!(game.match_view().round_steps_left, 2699);
    for a in 0..2 {
        let mut game = touch_at_100(&duel(a, 91, NEAR), a);
        assert_eq!(game.match_view().round_steps_left, CLOCK_AT_100);
        for t in 101..=104 {
            game.advance(&[wild(R), wild(L)]);
            assert_eq!(game.match_view().round_steps_left, CLOCK_AT_100, "step {t}");
        }
        game.advance(&[idle(); 2]);
        assert_eq!(game.match_view().round_steps_left, CLOCK_AT_100 - 1);
    }
}

/// A fight whose clock reaches 0 at the end of step 100; next step 95. The fighters stand at
/// their starts, 400 px apart.
fn clock_ends_at_100(touches: [u8; 2], won: [u8; 2]) -> Sabre {
    let mut game = fighting_at(95);
    game.round_steps_left = 6;
    for (slot, fighter) in game.fighters.iter_mut().enumerate() {
        fighter.touches_left = touches[slot];
        fighter.rounds_won = won[slot];
    }
    game
}

// Fin du chrono avec un gagnant, exemple de la convention : le chrono passe à 0 à la fin du pas
// 100, la manche n'est pas encore comptée ; au pas 101, sans arrêt sur image, elle est comptée et
// les joueurs replacés ; neutre aux pas 101 à 124 ; combat au pas 125. (H) L'attaque en cours
// est annulée au pas 101, comme par une touche. Le combat dure jusqu'au pas 100 compris : une
// attaque pressée au pas 100 part.
#[test]
fn a_round_won_on_the_clock_follows_the_convention() {
    for w in 0..2 {
        let l = 1 - w;
        let mut touches = [3; 2];
        touches[l] = 2;
        let start = clock_ends_at_100(touches, [0; 2]);
        let mut game = assert_exchanged(
            &start,
            101,
            [idle(); 2],
            &[
                (95, pair(l, attack(), idle())),
                (100, pair(w, attack(), idle())),
            ],
        );
        // Last fighting step: the attacks run, the clock is at 0, nothing counted.
        assert_eq!(
            game.match_view(),
            mv(MatchPhase::Fighting, 25, 1, 0, false, 255)
        );
        assert_eq!(action_of(&game, l), (FighterAction::Preparation, 95));
        assert_eq!(action_of(&game, w), (FighterAction::Preparation, 100));
        assert_eq!(score(&game)[l], (2, 0));

        // Step 101: counted, replaced, attacks cancelled; the inputs are already ignored.
        let before = game.clone();
        pause(&mut game, 101, 101);
        let neutral = mv(MatchPhase::Neutral, 101, 2, 2700, false, slot_u8(w));
        assert_eq!(game.match_view(), neutral, "{w}");
        let mut won = [(3, 0); 2];
        won[w] = (3, 1);
        assert_eq!(score(&game), won);
        assert_replaced(&game, 101, 101);
        assert!(game.ranking().is_empty());
        let mut other = exchanged(&before);
        other.advance(&[wild(L), wild(R)]);
        assert_eq!(other, exchanged_after_restart(&game));

        // Neutral until step 124, fighting at step 125.
        pause(&mut game, 102, 124);
        assert_eq!(game.match_view(), neutral);
        game.advance(&pair(w, attack(), idle()));
        assert_eq!(
            game.match_view(),
            mv(MatchPhase::Fighting, 125, 2, 2699, false, slot_u8(w))
        );
        assert_eq!(action_of(&game, w), (FighterAction::Preparation, 125));
    }
}

// Fin du chrono sans rien placer à la main : une touche au pas 100, puis personne ne touche. Le
// combat reprend au pas 105 (spec 005, critère 15) avec 2 624 pas : le chrono passe à 0 à la fin
// du pas 2 728, la manche est comptée au pas 2 729, neutre jusqu'au pas 2 752, combat au pas
// 2 753.
#[test]
fn a_round_is_won_on_the_clock_after_2700_fighting_steps() {
    for a in 0..2 {
        let mut game = touch_at_100(&duel(a, 91, NEAR), a);
        idle_until(&mut game, 2728);
        assert_eq!(game.match_view().round_steps_left, 1);
        game.advance(&[idle(); 2]);
        assert_eq!(
            game.match_view(),
            mv(MatchPhase::Fighting, 105, 1, 0, false, 255)
        );
        game.advance(&[idle(); 2]);
        assert_eq!(
            game.match_view(),
            mv(MatchPhase::Neutral, 2729, 2, 2700, false, slot_u8(a))
        );
        assert_eq!(game.fighter_view(a).rounds_won, 1);
        idle_until(&mut game, 2753);
        assert_eq!(game.match_view().phase, MatchPhase::Neutral);
        game.advance(&[idle(); 2]);
        assert_eq!(
            game.match_view(),
            mv(MatchPhase::Fighting, 2753, 2, 2699, false, slot_u8(a))
        );
    }
}

// Fin du chrono qui finit le match : la phase passe à `Over` au pas 101. (H) Personne n'est
// replacé, les attaques sont annulées, le chrono reste à 0.
#[test]
fn a_round_won_on_the_clock_can_end_the_match() {
    for w in 0..2 {
        let l = 1 - w;
        let mut touches = [1; 2];
        touches[w] = 2;
        let mut won = [1; 2];
        won[w] = 2;
        let mut start = clock_ends_at_100(touches, won);
        (start.round, start.last_round_winner) = (3, slot_u8(l));
        let mut game =
            assert_exchanged(&start, 101, [idle(); 2], &[(95, pair(l, attack(), idle()))]);
        assert!(game.ranking().is_empty());
        let at_end = [body(&game, 0).pos, body(&game, 1).pos];
        let game_before = game.clone();
        game.advance(&[wild(R), wild(L)]);
        let over = mv(MatchPhase::Over, 101, 3, 0, false, slot_u8(w));
        assert_eq!(game.match_view(), over, "{w}");
        let mut expected = [(1, 1); 2];
        expected[w] = (2, 3);
        assert_eq!(score(&game), expected);
        let ranking = if w == 0 { vec![1, 2] } else { vec![2, 1] };
        assert_eq!(game.ranking(), ranking);
        for (slot, &at) in at_end.iter().enumerate() {
            let p = body(&game, slot);
            assert_eq!((p.pos, p.prev_pos), (at, at));
            assert_eq!(action_of(&game, slot), (FighterAction::Neutral, 101));
        }
        let mut other = exchanged(&game_before);
        other.advance(&[wild(L), wild(R)]);
        assert_eq!(other, exchanged(&game));
        assert_frozen(&mut game, 120);
        assert_eq!(game.match_view(), over);
    }
}

// Égalité à la fin du chrono : mort subite dès la fin du pas où le chrono passe à 0 (H : sans
// pause ni replacement), le combat continue, le chrono reste à 0 ; la prochaine touche gagne la
// manche. Sans rien placer à la main : 2 700 pas de combat, pas 25 à 2 724.
#[test]
fn a_tie_on_the_clock_starts_the_sudden_death() {
    for a in 0..2 {
        let mut game = Sabre::new(2, 11);
        idle_until(&mut game, 2724);
        assert_eq!(
            game.match_view(),
            mv(MatchPhase::Fighting, 25, 1, 1, false, 255)
        );
        game.advance(&[idle(); 2]);
        let sudden = mv(MatchPhase::Fighting, 25, 1, 0, true, 255);
        assert_eq!(game.match_view(), sudden);
        // The fight goes on: the inputs move the fighters; the clock stays at 0. Each one goes
        // towards the middle: since spec 009, task 2, the walls 400 px apart pushed both against
        // them.
        let before = game.clone();
        let inwards = if a == 0 { R } else { L };
        game.advance(&pair(a, go(inwards, Vertical::None), idle()));
        assert_eq!(game.match_view(), sudden);
        assert_ne!(body(&game, a).pos, body(&before, a).pos);
        idle_until(&mut game, 3000);
        assert_eq!(game.match_view(), sudden);
        assert_eq!(score(&game), [(3, 0); 2]);

        // The next touch wins the round, though the loser has touches left.
        let at = touch_now(&mut game, a);
        assert_eq!(game.fighter_view(1 - a).touches_left, 2);
        assert_eq!(
            game.match_view(),
            mv(MatchPhase::HitStop, at + 1, 1, 0, true, 255)
        );
        idle_until(&mut game, at + 5);
        assert_eq!(game.match_view().phase, MatchPhase::HitStop);
        game.advance(&[idle(); 2]);
        assert_eq!(
            game.match_view(),
            mv(MatchPhase::Neutral, at + 5, 2, 2700, false, slot_u8(a))
        );
        let mut won = [(3, 0); 2];
        won[a] = (3, 1);
        assert_eq!(score(&game), won);
        assert_replaced(&game, at + 5, at);
    }
}

// Une touche en mort subite au pas 100 : arrêt sur image aux pas 101 à 104, manche comptée au
// pas 105 (convention de la touche qui finit la manche), échange des emplacements.
#[test]
fn a_touch_in_sudden_death_follows_the_convention() {
    for a in 0..2 {
        let mut start = duel_with(a, [2; 2], [0; 2]);
        (start.round_steps_left, start.sudden_death) = (0, true);
        let mut game = touch_at_100(&start, a);
        assert_eq!(
            game.match_view(),
            mv(MatchPhase::HitStop, 101, 1, 0, true, 255)
        );
        pause(&mut game, 101, 104);
        assert_eq!(game.match_view().phase, MatchPhase::HitStop);
        let before = game.clone();
        game.advance(&[idle(); 2]);
        assert_eq!(
            game.match_view(),
            mv(MatchPhase::Neutral, 105, 2, 2700, false, slot_u8(a))
        );
        let mut won = [(3, 0); 2];
        won[a] = (3, 1);
        assert_eq!(score(&game), won);
        assert_replaced(&game, 105, 100);
        let mut other = exchanged(&before);
        other.advance(&[idle(); 2]);
        assert_eq!(other, exchanged_after_restart(&game));
        pause(&mut game, 106, 128);
        game.advance(&[idle(); 2]);
        assert_eq!(
            game.match_view(),
            mv(MatchPhase::Fighting, 129, 2, 2699, false, slot_u8(a))
        );
    }
}

// La mort subite ne fait pas baisser le chrono ni ne le remet à 2 700 tant que la manche dure,
// et une touche en mort subite peut finir le match.
#[test]
fn a_touch_in_sudden_death_can_end_the_match() {
    for a in 0..2 {
        let mut start = duel_with(a, [3; 2], [2; 2]);
        (start.round_steps_left, start.sudden_death, start.round) = (0, true, 5);
        let mut game = touch_at_100(&start, a);
        idle_until(&mut game, 105);
        game.advance(&[idle(); 2]);
        assert_eq!(
            game.match_view(),
            mv(MatchPhase::Over, 105, 5, 0, true, slot_u8(a))
        );
        let ranking = if a == 0 { vec![1, 2] } else { vec![2, 1] };
        assert_eq!(game.ranking(), ranking);
        assert_frozen(&mut game, 30);
    }
}

// ---------------------------------------------------------------------------------------------
// Cas limite : coup qui touche au dernier pas du chrono. La touche compte, puis le chrono est
// jugé, à la fin de l'arrêt sur image (pas 105), avec les touches d'après la touche. Une manche
// comptée replace les joueurs ; une égalité lance la mort subite sans replacement ni neutre, et le
// joueur touché est invincible (spec 005, critères 14 à 16).

/// A duel whose next step is 91, attacker `a`, with these touches left, whose clock reaches 0
/// at the end of step 100.
fn last_clock_step(a: usize, touches: [u8; 2]) -> Sabre {
    let mut game = duel_with(a, touches, [0; 2]);
    game.round_steps_left = 10;
    game
}

#[test]
fn a_touch_at_the_last_step_of_the_clock_counts_then_the_clock_is_judged() {
    for a in 0..2 {
        let d = 1 - a;
        // (touches of a, touches of d) before the touch, winner of the round (None: sudden
        // death).
        for (ta, td, winner) in [
            // The attacker leads after the touch: it wins on the clock.
            (3, 3, Some(a)),
            // The touch ends the round: counted once.
            (3, 1, Some(a)),
            // The defender still leads after the touch: it wins on the clock.
            (1, 3, Some(d)),
            // The touch makes a tie: sudden death, no round counted.
            (2, 3, None),
        ] {
            let mut touches = [0; 2];
            (touches[a], touches[d]) = (ta, td);
            let mut game = touch_at_100(&last_clock_step(a, touches), a);
            let case = (a, ta, td);
            assert_eq!(
                game.match_view(),
                mv(MatchPhase::HitStop, 101, 1, 0, false, 255),
                "{case:?}"
            );
            assert_eq!(game.fighter_view(d).touches_left, td - 1);
            // No end on the clock during the hit stop.
            pause(&mut game, 101, 104);
            assert_eq!(game.match_view().phase, MatchPhase::HitStop, "{case:?}");
            let before = game.clone();
            game.advance(&[idle(); 2]);
            let mut other = exchanged(&before);
            other.advance(&[idle(); 2]);
            match winner {
                Some(w) => {
                    assert_eq!(other, exchanged_after_restart(&game), "{case:?}");
                    assert_replaced(&game, 105, 100);
                    assert_eq!(
                        game.match_view(),
                        mv(MatchPhase::Neutral, 105, 2, 2700, false, slot_u8(w)),
                        "{case:?}"
                    );
                    let mut won = [(3, 0); 2];
                    won[w] = (3, 1);
                    assert_eq!(score(&game), won, "{case:?}");
                }
                None => {
                    // (H) The sudden death starts when the fight resumes, at step 105, with the
                    // clock at 0, nobody moved, the touched one invincible (spec 005). The
                    // touches are kept, as in a sudden death started by the clock.
                    assert_eq!(other, exchanged(&game), "{case:?}");
                    assert_eq!(
                        game.match_view(),
                        mv(MatchPhase::Fighting, 105, 1, 0, true, 255),
                        "{case:?}"
                    );
                    assert_eq!(score(&game), [(2, 0); 2]);
                    for slot in 0..2 {
                        assert_eq!(body(&game, slot), body(&before, slot), "{case:?}");
                    }
                    let invincible = |slot: usize| game.fighter_view(slot).invincible_left;
                    assert_eq!((invincible(a), invincible(d)), (0, 29));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Critère 27 : manche nulle. Deux touches au même pas qui mettent les deux joueurs à 0 touche, ou
// deux touches au même pas en mort subite : personne ne marque, `round` n'augmente pas,
// `last_round_winner` vaut 255, et la manche est rejouée (touches à 3, chrono à 2 700).

#[test]
fn two_touches_that_bring_both_to_0_are_a_drawn_round() {
    // A score of 2 to 2 stays 2 to 2: a drawn round never ends the match.
    for won in [[1, 1], [2, 2], [2, 0]] {
        let mut start = duel_with(0, [1; 2], won);
        (start.round, start.last_round_winner) = (3, 1);
        let mut game = double_touch_at_100(&start);
        assert_eq!(score(&game), [(0, won[0]), (0, won[1])]);
        pause(&mut game, 101, 104);
        assert_eq!(
            game.match_view(),
            mv(MatchPhase::HitStop, 101, 3, CLOCK_AT_100, false, 1)
        );
        let before = game.clone();
        game.advance(&[idle(); 2]);
        assert_eq!(
            game.match_view(),
            mv(MatchPhase::Neutral, 105, 3, 2700, false, 255),
            "{won:?}"
        );
        assert_eq!(score(&game), [(3, won[0]), (3, won[1])]);
        assert_replaced(&game, 105, 100);
        assert!(game.ranking().is_empty());
        let mut other = exchanged(&before);
        other.advance(&[idle(); 2]);
        assert_eq!(other, exchanged_after_restart(&game));
        pause(&mut game, 106, 128);
        game.advance(&[idle(); 2]);
        assert_eq!(
            game.match_view(),
            mv(MatchPhase::Fighting, 129, 3, 2699, false, 255)
        );
    }
}

#[test]
fn two_touches_in_sudden_death_are_a_drawn_round() {
    for touches in [[3, 3], [2, 2], [1, 1]] {
        let mut start = duel_with(0, touches, [1, 0]);
        (start.round_steps_left, start.sudden_death) = (0, true);
        (start.round, start.last_round_winner) = (2, 0);
        let mut game = double_touch_at_100(&start);
        assert_eq!(
            game.match_view(),
            mv(MatchPhase::HitStop, 101, 2, 0, true, 0)
        );
        idle_until(&mut game, 105);
        game.advance(&[idle(); 2]);
        assert_eq!(
            game.match_view(),
            mv(MatchPhase::Neutral, 105, 2, 2700, false, 255),
            "{touches:?}"
        );
        assert_eq!(score(&game), [(3, 1), (3, 0)]);
        assert_replaced(&game, 105, 100);
    }
}

// Deux touches au même pas, dont une seule met un joueur à 0 : celui qui a encore une touche a
// retiré les 3 touches de l'autre, il gagne la manche.
#[test]
fn two_touches_at_the_same_step_with_one_left_win_the_round() {
    for (touches, w) in [([2, 1], 0), ([1, 2], 1)] {
        let mut game = double_touch_at_100(&duel_with(0, touches, [0; 2]));
        idle_until(&mut game, 105);
        game.advance(&[idle(); 2]);
        assert_eq!(
            game.match_view(),
            mv(MatchPhase::Neutral, 105, 2, 2700, false, slot_u8(w))
        );
        let mut won = [(3, 0); 2];
        won[w] = (3, 1);
        assert_eq!(score(&game), won);
    }
}

// Deux touches au même pas sans que personne ne tombe à 0, hors mort subite : la manche
// continue (critère 19). Cas limite de la spec 005 : le combat reprend au pas 105 sans
// replacement et les deux joueurs sont invincibles 30 pas, aux pas 105 à 134.
#[test]
fn two_touches_that_leave_touches_do_not_end_the_round() {
    let mut game = double_touch_at_100(&duel_with(0, [3, 2], [0; 2]));
    let bodies = [body(&game, 0).clone(), body(&game, 1).clone()];
    idle_until(&mut game, 105);
    game.advance(&[idle(); 2]);
    assert_eq!(
        game.match_view(),
        mv(MatchPhase::Fighting, 105, 1, CLOCK_AT_100 - 1, false, 255)
    );
    assert_eq!(score(&game), [(2, 0), (1, 0)]);
    for (slot, at) in bodies.iter().enumerate() {
        assert_eq!(body(&game, slot).pos, at.pos, "slot {slot}");
        assert_eq!(game.fighter_view(slot).invincible_left, 29, "slot {slot}");
    }
    idle_until(&mut game, 134);
    for slot in 0..2 {
        assert_eq!(game.fighter_view(slot).invincible_left, 1, "slot {slot}");
    }
    game.advance(&[idle(); 2]);
    for slot in 0..2 {
        assert_eq!(game.fighter_view(slot).invincible_left, 0, "slot {slot}");
    }
}

// ---------------------------------------------------------------------------------------------
// Le classement : vide avant la fin, `[1, 2]` ou `[2, 1]` d'après les manches gagnées, et
// l'ordre de la somme ne bouge pas (aucun champ ajouté).

#[test]
fn the_ranking_is_read_from_the_rounds_won_at_the_end_only() {
    let mut game = fighting_at(100);
    for (won, phase, expected) in [
        ([3, 1], MatchPhase::Over, vec![1, 2]),
        ([2, 3], MatchPhase::Over, vec![2, 1]),
        ([2, 2], MatchPhase::Fighting, vec![]),
        ([3, 0], MatchPhase::Neutral, vec![]),
        ([0, 3], MatchPhase::HitStop, vec![]),
    ] {
        game.fighters[0].rounds_won = won[0];
        game.fighters[1].rounds_won = won[1];
        game.phase = phase;
        assert_eq!(game.ranking(), expected, "{won:?} {phase:?}");
    }
}
