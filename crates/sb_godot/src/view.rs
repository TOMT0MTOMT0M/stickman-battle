//! Conversion en px et interpolation de l'affichage (ADR 0003, ADR 0006 section 3).
//!
//! Fonctions pures, sans Godot : testables avec `cargo test`. Godot ne décide rien ici,
//! il dessine ce qui sort de ces fonctions. Les flottants sont permis dans cette crate
//! (affichage seulement) ; la simulation, elle, n'en a aucun.

use sb_sim::{PlayerView, Rect, STEPS_PER_SECOND, UNITS_PER_PIXEL, Vec2};

/// Zoom d'affichage de l'ADR 0003 : le stickman de 96 px de simulation mesure 130 px à l'écran.
/// Constante unique : c'est la seule à changer pour régler l'échelle. Godot la lit via le pont.
pub const ZOOM_NUMERATOR: u32 = 130;
pub const ZOOM_DENOMINATOR: u32 = 96;

/// Un point ou une taille, en px de simulation (avant zoom), y vers le bas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Px {
    pub x: f64,
    pub y: f64,
}

/// Un rectangle en px de simulation : coin haut gauche et taille.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PxRect {
    pub pos: Px,
    pub size: Px,
}

pub fn zoom() -> f64 {
    f64::from(ZOOM_NUMERATOR) / f64::from(ZOOM_DENOMINATOR)
}

pub fn units_to_px(units: i32) -> f64 {
    f64::from(units) / f64::from(UNITS_PER_PIXEL)
}

fn vec_to_px(v: Vec2) -> Px {
    Px {
        x: units_to_px(v.x),
        y: units_to_px(v.y),
    }
}

/// Cadre ou solide de l'arène, en px de simulation.
pub fn rect_to_px(rect: Rect) -> PxRect {
    let min = vec_to_px(rect.min);
    let max = vec_to_px(rect.max);
    PxRect {
        pos: min,
        size: Px {
            x: max.x - min.x,
            y: max.y - min.y,
        },
    }
}

/// `prev_pos + (pos - prev_pos) × alpha`, `alpha` ramené entre 0 et 1.
/// Aucun cas particulier pour une réapparition : la simulation met alors `prev_pos = pos`.
pub fn interpolated_pos(view: &PlayerView, alpha: f64) -> Px {
    let alpha = alpha.clamp(0.0, 1.0);
    let prev = vec_to_px(view.prev_pos);
    let pos = vec_to_px(view.pos);
    Px {
        x: prev.x + (pos.x - prev.x) * alpha,
        y: prev.y + (pos.y - prev.y) * alpha,
    }
}

/// Boîte du corps : position interpolée (milieu des pieds), taille du dernier pas.
/// La boîte va de `x - w/2` à `x + w/2` et de `y - h` à `y`.
pub fn body_box(view: &PlayerView, alpha: f64) -> PxRect {
    let feet = interpolated_pos(view, alpha);
    let size = vec_to_px(view.body_size);
    PxRect {
        pos: Px {
            x: feet.x - size.x / 2.0,
            y: feet.y - size.y,
        },
        size,
    }
}

/// Cadence provisoire de l'affichage : transforme le temps écoulé en pas de simulation dus
/// et en `alpha`. La vraie boucle (rattrapage, paniques) est la tâche 11 ; celle-ci sert à
/// montrer l'interpolation et à tester le critère 38.
#[derive(Clone, Copy, Debug, Default)]
pub struct StepClock {
    accumulated: f64,
}

impl StepClock {
    /// Au plus 5 pas rattrapés par image (spec 001, « Ralentissement de l'affichage ») :
    /// le retard au-delà est abandonné, le jeu ralentit, aucun pas n'est sauté.
    pub const MAX_STEPS_PER_FRAME: u32 = 5;

    const STEP_SECONDS: f64 = 1.0 / STEPS_PER_SECOND as f64;

    /// Ajoute `dt` secondes et rend le nombre de pas à simuler avant d'afficher.
    pub fn push(&mut self, dt: f64) -> u32 {
        self.accumulated += dt.max(0.0);
        let mut steps = 0;
        while self.accumulated >= Self::STEP_SECONDS && steps < Self::MAX_STEPS_PER_FRAME {
            self.accumulated -= Self::STEP_SECONDS;
            steps += 1;
        }
        if steps == Self::MAX_STEPS_PER_FRAME {
            // Seule la fraction de pas reste : le retard entier est abandonné.
            self.accumulated %= Self::STEP_SECONDS;
        }
        steps
    }

