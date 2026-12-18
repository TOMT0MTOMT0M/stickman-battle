use super::*;
use crate::skeleton::{Anim, skeleton};

/// Vues construites à la main : le pont ne lit que ces champs (ADR 0009).
fn fighter() -> FighterView {
    FighterView {
        guard: Guard::High,
        action: FighterAction::Neutral,
        action_since: 0,
        attack_level: Guard::High,
        touches_left: 3,
        rounds_won: 0,
        hit_at: 0,
        blocked_at: 0,
        parried_at: 0,
        clashed_at: 0,
        dash_rest_left: 0,
        dash_cooldown_max: 60,
    }
}

fn doing(action: FighterAction, level: Guard) -> FighterView {
    FighterView {
        action,
        attack_level: level,
        action_since: 100,
        ..fighter()
    }
}

fn body(right: bool) -> Skeleton {
    skeleton(&Anim {
        pose: Pose::Idle,
        right,
        age: 20,
        land_age: None,
        dash_forward: false,
        dash_vertical: 0,
    })
}

/// Lame d'un combattant tourné vers la droite, sol, au pas `step`.
fn blade_of(f: &FighterView, step: u32) -> Blade {
    arm(&mut body(true), true, f, false, step, None)
}

/// `arm_sabre` sur un corps qui est déjà celui de la pose clé.
fn arm(
    sk: &mut Skeleton,
    right: bool,
    f: &FighterView,
    airborne: bool,
    step: u32,
    free_hand: Option<Px>,
) -> Blade {
    let key = *sk;
    arm_sabre(sk, &key, right, f, airborne, step, free_hand)
}

fn direction(b: &Blade) -> Px {
    let (dx, dy) = (b.tip.x - b.hilt.x, b.tip.y - b.hilt.y);
    let n = dx.hypot(dy);
    p(dx / n, dy / n)
}

fn match_view(phase: MatchPhase) -> MatchView {
    MatchView {
        phase,
        phase_since: 0,
        round: 1,
        round_steps_left: 2700,
        sudden_death: false,
        last_round_winner: 255,
    }
}

#[test]
fn every_action_and_level_gives_a_blade_the_hand_can_hold() {
    let actions = [
        FighterAction::Neutral,
        FighterAction::Preparation,
        FighterAction::Active,
        FighterAction::Recovery,
        FighterAction::Parry,
        FighterAction::ParryMissed,
        FighterAction::Disarmed,
    ];
    for right in [true, false] {
        for air in [false, true] {
            for action in actions {
                for level in [Guard::High, Guard::Low] {
                    for guard in [Guard::High, Guard::Low] {
                        let f = FighterView {
                            guard,
                            ..doing(action, level)
                        };
                        let mut sk = body(right);
                        let shoulders = [sk.arms[0][0], sk.arms[1][0]];
                        let b = arm(&mut sk, right, &f, air, 200, None);
                        // Les épaules ne bougent pas ; les mains sont à portée du bras ; la lame
                        // part de la main proche.
                        for k in 0..2 {
                            assert_eq!(sk.arms[k][0], shoulders[k]);
                            let (h, s) = (sk.arms[k][2], sk.arms[k][0]);
                            assert!((h.x - s.x).hypot(h.y - s.y) <= ARM_LENGTH + 1e-6);
                        }
                        assert_eq!(b.hilt, sk.arms[1][2]);
                        let len = (b.tip.x - b.hilt.x).hypot(b.tip.y - b.hilt.y);
                        assert!(len >= BLADE_LENGTH - 1e-6, "{action:?} {len}");
                        assert!(b.tip.x.is_finite() && b.tip.y.is_finite());
                    }
                }
            }
        }
    }
}

#[test]
fn the_left_side_is_the_mirror_of_the_right_side() {
    for action in [
        FighterAction::Neutral,
        FighterAction::Active,
        FighterAction::Disarmed,
    ] {
        let f = doing(action, Guard::Low);
        let r = arm(&mut body(true), true, &f, false, 200, None);
        let l = arm(&mut body(false), false, &f, false, 200, None);
        assert!((r.tip.x + l.tip.x).abs() < 1e-9 && (r.tip.y - l.tip.y).abs() < 1e-9);
        assert!((r.hilt.x + l.hilt.x).abs() < 1e-9);
    }
}

