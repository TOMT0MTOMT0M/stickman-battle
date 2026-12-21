use super::*;
use crate::view::{units_to_px, zoom};
use sb_sim::{
    ArenaId, BODY_HEIGHT, BODY_WIDTH, Button, Direction, Facing, MiniGame, PlayerView, Pose,
    SLIDE_HEIGHT, Sandbox, StepInput, Vec2, Vertical,
};

fn anim(pose: Pose) -> Anim {
    Anim {
        pose,
        right: true,
        age: 20,
        land_age: None,
        dash_forward: true,
        dash_vertical: 0,
    }
}

/// Hauteur de la boîte de la pose (28 × 96, ou 28 × 48 en glissade : ADR 0006).
fn box_height(pose: Pose) -> f64 {
    if pose == Pose::Slide {
        SLIDE_BOX_HEIGHT
    } else {
        HEIGHT
    }
}

fn max_gap(a: &Skeleton, b: &Skeleton) -> f64 {
    a.points()
        .iter()
        .zip(b.points())
        .map(|(p, q)| (p.x - q.x).abs().max((p.y - q.y).abs()))
        .fold(0.0, f64::max)
}

#[test]
fn box_constants_match_the_simulation() {
    assert_eq!(units_to_px(BODY_HEIGHT), HEIGHT);
    assert_eq!(units_to_px(BODY_WIDTH), BOX_WIDTH);
    assert_eq!(units_to_px(SLIDE_HEIGHT), SLIDE_BOX_HEIGHT);
}

#[test]
fn style_guide_values() {
    // Critère 34 : trait de 4 à 6 px en 1080p, tête ronde de 18 % de la hauteur.
    let stroke_1080 = STROKE * zoom();
    assert!((4.0..=6.0).contains(&stroke_1080), "{stroke_1080}");
    assert!((2.0 * HEAD_RADIUS / HEIGHT - 0.18).abs() < 1e-12);
    assert!((NECK_LENGTH / HEIGHT - 0.06).abs() < 1e-12);
    // Spec 005, critère 3 bis : le torse (0,37 du guide) est 15 % plus court.
    assert!((TORSO_LENGTH / HEIGHT - 0.37 * 0.85).abs() < 1e-12);
    assert!((ARM_LENGTH / HEIGHT - 0.33).abs() < 1e-12);
    // Les jambes valent 39 % moins le demi-trait du pied (voir LEG_LENGTH), plus les 15 % du
    // torse qu'elles ont repris : la hauteur totale ne change pas.
    assert!((LEG_LENGTH - (0.39 * HEIGHT + 0.37 * 0.15 * HEIGHT - STROKE / 2.0)).abs() < 1e-9);
    assert_eq!(PLAYER_COLORS[0], [0x22, 0xD3, 0xEE]);
    // Membres éloignés : 30 % plus sombres, opaques (trois canaux, pas d'alpha).
    assert_eq!(far_tint([0x22, 0xD3, 0xEE]), [24, 148, 167]);
}

#[test]
fn drawn_lengths_follow_the_guide() {
    let sk = skeleton(&anim(Pose::Idle));
    let dist = |a: Px, b: Px| ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt();
    assert!((dist(sk.torso[0], sk.torso[1]) - TORSO_LENGTH).abs() < 1e-9);
    assert!((dist(sk.neck[0], sk.neck[1]) - NECK_LENGTH).abs() < 1e-9);
    // La tête est posée sur le cou : son bas touche le haut du cou.
    assert!((dist(sk.head, sk.neck[0]) - HEAD_RADIUS).abs() < 1e-9);
    // Les os d'un membre ont chacun la moitié de sa longueur, et le coude ne sort jamais de là.
    for arm in sk.arms {
        assert!((dist(arm[0], arm[1]) - ARM_LENGTH / 2.0).abs() < 1e-9);
    }
    for leg in sk.legs {
        assert!((dist(leg[0], leg[1]) - LEG_LENGTH / 2.0).abs() < 1e-9);
    }
}