    /// Avancement dans le pas courant, dans [0, 1].
    pub fn alpha(&self) -> f64 {
        (self.accumulated / Self::STEP_SECONDS).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_sim::{ArenaId, BODY_HEIGHT, BODY_WIDTH, Direction, Facing, Pose, SLIDE_HEIGHT};

    fn px(v: i32) -> i32 {
        v * UNITS_PER_PIXEL
    }

    fn view(prev: (i32, i32), pos: (i32, i32), height: i32) -> PlayerView {
        PlayerView {
            prev_pos: Vec2 {
                x: prev.0,
                y: prev.1,
            },
            pos: Vec2 { x: pos.0, y: pos.1 },
            vel: Vec2::default(),
            body_size: Vec2 {
                x: BODY_WIDTH,
                y: height,
            },
            facing: Facing::Right,
            pose: Pose::Idle,
            pose_since: 0,
            landed_at: 0,
            dash_dir: Direction::default(),
            dash_cooldown: 0,
            dash_refused_at: 0,
            dash_early_at: 0,
        }
    }

    #[test]
    fn zoom_is_130_over_96() {
        assert_eq!(ZOOM_NUMERATOR, 130);
        assert_eq!(ZOOM_DENOMINATOR, 96);
        // Un stickman de 96 px de simulation mesure 130 px à l'écran (critère 30).
        let body = units_to_px(BODY_HEIGHT) * zoom();
        assert!((body - 130.0).abs() < 1e-9, "{body}");
    }

    #[test]
    fn units_convert_to_px() {
        assert_eq!(units_to_px(256), 1.0);
        assert_eq!(units_to_px(-128), -0.5);
        assert_eq!(units_to_px(0), 0.0);
    }

    #[test]
    fn arena_frames_fit_a_1080p_screen_once_zoomed() {
        // Critère 30 : l'arène entière tient dans 1920 x 1080 au zoom de 130/96,
        // pour les arènes actuelles, quelles que soient leurs dimensions exactes.
        let frame = rect_to_px(ArenaId::TestArena.data().frame);
        assert!(frame.size.x * zoom() <= 1920.0, "{}", frame.size.x * zoom());
        assert!(frame.size.y * zoom() <= 1080.0, "{}", frame.size.y * zoom());
    }

    #[test]
    fn maximum_arena_size_fits_a_1080p_screen() {
        // Calcul pur sur la taille maximale de la spec (1 417 x 797 px), sans arène de sb_sim.
        let max = rect_to_px(Rect {
            min: Vec2 { x: 0, y: 0 },
            max: Vec2 {
                x: px(1417),
                y: px(797),
            },
        });
        assert_eq!(
            max.size,
            Px {
                x: 1417.0,
                y: 797.0
            }
        );
        assert!(max.size.x * zoom() <= 1920.0);
        assert!(max.size.y * zoom() <= 1080.0);
        // Elle remplit presque tout l'écran : moins de 4 px de marge au total par axe.
        assert!(1920.0 - max.size.x * zoom() < 4.0);
        assert!(1080.0 - max.size.y * zoom() < 4.0);
    }

    #[test]
    fn solids_are_inside_the_frame_in_px() {
        for id in [ArenaId::TestArena, ArenaId::TestTrack] {
            let arena = id.data();
            let frame = rect_to_px(arena.frame);
            for solid in arena.solids {
                let s = rect_to_px(*solid);
                assert!(s.pos.x >= frame.pos.x && s.pos.y >= frame.pos.y);
                assert!(s.pos.x + s.size.x <= frame.pos.x + frame.size.x);
                assert!(s.pos.y + s.size.y <= frame.pos.y + frame.size.y);
                assert!(s.size.x > 0.0 && s.size.y > 0.0);
            }
        }
    }

    #[test]
    fn interpolation_follows_prev_plus_delta_times_alpha() {
        let v = view((px(100), px(500)), (px(109), px(491)), BODY_HEIGHT);
        assert_eq!(interpolated_pos(&v, 0.0), Px { x: 100.0, y: 500.0 });
        assert_eq!(interpolated_pos(&v, 1.0), Px { x: 109.0, y: 491.0 });
        assert_eq!(interpolated_pos(&v, 0.5), Px { x: 104.5, y: 495.5 });
        // alpha hors de [0, 1] est ramené dedans.
        assert_eq!(interpolated_pos(&v, -3.0), Px { x: 100.0, y: 500.0 });
        assert_eq!(interpolated_pos(&v, 7.0), Px { x: 109.0, y: 491.0 });
    }

    #[test]
    fn box_size_and_pose_come_from_the_last_step() {
        // Pied au milieu, boîte de x - w/2 à x + w/2 et de y - h à y.
        let standing = view((px(100), px(500)), (px(110), px(500)), BODY_HEIGHT);
        let b = body_box(&standing, 0.0);
        assert_eq!(b.pos, Px { x: 86.0, y: 404.0 });
        assert_eq!(b.size, Px { x: 28.0, y: 96.0 });
        // En glissade, la taille vient du dernier pas et ne dépend pas d'alpha.
        let sliding = view((px(100), px(500)), (px(110), px(500)), SLIDE_HEIGHT);
        for alpha in [0.0, 0.25, 0.5, 1.0] {
            let b = body_box(&sliding, alpha);
            assert_eq!(b.size, Px { x: 28.0, y: 48.0 });
            assert_eq!(b.pos.y + b.size.y, 500.0);
        }
    }

    #[test]
    fn respawn_interpolates_nothing() {
        // La simulation met prev_pos = pos à une réapparition : l'affichage reste immobile.
        let spawn = (px(200), px(757));
        let v = view(spawn, spawn, BODY_HEIGHT);
        let first = interpolated_pos(&v, 0.0);
        assert_eq!(first, Px { x: 200.0, y: 757.0 });
        for alpha in [0.1, 0.5, 0.99, 1.0] {
            assert_eq!(interpolated_pos(&v, alpha), first);
        }
    }

    /// Vue au pas `n` d'un stickman à vitesse constante : 9 px par pas (2 304 unités).
    fn constant_speed_view(n: i32) -> PlayerView {
        const PER_STEP: i32 = 2_304;
        let at = |k: i32| (px(200) + k * PER_STEP, px(757));
        view(at((n - 1).max(0)), at(n), BODY_HEIGHT)
    }

    #[test]
    fn criterion_38_display_never_goes_back_and_stays_between_the_last_two_steps() {
        // Hypothèse explicite : vitesse constante, vues construites à la main.
        let v = constant_speed_view(5);
        assert_eq!(v.pos.x - v.prev_pos.x, 2_304);
        for hz in [60.0_f64, 144.0, 240.0] {
            let mut clock = StepClock::default();
            let dt = 1.0 / hz;
            let frames = (hz * 1.5) as u32;
            let mut step = 0;
            let mut last_x = f64::NEG_INFINITY;
            let mut advanced_within_step = 0;
            let mut strictly_before_pos = 0;
            for frame in 0..frames {
                let steps_before = step;
                step += clock.push(dt) as i32;
                let v = constant_speed_view(step);
                let alpha = clock.alpha();
                let shown = interpolated_pos(&v, alpha);
                let (prev, pos) = (units_to_px(v.prev_pos.x), units_to_px(v.pos.x));
                assert!(
                    shown.x >= last_x,
                    "{hz} Hz, frame {frame}: {} after {last_x}",
                    shown.x
                );
                assert!(
                    shown.x >= prev && shown.x <= pos,
                    "{hz} Hz, frame {frame}: {} not in [{prev}, {pos}]",
                    shown.x
                );
                // Le corps affiché garde la taille du dernier pas.
                assert_eq!(body_box(&v, alpha).size, Px { x: 28.0, y: 96.0 });
                // Entre deux pas, l'affichage doit avancer : il n'est pas collé à `pos`.
                if step == steps_before && step > 0 && shown.x > last_x {
                    advanced_within_step += 1;
                }
                if step > 0 && shown.x < pos {
                    strictly_before_pos += 1;
                }
                last_x = shown.x;
            }
            if hz > 60.0 {
                assert!(
                    advanced_within_step > 0,
                    "{hz} Hz: no motion between two steps"
                );
                assert!(
                    strictly_before_pos > 0,
                    "{hz} Hz: display always equals pos"
                );
            }
        }
    }

    #[test]
    fn clock_alpha_stays_in_range_and_caps_catch_up() {
        let mut clock = StepClock::default();
        assert_eq!(clock.push(0.0), 0);
        assert_eq!(clock.alpha(), 0.0);
        assert_eq!(clock.push(1.0 / 120.0), 0);
        assert!((clock.alpha() - 0.5).abs() < 1e-9);
        // Spec 001 : 5 pas rattrapés au plus par image.
        assert_eq!(StepClock::MAX_STEPS_PER_FRAME, 5);
        assert_eq!(clock.push(10.0), 5);
        assert!((0.0..=1.0).contains(&clock.alpha()));
    }

    #[test]
    fn long_stall_drops_the_backlog() {
        let mut clock = StepClock::default();
        assert_eq!(clock.push(10.0), 5);
        // Seule la fraction de pas survit : une image normale ensuite ne simule qu'un pas
        // (ou zéro), jamais les pas de retard abandonnés.
        assert!(clock.alpha() < 1.0);
        let next = clock.push(1.0 / 60.0);
        assert!(next <= 1, "{next} steps after a stall");
        assert_eq!(clock.push(1.0 / 60.0), 1);
    }
}
