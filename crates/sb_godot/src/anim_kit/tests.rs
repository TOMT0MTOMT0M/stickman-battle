use super::*;
use crate::skeleton::{ALL_POSES, SLIDE_BOX_HEIGHT, skeleton_of_rig};
use sb_sim::FighterAction;

fn anim(pose: Pose, right: bool) -> Anim {
    Anim {
        pose,
        right,
        age: 30,
        land_age: None,
        dash_forward: true,
        dash_vertical: 0,
    }
}

fn fighter(action: FighterAction, since: u32) -> FighterView {
    FighterView {
        action,
        action_since: since,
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

fn finite(r: &Rig) -> bool {
    [
        r.hip.x,
        r.hip.y,
        r.lean,
        r.head_lean,
        r.torso_scale,
        r.neck_scale,
        r.hands[0].x,
        r.hands[0].y,
        r.hands[1].x,
        r.hands[1].y,
        r.feet[0].x,
        r.feet[0].y,
        r.feet[1].x,
        r.feet[1].y,
    ]
    .iter()
    .all(|v| v.is_finite())
}

fn key_rig(a: &Anim, kit: Kit) -> Rig {
    skeleton::pose_rig(a, &kit.body_shape())
}

#[test]
fn kits_are_named_and_cycle_in_order() {
    assert_eq!(Kit::default(), Kit::Souple);
    assert_eq!(Kit::Souple.next(), Kit::Sec);
    assert_eq!(Kit::Sec.next(), Kit::Lourd);
    assert_eq!(Kit::Lourd.next(), Kit::Souple);
    for k in Kit::ALL {
        assert_eq!(Kit::from_name(k.name()), Some(k));
    }
    assert_eq!(Kit::from_name("rapide"), None);
    assert_eq!(Kit::from_name(""), None);
}

#[test]
fn the_three_kits_share_their_key_poses() {
    // Passé l'étirement et l'écrasement, la pose clé ne dépend pas du kit.
    for pose in ALL_POSES {
        for right in [true, false] {
            let a = anim(pose, right);
            assert_eq!(key_rig(&a, Kit::Souple), key_rig(&a, Kit::Sec), "{pose:?}");
            assert_eq!(
                key_rig(&a, Kit::Souple),
                key_rig(&a, Kit::Lourd),
                "{pose:?}"
            );
        }
    }
}

#[test]
fn weights_follow_the_sheets() {
    let groups = GROUPS;
    for kit in Kit::ALL {
        for role in [Role::P, Role::S, Role::X] {
            for g in groups {
                let w0 = weight(kit, role, g, 0.0);
                // Au premier pas : porteur 80 % au moins, le reste 50 % au moins.
                let min = if role == Role::P { 0.8 } else { 0.5 };
                assert!(w0 >= min - 1e-12, "{kit:?} {role:?} {g:?}: {w0}");
                // Rôle exact : tout de suite.
                assert_eq!(weight(kit, Role::C, g, 0.0), 1.0);
                // Exactement 1 à la durée annoncée, et après.
                let steps = group_steps(kit, role, g);
                assert_eq!(weight(kit, role, g, f64::from(steps - 1)), 1.0);
                assert_eq!(weight(kit, role, g, f64::from(steps) + 5.0), 1.0);
                // Jamais NaN, jamais très loin de [0, 1.2] (dépassement léger).
                for i in 0..=80 {
                    let w = weight(kit, role, g, f64::from(i) * 0.15);
                    assert!((0.0..=1.25).contains(&w), "{kit:?} {role:?} {g:?} {w}");
                }
            }
        }
    }
}

#[test]
fn transition_lengths_match_the_sheets() {
    let longest = |kit: Kit| {
        ALL_POSES
            .iter()
            .map(|&p| transition_steps(kit, &move_roles(p)))
            .max()
            .unwrap()
    };
    assert_eq!(longest(Kit::Sec), 4);
    assert_eq!(longest(Kit::Souple), 9);
    assert_eq!(longest(Kit::Lourd), 10);
    // Les transitions les plus courtes : 2 pas au moins pour un groupe qui bouge.
    for kit in Kit::ALL {
        assert!(transition_steps(kit, &TURN_ROLES) >= 2);
    }
}

#[test]
fn a_blend_starts_between_the_poses_and_ends_exactly_on_the_target() {
    for kit in Kit::ALL {
        for from in ALL_POSES {
            for to in ALL_POSES {
                let (a, b) = (
                    key_rig(&anim(from, true), kit),
                    key_rig(&anim(to, true), kit),
                );
                let roles = move_roles(to);
                let steps = transition_steps(kit, &roles);
                // Après la durée annoncée : la pose d'arrivée, au bit près.
                let end = blend_rig(kit, &a, &b, &roles, f64::from(steps - 1));
                assert_eq!(end, b, "{kit:?} {from:?} -> {to:?}");
                let later = blend_rig(kit, &a, &b, &roles, f64::from(steps) + 40.0);
                assert_eq!(later, b);
                // Pendant : fini, et le buste (rôle porteur ou non) fait la part prévue au pas 1.
                for i in 0..=(steps * 4) {
                    let r = blend_rig(kit, &a, &b, &roles, f64::from(i) * 0.25);
                    assert!(finite(&r), "{kit:?} {from:?} -> {to:?} {i}");
                }
                let first = blend_rig(kit, &a, &b, &roles, 0.0);
                let w = weight(kit, roles[Group::Hip as usize], Group::Hip, 0.0);
                let expect = a.hip.x + (b.hip.x - a.hip.x) * w;
                assert!((first.hip.x - expect).abs() < 1e-9);
            }
        }
    }
}

#[test]
fn a_blend_never_moves_a_group_the_other_way_before_the_first_step() {
    // Le premier pas n'est jamais en retard : au moins la moitié du chemin pour la hanche.
    for kit in Kit::ALL {
        let (a, b) = (
            key_rig(&anim(Pose::Idle, true), kit),
            key_rig(&anim(Pose::Land, true), kit),
        );
        let r = blend_rig(kit, &a, &b, &move_roles(Pose::Land), 0.0);
        let done = (r.hip.y - a.hip.y) / (b.hip.y - a.hip.y);
        assert!(done >= 0.5, "{kit:?} {done}");
    }
}

/// Toutes les images d'une transition de `from` vers `to`, dessinées comme le jeu les dessine.
fn drawn_frames(kit: Kit, from: &Anim, to: &Anim) -> Vec<(Skeleton, f64)> {
    let (a, b) = (key_rig(from, kit), key_rig(to, kit));
    let roles = move_roles(to.pose);
    let shape = kit.body_shape();
    let mut out = Vec::new();
    for i in 0..=48 {
        let age = f64::from(i) * 0.25;
        let r = blend_rig(kit, &a, &b, &roles, age);
        let mut sk = skeleton_of_rig(
            &r,
            to.right,
            skeleton::squash_with(to, &shape),
            shape.squash_min,
        );
        let h = box_height(to.pose);
        fit_in_box(&mut sk, h, None);
        out.push((sk, h));
    }
    out
}

fn arms_within_limit(sk: &Skeleton, box_h: f64) -> bool {
    let half = BOX_WIDTH / 2.0 + ARM_OVERSHOOT + 1e-6;
    sk.arms.iter().flatten().all(|q| {
        q.x.abs() <= half && q.y >= -box_h - ARM_OVERSHOOT - 1e-6 && q.y <= ARM_OVERSHOOT + 1e-6
    })
}

#[test]
fn key_poses_keep_their_arms_within_six_pixels_and_need_no_guard() {
    for kit in Kit::ALL {
        for pose in ALL_POSES {
            for right in [true, false] {
                for (fwd, v) in [(true, 0), (true, -1), (true, 1), (false, -1), (false, 1)] {
                    for age in [
                        0u32, 1, 2, 3, 4, 5, 6, 8, 11, 12, 14, 16, 18, 20, 30, 60, 119,
                    ] {
                        let a = Anim {
                            dash_forward: fwd,
                            dash_vertical: v,
                            age,
                            ..anim(pose, right)
                        };
                        let r = key_rig(&a, kit);
                        let sk = skeleton_of_rig(
                            &r,
                            right,
                            skeleton::squash_with(&a, &kit.body_shape()),
                            kit.body_shape().squash_min,
                        );
                        let h = box_height(pose);
                        assert!(sk.body_inside_box(h), "{pose:?} {a:?}");
                        assert!(arms_within_limit(&sk, h), "{pose:?} {a:?}: {:?}", sk.arms);
                        // Le garde-fou ne change rien à une pose clé.
                        let mut fitted = sk;
                        fit_in_box(&mut fitted, h, None);
                        assert_eq!(fitted, sk, "{pose:?} {a:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn every_transition_stays_in_the_box() {
    for kit in Kit::ALL {
        for from in ALL_POSES {
            for to in ALL_POSES {
                for right in [true, false] {
                    let (fa, ta) = (anim(from, right), anim(to, right));
                    for (sk, h) in drawn_frames(kit, &fa, &ta) {
                        assert!(sk.body_inside_box(h), "{kit:?} {from:?} -> {to:?}");
                        assert!(arms_within_limit(&sk, h), "{kit:?} {from:?} -> {to:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn the_guard_bites_and_spares_the_blade_arm() {
    let a = anim(Pose::Idle, true);
    let mut sk = skeleton_of_rig(&key_rig(&a, Kit::Souple), true, 0.0, 1.0);
    sk.head.x = 40.0;
    sk.arms[0][2] = p(60.0, -150.0);
    sk.arms[1][2] = p(60.0, -150.0);
    let mut fitted = sk;
    fit_in_box(&mut fitted, HEIGHT, Some(1));
    assert!(fitted.head.x <= BOX_WIDTH / 2.0 - HEAD_RADIUS + 1e-9);
    assert!(arms_within_limit(
        &Skeleton {
            arms: [fitted.arms[0], fitted.arms[0]],
            ..fitted
        },
        HEIGHT
    ));
    assert_eq!(fitted.arms[1], sk.arms[1], "the blade arm is exempt");
    let mut low = skeleton_of_rig(&key_rig(&a, Kit::Souple), true, 0.0, 1.0);
    fit_in_box(&mut low, SLIDE_BOX_HEIGHT, None);
    assert!(low.body_inside_box(SLIDE_BOX_HEIGHT));
}

fn run_animator(an: &mut Animator, kit: Kit, a: &Anim, since: u32, from: f64, to: f64) -> Rig {
    let mut now = from;
    let mut out = None;
    while now <= to {
        out = Some(an.advance(now, kit, a, since + a.age, p(0.0, 0.0)));
        now += 0.25;
    }
    out.unwrap()
}

#[test]
fn the_animator_starts_on_the_key_pose_and_lands_on_the_next_one() {
    for kit in Kit::ALL {
        let mut an = Animator::default();
        let idle = Anim {
            age: 40,
            ..anim(Pose::Idle, true)
        };
        // Premier dessin : la pose clé, sans transition.
        let first = an.advance(0.0, kit, &idle, 100, p(0.0, 0.0));
        assert_eq!(first, key_rig(&idle, kit));
        // Un saut commence au pas 150 : la silhouette bouge dès le premier dessin (au moins 50 %).
        let jump = Anim {
            age: 0,
            ..anim(Pose::Jump, true)
        };
        let r0 = an.advance(10.0, kit, &jump, 150, p(0.0, 0.0));
        let (a, b) = (first, key_rig(&jump, kit));
        let done = (r0.hip.y - a.hip.y) / (b.hip.y - a.hip.y);
        assert!(done >= 0.5, "{kit:?} {done}");
        // Plus tard (étirement fini, transition finie) : exactement la pose clé du saut.
        let settled = Anim { age: 30, ..jump };
        let end = run_animator(&mut an, kit, &settled, 150, 10.25, 30.0);
        assert_eq!(end, key_rig(&settled, kit));
    }
}

#[test]
fn a_cancelled_action_does_not_leave_a_stuck_pose() {
    // Rollback : le pas affiché passe de la course au saut, puis la correction annule le saut. La
    // transition repart de ce qui est à l'écran et finit sur la course, dans la durée annoncée.
    for kit in Kit::ALL {
        let mut an = Animator::default();
        let run = Anim {
            age: 10,
            ..anim(Pose::Run, true)
        };
        an.advance(0.0, kit, &run, 100, p(0.0, 0.0));
        let jump = Anim {
            age: 0,
            ..anim(Pose::Jump, true)
        };
        let mid = an.advance(5.0, kit, &jump, 110, p(0.0, 0.0));
        assert!(finite(&mid));
        // Annulé un demi-pas plus tard : la course reprend (même `pose_since`, mais vue corrigée).
        let back = Anim {
            age: 11,
            ..anim(Pose::Run, true)
        };
        let shown_before = an.advance(5.5, kit, &back, 100 + 11, p(0.0, 0.0));
        assert!(finite(&shown_before));
        let steps = transition_steps(kit, &move_roles(Pose::Run));
        let end = an.advance(
            5.5 + f64::from(steps) + 0.5,
            kit,
            &back,
            100 + 11,
            p(0.0, 0.0),
        );
        // La pose clé de la course suit son cycle : on compare à la pose clé de l'âge courant.
        assert_eq!(end, key_rig(&back, kit));
    }
}

#[test]
fn switching_kit_mid_transition_breaks_nothing() {
    let mut an = Animator::default();
    let idle = Anim {
        age: 40,
        ..anim(Pose::Idle, true)
    };
    an.advance(0.0, Kit::Souple, &idle, 100, p(0.0, 0.0));
    let dash = Anim {
        age: 0,
        dash_forward: true,
        ..anim(Pose::Dash, true)
    };
    let mut kit = Kit::Souple;
    let mut now = 3.0;
    for i in 0..30u32 {
        if i % 2 == 0 {
            kit = kit.next();
        }
        let d = Anim { age: i, ..dash };
        let r = an.advance(now, kit, &d, 150 + i, p(0.0, 0.0));
        assert!(finite(&r), "{kit:?} {i}");
        now += 0.5;
    }
    // Une fois le kit fixé, la pose finit sur la pose clé de ce kit.
    let settled = Anim { age: 60, ..dash };
    let end = run_animator(&mut an, kit, &settled, 150, now, now + 15.0);
    assert_eq!(end, key_rig(&settled, kit));
}

#[test]
fn a_turn_keeps_the_image_on_screen_and_a_teleport_snaps() {
    let kit = Kit::Souple;
    let mut an = Animator::default();
    let run_r = Anim {
        age: 10,
        ..anim(Pose::Run, true)
    };
    let before = an.advance(0.0, kit, &run_r, 100, p(0.0, 0.0));
    // Même pose, autre sens : transition de changement de sens (la hanche reste proche de l'écran).
    let run_l = Anim {
        right: false,
        ..run_r
    };
    let r = an.advance(1.0, kit, &run_l, 100, p(0.0, 0.0));
    assert!(finite(&r));
    assert!((r.hip.x - before.hip.x).abs() < 12.0);
    // Téléportation : la pose clé tout de suite.
    let idle = Anim {
        age: 0,
        ..anim(Pose::Idle, true)
    };
    let snapped = an.advance(2.0, kit, &idle, 130, p(500.0, 0.0));
    assert_eq!(snapped, key_rig(&idle, kit));
}

#[test]
fn the_free_hand_follows_the_kit_and_lands_on_the_key() {
    for kit in Kit::ALL {
        let mut an = Animator::default();
        let guard = FreeKey {
            action: FighterAction::Neutral,
            since: 0,
            plunge: false,
        };
        let (a, b) = (p(8.0, 14.0), p(-22.0, -14.0));
        let h0 = an.advance_free_hand(0.0, kit, guard, Role::S, a);
        assert_eq!(h0, a);
        let missed = FreeKey {
            action: FighterAction::ParryMissed,
            since: 50,
            ..guard
        };
        let first = an.advance_free_hand(1.0, kit, missed, Role::S, b);
        assert!(first.x < a.x, "{kit:?}");
        let end = an.advance_free_hand(1.0 + 20.0, kit, missed, Role::S, b);
        assert_eq!(end, b);
        // Exact (coup plongeant) : tout de suite.
        let plunge = FreeKey {
            plunge: true,
            since: 60,
            ..missed
        };
        let c = p(4.0, 26.0);
        assert_eq!(an.advance_free_hand(30.0, kit, plunge, Role::C, c), c);
    }
}

#[test]
fn free_arm_roles_follow_the_sheets() {
    let f = |a| fighter(a, 10);
    assert_eq!(free_arm_role(&f(FighterAction::Neutral), false), Role::S);
    assert_eq!(free_arm_role(&f(FighterAction::Active), false), Role::X);
    assert_eq!(free_arm_role(&f(FighterAction::Parry), false), Role::S);
    assert_eq!(free_arm_role(&f(FighterAction::Active), true), Role::C);
}

#[test]
fn reactions_read_the_step_numbers_and_fade() {
    for kit in Kit::ALL {
        let mut f = fighter(FighterAction::Neutral, 0);
        assert_eq!(reaction(kit, &f, 100), 0.0);
        f.clashed_at = 100;
        assert_eq!(reaction(kit, &f, 99), 0.0, "before the clash");
        assert_eq!(reaction(kit, &f, 100), 1.0);
        assert!(reaction(kit, &f, 101) < 1.0);
        assert_eq!(
            reaction(kit, &f, 100 + kit.reaction_curve().len() as u32),
            0.0
        );
        f.clashed_at = 102;
        assert!(reaction(kit, &f, 102) == 1.0);
    }
    let r = key_rig(&anim(Pose::Idle, true), Kit::Souple);
    let pushed = with_reaction(&r, 1.0);
    assert!(pushed.lean < r.lean && pushed.head_lean < r.head_lean);
    assert_eq!(with_reaction(&r, 0.0), r);
    // Dans la boîte, même au pire du recul.
    let mut sk = skeleton_of_rig(&pushed, true, 0.0, 1.0);
    fit_in_box(&mut sk, HEIGHT, None);
    assert!(sk.body_inside_box(HEIGHT));
}

#[test]
fn squash_and_stretch_follow_the_kit() {
    let land = |age| Anim {
        land_age: Some(age),
        ..anim(Pose::Land, true)
    };
    for kit in Kit::ALL {
        let shape = kit.body_shape();
        assert_eq!(skeleton::squash_with(&land(0), &shape), 1.0);
        assert_eq!(
            skeleton::squash_with(&land(shape.squash_steps), &shape),
            0.0
        );
        let mut last = 2.0;
        for age in 0..shape.squash_steps {
            let v = skeleton::squash_with(&land(age), &shape);
            assert!(v > 0.0 && v <= last, "{kit:?} {age} {v}");
            last = v;
        }
    }
    assert!(Kit::Lourd.body_shape().squash_min < Kit::Souple.body_shape().squash_min);
    assert!(Kit::Souple.body_shape().squash_min < Kit::Sec.body_shape().squash_min);
}

#[test]
fn the_sabre_free_arm_is_limited_and_the_blade_never_depends_on_the_kit() {
    use crate::sabre_display::{airborne, arm_sabre, free_hand_key};
    let actions = [
        FighterAction::Neutral,
        FighterAction::Preparation,
        FighterAction::Active,
        FighterAction::Recovery,
        FighterAction::Parry,
        FighterAction::ParryMissed,
        FighterAction::Stunned,
    ];
    let mut worst_key_overshoot: f64 = 0.0;
    for kit in Kit::ALL {
        for pose in [Pose::Idle, Pose::Jump, Pose::Fall] {
            for &from in &actions {
                for &to in &actions {
                    let (f0, f1) = (fighter(from, 10), fighter(to, 50));
                    let a = anim(pose, true);
                    let air = airborne(pose);
                    let (k0, _) = free_hand_key(&f0, air, 300);
                    let (k1, plunge) = free_hand_key(&f1, air, 300);
                    let role = free_arm_role(&f1, plunge);
                    for i in 0..=40 {
                        let h = blend_free_hand(kit, k0, k1, role, f64::from(i) * 0.25);
                        let mut sk = skeleton_of_rig(&key_rig(&a, kit), true, 0.0, 1.0);
                        let mut plain = sk;
                        let blade = arm_sabre(&mut sk, &plain, true, &f1, air, 300, Some(h));
                        let key = plain;
                        let key_blade = arm_sabre(&mut plain, &key, true, &f1, air, 300, None);
                        // La lame et la main qui la tient : la pose clé, quel que soit le kit.
                        assert_eq!(blade, key_blade);
                        assert_eq!(sk.arms[1], plain.arms[1]);
                        fit_in_box(&mut sk, HEIGHT, Some(1));
                        assert!(sk.body_inside_box(HEIGHT));
                        assert!(
                            arms_within_limit(
                                &Skeleton {
                                    arms: [sk.arms[0]; 2],
                                    ..sk
                                },
                                HEIGHT
                            ),
                            "{kit:?} {from:?}->{to:?}"
                        );
                    }
                    // Les poses clés du bras libre : combien dépassent sans le garde-fou ?
                    let mut sk = skeleton_of_rig(&key_rig(&a, kit), true, 0.0, 1.0);
                    let key = sk;
                    arm_sabre(&mut sk, &key, true, &f1, air, 300, None);
                    let over = sk.arms[0]
                        .iter()
                        .map(|q| (q.x.abs() - (BOX_WIDTH / 2.0 + ARM_OVERSHOOT)).max(0.0))
                        .fold(0.0, f64::max);
                    worst_key_overshoot = worst_key_overshoot.max(over);
                }
            }
        }
    }
    eprintln!("worst free-arm key overshoot beyond 6 px: {worst_key_overshoot}");
}

#[test]
fn clock_ignores_a_delta_that_is_not_finite() {
    assert_eq!(clock_advance(f64::NAN), 0.0);
    assert_eq!(clock_advance(f64::INFINITY), 0.0);
    assert_eq!(clock_advance(f64::NEG_INFINITY), 0.0);
    assert_eq!(clock_advance(-1.0), 0.0);
    assert_eq!(clock_advance(0.0), 0.0);
    assert!((clock_advance(1.0 / 60.0) - 1.0).abs() < 1e-9);
    assert_eq!(clock_advance(10.0), 6.0);
    // Une horloge qui a reçu un NaN continue de marcher.
    let mut clock = 5.0;
    clock += clock_advance(f64::NAN);
    clock += clock_advance(1.0 / 60.0);
    assert!(clock.is_finite() && (clock - 6.0).abs() < 1e-9);
}

/// Bout en bout : un corps qui change vraiment de pose (arrêt, course, saut, chute, atterrissage),
/// un combattant qui enchaîne garde, préparation, coup, récupération, parade, parade ratée,
/// désarmé, avec un choc, passés par l'animateur puis par `compose`. La lame, sa main et
/// la garde sont exactement celles de la pose clé sans kit, à chaque pas et sous les 3 kits.
#[test]
fn the_blade_is_the_key_pose_blade_whatever_the_animated_body_does() {
    use crate::sabre_display::arm_sabre;
    let body = |s: u32| -> (Pose, u32) {
        match s {
            0..=9 => (Pose::Idle, 0),
            10..=19 => (Pose::Run, 10),
            20..=27 => (Pose::Jump, 20),
            28..=35 => (Pose::Fall, 28),
            36..=45 => (Pose::Land, 36),
            _ => (Pose::Idle, 46),
        }
    };
    let fight = |s: u32| -> FighterView {
        let (action, since) = match s {
            0..=7 => (FighterAction::Neutral, 0),
            8..=16 => (FighterAction::Preparation, 8),
            17..=19 => (FighterAction::Active, 17),
            20..=30 => (FighterAction::Recovery, 20),
            31..=36 => (FighterAction::Parry, 31),
            37..=44 => (FighterAction::ParryMissed, 37),
            45..=52 => (FighterAction::Stunned, 45),
            _ => (FighterAction::Neutral, 53),
        };
        FighterView {
            clashed_at: if s >= 33 { 33 } else { 0 },
            ..fighter(action, since)
        }
    };
    for kit in Kit::ALL {
        for right in [true, false] {
            let mut an = Animator::default();
            let mut checked = 0;
            for s in 0..60u32 {
                let step = 100 + s;
                let (pose, since) = body(s);
                let a = Anim {
                    pose,
                    right,
                    age: s - since,
                    land_age: (s >= 36).then(|| s - 36),
                    dash_forward: false,
                    dash_vertical: 0,
                };
                let f = fight(s);
                let air = crate::sabre_display::airborne(pose);
                for quarter in 0..4 {
                    let now = f64::from(s) + f64::from(quarter) * 0.25;
                    an.advance(now, kit, &a, step, p(0.0, 0.0));
                    advance_sabre(&mut an, now, kit, &f, air, step);
                    let (sk, blade) = compose(
                        kit,
                        an.shown().copied(),
                        an.free_hand(),
                        &a,
                        Some(&f),
                        air,
                        step,
                    );
                    // La référence : le jeu sans kit.
                    let mut plain = skeleton::skeleton(&a);
                    let key = plain;
                    let want = arm_sabre(&mut plain, &key, right, &f, air, step, None);
                    let got = blade.expect("a blade at the sabre");
                    assert_eq!(got, want, "{kit:?} right={right} step {s}");
                    // La main de la lame aussi.
                    assert_eq!(sk.arms[1][2], plain.arms[1][2], "{kit:?} step {s}");
                    // Corps et bras libre toujours dans les limites.
                    assert!(sk.body_inside_box(box_height(pose)), "{kit:?} step {s}");
                    checked += 1;
                }
            }
            assert_eq!(checked, 240);
        }
    }
}

#[test]
fn the_forearm_stretch_stays_small() {
    // Raccord bras-corps : la main de la lame reste à la pose clé, l'avant-bras s'allonge si
    // l'épaule animée est trop loin. On mesure de combien, pour la fiche de décisions.
    let mut worst: f64 = 0.0;
    for kit in Kit::ALL {
        let mut an = Animator::default();
        let f = fighter(FighterAction::Active, 0);
        let idle = Anim {
            age: 40,
            ..anim(Pose::Idle, true)
        };
        an.advance(0.0, kit, &idle, 100, p(0.0, 0.0));
        let dash = Anim {
            age: 0,
            ..anim(Pose::Dash, true)
        };
        for i in 0..24 {
            let now = 1.0 + f64::from(i) * 0.5;
            an.advance(now, kit, &dash, 150, p(0.0, 0.0));
            let (sk, _) = compose(kit, an.shown().copied(), None, &dash, Some(&f), false, 150);
            let [s, e, h] = sk.arms[1];
            let len = (e.x - s.x).hypot(e.y - s.y) + (h.x - e.x).hypot(h.y - e.y);
            worst = worst.max(len - skeleton::ARM_LENGTH);
        }
    }
    eprintln!("worst forearm stretch: {worst:.2} px");
    assert!(worst < 12.0, "{worst}");
}

#[test]
fn the_double_jump_ball_is_the_exact_pose_at_the_first_step_under_every_kit() {
    for kit in Kit::ALL {
        for from in ALL_POSES {
            let (a, b) = (
                key_rig(&anim(from, true), kit),
                key_rig(&anim(Pose::DoubleJump, true), kit),
            );
            let first = blend_rig(kit, &a, &b, &move_roles(Pose::DoubleJump), 0.0);
            assert_eq!(first, b, "{kit:?} {from:?} -> DoubleJump");
        }
    }
}

#[test]
fn only_the_double_jump_is_exact_among_the_air_poses() {
    use Role::{P, S, X};
    assert_eq!(move_roles(Pose::Jump), [S, S, P, S, X, P, P]);
    assert_eq!(move_roles(Pose::Fall), [S, S, S, S, X, P, P]);
    assert_eq!(move_roles(Pose::WallJump), [P, P, S, S, X, P, P]);
    assert_eq!(move_roles(Pose::DoubleJump), [Role::C; 7]);
}

// ---------------------------------------------------------------- accents (spec 009, n° 78)

fn jump_at(age: u32) -> Anim {
    Anim {
        age,
        ..anim(Pose::Jump, true)
    }
}

#[test]
fn the_push_lasts_the_curve_of_the_kit_and_only_in_the_jump_pose() {
    for kit in Kit::ALL {
        let curve = kit.push_curve();
        for age in 0..12u32 {
            let got = accents(kit, &jump_at(age), None, false, 500).push;
            let want = curve.get(age as usize).copied().unwrap_or(0.0);
            assert_eq!(got, want, "{kit:?} age {age}");
        }
        assert_eq!(accents(kit, &jump_at(0), None, false, 500).push, 1.0);
        for pose in ALL_POSES.into_iter().filter(|&p| p != Pose::Jump) {
            let a = Anim {
                age: 0,
                ..anim(pose, true)
            };
            assert_eq!(accents(kit, &a, None, false, 500), Accents::default());
        }
    }
}

#[test]
fn the_lunge_runs_through_the_strike_then_fades_and_never_in_the_air() {
    for kit in Kit::ALL {
        let a = anim(Pose::Idle, true);
        let at = |action, since, step, air| {
            accents(kit, &a, Some(&fighter(action, since)), air, step).lunge
        };
        // Active : entre dans la fente, puis la tient.
        assert_eq!(
            at(FighterAction::Active, 100, 100, false),
            kit.lunge_in_curve()[0]
        );
        assert_eq!(at(FighterAction::Active, 100, 150, false), 1.0);
        // Recovery : s'efface, puis zéro.
        let out = kit.lunge_out_curve();
        for (age, want) in out.iter().enumerate() {
            assert_eq!(
                at(FighterAction::Recovery, 200, 200 + age as u32, false),
                *want
            );
        }
        assert_eq!(
            at(FighterAction::Recovery, 200, 200 + out.len() as u32, false),
            0.0
        );
        // Hors de l'attaque, en l'air (plongeant), ou avant le début de l'action : rien.
        for action in [
            FighterAction::Neutral,
            FighterAction::Preparation,
            FighterAction::Parry,
            FighterAction::ParryMissed,
            FighterAction::Stunned,
        ] {
            assert_eq!(at(action, 100, 100, false), 0.0, "{action:?}");
        }
        assert_eq!(at(FighterAction::Active, 100, 100, true), 0.0, "plunge");
        assert_eq!(at(FighterAction::Recovery, 100, 100, true), 0.0, "plunge");
        assert_eq!(at(FighterAction::Active, 100, 99, false), 0.0, "before");
    }
}

#[test]
fn the_disarm_shock_is_for_the_stunned_state_only_and_fades() {
    for kit in Kit::ALL {
        let a = anim(Pose::Idle, true);
        let at = |action, step| accents(kit, &a, Some(&fighter(action, 100)), false, step).shock;
        let curve = kit.shock_curve();
        for (age, want) in curve.iter().enumerate() {
            assert_eq!(
                at(FighterAction::Stunned, 100 + age as u32),
                *want,
                "{kit:?}"
            );
        }
        assert_eq!(at(FighterAction::Stunned, 100), 1.0);
        assert_eq!(at(FighterAction::Stunned, 100 + curve.len() as u32), 0.0);
        assert_eq!(at(FighterAction::Stunned, 99), 0.0, "before");
        // La durée de l'accent est bien plus courte que les 30 pas de l'état.
        assert!(curve.len() < 10);
        for action in [
            FighterAction::Neutral,
            FighterAction::Preparation,
            FighterAction::Active,
            FighterAction::Recovery,
            FighterAction::Parry,
            FighterAction::ParryMissed,
        ] {
            assert_eq!(at(action, 100), 0.0, "{action:?}");
        }
        // Hors du Sabre : aucun combattant, aucun accent de combat.
        assert_eq!(accents(kit, &a, None, false, 100), Accents::default());
    }
}

#[test]
fn accents_are_pure_functions_of_the_view_and_the_step() {
    // Rollback : le même pas rejoué, ou un pas revenu en arrière, donne les mêmes amplitudes.
    for kit in Kit::ALL {
        let a = jump_at(2);
        let f = fighter(FighterAction::Active, 100);
        let first: Vec<_> = (95..110)
            .map(|s| accents(kit, &a, Some(&f), false, s))
            .collect();
        let _forward = accents(kit, &a, Some(&f), false, 400);
        let again: Vec<_> = (95..110)
            .map(|s| accents(kit, &a, Some(&f), false, s))
            .collect();
        assert_eq!(first, again);
    }
}

#[test]
fn zero_accents_leave_the_pose_untouched_and_each_accent_moves_the_body_its_way() {
    let r = key_rig(&anim(Pose::Idle, true), Kit::Souple);
    assert_eq!(with_accents(&r, &Accents::default()), r);
    let push = with_accents(
        &r,
        &Accents {
            push: 1.0,
            ..Accents::default()
        },
    );
    assert!(push.lean > r.lean && push.hip.x > r.hip.x && push.feet[0].x < r.feet[0].x);
    let lunge = with_accents(
        &r,
        &Accents {
            lunge: 1.0,
            ..Accents::default()
        },
    );
    assert!(lunge.lean > r.lean && lunge.head_lean < r.head_lean);
    assert!(lunge.feet[1].x > r.feet[1].x && lunge.feet[0].x < r.feet[0].x);
    let shock = with_accents(
        &r,
        &Accents {
            shock: 1.0,
            ..Accents::default()
        },
    );
    assert!(shock.lean < r.lean && shock.head_lean < r.head_lean && shock.hip.x > r.hip.x);
    // Le choc du désarmement recule plus que le recul du choc des lames.
    let clash = with_reaction(&r, 1.0);
    assert!(shock.lean < clash.lean && shock.head_lean < clash.head_lean);
}

#[test]
fn accents_keep_the_body_in_the_box_and_the_blade_on_its_key_pose() {
    for kit in Kit::ALL {
        for right in [true, false] {
            let cases: [(Anim, FighterAction, bool, u32); 5] = [
                (
                    Anim {
                        age: 0,
                        ..anim(Pose::Jump, right)
                    },
                    FighterAction::Neutral,
                    false,
                    100,
                ),
                (anim(Pose::Idle, right), FighterAction::Active, false, 100),
                (anim(Pose::Run, right), FighterAction::Active, false, 101),
                (anim(Pose::Idle, right), FighterAction::Recovery, false, 100),
                // Âge 3 : la lame de l'étourdi garde sa pose sonnée (avant, elle variait avec l'âge
                // de l'impact, `DISARM_JERK_STEPS` pas de moins).
                (anim(Pose::Idle, right), FighterAction::Stunned, false, 103),
            ];
            for (a, action, air, step) in cases {
                let f = fighter(action, 100);
                let (sk, blade) = compose(kit, None, None, &a, Some(&f), air, step);
                assert!(
                    sk.body_inside_box(box_height(a.pose)),
                    "{kit:?} {action:?} {:?} right={right}",
                    a.pose
                );
                // La lame ne dépend pas des accents : même lame qu'au pas où il n'y en a plus.
                let (_, calm) = compose(kit, None, None, &a, Some(&f), air, step + 200);
                assert_eq!(blade, calm, "{kit:?} {action:?}");
            }
        }
    }
}

/// Plus grand écart entre deux dessins, point par point (px).
fn max_gap(a: &Skeleton, b: &Skeleton) -> f64 {
    a.points()
        .iter()
        .zip(b.points())
        .map(|(p, q)| (p.x - q.x).hypot(p.y - q.y))
        .fold(0.0, f64::max)
}

#[test]
fn each_accent_still_shows_after_the_box_fit() {
    // Après `compose` (recadrage compris), le dessin avec accent diffère nettement du dessin sans.
    for kit in Kit::ALL {
        for right in [true, false] {
            let idle = anim(Pose::Idle, right);
            let strike = fighter(FighterAction::Active, 100);
            let recov = fighter(FighterAction::Recovery, 100);
            let stun = fighter(FighterAction::Stunned, 100);
            let jump = Anim {
                age: 0,
                ..anim(Pose::Jump, right)
            };
            let none = fighter(FighterAction::Neutral, 100);
            let shown = |a: &Anim, f: &FighterView, air: bool, step: u32| {
                compose(kit, None, None, a, Some(f), air, step).0
            };
            // Le saut sans accent : même pose clé, même âge, recadrée, sans passer par `accents`.
            let shape = kit.body_shape();
            let mut calm_jump = skeleton::skeleton_of_rig(
                &key_rig(&jump, kit),
                right,
                skeleton::squash_with(&jump, &shape),
                shape.squash_min,
            );
            fit_in_box(&mut calm_jump, box_height(jump.pose), None);
            for (name, a, f, air) in [
                ("lunge", &idle, &strike, false),
                ("lunge out", &idle, &recov, false),
                ("shock", &idle, &stun, false),
                ("push", &jump, &none, true),
            ] {
                // Sans accent : pas affiché avant le début de l'action, ou pose au-delà de la
                // courbe de la poussée.
                let calm = if name == "push" {
                    calm_jump
                } else {
                    shown(a, f, air, 50)
                };
                let gap = max_gap(&shown(a, f, air, 100), &calm);
                let min = if name == "lunge out" { 1.0 } else { 3.0 };
                assert!(gap >= min, "{kit:?} {name} right={right}: only {gap} px");
            }
        }
    }
}

#[test]
fn the_lunge_is_for_standing_poses_only() {
    for kit in Kit::ALL {
        for pose in ALL_POSES {
            let a = anim(pose, true);
            for action in [FighterAction::Active, FighterAction::Recovery] {
                let got = accents(kit, &a, Some(&fighter(action, 100)), false, 100).lunge;
                if matches!(pose, Pose::Idle | Pose::Run) {
                    assert!(got > 0.0, "{kit:?} {pose:?} {action:?}");
                } else {
                    assert_eq!(got, 0.0, "{kit:?} {pose:?} {action:?}");
                }
            }
        }
    }
}

// ---------------------------------------------------------------- animations polies (spec 011)

/// Dessin d'un `Rig` d'un stickman tourné vers la droite, sans écrasement.
fn drawn(r: &Rig) -> Skeleton {
    skeleton_of_rig(r, true, 0.0, 1.0)
}

/// Joue `Run` puis `Idle` dans l'animateur et rend, pour chaque quart de pas après l'arrêt,
/// la pose dessinée.
fn stop_frames(kit: Kit, before: Pose) -> Vec<(f64, Rig, bool)> {
    let mut an = Animator::default();
    let at = p(0.0, 0.0);
    let run = Anim {
        age: 40,
        ..anim(before, true)
    };
    let mut now = 0.0;
    for step in 0..8 {
        an.advance(now, kit, &Anim { age: step, ..run }, 100 + step, at);
        now += 1.0;
    }
    let idle = Anim {
        age: 0,
        ..anim(Pose::Idle, true)
    };
    let mut out = Vec::new();
    for q in 0..28 {
        let t = now + f64::from(q) * 0.25;
        let a = Anim {
            age: (f64::from(q) * 0.25) as u32,
            ..idle
        };
        let since = 108;
        let r = an.advance(t, kit, &a, since + a.age, at);
        out.push((t - now, r, an.stopping(t)));
    }
    out
}

#[test]
fn the_stop_pose_follows_a_run_only() {
    for kit in Kit::ALL {
        let plain = key_rig(
            &Anim {
                age: 0,
                ..anim(Pose::Idle, true)
            },
            kit,
        );
        // Après une course : le buste part en arrière du repos, puis revient au-delà de la
        // verticale (au-delà de l'inclinaison du repos), puis se pose.
        let frames = stop_frames(kit, Pose::Run);
        let leans: Vec<f64> = frames.iter().map(|(_, r, _)| r.lean).collect();
        assert!(
            leans.iter().any(|&l| l < plain.lean - 0.05),
            "{kit:?}: buste en arrière: {leans:?}"
        );
        assert!(
            leans.iter().any(|&l| l > plain.lean + 0.03),
            "{kit:?}: retour vers l'avant: {leans:?}"
        );
        // Un pied planté devant au début de l'arrêt.
        assert!(
            frames
                .iter()
                .any(|(_, r, _)| r.feet[1].x > plain.feet[1].x + 0.8),
            "{kit:?}: pied devant"
        );
        // Fini en 6 pas au plus, ensuite la pose debout, sans reste.
        let last = frames.last().unwrap().1;
        assert!(
            frames[0].2 && !frames.last().unwrap().2,
            "{kit:?}: arrêt en cours puis fini"
        );
        assert!((last.lean - plain.lean).abs() < 1e-6, "{kit:?}: {last:?}");
        // Jamais après `Land` ni après `Dash` : seulement la pose debout (transition ordinaire,
        // qui ne passe pas par l'arrêt : le buste ne part pas en arrière).
        for before in [Pose::Land, Pose::Dash, Pose::Fall, Pose::Slide] {
            let others = stop_frames(kit, before);
            assert!(
                others.iter().all(|(_, _, stopping)| !stopping),
                "{kit:?} après {before:?}: pas de pose d'arrêt"
            );
        }
    }
}

#[test]
fn the_stop_lasts_three_to_six_steps_and_is_flagged_by_the_animator() {
    for kit in Kit::ALL {
        let mut an = Animator::default();
        let at = p(0.0, 0.0);
        let run = Anim {
            age: 9,
            ..anim(Pose::Run, true)
        };
        an.advance(0.0, kit, &run, 109, at);
        assert!(!an.stopping(0.0));
        let idle = Anim {
            age: 0,
            ..anim(Pose::Idle, true)
        };
        an.advance(1.0, kit, &idle, 110, at);
        assert!(an.stopping(1.0), "{kit:?}");
        assert!(an.stopping(1.0 + 2.9));
        assert!(!an.stopping(1.0 + skeleton::STOP_STEPS), "{kit:?}");
        assert!((3.0..=6.0).contains(&skeleton::STOP_STEPS));
        // Repartir en course efface l'arrêt.
        an.advance(2.0, kit, &run, 111, at);
        assert!(!an.stopping(2.0));
    }
}

#[test]
fn the_stop_rig_is_a_pure_function_and_stays_in_the_box() {
    let base = key_rig(
        &Anim {
            age: 0,
            ..anim(Pose::Idle, true)
        },
        Kit::Souple,
    );
    let mut age = 0.0;
    while age < skeleton::STOP_STEPS + 1.0 {
        let a = skeleton::stop_rig(&base, age, None);
        assert_eq!(a, skeleton::stop_rig(&base, age, None), "age {age}");
        assert!(finite(&a));
        for right in [true, false] {
            let sk = skeleton_of_rig(&a, right, 0.0, 1.0);
            assert!(sk.body_inside_box(HEIGHT_BOX), "age {age}: {sk:?}");
            assert!(arms_within_limit(&sk, HEIGHT_BOX), "age {age}");
        }
        age += 0.25;
    }
    assert_eq!(skeleton::stop_rig(&base, skeleton::STOP_STEPS, None), base);
}

const HEIGHT_BOX: f64 = skeleton::HEIGHT;

#[test]
fn breathing_keeps_the_feet_still_and_the_chest_within_two_px() {
    for kit in Kit::ALL {
        let rigs: Vec<Rig> = (0..skeleton::BREATH_CYCLE_STEPS + 5)
            .map(|age| {
                key_rig(
                    &Anim {
                        age,
                        ..anim(Pose::Idle, true)
                    },
                    kit,
                )
            })
            .collect();
        let first = drawn(&rigs[0]);
        let (mut lo, mut hi) = (f64::MAX, f64::MIN);
        let mut arms_moved = false;
        for r in &rigs {
            let sk = drawn(r);
            // Pieds (cheville et bout) et hanche : exactement fixes.
            for k in 0..2 {
                for j in 2..4 {
                    let (u, v) = (sk.legs[k][j], first.legs[k][j]);
                    assert!(
                        (u.x - v.x).abs() < 1e-9 && (u.y - v.y).abs() < 1e-9,
                        "{kit:?}: pied"
                    );
                }
            }
            lo = lo.min(sk.torso[1].y);
            hi = hi.max(sk.torso[1].y);
            arms_moved |= sk.arms[1][2] != first.arms[1][2];
        }
        assert!(hi - lo >= 1.0, "{kit:?}: la poitrine bouge ({})", hi - lo);
        assert!(hi - lo <= 2.0, "{kit:?}: au plus 2 px ({})", hi - lo);
        assert!(arms_moved, "{kit:?}: les bras oscillent");
        // Cycle de 2 s : le dessin revient à l'identique.
        assert_eq!(
            drawn(&rigs[0]),
            drawn(&rigs[skeleton::BREATH_CYCLE_STEPS as usize])
        );
    }
}

#[test]
fn the_double_jump_is_a_ball_from_the_very_first_image_under_every_kit() {
    for kit in Kit::ALL {
        for age in 0..skeleton::BALL_STEPS {
            let sk = drawn(&key_rig(
                &Anim {
                    age,
                    ..anim(Pose::DoubleJump, true)
                },
                kit,
            ));
            assert!(sk.body_inside_box(skeleton::HEIGHT));
            for leg in sk.legs {
                // Genoux au-dessus des hanches : contre la poitrine.
                assert!(leg[1].y < leg[0].y - 5.0, "{kit:?} age {age}");
            }
        }
        // Puis la réouverture étire le corps : plus de boule, tête plus haute.
        let ball = drawn(&key_rig(
            &Anim {
                age: 0,
                ..anim(Pose::DoubleJump, true)
            },
            kit,
        ));
        let open = drawn(&key_rig(
            &Anim {
                age: 40,
                ..anim(Pose::DoubleJump, true)
            },
            kit,
        ));
        assert!(open.head.y < ball.head.y - 20.0, "{kit:?}");
    }
}

#[test]
fn every_new_pose_is_a_pure_function_of_the_view_and_the_step() {
    let frames: Vec<Anim> = ALL_POSES
        .into_iter()
        .flat_map(|pose| {
            (0..70).map(move |age| Anim {
                age,
                land_age: (age % 7 < 6).then_some(age % 7),
                dash_vertical: (age % 3) as i8 - 1,
                ..anim(pose, age % 2 == 0)
            })
        })
        .collect();
    for kit in Kit::ALL {
        let first: Vec<Rig> = frames.iter().map(|a| key_rig(a, kit)).collect();
        // Rappelées après d'autres vues, dans l'ordre inverse : même résultat.
        let again: Vec<Rig> = frames.iter().rev().map(|a| key_rig(a, kit)).collect();
        for (i, r) in first.iter().enumerate() {
            assert_eq!(*r, again[frames.len() - 1 - i], "{kit:?} {:?}", frames[i]);
            assert!(finite(r));
        }
        for a in &frames {
            let (s1, _) = compose(kit, None, None, a, None, false, 500);
            let _other = compose(kit, None, None, &anim(Pose::Run, true), None, false, 3);
            let (s2, _) = compose(kit, None, None, a, None, false, 500);
            assert_eq!(s1, s2, "{kit:?} {a:?}");
        }
    }
}

#[test]
fn the_new_movement_poses_stay_in_their_box_plus_six_px_under_every_kit() {
    // Boîte debout 28 x 96 (dash compris), 28 x 48 en glissade : corps dedans, bras à 6 px au plus.
    for kit in Kit::ALL {
        for pose in [
            Pose::Idle,
            Pose::Run,
            Pose::Jump,
            Pose::DoubleJump,
            Pose::Fall,
            Pose::Land,
            Pose::Dash,
            Pose::Slide,
            Pose::WallSlide,
            Pose::WallJump,
            Pose::Ceiling,
        ] {
            for age in 0..60u32 {
                for right in [true, false] {
                    for land_age in [None, Some(0), Some(3)] {
                        let a = Anim {
                            age,
                            land_age,
                            ..anim(pose, right)
                        };
                        let sk = skeleton::skeleton_of_rig(
                            &key_rig(&a, kit),
                            right,
                            skeleton::squash_with(&a, &kit.body_shape()),
                            kit.body_shape().squash_min,
                        );
                        let h = box_height(pose);
                        assert!(sk.body_inside_box(h), "{kit:?} {a:?}");
                        assert!(arms_within_limit(&sk, h), "{kit:?} {a:?}");
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- boîte élargie (ADR 0019)

fn wide_rig(a: &Anim, kit: Kit) -> Rig {
    skeleton::pose_rig_wide(a, &kit.body_shape())
}

fn arms_within_wide_limit(sk: &Skeleton, box_h: f64) -> bool {
    let half = skeleton::WIDE_HALF_WIDTH + ARM_OVERSHOOT + 1e-6;
    sk.arms.iter().flatten().all(|q| {
        q.x.abs() <= half && q.y >= -box_h - ARM_OVERSHOOT - 1e-6 && q.y <= ARM_OVERSHOOT + 1e-6
    })
}

#[test]
fn wide_poses_stay_in_the_wide_box_plus_six_px_under_every_kit() {
    for kit in Kit::ALL {
        for pose in ALL_POSES {
            for age in 0..60u32 {
                for right in [true, false] {
                    for (fwd, v) in [(true, 0), (true, -1), (true, 1), (false, -1)] {
                        let a = Anim {
                            age,
                            dash_forward: fwd,
                            dash_vertical: v,
                            land_age: (age % 5 == 0).then_some(age % 4),
                            ..anim(pose, right)
                        };
                        let sk = skeleton_of_rig(
                            &wide_rig(&a, kit),
                            right,
                            skeleton::squash_with(&a, &kit.body_shape()),
                            kit.body_shape().squash_min,
                        );
                        let h = box_height(pose);
                        assert!(
                            sk.body_inside_box_of(h, skeleton::WIDE_HALF_WIDTH),
                            "{kit:?} {a:?} {sk:?}"
                        );
                        assert!(arms_within_wide_limit(&sk, h), "{kit:?} {a:?}");
                        // Le garde-fou élargi ne change pas une pose clé.
                        let mut fitted = sk;
                        fit_in_box_of(&mut fitted, h, skeleton::WIDE_HALF_WIDTH, None);
                        assert_eq!(fitted, sk, "{kit:?} {a:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn the_strict_poses_are_untouched_and_the_wide_ones_really_go_beyond() {
    for kit in Kit::ALL {
        let dash = Anim {
            age: 3,
            ..anim(Pose::Dash, true)
        };
        // Couché : la ligne talon-tête dépasse 1 rad et sort des 28 px de la boîte stricte.
        let lying = wide_rig(&dash, kit);
        assert!(lying.lean > 0.95, "{kit:?}: {}", lying.lean);
        let sk = skeleton_of_rig(&lying, true, 0.0, 1.0);
        assert!(!sk.body_inside_box(skeleton::HEIGHT));
        assert!(sk.body_inside_box_of(skeleton::HEIGHT, skeleton::WIDE_HALF_WIDTH));
        // Au Sabre (boîte stricte) : compose reste dans la boîte du corps, et la pose clé stricte
        // n'a pas bougé.
        let strict = key_rig(&dash, kit);
        assert!(strict.lean < 0.25);
        let f = fighter(FighterAction::Neutral, 100);
        for pose in ALL_POSES {
            let a = Anim {
                age: 3,
                ..anim(pose, true)
            };
            let (sk, _) = compose_in(kit, None, None, &a, Some(&f), false, 300, false);
            assert!(sk.body_inside_box(box_height(pose)), "{kit:?} {pose:?}");
        }
    }
}

#[test]
fn raised_wide_arms_are_straight_and_do_not_fold_against_the_head() {
    for kit in Kit::ALL {
        for (pose, age) in [
            (Pose::Jump, 0u32),
            (Pose::Jump, 30),
            (Pose::DoubleJump, 40),
            (Pose::Ceiling, 7),
        ] {
            let a = Anim {
                age,
                ..anim(pose, true)
            };
            let sk = skeleton_of_rig(&wide_rig(&a, kit), true, 0.0, 1.0);
            for arm in sk.arms {
                let (s, e, h) = (arm[0], arm[1], arm[2]);
                // Écart du coude à la droite épaule-main : au plus 9 px (bras presque tendu).
                let (dx, dy) = (h.x - s.x, h.y - s.y);
                let len = dx.hypot(dy);
                let off = ((e.x - s.x) * dy - (e.y - s.y) * dx).abs() / len;
                assert!(off < 9.0, "{kit:?} {pose:?} {age}: coude à {off}");
                // Aucune main ne revient contre la tête.
                assert!(
                    (h.x - sk.head.x).hypot(h.y - sk.head.y) > HEAD_RADIUS + 3.0,
                    "{kit:?} {pose:?}"
                );
            }
        }
    }
}

#[test]
fn wide_poses_are_pure_and_the_kits_stay_distinct() {
    let frames: Vec<Anim> = ALL_POSES
        .into_iter()
        .flat_map(|pose| {
            (0..50).map(move |age| Anim {
                age,
                dash_vertical: (age % 3) as i8 - 1,
                ..anim(pose, true)
            })
        })
        .collect();
    for kit in Kit::ALL {
        let first: Vec<Rig> = frames.iter().map(|a| wide_rig(a, kit)).collect();
        let again: Vec<Rig> = frames.iter().rev().map(|a| wide_rig(a, kit)).collect();
        for (i, r) in first.iter().enumerate() {
            assert_eq!(*r, again[frames.len() - 1 - i]);
            assert!(finite(r));
        }
    }
    // Dans le cycle de course, les trois kits ne dessinent pas la même foulée (écart d'au moins
    // 3 px sur un pied, 0,05 rad sur le buste).
    for (x, y) in [
        (Kit::Souple, Kit::Sec),
        (Kit::Souple, Kit::Lourd),
        (Kit::Sec, Kit::Lourd),
    ] {
        let a = Anim {
            age: 6,
            ..anim(Pose::Run, true)
        };
        let (rx, ry) = (wide_rig(&a, x), wide_rig(&a, y));
        let gap = (rx.feet[0].x - ry.feet[0].x)
            .abs()
            .max((rx.feet[1].x - ry.feet[1].x).abs());
        assert!(
            gap > 3.0 || (rx.lean - ry.lean).abs() > 0.05,
            "{x:?} / {y:?}"
        );
    }
}

#[test]
fn the_wide_run_cycle_loops_without_a_jump() {
    for kit in Kit::ALL {
        let at = |age: u32| {
            wide_rig(
                &Anim {
                    age,
                    ..anim(Pose::Run, true)
                },
                kit,
            )
        };
        assert_eq!(at(7), at(7 + skeleton::RUN_CYCLE_STEPS));
        // Pas à pas : écart maximal d'un point entre deux images du cycle, mesuré à 7,3 px (sec),
        // 9,1 px (souple) et 11,1 px (lourd, la foulée la plus grande) : seuil à 11,5 px.
        for age in 5..5 + skeleton::RUN_CYCLE_STEPS {
            let (a, b) = (
                skeleton_of_rig(&at(age), true, 0.0, 1.0),
                skeleton_of_rig(&at(age + 1), true, 0.0, 1.0),
            );
            let gap = a
                .points()
                .iter()
                .zip(b.points())
                .map(|(p, q)| (p.x - q.x).abs().max((p.y - q.y).abs()))
                .fold(0.0, f64::max);
            assert!(gap < 11.5, "{kit:?} age {age}: {gap}");
        }
    }
}

#[test]
fn the_wide_stop_plants_the_foot_far_ahead() {
    for kit in Kit::ALL {
        let base = wide_rig(
            &Anim {
                age: 0,
                ..anim(Pose::Idle, true)
            },
            kit,
        );
        let planted = skeleton::stop_rig(&base, 0.0, Some(kit.body_shape()));
        assert!(planted.feet[1].x > base.feet[1].x + 12.0, "{kit:?}");
        let sk = skeleton_of_rig(&planted, true, 0.0, 1.0);
        assert!(sk.body_inside_box_of(skeleton::HEIGHT, skeleton::WIDE_HALF_WIDTH));
    }
}

// ---------------------------------------------------------------- poses du sabre (spec 011, tâche 3)

const ALL_ACTIONS: [FighterAction; 7] = [
    FighterAction::Neutral,
    FighterAction::Preparation,
    FighterAction::Active,
    FighterAction::Recovery,
    FighterAction::Parry,
    FighterAction::ParryMissed,
    FighterAction::Stunned,
];

/// Une vue du combattant au pas 100 + `age` : action commencée au pas 100, touche et choc à la
/// demande (`hit` et `clash` : âge de l'événement, `None` = jamais).
fn view_at(action: FighterAction, hit: Option<u32>, clash: Option<u32>) -> FighterView {
    FighterView {
        hit_at: hit.map_or(0, |a| 100 + a),
        clashed_at: clash.map_or(0, |a| 100 + a),
        ..fighter(action, 100)
    }
}

/// Tous les dessins du sabre qu'on peut voir : noyau commun des tests de cette section.
fn sabre_frames(
    kit: Kit,
    pose: Pose,
    right: bool,
    mut each: impl FnMut(&str, &Skeleton, &sabre_display::Blade, &FighterView, bool),
) {
    for action in ALL_ACTIONS {
        for (hit, clash) in [(None, None), (Some(0), None), (None, Some(0))] {
            for age in [0u32, 1, 2, 3, 4, 6, 9, 14, 20, 29] {
                let a = Anim {
                    age: 30,
                    ..anim(pose, right)
                };
                let air = sabre_display::airborne(pose);
                let f = view_at(action, hit, clash);
                let (sk, blade) = compose(kit, None, None, &a, Some(&f), air, 100 + age);
                let name =
                    format!("{kit:?} {pose:?} {action:?} age {age} hit {hit:?} clash {clash:?}");
                each(&name, &sk, &blade.expect("blade"), &f, air);
            }
        }
    }
}

#[test]
fn the_sabre_poses_keep_the_strict_box_plus_six_px_for_the_arms_under_every_kit() {
    // ADR 0019, point 4 : au Sabre la boîte reste stricte, mouvement compris. Les 6 px de
    // dépassement valent pour le bras libre ; le bras de la lame est exempt (portée du coup).
    for kit in Kit::ALL {
        for pose in ALL_POSES {
            for right in [true, false] {
                sabre_frames(kit, pose, right, |name, sk, _, _, _| {
                    let h = box_height(pose);
                    assert!(sk.body_inside_box(h), "{name}");
                    let free = Skeleton {
                        arms: [sk.arms[0]; 2],
                        ..*sk
                    };
                    assert!(arms_within_limit(&free, h), "{name}: {:?}", sk.arms[0]);
                });
            }
        }
    }
}

#[test]
fn a_missed_parry_keeps_the_feet_still_for_its_18_steps_whatever_the_body_was_doing() {
    // Série 2 de Hugo, n° 7 : pieds immobiles. Les pieds ne dépendent ni de l'âge, ni du kit de
    // départ (course, respiration), ni de la touche reçue.
    for kit in Kit::ALL {
        for right in [true, false] {
            let feet = |pose: Pose, body_age: u32, age: u32, hit: Option<u32>| {
                let a = Anim {
                    age: body_age,
                    ..anim(pose, right)
                };
                let f = view_at(FighterAction::ParryMissed, hit, None);
                let (sk, _) = compose(kit, None, None, &a, Some(&f), false, 100 + age);
                [sk.legs[0][2], sk.legs[0][3], sk.legs[1][2], sk.legs[1][3]]
            };
            let reference = feet(Pose::Idle, 30, 0, None);
            for age in 0..18 {
                for (pose, body_age, hit) in [
                    (Pose::Idle, 30, None),
                    (Pose::Idle, 77, None),
                    (Pose::Run, 3, None),
                    (Pose::Run, 17, None),
                    (Pose::Land, 2, None),
                    (Pose::Idle, 30, Some(age.min(4))),
                ] {
                    for (got, want) in feet(pose, body_age, age, hit).iter().zip(reference) {
                        assert!(
                            (got.x - want.x).abs() < 1e-9 && (got.y - want.y).abs() < 1e-9,
                            "{kit:?} right={right} {pose:?} {body_age} age {age}: {got:?} vs {want:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn the_planted_feet_are_only_for_a_standing_body_and_the_stunned_are_planted_too() {
    for kit in Kit::ALL {
        let acc = |pose: Pose, action: FighterAction| {
            accents(
                kit,
                &anim(pose, true),
                Some(&fighter(action, 100)),
                sabre_display::airborne(pose),
                100,
            )
        };
        assert_eq!(
            acc(Pose::Idle, FighterAction::ParryMissed).planted,
            Some(Planted::Missed)
        );
        assert_eq!(
            acc(Pose::Idle, FighterAction::Stunned).planted,
            Some(Planted::Stunned)
        );
        // En l'air : les jambes du saut.
        for pose in [Pose::Jump, Pose::Fall, Pose::DoubleJump, Pose::WallJump] {
            for action in [FighterAction::ParryMissed, FighterAction::Stunned] {
                assert_eq!(acc(pose, action).planted, None, "{pose:?} {action:?}");
            }
        }
        for action in ALL_ACTIONS {
            if !matches!(action, FighterAction::ParryMissed | FighterAction::Stunned) {
                assert_eq!(acc(Pose::Idle, action).planted, None, "{action:?}");
            }
        }
    }
}

#[test]
fn the_air_keeps_the_jump_legs_under_every_sabre_action() {
    // Cas limite de la spec : préparation, coup et parade en l'air gardent les jambes du saut.
    for kit in Kit::ALL {
        for pose in [Pose::Jump, Pose::Fall] {
            for action in ALL_ACTIONS {
                for hit in [None, Some(0)] {
                    let a = anim(pose, true);
                    let f = view_at(action, hit, None);
                    let (sk, _) = compose(kit, None, None, &a, Some(&f), true, 105);
                    let calm = view_at(FighterAction::Neutral, None, None);
                    let (base, _) = compose(kit, None, None, &a, Some(&calm), true, 105);
                    // Les pieds (cheville et orteil) gardent la pose du saut ; la hanche peut suivre
                    // le recul du buste.
                    for k in 0..2 {
                        for (got, want) in sk.legs[k][2..].iter().zip(&base.legs[k][2..]) {
                            assert!(
                                (got.x - want.x).abs() < 1e-9 && (got.y - want.y).abs() < 1e-9,
                                "{kit:?} {pose:?} {action:?} hit {hit:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}

fn point_to_segment(q: Px, a: Px, b: Px) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let n = (dx * dx + dy * dy).max(1e-12);
    let t = (((q.x - a.x) * dx + (q.y - a.y) * dy) / n).clamp(0.0, 1.0);
    (q.x - (a.x + t * dx)).hypot(q.y - (a.y + t * dy))
}

/// Plus petite distance entre la lame et le corps (tête, cou, torse, jambes ; pas les bras, qui
/// tiennent la lame ou n'ont rien à voir avec elle).
fn blade_body_gap(sk: &Skeleton, b: &sabre_display::Blade) -> f64 {
    let mut best = f64::INFINITY;
    let mut take = |q: Px| best = best.min(point_to_segment(q, b.hilt, b.tip));
    take(sk.head);
    for seg in [sk.neck, sk.torso] {
        for t in 0..=8 {
            let k = f64::from(t) / 8.0;
            take(p(
                seg[0].x + (seg[1].x - seg[0].x) * k,
                seg[0].y + (seg[1].y - seg[0].y) * k,
            ));
        }
    }
    for leg in &sk.legs {
        for w in leg.windows(2) {
            for t in 0..=8 {
                let k = f64::from(t) / 8.0;
                take(p(
                    w[0].x + (w[1].x - w[0].x) * k,
                    w[0].y + (w[1].y - w[0].y) * k,
                ));
            }
        }
    }
    best
}

#[test]
fn no_sabre_pose_puts_the_blade_through_the_body() {
    // Règle de la spec 011 : la lame ne traverse jamais le corps. Distance minimale entre la lame
    // et la tête, le cou, le torse ou une jambe : plus que les deux demi-traits et 0,5 px de marge
    // (environ 4,3 px), sous les 3 kits, dans toutes les poses, avec touche et choc.
    let mut worst = f64::INFINITY;
    for kit in Kit::ALL {
        for pose in ALL_POSES {
            for right in [true, false] {
                sabre_frames(kit, pose, right, |name, sk, blade, f, air| {
                    // Le fondu de 3 pas de la préparation au sol (spec 009, `EASE_STEPS`) passe un
                    // instant par la verticale, au-dessus de l'épaule : seuls ses pas
                    // intermédiaires sont exemptés.
                    let easing =
                        !air && f.action == FighterAction::Preparation && name.contains("age 1 ")
                            || name.contains("age 2 ")
                                && !air
                                && f.action == FighterAction::Preparation;
                    let gap = blade_body_gap(sk, blade);
                    if easing {
                        // Exempté du seuil, mais l'axe de la lame ne passe jamais sur le corps.
                        assert!(gap > 0.0, "{name}: blade axis on the body");
                        return;
                    }
                    worst = worst.min(gap);
                    // Demi-trait du corps + demi-épaisseur de la lame + 0,5 px de marge : les
                    // deux traits ne se touchent pas.
                    let min = STROKE / 2.0 + sabre_display::BLADE_WIDTH / 2.0 + 0.5;
                    assert!(
                        gap >= min,
                        "{name}: blade {gap:.2} px from the body (min {min:.2})"
                    );
                });
            }
        }
    }
    eprintln!("worst blade-to-body gap: {worst:.2} px");
}

#[test]
fn the_validated_strike_arm_is_unchanged_and_the_blade_is_48_px() {
    // Bras validé par Hugo (spec 009, réponse 74) : main devant l'épaule (24, 4), plus bas que
    // l'épaule, bras plié ; lame à 5 degrés. Ces nombres sont ceux d'avant la spec 011.
    for kit in Kit::ALL {
        for right in [true, false] {
            let a = anim(Pose::Idle, right);
            let sign = if right { 1.0 } else { -1.0 };
            let key = skeleton::skeleton(&a);
            let f = view_at(FighterAction::Active, None, None);
            for age in 0..3 {
                let (sk, blade) = compose(kit, None, None, &a, Some(&f), false, 100 + age);
                let blade = blade.unwrap();
                let shoulder = key.arms[1][0];
                assert!((blade.hilt.x - (shoulder.x + 24.0 * sign)).abs() < 1e-9);
                assert!((blade.hilt.y - (shoulder.y + 4.0)).abs() < 1e-9);
                let len = (blade.tip.x - blade.hilt.x).hypot(blade.tip.y - blade.hilt.y);
                assert!((len - 48.0).abs() < 1e-9, "{len}");
                let angle = (blade.tip.y - blade.hilt.y).atan2((blade.tip.x - blade.hilt.x) * sign);
                assert!((angle.to_degrees() - 5.0).abs() < 1e-9);
                // La main de la lame est celle de la pose clé : bras plié, main sous l'épaule.
                assert_eq!(sk.arms[1][2], blade.hilt);
                let (elbow, _) = skeleton::two_bone(
                    p(shoulder.x * sign, shoulder.y),
                    p(blade.hilt.x * sign, blade.hilt.y),
                    skeleton::ARM_LENGTH,
                    1.0,
                );
                assert!(elbow.y >= shoulder.y - 2.0, "elbow not raised");
            }
        }
    }
}

#[test]
fn the_plunge_blade_is_58_px_and_never_crosses_the_torso() {
    // Critère 17 : 58 px ; prise à deux mains au sommet (préparation), puis lame le long de
    // l'avant, pointe sous les pieds, sans croiser le torse.
    for kit in Kit::ALL {
        for pose in [Pose::Jump, Pose::DoubleJump, Pose::Fall, Pose::WallJump] {
            for right in [true, false] {
                for action in [
                    FighterAction::Preparation,
                    FighterAction::Active,
                    FighterAction::Recovery,
                ] {
                    for age in [0u32, 3, 8, 14] {
                        let a = Anim {
                            age: 12,
                            ..anim(pose, right)
                        };
                        let f = view_at(action, None, None);
                        let (sk, blade) = compose(kit, None, None, &a, Some(&f), true, 100 + age);
                        let b = blade.unwrap();
                        let len = (b.tip.x - b.hilt.x).hypot(b.tip.y - b.hilt.y);
                        assert!((len - 58.0).abs() < 1e-9, "{len}");
                        assert!(
                            blade_body_gap(&sk, &b) >= 8.0,
                            "{kit:?} {pose:?} {action:?}"
                        );
                        if action != FighterAction::Preparation {
                            let lowest = sk
                                .legs
                                .iter()
                                .flatten()
                                .map(|q| q.y)
                                .fold(f64::MIN, f64::max);
                            assert!(
                                b.tip.y > lowest + 2.0,
                                "{kit:?} {pose:?} {action:?} tip under the feet"
                            );
                            // Le long de l'avant : devant le torse, jamais de son côté.
                            let sign = if right { 1.0 } else { -1.0 };
                            assert!((b.hilt.x - sk.torso[1].x) * sign > 10.0);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn sabre_poses_are_pure_functions_of_the_view_and_the_step() {
    // Même vue, même pas : même dessin, appelé deux fois et après un tout autre dessin.
    for kit in Kit::ALL {
        for action in ALL_ACTIONS {
            for air in [false, true] {
                let pose = if air { Pose::Fall } else { Pose::Idle };
                let a = anim(pose, true);
                let f = view_at(action, Some(1), Some(2));
                let draw = || {
                    (100..125)
                        .map(|s| compose(kit, None, None, &a, Some(&f), air, s))
                        .collect::<Vec<_>>()
                };
                let first = draw();
                // Un tout autre combattant entre-temps.
                let other = view_at(FighterAction::Stunned, Some(0), None);
                let _ = compose(
                    kit,
                    None,
                    None,
                    &anim(Pose::Run, false),
                    Some(&other),
                    false,
                    400,
                );
                let _ = sabre_display::slash_trail(&other, false, 401, &first[0].1.unwrap());
                assert_eq!(first, draw(), "{kit:?} {action:?} air={air}");
                let again = accents(kit, &a, Some(&f), air, 110);
                let _ = accents(kit, &a, Some(&other), false, 900);
                assert_eq!(again, accents(kit, &a, Some(&f), air, 110));
            }
        }
    }
}

#[test]
fn the_armed_body_the_back_step_and_the_off_balance_move_the_body_their_way() {
    let r = key_rig(&anim(Pose::Idle, true), Kit::Souple);
    let armed = with_accents(
        &r,
        &Accents {
            armed: 1.0,
            ..Accents::default()
        },
    );
    assert!(
        armed.feet[0].x < r.feet[0].x && armed.feet[1].x > r.feet[1].x && armed.hip.y > r.hip.y
    );
    let back = with_accents(
        &r,
        &Accents {
            back_step: 1.0,
            ..Accents::default()
        },
    );
    assert!(back.hip.x < r.hip.x && back.lean < r.lean);
    let off = with_accents(
        &r,
        &Accents {
            off_balance: 1.0,
            planted: Some(Planted::Missed),
            ..Accents::default()
        },
    );
    assert!(off.lean > r.lean + 0.05 && off.head_lean > r.head_lean && off.hip.x < r.hip.x);
    let stagger = with_accents(
        &r,
        &Accents {
            stagger: 1.0,
            planted: Some(Planted::Stunned),
            ..Accents::default()
        },
    );
    assert!(
        stagger.lean > r.lean + 0.05,
        "bent forward once the shock has passed"
    );
}

#[test]
fn the_armed_stance_the_back_step_and_the_stagger_follow_the_view() {
    for kit in Kit::ALL {
        let a = anim(Pose::Idle, true);
        let at = |action, age: u32| accents(kit, &a, Some(&fighter(action, 100)), false, 100 + age);
        // Préparation : s'arme en `EASE_STEPS` pas puis tient.
        assert_eq!(at(FighterAction::Preparation, 0).armed, 0.0);
        assert_eq!(
            at(FighterAction::Preparation, sabre_display::EASE_STEPS).armed,
            1.0
        );
        assert_eq!(at(FighterAction::Preparation, 8).armed, 1.0);
        // Parade : pas en arrière pendant les premiers pas de la fenêtre de 14, rien ensuite.
        for age in 0..kit.back_step_curve().len() as u32 {
            assert!(
                at(FighterAction::Parry, age).back_step > 0.0,
                "{kit:?} {age}"
            );
        }
        assert!(
            kit.back_step_curve().len() <= 8,
            "the step back is over well before the window"
        );
        for age in kit.back_step_curve().len() as u32..14 {
            assert_eq!(
                at(FighterAction::Parry, age).back_step,
                0.0,
                "{kit:?} {age}"
            );
        }
        // Étourdi : le choc recule d'abord, le buste penché vient après.
        assert_eq!(at(FighterAction::Stunned, 0).stagger, 0.0);
        assert_eq!(at(FighterAction::Stunned, 6).stagger, 1.0);
        assert!(at(FighterAction::Stunned, 0).shock > at(FighterAction::Stunned, 6).shock);
        // Ces accents n'existent qu'avec leur action.
        for action in [
            FighterAction::Neutral,
            FighterAction::Active,
            FighterAction::Recovery,
        ] {
            let x = at(action, 1);
            assert_eq!(
                (x.armed, x.back_step, x.off_balance, x.stagger),
                (0.0, 0.0, 0.0, 0.0)
            );
        }
    }
}

#[test]
fn a_hit_throws_the_head_back_then_fades_and_lifts_a_leg_only_on_the_ground() {
    for kit in Kit::ALL {
        let a = anim(Pose::Idle, true);
        let f = |hit_age: Option<u32>| view_at(FighterAction::Neutral, hit_age, None);
        let hurt = |hit_age: Option<u32>, step: u32, air: bool, pose: Pose| {
            accents(kit, &anim(pose, true), Some(&f(hit_age)), air, step)
        };
        // Jamais touché : rien. Avant l'événement (rollback) : rien.
        assert_eq!(hurt(None, 100, false, Pose::Idle).hurt, 0.0);
        assert_eq!(hurt(Some(5), 100, false, Pose::Idle).hurt, 0.0);
        let curve = kit.hurt_curve();
        assert_eq!(hurt(Some(0), 100, false, Pose::Idle).hurt, curve[0]);
        assert_eq!(
            hurt(Some(0), 100 + curve.len() as u32, false, Pose::Idle).hurt,
            0.0
        );
        assert!(hurt(Some(0), 100, false, Pose::Idle).hurt_legs);
        assert!(
            !hurt(Some(0), 100, true, Pose::Fall).hurt_legs,
            "air: jump legs"
        );
        // Effet : tête et buste en arrière, un pied levé ; en l'air, pas de jambe.
        let r = key_rig(&a, kit);
        let on = with_accents(&r, &hurt(Some(0), 100, false, Pose::Idle));
        assert!(on.head_lean < r.head_lean - 0.1 && on.lean < r.lean && on.hip.x < r.hip.x);
        assert!(on.feet[1].y < r.feet[1].y - 3.0);
        let air = with_accents(&r, &hurt(Some(0), 100, true, Pose::Fall));
        assert_eq!(air.feet, r.feet);
        // Pendant une préparation, le recul est réduit (la lame est derrière la tête).
        let prep = FighterView {
            hit_at: 100,
            ..fighter(FighterAction::Preparation, 100)
        };
        let k = accents(kit, &a, Some(&prep), false, 100).hurt;
        assert!(k < curve[0] && k > 0.0);
    }
}

#[test]
fn the_disarmed_pose_ends_standing_with_low_hands_and_never_raised_fists() {
    for kit in Kit::ALL {
        for right in [true, false] {
            let a = anim(Pose::Idle, right);
            let reference = disarmed_skeleton(kit, &a, 3);
            assert_eq!(reference, disarmed_skeleton(kit, &a, 3), "pure");
            for age in 0..40 {
                let sk = disarmed_skeleton(kit, &a, age);
                assert!(sk.body_inside_box(HEIGHT), "{kit:?} age {age}");
                assert!(arms_within_limit(&sk, HEIGHT), "{kit:?} age {age}");
            }
            // (P) Debout, mains basses : sous la ceinture, pas de poings levés à la fin.
            let end = disarmed_skeleton(kit, &a, 20);
            for arm in end.arms {
                assert!(arm[2].y > arm[0].y + 25.0, "{kit:?}: hand low");
            }
            // Au début, le bras est projeté (désarmé 3) : une main au moins plus haut que la hanche.
            let start = disarmed_skeleton(kit, &a, 0);
            assert!(start.arms.iter().any(|arm| arm[2].y < arm[0].y + 5.0));
        }
    }
}

#[test]
fn the_slash_trail_is_light_short_and_only_for_the_strike_on_the_ground() {
    let blade = sabre_display::Blade {
        hilt: p(24.0, -72.0),
        tip: p(71.8, -68.0),
        crossguard: [p(0.0, 0.0), p(0.0, 0.0)],
    };
    let f = fighter(FighterAction::Active, 100);
    let shown: Vec<_> = (98..106)
        .map(|s| sabre_display::slash_trail(&f, false, s, &blade).map(|t| t.alpha))
        .collect();
    // Active dure 3 pas ; la traînée n'en dure que deux, la première plus marquée.
    assert_eq!(shown[..2], [None, None], "before the strike");
    assert!(shown[2].is_some() && shown[3].is_some());
    assert_eq!(shown[4..], [None, None, None, None]);
    assert!(shown[2] > shown[3]);
    for t in [&shown[2], &shown[3]] {
        assert!(t.unwrap() <= 0.35, "faint");
    }
    // Pas en l'air, pas pour une autre action.
    assert!(sabre_display::slash_trail(&f, true, 100, &blade).is_none());
    for action in ALL_ACTIONS
        .into_iter()
        .filter(|a| *a != FighterAction::Active)
    {
        let o = fighter(action, 100);
        assert!(
            sabre_display::slash_trail(&o, false, 100, &blade).is_none(),
            "{action:?}"
        );
    }
    // Clair, ni gris ni couleur réservée : bleu pâle (#D9DEE8), canaux hauts, bleu >= rouge.
    let [r, g, b] = sabre_display::TRAIL_COLOR;
    assert_eq!([r, g, b], [0xD9, 0xDE, 0xE8]);
    assert!(
        r.min(g).min(b) > 0xC0 && b >= r,
        "light and not orange or yellow"
    );
    // L'arc part de la lame levée et finit sur la pointe ; il reste devant la main.
    let t = sabre_display::slash_trail(&f, false, 100, &blade).unwrap();
    assert_eq!(t.points.len(), sabre_display::TRAIL_POINTS);
    let end = t.points.last().unwrap();
    assert!((end.x - blade.tip.x).abs() < 1.0 && (end.y - blade.tip.y).abs() < 1.0);
    assert!(
        t.points.iter().all(|q| q.x >= blade.hilt.x - 1e-9),
        "never behind the hand"
    );
}

#[test]
fn the_stunned_body_never_looks_like_a_preparation() {
    // Le corps aussi : à aucun âge de l'étourdi le dessin n'est celui d'une préparation.
    for kit in Kit::ALL {
        let a = anim(Pose::Idle, true);
        let (prep, _) = compose(
            kit,
            None,
            None,
            &a,
            Some(&fighter(FighterAction::Preparation, 100)),
            false,
            110,
        );
        for age in 0..30 {
            let (stun, _) = compose(
                kit,
                None,
                None,
                &a,
                Some(&fighter(FighterAction::Stunned, 100)),
                false,
                100 + age,
            );
            assert!(max_gap(&prep, &stun) > 6.0, "{kit:?} age {age}");
        }
    }
}

#[test]
fn the_sabre_poses_fit_the_strict_box_before_any_fitting() {
    // Sans `fit_in_box_of` : les poses et leurs accents (armé, fente, touché, parade ratée,
    // étourdi, choc) tiennent d'elles-mêmes dans 28 x 96 ; le bras libre dépasse de 6 px au plus
    // (parade ratée comprise). Une pose qui ne tiendrait que grâce au recadrage est à corriger.
    let mut worst_arm: f64 = 0.0;
    for kit in Kit::ALL {
        for pose in [Pose::Idle, Pose::Run, Pose::Land, Pose::Jump, Pose::Fall] {
            for right in [true, false] {
                for action in ALL_ACTIONS {
                    for (hit, clash) in [(None, None), (Some(0), None), (None, Some(0))] {
                        for age in 0..30u32 {
                            let a = Anim {
                                age: 30,
                                ..anim(pose, right)
                            };
                            let air = sabre_display::airborne(pose);
                            let f = view_at(action, hit, clash);
                            let (sk, _) =
                                compose_raw(kit, None, None, &a, Some(&f), air, 100 + age, false);
                            let name = format!(
                                "{kit:?} {pose:?} {action:?} age {age} hit {hit:?} clash {clash:?}"
                            );
                            let h = box_height(pose);
                            assert!(
                                sk.body_inside_box(h),
                                "{name}: body outside the box: {:?}",
                                sk.points()
                                    .iter()
                                    .filter(|q| q.x.abs() > 11.7 || q.y < -h || q.y > 0.0)
                                    .collect::<Vec<_>>()
                            );
                            let free = Skeleton {
                                arms: [sk.arms[0]; 2],
                                ..sk
                            };
                            let over = free.arms[0]
                                .iter()
                                .skip(1)
                                .map(|q| (q.x.abs() - BOX_WIDTH / 2.0).max(0.0))
                                .fold(0.0, f64::max);
                            // Coup plongeant : les deux bras tiennent la lame, le bras de la lame
                            // est exempt de la limite (portée du coup).
                            let plunging = air
                                && matches!(
                                    action,
                                    FighterAction::Preparation
                                        | FighterAction::Active
                                        | FighterAction::Recovery
                                );
                            if plunging {
                                continue;
                            }
                            worst_arm = worst_arm.max(over);
                            assert!(
                                arms_within_limit(&free, h),
                                "{name}: free arm {:?}",
                                sk.arms[0]
                            );
                            if action == FighterAction::ParryMissed {
                                assert!(
                                    over <= ARM_OVERSHOOT + 1e-6,
                                    "{name}: missed-parry arm {over}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    eprintln!("worst unfitted free-arm overshoot: {worst_arm:.2} px");
}

#[test]
fn at_the_sabre_the_head_stays_within_the_28_px_of_the_body() {
    for kit in Kit::ALL {
        for pose in ALL_POSES {
            for right in [true, false] {
                sabre_frames(kit, pose, right, |name, sk, _, _, _| {
                    assert!(
                        sk.head.x.abs() + HEAD_RADIUS <= BOX_WIDTH / 2.0 + 1e-6,
                        "{name}: head at {}",
                        sk.head.x
                    );
                });
            }
        }
    }
}