#[test]
fn head_disc_is_inside_the_box_in_every_pose() {
    // Le rayon de la tête est une constante unique (`HEAD_RADIUS`, voir `style_guide_values`) ;
    // ici, le disque entier est dans la boîte, en haut comme sur les côtés.
    for pose in ALL_POSES {
        let sk = skeleton(&anim(pose));
        assert!(
            sk.head.y - HEAD_RADIUS >= -box_height(pose) - 1e-6
                && sk.head.x.abs() + HEAD_RADIUS <= BOX_WIDTH / 2.0 + 1e-6,
            "{pose:?}"
        );
    }
}

/// Toutes les images d'animation d'une pose : âges de 0 à plus d'un cycle de course et
/// d'accroche, écrasements, étirements, huit directions de dash.
fn every_frame() -> Vec<Anim> {
    let mut out = Vec::new();
    for pose in ALL_POSES {
        for right in [true, false] {
            for age in 0..(2 * HANG_CYCLE_STEPS + 3) {
                for land_age in [
                    None,
                    Some(0),
                    Some(1),
                    Some(2),
                    Some(3),
                    Some(4),
                    Some(5),
                    Some(6),
                ] {
                    for (dash_forward, dash_vertical) in [
                        (true, 0),
                        (true, -1),
                        (true, 1),
                        (false, -1),
                        (false, 1),
                        (false, 0),
                    ] {
                        out.push(Anim {
                            pose,
                            right,
                            age,
                            land_age,
                            dash_forward,
                            dash_vertical,
                        });
                    }
                }
            }
        }
    }
    out
}

#[test]
fn head_torso_and_legs_stay_inside_the_box() {
    // Critère 36 : toutes les poses, les deux sens, tous les âges (cycles de course et
    // d'accroche), toutes les images d'étirement et d'écrasement, les directions de dash.
    for a in every_frame() {
        let sk = skeleton(&a);
        assert!(
            sk.body_inside_box(box_height(a.pose)),
            "{a:?} leaves the box: {sk:?}"
        );
    }
}

#[test]
fn the_check_bites() {
    // Le test « dans la boîte » refuse bien un squelette qui dépasse.
    let mut sk = skeleton(&anim(Pose::Idle));
    assert!(sk.body_inside_box(HEIGHT));
    sk.head.x = BOX_WIDTH / 2.0 - HEAD_RADIUS + 0.5;
    assert!(!sk.body_inside_box(HEIGHT));
    let mut sk = skeleton(&anim(Pose::Idle));
    sk.legs[1][3].y = 0.5;
    assert!(!sk.body_inside_box(HEIGHT));
    // Le squelette debout est trop haut pour la boîte de glissade.
    assert!(!skeleton(&anim(Pose::Idle)).body_inside_box(SLIDE_BOX_HEIGHT));
}

#[test]
fn arms_may_leave_the_box() {
    // Les bras ne comptent pas : au moins une pose les fait sortir (« seuls les bras »).
    let leaves = ALL_POSES.iter().any(|&pose| {
        skeleton(&anim(pose))
            .arms
            .iter()
            .flatten()
            .any(|q| q.x.abs() > BOX_WIDTH / 2.0 || q.y < -HEIGHT)
    });
    assert!(leaves);
}

#[test]
fn eleven_poses_are_pairwise_different() {
    assert_eq!(ALL_POSES.len(), 11);
    for (i, &a) in ALL_POSES.iter().enumerate() {
        assert_eq!(a as usize, i, "ALL_POSES follows Pose as u8");
        assert_eq!(pose_from_index(i as i64), Some(a));
        for &b in &ALL_POSES[i + 1..] {
            let gap = max_gap(&skeleton(&anim(a)), &skeleton(&anim(b)));
            assert!(gap >= 4.0, "{a:?} and {b:?} look alike (gap {gap} px)");
        }
    }
    assert_eq!(pose_from_index(11), None);
    assert_eq!(pose_from_index(-1), None);
}

