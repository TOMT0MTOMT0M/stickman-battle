use super::*;
use crate::skeleton::{Anim, skeleton};

/// Vues construites à la main : le pont ne lit que ces champs (ADR 0009).
fn fighter() -> FighterView {
    FighterView {
        action: FighterAction::Neutral,
        action_since: 0,
        touches_left: 3,
        rounds_won: 0,
        hit_at: 0,
        parried_at: 0,
        clashed_at: 0,
        dash_rest_left: 0,
        dash_cooldown_max: 60,
        invincible_left: 0,
    }
}

fn doing(action: FighterAction) -> FighterView {
    FighterView {
        action,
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
fn every_action_gives_a_blade_the_hand_can_hold() {
    let actions = [
        FighterAction::Neutral,
        FighterAction::Preparation,
        FighterAction::Active,
        FighterAction::Recovery,
        FighterAction::Parry,
        FighterAction::ParryMissed,
        FighterAction::Stunned,
    ];
    for right in [true, false] {
        for air in [false, true] {
            for action in actions {
                let f = doing(action);
                let mut sk = body(right);
                let shoulders = [sk.arms[0][0], sk.arms[1][0]];
                let b = arm(&mut sk, right, &f, air, 200, None);
                // Les épaules ne bougent pas ; les mains sont à portée du bras ; la lame part de
                // la main proche.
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

#[test]
fn the_left_side_is_the_mirror_of_the_right_side() {
    for action in [
        FighterAction::Neutral,
        FighterAction::Active,
        FighterAction::Stunned,
    ] {
        let f = doing(action);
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
fn a_preparation_reads_differently_from_a_guard() {
    let guard = blade_of(&fighter(), 0);
    let prep = blade_of(&doing(FighterAction::Preparation), 109);
    // Lame en arrière, pointe en l'air, par-dessus l'épaule.
    assert!(direction(&prep).x < -0.5 && direction(&prep).y < -0.3);
    assert!(direction(&guard).x > 0.5 && direction(&guard).y < -0.5);
    assert!(prep.tip.x < prep.hilt.x);
}

#[test]
fn a_preparation_eases_in_from_the_guard_then_stays() {
    let f = doing(FighterAction::Preparation);
    let first = blade_of(&f, 100);
    let guard = blade_of(&fighter(), 100);
    assert_eq!(first, guard, "age 0 is still the guard");
    let mid = blade_of(&f, 100 + 1);
    let done = blade_of(&f, 100 + EASE_STEPS);
    assert_ne!(mid, first);
    assert_ne!(mid, done);
    assert_eq!(done, blade_of(&f, 100 + 50), "no change once eased in");
}

#[test]
fn the_strike_goes_forward_at_head_height() {
    let high = blade_of(&doing(FighterAction::Active), 0);
    let sk = body(true);
    assert!(direction(&high).x > 0.9 && high.tip.x > 40.0);
    assert!((high.tip.y - sk.head.y).abs() < 30.0, "head height");
}

#[test]
fn a_parry_holds_the_blade_vertical_in_front_of_the_body() {
    let b = blade_of(&doing(FighterAction::Parry), 0);
    assert!((b.tip.x - b.hilt.x).abs() < 1e-9 && b.tip.y < b.hilt.y);
    assert!(b.hilt.x > 10.0, "in front");
}

#[test]
fn a_stunned_fighter_drags_the_blade_low_behind_him_and_never_looks_like_a_preparation() {
    // Spec 005, critère 9 (« sonné ») puis spec 011, critère 15 : la lame traîne basse en
    // arrière (avant : pendue à la verticale, bras libre pendant).
    let b = blade_of(&doing(FighterAction::Stunned), 109);
    let d = direction(&b);
    assert!(d.x < -0.7 && d.y > 0.3, "blade low and behind: {d:?}");
    let sk0 = body(true);
    assert!(b.hilt.y > sk0.arms[1][0].y + 20.0, "hand low");
    assert!(b.hilt.x < sk0.arms[1][0].x, "hand behind the hip line");
    let mut sk = body(true);
    arm(
        &mut sk,
        true,
        &doing(FighterAction::Stunned),
        false,
        109,
        None,
    );
    // Bras libre devant, plié, sous l'épaule : pas levé comme pour une préparation.
    assert!(sk.arms[0][2].x > sk.arms[0][0].x + 5.0);
    assert!(sk.arms[0][2].y > sk.arms[0][0].y);
    // Jamais une préparation : la lame de la préparation est levée (pointe au-dessus de la main).
    let prep = blade_of(&doing(FighterAction::Preparation), 109);
    assert!(prep.tip.y < prep.hilt.y && b.tip.y > b.hilt.y);
    for age in 0..40 {
        let b = blade_of(&doing(FighterAction::Stunned), 100 + age);
        assert!(
            (direction(&b).x - direction(&prep).x).hypot(direction(&b).y - direction(&prep).y)
                > 0.5,
            "age {age}"
        );
    }
}

#[test]
fn the_stunned_blade_is_knocked_up_at_the_impact_then_drops_in_one_step() {
    // `coup-etourdi` 3 : épée arrachée (main levée devant, pointe en l'air) pendant
    // `DISARM_JERK_STEPS` pas, puis la pose sonnée. Pas de fondu : il ferait traverser le corps
    // à la lame.
    for age in 0..DISARM_JERK_STEPS {
        let b = blade_of(&doing(FighterAction::Stunned), 100 + age);
        assert!(b.tip.y < b.hilt.y - 20.0, "age {age}: knocked up");
    }
    let after = blade_of(&doing(FighterAction::Stunned), 100 + DISARM_JERK_STEPS);
    assert!(after.tip.y > after.hilt.y);
    assert_eq!(after, blade_of(&doing(FighterAction::Stunned), 100 + 29));
}

#[test]
fn the_stunned_pose_differs_from_every_other_pose() {
    let stunned_f = doing(FighterAction::Stunned);
    let key = |f: &FighterView, air: bool| {
        let mut sk = body(true);
        let b = arm(&mut sk, true, f, air, 109, None);
        (sk.arms, b)
    };
    let stunned = key(&stunned_f, false);
    for action in [
        FighterAction::Neutral,
        FighterAction::Preparation,
        FighterAction::Active,
        FighterAction::Recovery,
        FighterAction::Parry,
        FighterAction::ParryMissed,
    ] {
        let other = key(&doing(action), false);
        assert_ne!(stunned.1, other.1, "blade vs {action:?}");
        assert_ne!(stunned.0, other.0, "arms vs {action:?}");
        // La lame seule suffit à les séparer : pas seulement un bras.
        let (d, o) = (direction(&stunned.1), direction(&other.1));
        assert!(
            (d.x - o.x).hypot(d.y - o.y) > 0.3 || (stunned.1.hilt.y - other.1.hilt.y).abs() > 8.0,
            "{action:?} too close"
        );
    }
    // Poses du kit : le corps garde la pose du kit, jamais d'autre action que la sienne.
    for pose in [Pose::Idle, Pose::Run, Pose::Jump, Pose::Fall, Pose::Dash] {
        let mut sk = skeleton(&Anim {
            pose,
            right: true,
            age: 20,
            land_age: None,
            dash_forward: false,
            dash_vertical: 0,
        });
        let kit_arms = sk.arms;
        arm(&mut sk, true, &stunned_f, airborne(pose), 109, None);
        assert_ne!(sk.arms, kit_arms, "{pose:?}");
    }
}

#[test]
fn the_invincibility_blink_reads_from_the_view_only() {
    let inv = |n: u8| FighterView {
        invincible_left: n,
        ..fighter()
    };
    // 0 : jamais atténué, opacité pleine.
    assert!(!invincible_dim(&inv(0)));
    assert_eq!(blink_alpha(&inv(0)), 1.0);
    // Cadence : 3 pas plein (3 à 1, la fin), 3 atténué (6 à 4), et ainsi de suite.
    let pattern: Vec<bool> = (1..=30u8).rev().map(|n| invincible_dim(&inv(n))).collect();
    for (i, w) in pattern.chunks(3).enumerate() {
        assert!(w.iter().all(|&d| d == w[0]), "phase {i} is uniform");
        assert_eq!(w[0], i % 2 == 0, "phase {i}");
    }
    // Début et fin exacts : 30 à 28 atténués, 3 à 1 pleins ; 0 plein. Alternance stricte.
    assert!(invincible_dim(&inv(30)) && invincible_dim(&inv(28)));
    assert!(!invincible_dim(&inv(27)));
    assert!(!invincible_dim(&inv(3)) && !invincible_dim(&inv(1)));
    assert!(invincible_dim(&inv(4)) && invincible_dim(&inv(6)));
    assert_eq!(pattern.iter().filter(|&&d| d).count(), 15);
    assert_eq!(blink_alpha(&inv(30)), BLINK_DIM_ALPHA);
    const { assert!(BLINK_DIM_ALPHA > 0.0 && BLINK_DIM_ALPHA < 1.0) };
}

#[test]
fn the_invincibility_blink_makes_ten_cycles_per_second_without_any_tint() {
    // 3 pas atténué + 3 pas plein = 6 pas ; 60 pas/s / 6 = 10 cycles par seconde.
    assert_eq!(i32::from(BLINK_PHASE_STEPS) * 2 * 10, STEPS_PER_SECOND);
    let inv = |n: u8| FighterView {
        invincible_left: n,
        ..fighter()
    };
    // Sur une seconde pleine (60 pas d'invincibilité) : 10 passages plein -> atténué.
    let dim: Vec<bool> = (1..=60u8).rev().map(|n| invincible_dim(&inv(n))).collect();
    let edges = dim.windows(2).filter(|w| !w[0] && w[1]).count() + usize::from(dim[0]);
    assert_eq!(edges, 10);
    assert_eq!(dim.iter().filter(|&&d| d).count(), 30);
    // Sans teinte : le pont n'expose qu'une opacité (`blink_alpha`), jamais une couleur.
    assert_eq!(blink_alpha(&inv(60)), BLINK_DIM_ALPHA);
    assert_eq!(blink_alpha(&inv(57)), 1.0);
    // Opacité du pas atténué : 35 %, choix provisoire (spec 009, critère 12).
    assert_eq!(BLINK_DIM_ALPHA, 0.35);
}

#[test]
fn a_missed_parry_points_the_blade_at_the_ground() {
    // Spec 011, critère 14 : « en plus doux » que les 82 degrés d'avant (0,99) : 62 degrés.
    let b = blade_of(&doing(FighterAction::ParryMissed), 0);
    assert!(direction(&b).y > 0.8 && direction(&b).x > 0.3);
    let parry = blade_of(&doing(FighterAction::Parry), 0);
    assert_ne!(b, parry);
}

#[test]
fn only_an_attack_in_the_air_plunges() {
    // Spec 012 : la pose et le son du coup suivent la même règle.
    for action in [
        FighterAction::Preparation,
        FighterAction::Active,
        FighterAction::Recovery,
    ] {
        assert!(plunging(&doing(action), true));
        assert!(!plunging(&doing(action), false));
    }
    for action in [
        FighterAction::Neutral,
        FighterAction::Parry,
        FighterAction::ParryMissed,
        FighterAction::Stunned,
    ] {
        assert!(!plunging(&doing(action), true));
    }
}

#[test]
fn the_plunge_reads_the_pose_not_the_lack_of_ground() {
    let f = doing(FighterAction::Active);
    for pose in [Pose::Jump, Pose::DoubleJump, Pose::Fall, Pose::WallJump] {
        assert!(plunging(&f, airborne(pose)), "{pose:?}");
    }
    // Glissade murale et dash peuvent se faire sans sol sous les pieds : pas de plongeon.
    for pose in [
        Pose::WallSlide,
        Pose::Dash,
        Pose::Idle,
        Pose::Run,
        Pose::Slide,
    ] {
        assert!(!plunging(&f, airborne(pose)), "{pose:?}");
    }
}

#[test]
fn a_plunging_attack_holds_the_blade_down_with_both_hands_below_the_feet() {
    // Spec 011, critère 17 : la préparation tient la lame levée vers l'avant (`saut-plongeant` 4) ;
    // le coup et la récupération la tiennent le long de l'avant, pointe sous les pieds.
    for action in [FighterAction::Active, FighterAction::Recovery] {
        let mut sk = key_body(Pose::Fall, true);
        let b = arm(&mut sk, true, &doing(action), true, 200, None);
        assert_eq!(sk.arms[0][2], sk.arms[1][2], "two hands on the hilt");
        assert!((b.tip.x - b.hilt.x).abs() < 1e-9 && b.tip.y > b.hilt.y);
        assert!(
            b.tip.y > lowest_foot(&sk) + 1.0,
            "below the feet: {}",
            b.tip.y
        );
    }
    let mut sk = key_body(Pose::Fall, true);
    let b = arm(
        &mut sk,
        true,
        &doing(FighterAction::Preparation),
        true,
        200,
        None,
    );
    assert_eq!(sk.arms[0][2], sk.arms[1][2], "two hands at the apex");
    assert!(b.tip.y < b.hilt.y && b.tip.x > b.hilt.x, "raised, forward");
    // Sans attaque en l'air, ou au sol : pas de plongeon.
    for (action, air) in [
        (FighterAction::Neutral, true),
        (FighterAction::Parry, true),
        (FighterAction::Stunned, true),
        (FighterAction::Active, false),
    ] {
        let mut sk = body(true);
        arm(&mut sk, true, &doing(action), air, 200, None);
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
            // Le score reste, c'est le résultat ; ni manche ni chrono.
            assert_eq!(h.score, won);
            assert_eq!((h.round_text.as_str(), h.clock.as_str()), ("", ""));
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
        ..doing(FighterAction::Preparation)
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

// ---------------------------------------------------------------- poses refaites (spec 009, n° 74)

fn distance_to_segment(q: Px, a: Px, b: Px) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let t = (((q.x - a.x) * dx + (q.y - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (q.x - (a.x + t * dx)).hypot(q.y - (a.y + t * dy))
}

/// Plus petite distance entre la lame et le corps (tête, cou, torse, jambes), sans les bras.
fn blade_to_body(sk: &Skeleton, b: &Blade) -> f64 {
    let mut pts = vec![sk.head];
    for seg in [sk.neck, sk.torso] {
        for t in 0..=8 {
            let k = f64::from(t) / 8.0;
            pts.push(p(
                seg[0].x + (seg[1].x - seg[0].x) * k,
                seg[0].y + (seg[1].y - seg[0].y) * k,
            ));
        }
    }
    for leg in &sk.legs {
        for w in leg.windows(2) {
            for t in 0..=8 {
                let k = f64::from(t) / 8.0;
                pts.push(p(
                    w[0].x + (w[1].x - w[0].x) * k,
                    w[0].y + (w[1].y - w[0].y) * k,
                ));
            }
        }
    }
    pts.iter()
        .map(|&q| distance_to_segment(q, b.hilt, b.tip))
        .fold(f64::INFINITY, f64::min)
}

/// Le point le plus bas des jambes (y vers le bas : le plus grand y).
fn lowest_foot(sk: &Skeleton) -> f64 {
    sk.legs
        .iter()
        .flatten()
        .map(|q| q.y)
        .fold(f64::MIN, f64::max)
}

fn key_body(pose: Pose, right: bool) -> Skeleton {
    skeleton(&Anim {
        pose,
        right,
        age: 30,
        land_age: None,
        dash_forward: false,
        dash_vertical: 0,
    })
}

#[test]
fn every_blade_is_48_px_long_except_the_plunge_which_is_58() {
    let actions = [
        FighterAction::Neutral,
        FighterAction::Preparation,
        FighterAction::Active,
        FighterAction::Recovery,
        FighterAction::Parry,
        FighterAction::ParryMissed,
        FighterAction::Stunned,
    ];
    for air in [false, true] {
        for action in actions {
            let b = blade_of_air(&doing(action), air);
            let len = (b.tip.x - b.hilt.x).hypot(b.tip.y - b.hilt.y);
            // Seule exception : l'attaque en l'air (plongeant), 58 px.
            let plunging = air
                && matches!(
                    action,
                    FighterAction::Preparation | FighterAction::Active | FighterAction::Recovery
                );
            let expected = if plunging { 58.0 } else { 48.0 };
            assert!((len - expected).abs() < 1e-9, "{action:?} air={air} {len}");
        }
    }
    assert_eq!(BLADE_LENGTH, 48.0);
    assert_eq!(PLUNGE_BLADE_LENGTH, 58.0);
}

fn blade_of_air(f: &FighterView, air: bool) -> Blade {
    arm(&mut body(true), true, f, air, 300, None)
}

#[test]
fn the_strike_stays_on_the_upper_half_of_the_body_with_the_hand_below_the_shoulder_line_of_the_head()
 {
    for right in [true, false] {
        for pose in [Pose::Idle, Pose::Run] {
            let mut sk = key_body(pose, right);
            let shoulder_y = sk.arms[1][0].y;
            let head_y = sk.head.y;
            let b = arm(
                &mut sk,
                right,
                &doing(FighterAction::Active),
                false,
                300,
                None,
            );
            let sign = if right { 1.0 } else { -1.0 };
            // Hauteur de tête et de buste : ni au-dessus de la tête, ni sous la ceinture.
            for q in [b.hilt, b.tip] {
                assert!(
                    q.y > head_y - 4.0 && q.y < shoulder_y + 30.0,
                    "{pose:?} y={}",
                    q.y
                );
            }
            // La main est devant, au bout d'un bras plié : pas au-dessus de l'épaule.
            assert!(sk.arms[1][2].y >= shoulder_y, "hand not above the shoulder");
            assert!(sk.arms[1][1].y >= shoulder_y - 2.0, "elbow not raised");
            assert!((b.tip.x - b.hilt.x) * sign > 40.0, "blade forward");
            // Le bras libre ne part pas haut non plus.
            assert!(sk.arms[0][2].y >= shoulder_y - 2.0);
        }
    }
}

#[test]
fn the_plunging_blade_stays_out_of_the_body_and_ends_below_the_feet() {
    for right in [true, false] {
        for pose in [Pose::Jump, Pose::DoubleJump, Pose::Fall, Pose::WallJump] {
            for action in [
                FighterAction::Preparation,
                FighterAction::Active,
                FighterAction::Recovery,
            ] {
                let mut sk = key_body(pose, right);
                let b = arm(&mut sk, right, &doing(action), true, 300, None);
                let gap = blade_to_body(&sk, &b);
                assert!(
                    gap >= 8.0,
                    "{pose:?} {action:?} right={right}: blade {gap} px from the body"
                );
                if action == FighterAction::Preparation {
                    // Lame levée au sommet : loin du corps, pointe en l'air.
                    assert!(b.tip.y < b.hilt.y, "{pose:?}: raised at the apex");
                } else {
                    assert!(
                        b.tip.y > lowest_foot(&sk) + 2.0,
                        "{pose:?} {action:?}: tip {} not under the feet",
                        b.tip.y
                    );
                    assert!(b.tip.y > b.hilt.y);
                }
                // Les deux mains tiennent la poignée.
                assert_eq!(sk.arms[0][2], sk.arms[1][2]);
            }
        }
    }
}

#[test]
fn the_old_plunge_did_cross_the_body_and_the_new_one_does_not() {
    // Garde-fou du test précédent : le même calcul de distance voit bien une lame dans l'axe du
    // corps (les mains sous l'épaule, comme avant la spec 009).
    let sk = key_body(Pose::Fall, true);
    let x = sk.torso[0].x;
    let through = Blade {
        hilt: p(x, sk.torso[1].y + 20.0),
        tip: p(x, 30.0),
        crossguard: [p(0.0, 0.0), p(0.0, 0.0)],
    };
    assert!(blade_to_body(&sk, &through) < 8.0);
}