#[test]
fn a_guard_holds_the_blade_naturally_hand_low_blade_slanted_up_and_forward() {
    // Spec 005, critères 1 et 2 : avant, la main était au-dessus de l'épaule et la lame à
    // l'horizontale à hauteur de tête (« tenu en l'air »).
    let sk = body(true);
    let b = blade_of(&fighter(), 0);
    let shoulder = sk.arms[1][0];
    assert!(b.hilt.y > shoulder.y + 5.0, "hand below the shoulder");
    assert!(b.hilt.y < sk.torso[0].y, "hand above the hip");
    let d = direction(&b);
    assert!(
        d.x > 0.4 && d.y < -0.5,
        "slanted up and toward the opponent: {d:?}"
    );
    assert!(b.tip.x > b.hilt.x && b.tip.y < b.hilt.y);
    // La pointe ne dépasse pas la tête : une garde, pas une lame brandie.
    assert!(b.tip.y > sk.head.y - skeleton::HEAD_RADIUS);
    // Longueur inchangée.
    let len = (b.tip.x - b.hilt.x).hypot(b.tip.y - b.hilt.y);
    assert!((len - BLADE_LENGTH).abs() < 1e-9);
}

#[test]
fn a_low_guard_holds_the_blade_slanted_in_front_of_the_shins() {
    let f = FighterView {
        guard: Guard::Low,
        ..fighter()
    };
    let b = blade_of(&f, 0);
    assert!(
        b.tip.x > b.hilt.x && b.tip.y > b.hilt.y + 20.0,
        "forward and down"
    );
    assert!(
        b.tip.y < 0.0 && b.tip.y > -40.0,
        "ends at shin height: {}",
        b.tip.y
    );
}

#[test]
fn a_preparation_reads_differently_from_a_guard_and_from_each_other() {
    let guard = blade_of(&fighter(), 0);
    let high = blade_of(&doing(FighterAction::Preparation, Guard::High), 109);
    let low = blade_of(&doing(FighterAction::Preparation, Guard::Low), 109);
    // Haute : lame en arrière, pointe en l'air, par-dessus l'épaule ; basse : en arrière, plus bas.
    assert!(direction(&high).x < -0.5 && direction(&high).y < -0.3);
    assert!(direction(&low).x < -0.5 && direction(&low).y > 0.0);
    assert!(high.hilt.y < low.hilt.y - 10.0);
    assert!(direction(&guard).x > 0.5 && direction(&guard).y < -0.5);
    assert!(high.tip.x < high.hilt.x && low.tip.x < low.hilt.x);
}

#[test]
fn a_preparation_eases_in_from_the_guard_then_stays() {
    let f = doing(FighterAction::Preparation, Guard::High);
    let first = blade_of(&f, 100);
    let guard = blade_of(&fighter(), 100);
    assert_eq!(first, guard, "age 0 is still the guard");
    let mid = blade_of(&f, 100 + 1);
    let done = blade_of(&f, 100 + EASE_STEPS);
    assert_ne!(mid, first);
    assert_ne!(mid, done);
    assert_eq!(done, blade_of(&f, 100 + 50), "no change once eased in");
    // Une feinte relance l'âge et change le niveau : on le voit passer d'une main à l'autre.
    let feint = FighterView {
        action_since: 110,
        attack_level: Guard::Low,
        ..f
    };
    assert_ne!(blade_of(&feint, 110), blade_of(&feint, 110 + EASE_STEPS));
}

#[test]
fn the_strike_goes_forward_at_head_height_or_low_for_a_sweep() {
    let high = blade_of(&doing(FighterAction::Active, Guard::High), 0);
    let low = blade_of(&doing(FighterAction::Active, Guard::Low), 0);
    let sk = body(true);
    assert!(direction(&high).x > 0.9 && high.tip.x > 40.0);
    assert!((high.tip.y - sk.head.y).abs() < 30.0, "head height");
    assert!(
        low.tip.y > high.tip.y + 30.0 && low.tip.x > 40.0,
        "knee height, forward"
    );
}

#[test]
fn a_parry_holds_the_blade_vertical_in_front_of_the_body() {
    let b = blade_of(&doing(FighterAction::Parry, Guard::High), 0);
    assert!((b.tip.x - b.hilt.x).abs() < 1e-9 && b.tip.y < b.hilt.y);
    assert!(b.hilt.x > 10.0, "in front");
}