#[test]
fn dash_directions_look_different_from_each_other_and_from_other_poses() {
    let dashes: Vec<Skeleton> = [(true, 0), (true, -1), (true, 1), (false, -1), (false, 1)]
        .iter()
        .map(|&(dash_forward, dash_vertical)| {
            skeleton(&Anim {
                dash_forward,
                dash_vertical,
                // Pendant le dash (9 pas) ; le dernier pas est le freinage, commun aux directions.
                age: 3,
                ..anim(Pose::Dash)
            })
        })
        .collect();
    for (i, d) in dashes.iter().enumerate() {
        for other in &dashes[i + 1..] {
            assert!(
                max_gap(d, other) >= 4.0,
                "dash {i}: gap {}",
                max_gap(d, other)
            );
        }
        for pose in ALL_POSES.into_iter().filter(|&q| q != Pose::Dash) {
            assert!(
                max_gap(d, &skeleton(&anim(pose))) >= 4.0,
                "dash {i} looks like {pose:?}"
            );
        }
    }
}

#[test]
fn left_is_the_exact_mirror_of_right() {
    for a in every_frame().into_iter().filter(|a| a.right) {
        let left = skeleton(&Anim { right: false, ..a });
        let right = skeleton(&a);
        for (l, r) in left.points().iter().zip(right.points()) {
            assert_eq!((l.x, l.y), (-r.x, r.y), "{a:?}");
        }
    }
}

#[test]
fn stretch_and_squash_last_four_to_six_images() {
    assert!((4..=6).contains(&STRETCH_STEPS));
    assert!((4..=6).contains(&SQUASH_STEPS));
    for pose in [Pose::Jump, Pose::WallJump] {
        let factors: Vec<f64> = (0..STRETCH_STEPS + 3)
            .map(|age| stretch(&Anim { age, ..anim(pose) }))
            .collect();
        let shown = factors.iter().filter(|&&f| f > 0.0).count() as u32;
        assert_eq!(shown, STRETCH_STEPS, "{pose:?}: {factors:?}");
        assert_eq!(factors[0], 1.0);
        assert!(factors.windows(2).all(|w| w[0] >= w[1]));
        assert_eq!(factors[STRETCH_STEPS as usize], 0.0);
    }
    // Pas d'étirement hors du saut du sol et du saut mural, ni au-delà de l'âge.
    for pose in ALL_POSES
        .into_iter()
        .filter(|p| !matches!(p, Pose::Jump | Pose::WallJump))
    {
        assert_eq!(
            stretch(&Anim {
                age: 0,
                ..anim(pose)
            }),
            0.0,
            "{pose:?}"
        );
    }
    let factors: Vec<f64> = (0..SQUASH_STEPS + 3)
        .map(|age| {
            squash(&Anim {
                land_age: Some(age),
                ..anim(Pose::Land)
            })
        })
        .collect();
    assert_eq!(
        factors.iter().filter(|&&f| f > 0.0).count() as u32,
        SQUASH_STEPS
    );
    assert_eq!(factors[0], 1.0);
    assert!(factors.windows(2).all(|w| w[0] >= w[1]));
    // Jamais atterri : aucun écrasement.
    assert_eq!(squash(&anim(Pose::Idle)), 0.0);
}