#[test]
fn a_disarmed_fighter_never_looks_like_a_high_preparation() {
    let disarmed = blade_of(&doing(FighterAction::Disarmed, Guard::High), 109);
    for level in [Guard::High, Guard::Low] {
        let prep = blade_of(&doing(FighterAction::Preparation, level), 109);
        // La pointe de l'épée désarmée va vers le bas, celle d'une préparation haute vers le haut ;
        // la main est plus basse et plus en avant que celle d'une préparation.
        assert!(direction(&disarmed).y > 0.5);
        assert!(direction(&disarmed).y > direction(&prep).y + 0.3);
        assert!(disarmed.hilt.x > prep.hilt.x + 10.0);
        assert!(disarmed.tip.y > disarmed.hilt.y);
    }
    // Le bras libre part en arrière.
    let mut sk = body(true);
    arm(
        &mut sk,
        true,
        &doing(FighterAction::Disarmed, Guard::High),
        false,
        0,
        None,
    );
    assert!(sk.arms[0][2].x < sk.arms[0][0].x - 10.0);
}

#[test]
fn a_missed_parry_points_the_blade_at_the_ground() {
    let b = blade_of(&doing(FighterAction::ParryMissed, Guard::High), 0);
    assert!(direction(&b).y > 0.9);
    let parry = blade_of(&doing(FighterAction::Parry, Guard::High), 0);
    assert_ne!(b, parry);
}

#[test]
fn a_plunging_attack_holds_the_blade_down_with_both_hands_below_the_feet() {
    for action in [
        FighterAction::Preparation,
        FighterAction::Active,
        FighterAction::Recovery,
    ] {
        let mut sk = body(true);
        let b = arm(&mut sk, true, &doing(action, Guard::Low), true, 200, None);
        assert_eq!(sk.arms[0][2], sk.arms[1][2], "two hands on the hilt");
        assert!((b.tip.x - b.hilt.x).abs() < 1e-9 && b.tip.y > b.hilt.y);
        assert!(b.tip.y > 0.0, "below the feet: {}", b.tip.y);
    }
    // Sans attaque en l'air, ou au sol : pas de plongeon.
    for (action, air) in [
        (FighterAction::Neutral, true),
        (FighterAction::Parry, true),
        (FighterAction::Disarmed, true),
        (FighterAction::Active, false),
    ] {
        let mut sk = body(true);
        arm(&mut sk, true, &doing(action, Guard::High), air, 200, None);
        assert_ne!(sk.arms[0][2], sk.arms[1][2], "{action:?} air={air}");
    }
}

#[test]
fn airborne_poses_come_from_the_kit_pose_only() {
    for pose in [Pose::Jump, Pose::DoubleJump, Pose::Fall, Pose::WallJump] {
        assert!(airborne(pose), "{pose:?}");
    }
    for pose in [Pose::Idle, Pose::Run, Pose::Land, Pose::Dash, Pose::Slide] {
        assert!(!airborne(pose), "{pose:?}");
    }
}

#[test]
fn the_hit_flash_lasts_one_step_and_never_for_a_fighter_never_hit() {
    let hit = FighterView {
        hit_at: 250,
        ..fighter()
    };
    assert!(!hit_flash(&hit, 249));
    assert!(hit_flash(&hit, 250));
    assert!(!hit_flash(&hit, 251));
    assert!(!hit_flash(&fighter(), 0), "hit_at 0 means never");
}

#[test]
fn the_touch_bar_has_three_segments_and_empties_from_the_right() {
    for left in 0..=3u8 {
        let bar = touch_bar(left);
        assert_eq!(bar.len(), 3);
        let filled: Vec<bool> = bar.iter().map(|s| s.filled).collect();
        let expected: Vec<bool> = (0..3).map(|i| i < usize::from(left)).collect();
        assert_eq!(filled, expected, "{left} touches left");
    }
    // Plus de touches que de segments : jamais plus de segments.
    assert!(touch_bar(9).iter().all(|s| s.filled));
    // Centrée sur le joueur, au-dessus de la boîte debout, segments séparés.
    let bar = touch_bar(3);
    assert!((bar[0].a.x + bar[2].b.x).abs() < 1e-9);
    assert!(bar.iter().all(|s| s.a.y < -HEIGHT && s.a.y == s.b.y));
    assert!(bar[0].b.x < bar[1].a.x && bar[1].b.x < bar[2].a.x);
}

#[test]
fn the_clock_rounds_up_to_whole_seconds() {
    assert_eq!(clock_text(2700), "0:45");
    assert_eq!(clock_text(2640), "0:44");
    assert_eq!(clock_text(2641), "0:45");
    assert_eq!(clock_text(61), "0:02");
    assert_eq!(clock_text(60), "0:01");
    assert_eq!(clock_text(1), "0:01");
    assert_eq!(clock_text(0), "0:00");
    assert_eq!(clock_text(u16::MAX), "18:13");
}