#[test]
fn stretch_and_squash_change_the_drawing() {
    let relaxed = skeleton(&anim(Pose::Jump));
    let first = skeleton(&Anim {
        age: 0,
        ..anim(Pose::Jump)
    });
    assert!(max_gap(&relaxed, &first) >= 2.0, "the stretch is visible");
    // Étirement : le dessin ne dépasse pas la hauteur de la boîte, il la remplit.
    let top = first.head.y - HEAD_RADIUS;
    assert!(
        (top + HEIGHT).abs() < 0.2,
        "stretched figure fills the box: {top}"
    );

    // Écrasement : par-dessus la course (J20) et l'arrêt, le corps est plus bas.
    for pose in [Pose::Idle, Pose::Run, Pose::Land] {
        let plain = skeleton(&anim(pose));
        let squashed = skeleton(&Anim {
            land_age: Some(0),
            ..anim(pose)
        });
        assert!(
            squashed.head.y > plain.head.y + 5.0,
            "{pose:?} is lower when squashed"
        );
        // La tête garde sa taille : seule sa position change.
        assert_eq!(squashed.head.x, plain.head.x);
        // À la dernière image, l'écrasement est presque fini ; ensuite plus rien.
        let end = skeleton(&Anim {
            land_age: Some(SQUASH_STEPS),
            ..anim(pose)
        });
        assert_eq!(end, plain);
    }
}

#[test]
fn run_and_hang_cycles_follow_the_step_count_only() {
    // Même âge, même dessin ; un cycle plus tard, le même dessin (pas d'horloge, critère de
    // reproductibilité).
    let a = Anim {
        age: 7,
        ..anim(Pose::Run)
    };
    assert_eq!(skeleton(&a), skeleton(&a));
    assert_eq!(
        skeleton(&a),
        skeleton(&Anim {
            age: 7 + RUN_CYCLE_STEPS,
            ..a
        })
    );
    assert_ne!(skeleton(&a), skeleton(&Anim { age: 8, ..a }));
    let h = Anim {
        age: 5,
        ..anim(Pose::Ceiling)
    };
    assert_eq!(
        skeleton(&h),
        skeleton(&Anim {
            age: 5 + HANG_CYCLE_STEPS,
            ..h
        })
    );
    assert_ne!(skeleton(&h), skeleton(&Anim { age: 10, ..h }));
}

#[test]
fn recharge_bar_is_full_at_zero_and_proportional() {
    assert_eq!(recharge_fill(0), 1.0);
    assert_eq!(recharge_fill(DASH_COOLDOWN_STEPS), 0.0);
    assert_eq!(recharge_fill(45), 0.5);
    for cd in 0..=DASH_COOLDOWN_STEPS {
        let want = f64::from(DASH_COOLDOWN_STEPS - cd) / f64::from(DASH_COOLDOWN_STEPS);
        assert!((recharge_fill(cd) - want).abs() < 1e-12);
    }
    // Hors plage : jamais au-delà de vide.
    assert_eq!(recharge_fill(200), 0.0);
    // Sous les pieds, centré, aussi large que la boîte.
    let [a, b] = recharge_bar(Px { x: 100.0, y: 300.0 });
    assert_eq!((a.x, b.x), (86.0, 114.0));
    assert!(a.y > 300.0 && a.y == b.y);
}

#[test]
fn anim_reads_the_view() {
    let mut game = Sandbox::new(1, 1, ArenaId::TestArena);
    for _ in 0..3 {
        game.advance(&[StepInput::default()]);
    }
    let view = game.view(0);
    let a = anim_of(&view, game.step());
    assert_eq!(a.pose, view.pose);
    assert_eq!(a.age, game.step() - view.pose_since);
    assert_eq!(a.right, view.facing == Facing::Right);
    assert_eq!(a.land_age, None);
}

fn press(held: bool, pressed: bool) -> Button {
    Button { pressed, held }
}

/// Entrées tirées au sort, tenues quelques pas, pour que la simulation passe par toutes les
/// poses (xorshift, sans dépendance).
fn random_inputs(seed: u64, steps: usize) -> Vec<StepInput> {
    let mut x = seed | 1;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    let mut out = Vec::new();
    while out.len() < steps {
        let r = next();
        let hold = 3 + (r % 18) as usize;
        let horizontal = match (r >> 8) % 3 {
            0 => sb_sim::Horizontal::None,
            1 => sb_sim::Horizontal::Left,
            _ => sb_sim::Horizontal::Right,
        };
        let vertical = match (r >> 12) % 4 {
            0 => sb_sim::Vertical::Up,
            1 | 2 => sb_sim::Vertical::Down,
            _ => sb_sim::Vertical::None,
        };
        let jump = (r >> 16) % 3 != 0;
        let dash = (r >> 20) % 5 == 0;
        for i in 0..hold {
            let current = StepInput {
                direction: Direction {
                    horizontal,
                    vertical,
                },
                jump: press(jump, jump && i == 0),
                action: Button::default(),
                defense: press(dash, dash && i == 0),
                parry: Button::default(),
            };
            out.push(current);
        }
    }
    out
}