#[test]
fn the_hud_shows_the_round_the_clock_and_the_score() {
    let a = FighterView {
        rounds_won: 2,
        ..fighter()
    };
    let b = FighterView {
        rounds_won: 1,
        ..fighter()
    };
    let m = MatchView {
        round: 4,
        round_steps_left: 600,
        ..match_view(MatchPhase::Fighting)
    };
    let h = hud(&m, &[a, b]);
    assert_eq!(h.score, [2, 1]);
    assert_eq!(h.round_text, "MANCHE 4");
    assert_eq!(h.clock, "0:10");
    assert!(h.banner.is_empty() && h.banner_slot.is_none());
}

#[test]
fn sudden_death_replaces_the_clock() {
    let m = MatchView {
        sudden_death: true,
        round_steps_left: 0,
        ..match_view(MatchPhase::Fighting)
    };
    assert_eq!(hud(&m, &[fighter(); 2]).clock, "MORT SUBITE");
}

#[test]
fn the_round_banner_shows_only_at_the_start_of_a_round() {
    let m = MatchView {
        round: 2,
        ..match_view(MatchPhase::Neutral)
    };
    assert_eq!(hud(&m, &[fighter(); 2]).banner, "MANCHE 2");
    // Neutre après une touche : un joueur a perdu une touche, pas de texte.
    let hurt = FighterView {
        touches_left: 2,
        ..fighter()
    };
    assert!(hud(&m, &[fighter(), hurt]).banner.is_empty());
    // Ni pendant le combat, ni pendant l'arrêt sur image.
    for phase in [MatchPhase::Fighting, MatchPhase::HitStop] {
        assert!(hud(&match_view(phase), &[fighter(); 2]).banner.is_empty());
    }
}

#[test]
fn the_end_of_the_match_names_the_winner_from_the_rounds_won() {
    for (won, winner) in [([3u8, 1], 0usize), ([0, 3], 1), ([2, 1], 0)] {
        // `last_round_winner` n'entre pas dans le résultat, quelle que soit sa valeur.
        for last in [0u8, 1, 255] {
            let m = MatchView {
                last_round_winner: last,
                ..match_view(MatchPhase::Over)
            };
            let fighters = [
                FighterView {
                    rounds_won: won[0],
                    ..fighter()
                },
                FighterView {
                    rounds_won: won[1],
                    ..fighter()
                },
            ];
            let h = hud(&m, &fighters);
            assert_eq!(h.banner, format!("JOUEUR {} GAGNE LE MATCH", winner + 1));
            assert_eq!(h.banner_slot, Some(winner));
        }
    }
    let tie = hud(&match_view(MatchPhase::Over), &[fighter(); 2]);
    assert_eq!(tie.banner, "FIN DU MATCH");
    assert_eq!(tie.banner_slot, None);
}

#[test]
fn the_touch_bar_has_as_many_segments_as_a_new_round_has_touches() {
    // Si la simulation change le nombre de touches d'une manche, ce test échoue.
    let sabre = sb_sim::Sabre::new(sb_sim::Sabre::PLAYERS, 1);
    for slot in 0..sb_sim::Sabre::PLAYERS {
        assert_eq!(
            usize::from(sabre.fighter_view(slot).touches_left),
            TOUCH_SEGMENTS
        );
    }
}

#[test]
fn a_phase_or_action_that_starts_after_the_displayed_step_does_not_underflow() {
    // `phase_since` peut valoir le pas + 1 (début du match : 1 au pas 0 ; touche au pas 100 :
    // 101 dès le pas 100). Même chose pour `action_since` : jamais de soustraction nue.
    let m = MatchView {
        phase_since: 1,
        ..match_view(MatchPhase::Neutral)
    };
    assert_eq!(hud(&m, &[fighter(); 2]).banner, "MANCHE 1");
    let f = FighterView {
        action_since: 101,
        ..doing(FighterAction::Preparation, Guard::High)
    };
    assert_eq!(
        blade_of(&f, 100),
        blade_of(&fighter(), 100),
        "age 0, not a huge age"
    );
    let hit = FighterView {
        hit_at: 101,
        ..fighter()
    };
    assert!(!hit_flash(&hit, 100));
}