#[test]
fn real_poses_fit_the_box_the_simulation_reports() {
    // Critère 36 sur la vraie simulation : pour chaque pas de parties aux entrées tirées au
    // sort, le squelette tient dans la boîte que la simulation expose, pose et boîte lues du
    // dernier pas.
    let mut seen = [false; 11];
    let mut squashed_run = false;
    let mut stretched = false;
    for (arena, seed) in [
        (ArenaId::TestArena, 11),
        (ArenaId::TestArena, 12),
        (ArenaId::TestArena, 13),
        (ArenaId::TestTrack, 14),
    ] {
        let mut game = Sandbox::new(1, 7, arena);
        for input in random_inputs(seed, 6000) {
            game.advance(&[input]);
            let view = game.view(0);
            let a = anim_of(&view, game.step());
            let sk = skeleton(&a);
            let box_h = units_to_px(view.body_size.y);
            assert!(
                sk.body_inside_box(box_h),
                "step {}: {a:?} in a box of {box_h} px: {sk:?}",
                game.step()
            );
            seen[view.pose as usize] = true;
            squashed_run |= a.pose == Pose::Run && squash(&a) > 0.0;
            stretched |= stretch(&a) > 0.0;
        }
    }
    assert!(
        seen.iter().all(|&s| s),
        "poses reached by the random run: {seen:?}"
    );
    assert!(squashed_run, "a landing with a held direction was drawn");
    assert!(stretched);
}

/// `PlayerView` fait à la main : tout à zéro, regard et vitesse au choix.
fn hand_view(pose: Pose, facing: Facing, vel_x: i32, dash_h: Horizontal) -> PlayerView {
    PlayerView {
        prev_pos: Vec2::default(),
        pos: Vec2::default(),
        vel: Vec2 { x: vel_x, y: 0 },
        body_size: Vec2 {
            x: BODY_WIDTH,
            y: BODY_HEIGHT,
        },
        facing,
        pose,
        pose_since: 0,
        landed_at: 0,
        dash_dir: Direction {
            horizontal: dash_h,
            vertical: Vertical::None,
        },
        dash_cooldown: 0,
        dash_refused_at: 0,
        dash_early_at: 0,
    }
}

fn drawn_right(pose: Pose, facing: Facing, vel_x: i32, dash_h: Horizontal) -> bool {
    anim_of(&hand_view(pose, facing, vel_x, dash_h), 5).right
}

#[test]
fn slide_is_drawn_in_the_direction_of_movement() {
    use Facing::{Left, Right};
    let n = Horizontal::None;
    // Vitesse vers la gauche, regard à droite : dessiné à gauche (et le miroir).
    assert!(!drawn_right(Pose::Slide, Right, -300 * 256, n));
    assert!(drawn_right(Pose::Slide, Left, 300 * 256, n));
    // Vitesse nulle : le regard décide.
    assert!(drawn_right(Pose::Slide, Right, 0, n));
    assert!(!drawn_right(Pose::Slide, Left, 0, n));
}

#[test]
fn dash_is_drawn_in_the_direction_of_the_dash() {
    use Facing::{Left, Right};
    // Dash à gauche, regard à droite : dessiné à gauche (et le miroir), quelle que soit la vitesse.
    assert!(!drawn_right(Pose::Dash, Right, 0, Horizontal::Left));
    assert!(drawn_right(Pose::Dash, Left, 0, Horizontal::Right));
    assert!(!drawn_right(Pose::Dash, Right, 500 * 256, Horizontal::Left));
    // Dash vertical : le regard décide.
    assert!(drawn_right(Pose::Dash, Right, 0, Horizontal::None));
    assert!(!drawn_right(Pose::Dash, Left, 0, Horizontal::None));
}

#[test]
fn wall_jump_is_drawn_by_the_sign_of_the_speed() {
    use Facing::{Left, Right};
    let n = Horizontal::None;
    // Regard figé à droite, mais la vitesse est repartie vers la gauche : dessiné à gauche.
    assert!(!drawn_right(Pose::WallJump, Right, -100 * 256, n));
    assert!(drawn_right(Pose::WallJump, Left, 100 * 256, n));
    // Vitesse nulle : le regard.
    assert!(drawn_right(Pose::WallJump, Right, 0, n));
    assert!(!drawn_right(Pose::WallJump, Left, 0, n));
}

#[test]
fn other_poses_follow_the_facing_whatever_the_speed() {
    use Facing::{Left, Right};
    for pose in ALL_POSES
        .into_iter()
        .filter(|p| !matches!(p, Pose::Slide | Pose::Dash | Pose::WallJump))
    {
        assert!(
            drawn_right(pose, Right, -300 * 256, Horizontal::Left),
            "{pose:?}"
        );
        assert!(
            !drawn_right(pose, Left, 300 * 256, Horizontal::Right),
            "{pose:?}"
        );
    }
}

#[test]
fn double_jump_knees_are_against_the_chest() {
    // Critère 35, « en boule » : les genoux sont au-dessus des hanches et au-dessous des
    // épaules, le tout dans la boîte.
    for right in [true, false] {
        // Dès la première image (spec 011, critère 6) : la boule n'attend pas.
        let sk = skeleton(&Anim {
            right,
            age: 0,
            ..anim(Pose::DoubleJump)
        });
        assert!(sk.body_inside_box(HEIGHT));
        let shoulder = sk.torso[1];
        for leg in sk.legs {
            let (hip, knee) = (leg[0], leg[1]);
            assert!(
                knee.y < hip.y - 5.0,
                "knee above the hip: {knee:?} vs {hip:?}"
            );
            assert!(
                knee.y > shoulder.y,
                "knee below the shoulder: {knee:?} vs {shoulder:?}"
            );
        }
    }
}

#[test]
fn slide_neck_is_visible() {
    // Le cou dépasse les bouts arrondis : plus long que le trait, donc un vrai trait visible.
    let sk = skeleton(&anim(Pose::Slide));
    let len =
        ((sk.neck[0].x - sk.neck[1].x).powi(2) + (sk.neck[0].y - sk.neck[1].y).powi(2)).sqrt();
    assert!(len > STROKE, "neck of {len} px");
    assert!(sk.body_inside_box(SLIDE_BOX_HEIGHT));
}

/// Bas et droite tenus, saut au choix.
fn down_right(jump: bool) -> StepInput {
    StepInput {
        direction: Direction {
            horizontal: sb_sim::Horizontal::Right,
            vertical: Vertical::Down,
        },
        jump: Button {
            pressed: jump,
            held: jump,
        },
        ..StepInput::default()
    }
}

#[test]
fn slide_pose_kept_in_the_air_is_drawn_on_the_feet() {
    // Saut de glissade Bas tenu (demandé par Tom le 18 décembre 2026) : la pose reste `Slide`
    // en l'air, avec la boîte debout (28 × 96). Le dessin ne lit pas la boîte : c'est
    // exactement celui de la glissade au sol, posé sur le milieu des pieds, chevilles au bas de
    // la boîte, sans flotter ni s'étirer vers le haut de la boîte debout.
    let mut game = Sandbox::new(1, 7, ArenaId::TestTrack);
    let run = StepInput {
        direction: Direction {
            horizontal: sb_sim::Horizontal::Right,
            vertical: Vertical::None,
        },
        ..StepInput::default()
    };
    for _ in 0..6 {
        game.advance(&[run]);
    }
    game.advance(&[down_right(false)]);
    let ground = game.view(0);
    assert_eq!(
        (ground.pose, ground.body_size.y),
        (Pose::Slide, SLIDE_HEIGHT)
    );
    let on_ground = skeleton(&anim_of(&ground, game.step()));
    assert!(on_ground.body_inside_box(SLIDE_BOX_HEIGHT));

    game.advance(&[down_right(true)]);
    let mut air_steps = 0;
    loop {
        let view = game.view(0);
        if view.vel.y == 0 {
            break;
        }
        air_steps += 1;
        assert_eq!((view.pose, view.body_size.y), (Pose::Slide, BODY_HEIGHT));
        let a = anim_of(&view, game.step());
        assert!(a.right);
        let sk = skeleton(&a);
        assert_eq!(
            max_gap(&sk, &on_ground),
            0.0,
            "same drawing as on the ground"
        );
        assert!(sk.body_inside_box(units_to_px(view.body_size.y)));
        assert!(
            sk.body_inside_box(SLIDE_BOX_HEIGHT),
            "not stretched to the standing box"
        );
        for leg in &sk.legs {
            assert_eq!(leg[2].y, ANKLE_Y, "ankles on the bottom of the box");
        }
        game.advance(&[down_right(false)]);
    }
    assert!(air_steps > 30, "{air_steps} steps in the air");
}

#[test]
fn wall_dust_is_only_during_the_wall_slide_and_has_three_puffs_at_most() {
    for pose in [Pose::Idle, Pose::Run, Pose::WallJump, Pose::Fall] {
        assert!(wall_dust(&anim(pose), 0.0).is_empty(), "{pose:?}");
    }
    for age in [0, 1, 8, 20, 90] {
        let puffs = wall_dust(
            &Anim {
                age,
                ..anim(Pose::WallSlide)
            },
            0.5,
        );
        assert!(
            puffs.len() <= WALL_DUST_PUFFS,
            "{} puffs at {age}",
            puffs.len()
        );
        assert!(!puffs.is_empty());
    }
}

#[test]
fn wall_dust_comes_from_the_wall_side_and_is_a_pure_function_of_the_age() {
    let slide = |right, age| Anim {
        right,
        age,
        ..anim(Pose::WallSlide)
    };
    // Dès le premier pas il y a de la poussière, du côté du mur, et à gauche c'est le miroir.
    let (r, l) = (
        wall_dust(&slide(true, 0), 0.0),
        wall_dust(&slide(false, 0), 0.0),
    );
    assert_eq!(r.len(), l.len());
    for ((a, ra), (b, rb)) in r.iter().zip(&l) {
        assert!(a.x > 0.0 && (a.x + b.x).abs() < 1e-9 && a.y == b.y && ra == rb);
    }
    // Rien ne se souvient d'un appel à l'autre : après des âges croissants puis un âge plus
    // ancien, le résultat d'un âge est celui de son premier appel.
    let first: Vec<_> = (0..60u32)
        .map(|age| wall_dust(&slide(true, age), 0.25))
        .collect();
    for age in [59u32, 3, 30, 3, 0, 44] {
        assert_eq!(
            wall_dust(&slide(true, age), 0.25),
            first[age as usize],
            "age {age}"
        );
    }
}

#[test]
fn wall_slide_hand_is_flat_on_the_wall_and_the_arm_stays_within_six_px() {
    for right in [true, false] {
        let sk = skeleton(&Anim {
            right,
            ..anim(Pose::WallSlide)
        });
        let side = if right { 1.0 } else { -1.0 };
        let hand = sk.arms[1][2];
        assert!(hand.x * side >= BOX_WIDTH / 2.0 - 0.5, "hand at {hand:?}");
        for q in sk.arms.iter().flatten() {
            assert!(q.x.abs() <= BOX_WIDTH / 2.0 + 6.0, "arm point {q:?}");
        }
    }
}
