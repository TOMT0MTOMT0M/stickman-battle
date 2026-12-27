//! Conversion en px et interpolation de l'affichage (ADR 0003, ADR 0006 section 3).
//!
//! Fonctions pures, sans Godot : testables avec `cargo test`. Godot ne décide rien ici,
//! il dessine ce qui sort de ces fonctions. Les flottants sont permis dans cette crate
//! (affichage seulement) ; la simulation, elle, n'en a aucun.

use sb_sim::{
    FighterAction, FighterView, MatchPhase, MatchView, PlayerView, Pose, Rect, STEPS_PER_SECOND,
    Sabre, UNITS_PER_PIXEL, Vec2, WallsView,
};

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

pub(crate) fn vec_to_px(v: Vec2) -> Px {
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

/// Solides du Sabre à dessiner (spec 009, critère 5) : ceux du dernier pas (`Sabre::solids` :
/// mur de gauche, mur de droite, plafond, sol), la face intérieure de chaque mur interpolée entre
/// le pas précédent et le dernier, comme `interpolated_pos`. Lecture seule de la vue : aucune
/// règle ici.
pub fn sabre_solids(solids: &[Rect; 4], walls: &WallsView, alpha: f64) -> [PxRect; 4] {
    let alpha = alpha.clamp(0.0, 1.0);
    let lerp = |prev: i32, now: i32| {
        let (prev, now) = (units_to_px(prev), units_to_px(now));
        prev + (now - prev) * alpha
    };
    let mut out = solids.map(rect_to_px);
    let left = lerp(walls.prev_left, walls.left);
    out[0].size.x = left - out[0].pos.x;
    let right = lerp(walls.prev_right, walls.right);
    let end = out[1].pos.x + out[1].size.x;
    out[1].pos.x = right;
    out[1].size.x = end - right;
    out
}

/// Tous les solides du Sabre à dessiner (spec 016) : les quatre côtés (`sabre_solids`), puis les
/// solides intérieurs de l'arène, fixes. Un mur qui avance recouvre la corniche : les deux ont la
/// même couleur.
pub fn sabre_shown_solids(sabre: &Sabre, alpha: f64) -> Vec<PxRect> {
    let sides = sabre_solids(&sabre.solids(), &sabre.walls_view(), alpha);
    let inner = sabre.inner_solids().iter().map(|solid| rect_to_px(*solid));
    sides.into_iter().chain(inner).collect()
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

/// Centre de la caméra sur l'axe horizontal, en px de simulation (critère 33).
///
/// Centrée sur `shown_x`, la position AFFICHÉE (interpolée) du stickman : jamais celle du
/// dernier pas, sinon le stickman tremblerait à l'écran entre deux pas. Sans lissage, bloquée
/// aux deux bouts du cadre. Si le cadre est plus étroit que la zone visible, la caméra reste
/// fixe au centre du cadre (arène de test).
pub fn camera_center_x(
    shown_x: f64,
    frame_min_x: f64,
    frame_width: f64,
    visible_width: f64,
) -> f64 {
    if frame_width <= visible_width {
        return frame_min_x + frame_width / 2.0;
    }
    let half = visible_width / 2.0;
    shown_x.clamp(frame_min_x + half, frame_min_x + frame_width - half)
}

/// Centre complet de la caméra (critère 33), en px de simulation : horizontalement la position
/// AFFICHÉE du joueur (`prev_pos` + (`pos` - `prev_pos`) × `alpha`, celle que dessine le stickman)
/// passée à [`camera_center_x`], verticalement le milieu du cadre. `visible` : zone montrée.
pub fn camera_center(view: &PlayerView, alpha: f64, offset: Px, frame: PxRect, visible: Px) -> Px {
    Px {
        x: camera_center_x(
            interpolated_pos(view, alpha).x + offset.x,
            frame.pos.x,
            frame.size.x,
            visible.x,
        ),
        y: frame.pos.y + frame.size.y / 2.0,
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

/// Durée du signal de dash refusé ou pressé trop tôt, en pas (H, tâche 11) : le trait de
/// recharge clignote en gris pendant ce temps, à partir du pas du signal.
pub const DASH_FLASH_STEPS: u32 = 18;
/// Longueur d'une phase du clignotement, en pas (H, tâche 11) : grise, normale, grise... soit
/// trois allumages gris dans `DASH_FLASH_STEPS`.
pub const DASH_FLASH_PERIOD: u32 = 3;

/// Le trait de recharge doit-il être gris à ce pas ? `refused_at` et `early_at` sont les numéros de
/// pas de `PlayerView` (0 = jamais, toujours testé avant de calculer un âge, ADR 0006). Le plus
/// récent des deux signaux commande ; au pas du signal, le trait est déjà gris (âge 0).
pub fn dash_flash_gray(step: u32, refused_at: u32, early_at: u32) -> bool {
    let since = refused_at.max(early_at);
    if since == 0 || step < since {
        return false;
    }
    let age = step - since;
    age < DASH_FLASH_STEPS && (age / DASH_FLASH_PERIOD).is_multiple_of(2)
}

/// Faut-il jouer le son du refus faute de place ? Vrai une seule fois par numéro de pas : `mark`
/// est le dernier numéro joué (0 au lancement d'une partie). Plusieurs pas dans une image, ou
/// plusieurs images pour un pas : le numéro ne change pas, le son ne repart pas (ADR 0006).
pub fn refusal_sound_due(mark: &mut u32, refused_at: u32) -> bool {
    if refused_at > *mark {
        *mark = refused_at;
        true
    } else {
        false
    }
}

/// Numéro de pas du saut neuf du joueur : `pose_since` tant que la pose est `Jump`, 0 sinon. Le
/// double saut et le saut mural ont chacun leur son (`double_jump_signal`, `wall_jump_signal`).
/// Un saut en glissade (pose `Slide`) n'a pas de pose de saut : il n'a pas de son.
pub fn jump_signal(v: &PlayerView) -> u32 {
    pose_signal(v, Pose::Jump)
}

/// Numéro de pas du double saut : `pose_since` tant que la pose est `DoubleJump`, 0 sinon.
pub fn double_jump_signal(v: &PlayerView) -> u32 {
    pose_signal(v, Pose::DoubleJump)
}

/// Numéro de pas du saut mural : `pose_since` tant que la pose est `WallJump`, 0 sinon.
pub fn wall_jump_signal(v: &PlayerView) -> u32 {
    pose_signal(v, Pose::WallJump)
}

/// Numéro de pas du début d'une glissade : `pose_since` tant que la pose est `Slide`, 0 sinon.
pub fn slide_signal(v: &PlayerView) -> u32 {
    pose_signal(v, Pose::Slide)
}

fn pose_signal(v: &PlayerView, pose: Pose) -> u32 {
    if v.pose == pose { v.pose_since } else { 0 }
}

/// Âge de la pose de course (en pas) auquel un pied touche le sol pour la première fois : le pied
/// arrière passe sous la hanche au quart du cycle de `skeleton::RUN_CYCLE_STEPS`.
pub const FOOTSTEP_FIRST_AGE: u32 = crate::skeleton::RUN_CYCLE_STEPS / 4;
/// Pas entre deux contacts de pied : un demi-cycle (un pied, puis l'autre).
pub const FOOTSTEP_PERIOD: u32 = crate::skeleton::RUN_CYCLE_STEPS / 2;

/// Numéro de pas du dernier contact de pied de la course en cours (0 : aucun). `step` est le pas
/// affiché. Les contacts tombent à l'âge 6, 18, 30... de la pose `Run`, comme le dessin du cycle
/// (`skeleton::pose_rig`) : le son est celui du pied qui se pose à l'écran. Le numéro ne dépend
/// que de `pose_since` : le même contact garde le même numéro tant que la course dure, et une
/// course interrompue puis reprise repart d'un `pose_since` neuf.
pub fn footstep_signal(v: &PlayerView, step: u32) -> u32 {
    if v.pose != Pose::Run {
        return 0;
    }
    let age = step.saturating_sub(v.pose_since);
    if age < FOOTSTEP_FIRST_AGE {
        return 0;
    }
    let contacts = (age - FOOTSTEP_FIRST_AGE) / FOOTSTEP_PERIOD;
    v.pose_since + FOOTSTEP_FIRST_AGE + contacts * FOOTSTEP_PERIOD
}

/// Numéro de pas du dash en cours : `pose_since` tant que la pose est `Dash`, 0 sinon. Un dash
/// refusé ne passe pas à la pose `Dash` : son numéro est `dash_refused_at`.
pub fn dash_signal(v: &PlayerView) -> u32 {
    if v.pose == Pose::Dash {
        v.pose_since
    } else {
        0
    }
}

/// Numéro de pas du dernier atterrissage (0 : aucun).
pub fn landing_signal(v: &PlayerView) -> u32 {
    v.landed_at
}

/// Numéro de pas de la touche qui gagne la manche, lu sur le combattant touché : sa `hit_at`
/// pendant l'arrêt sur image de cette touche (la touche est au pas `phase_since - 1`) si elle
/// l'a mené à 0 touche ou si la manche est en mort subite, ou, une fois le match fini, la
/// dernière touche d'un combattant à 0. 0 sinon. Choix provisoire : « éliminer ou marquer »
/// est compris comme gagner la manche. Une touche au dernier pas du chrono, qui fait juger
/// l'horloge, n'est pas lue (le combattant garde des touches).
pub fn elimination_signal(f: &FighterView, m: &MatchView) -> u32 {
    let winning = f.touches_left == 0 || m.sudden_death;
    match m.phase {
        MatchPhase::HitStop if winning && f.hit_at + 1 == m.phase_since => f.hit_at,
        MatchPhase::Over if f.touches_left == 0 => f.hit_at,
        _ => 0,
    }
}

/// Numéro de pas du début d'un coup de sabre : `action_since` tant que l'action est `Active`
/// (la lame sort), 0 sinon.
pub fn attack_signal(f: &FighterView) -> u32 {
    action_signal(f, FighterAction::Active)
}

/// Numéro de pas d'une parade dans le vide : `action_since` tant que l'action est `ParryMissed`.
pub fn parry_missed_signal(f: &FighterView) -> u32 {
    action_signal(f, FighterAction::ParryMissed)
}

/// Numéro de pas du début de l'étourdissement : `action_since` tant que l'action est `Stunned`.
pub fn stunned_signal(f: &FighterView) -> u32 {
    action_signal(f, FighterAction::Stunned)
}

/// Numéro de pas du dernier choc entre deux lames (`clashed_at`, 0 : aucun). Les deux combattants
/// le portent : le son ne doit partir qu'une fois pour la paire.
pub fn clash_signal(f: &FighterView) -> u32 {
    f.clashed_at
}

fn action_signal(f: &FighterView, action: FighterAction) -> u32 {
    if f.action == action {
        f.action_since
    } else {
        0
    }
}

/// Repères des sons du match, par partie : où en est la lecture des phases (ADR 0011).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MatchMarks {
    /// Une phase de combat (`Fighting`, `HitStop`) a été vue depuis la dernière fin de manche.
    pub in_round: bool,
    /// Une phase `Neutral` a été vue depuis le dernier départ.
    pub armed: bool,
    /// La mort subite a déjà été vue (elle ne s'annonce qu'une fois).
    pub sudden_seen: bool,
    /// Numéro de pas de la dernière fin de manche jouée.
    pub round_end: u32,
    /// Numéro de pas du dernier départ joué.
    pub round_start: u32,
    /// Numéro de pas du dernier « Prêts ? » joué.
    pub ready: u32,
    /// Numéro de pas de la dernière annonce de mort subite jouée.
    pub sudden: u32,
    /// Numéro de pas de la dernière victoire jouée.
    pub over: u32,
}

/// Les événements du match lus sur une vue : un numéro de pas à jouer chacun (0 : aucun).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MatchSignals {
    pub end: u32,
    pub start: u32,
    pub ready: u32,
    pub sudden: u32,
    pub over: u32,
}

/// Événements du match lus sur une vue.
/// - Fin de manche : passage de `Fighting` ou `HitStop` à `Neutral` ou `Over`, numéro
///   `phase_since`.
/// - Départ : passage de `Neutral` à `Fighting`, numéro `phase_since` (la première manche aussi,
///   qui commence en `Neutral`).
/// - « Prêts ? » : la phase `Neutral`, numéro `phase_since` (au moins 1).
/// - Mort subite : la première vue avec `sudden_death`, numéro `phase_since` de ce moment.
/// - Victoire : la phase `Over`, numéro `phase_since`.
///
/// Le repère mémorise seulement la phase vue : le numéro de pas reste la règle qui empêche un son
/// en double sous rollback.
pub fn match_signals(m: &MatchView, marks: &mut MatchMarks) -> MatchSignals {
    let mut out = MatchSignals::default();
    match m.phase {
        MatchPhase::Fighting | MatchPhase::HitStop => {
            marks.in_round = true;
            if m.phase == MatchPhase::Fighting && marks.armed {
                marks.armed = false;
                out.start = m.phase_since;
            }
        }
        MatchPhase::Neutral | MatchPhase::Over => {
            if marks.in_round {
                marks.in_round = false;
                out.end = m.phase_since;
            }
            marks.armed = m.phase == MatchPhase::Neutral;
        }
    }
    match m.phase {
        MatchPhase::Neutral => out.ready = m.phase_since.max(1),
        MatchPhase::Over => out.over = m.phase_since.max(1),
        _ => {}
    }
    if m.sudden_death {
        if !marks.sudden_seen {
            marks.sudden_seen = true;
            out.sudden = m.phase_since.max(1);
        }
    } else {
        marks.sudden_seen = false;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_sim::{ArenaId, BODY_HEIGHT, BODY_WIDTH, Direction, Facing, Pose, SLIDE_HEIGHT};

    const NO_OFFSET: Px = Px { x: 0.0, y: 0.0 };

    // Spec 009, critère 5 : les murs du Sabre sont dessinés à leur place du moment, lue dans la
    // vue des murs à chaque pas, face intérieure interpolée ; plafond et sol ne bougent pas.
    // Partie jouée sans touche jusqu'à l'avance des murs : au départ, les solides sont ceux de
    // l'arène ; pendant l'avance, chaque face va de la place du pas précédent à celle du pas.
    #[test]
    fn sabre_walls_are_drawn_where_the_view_puts_them() {
        use sb_sim::{MiniGame, Sabre, StepInput};
        let mut game = Sabre::new(2, 3);
        let arena: Vec<PxRect> = ArenaId::Sabre
            .data()
            .solids
            .iter()
            .map(|r| rect_to_px(*r))
            .collect();
        let shown = sabre_solids(&game.solids(), &game.walls_view(), 0.5);
        assert_eq!(shown.as_slice(), arena.as_slice(), "at the start");
        while game.walls_view().advance_steps < 300 {
            game.advance(&[StepInput::default(); 2]);
        }
        let w = game.walls_view();
        assert!(w.prev_left < w.left && w.prev_right > w.right);
        for (alpha, left, right) in [
            (0.0, w.prev_left, w.prev_right),
            (1.0, w.left, w.right),
            (2.0, w.left, w.right),
        ] {
            let shown = sabre_solids(&game.solids(), &w, alpha);
            assert_eq!(shown[0].pos.x, 0.0);
            assert_eq!(
                shown[0].pos.x + shown[0].size.x,
                units_to_px(left),
                "{alpha}"
            );
            assert_eq!(shown[1].pos.x, units_to_px(right), "{alpha}");
            assert_eq!(shown[1].pos.x + shown[1].size.x, 1312.0, "{alpha}");
            assert_eq!(&shown[2..], &arena[2..], "ceiling and floor");
        }
        let half = sabre_solids(&game.solids(), &w, 0.5);
        let mid = (units_to_px(w.prev_left) + units_to_px(w.left)) / 2.0;
        assert!((half[0].size.x - mid).abs() < 1e-9);
        // The walls at 400 px: 456 and 856 px.
        while game.walls_view().advance_steps < 600 {
            game.advance(&[StepInput::default(); 2]);
        }
        game.advance(&[StepInput::default(); 2]);
        let shown = sabre_solids(&game.solids(), &game.walls_view(), 0.3);
        assert_eq!(shown[0].size.x, 456.0);
        assert_eq!(shown[1].pos.x, 856.0);
    }

    // Spec 016, critère 20 : au Sabre, l'image montre les solides de la simulation, les côtés puis
    // les solides intérieurs, à plusieurs places des murs. L'arène plate n'a que ses côtés.
    #[test]
    fn the_shown_sabre_solids_are_the_ones_of_the_simulation() {
        use sb_sim::{MiniGame, Sabre, SabreArenaId, StepInput};
        for arena in SabreArenaId::ALL {
            let mut game = Sabre::in_arena(2, 3, arena);
            for advance in [0, 150, 300, 450, 600] {
                while game.walls_view().advance_steps < advance {
                    game.advance(&[StepInput::default(); 2]);
                }
                // Le pas suivant : les murs sont arrêtés ou avancent, `alpha` 1 les met à leur
                // place du dernier pas.
                let shown = sabre_shown_solids(&game, 1.0);
                let simulated: Vec<PxRect> = game
                    .solids()
                    .iter()
                    .chain(game.inner_solids())
                    .map(|r| rect_to_px(*r))
                    .collect();
                assert_eq!(shown, simulated, "{arena:?}, {advance}");
                assert_eq!(&shown[4..], &simulated[4..]);
            }
            let inner = match arena {
                SabreArenaId::Flat => 0,
                SabreArenaId::Ledges | SabreArenaId::Dojo => 3,
                SabreArenaId::Well => 2,
            };
            assert_eq!(sabre_shown_solids(&game, 0.5).len(), 4 + inner);
            assert_eq!(
                &sabre_shown_solids(&game, 0.5)[..4],
                sabre_solids(&game.solids(), &game.walls_view(), 0.5).as_slice()
            );
        }
    }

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

    /// Largeur visible en 1080p : 1 920 px d'écran au zoom de 130/96.
    fn visible_width() -> f64 {
        1920.0 / zoom()
    }

    #[test]
    fn camera_is_centered_on_the_shown_position_far_from_the_ends() {
        let vw = visible_width();
        assert_eq!(camera_center_x(2000.0, 0.0, 4000.0, vw), 2000.0);
        assert_eq!(camera_center_x(1234.5, 0.0, 4000.0, vw), 1234.5);
    }

    #[test]
    fn camera_is_blocked_at_both_ends() {
        let vw = visible_width();
        let half = vw / 2.0;
        assert_eq!(camera_center_x(0.0, 0.0, 4000.0, vw), half);
        assert_eq!(camera_center_x(half, 0.0, 4000.0, vw), half);
        assert_eq!(camera_center_x(4000.0, 0.0, 4000.0, vw), 4000.0 - half);
        assert_eq!(
            camera_center_x(4000.0 - half, 0.0, 4000.0, vw),
            4000.0 - half
        );
        // Cadre qui ne commence pas à 0.
        assert_eq!(camera_center_x(-50.0, 100.0, 4000.0, vw), 100.0 + half);
    }

    #[test]
    fn camera_stays_fixed_when_the_frame_is_narrower_than_the_view() {
        let vw = visible_width();
        // Arène de test : 1 417 px de large, 1 417,85 visibles (1 920 × 96 / 130).
        for x in [0.0, 200.0, 708.5, 1417.0, 5000.0] {
            assert_eq!(camera_center_x(x, 0.0, 1417.0, vw), 708.5);
        }
        assert_eq!(camera_center_x(10.0, 0.0, vw, vw), vw / 2.0);
        assert_eq!(camera_center_x(10.0, 40.0, 500.0, vw), 290.0);
    }

    /// Place à l'écran (en px de simulation) du stickman à `hz` images par seconde, avec la caméra
    /// complète de `camera_center` : loin des bouts, à vitesse constante.
    fn screen_offsets(hz: f64) -> Vec<f64> {
        let vw = visible_width();
        let frame = PxRect {
            pos: Px { x: 0.0, y: 0.0 },
            size: Px {
                x: 4000.0,
                y: 797.0,
            },
        };
        let visible = Px { x: vw, y: 810.0 };
        let mut clock = StepClock::default();
        let dt = 1.0 / hz;
        let mut step = 0;
        let mut offsets = Vec::new();
        for _ in 0..(hz * 3.0) as u32 {
            step += clock.push(dt) as i32;
            let v = constant_speed_view(step + 60);
            let shown = interpolated_pos(&v, clock.alpha()).x;
            let cam = camera_center(&v, clock.alpha(), NO_OFFSET, frame, visible).x;
            if cam > vw / 2.0 && cam < 4000.0 - vw / 2.0 && step > 0 {
                offsets.push(shown - cam);
            }
        }
        offsets
    }

    fn spread(offsets: &[f64]) -> f64 {
        let min = offsets.iter().copied().fold(f64::INFINITY, f64::min);
        let max = offsets.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        max - min
    }

    #[test]
    fn criterion_33_stickman_keeps_its_screen_place_at_constant_speed() {
        for hz in [60.0, 144.0, 240.0] {
            let offsets = screen_offsets(hz);
            assert!(offsets.len() > hz as usize, "{hz} Hz: too few samples");
            // À 1 px d'écran près, donc 96/130 px de simulation.
            assert!(
                spread(&offsets) * zoom() <= 1.0,
                "{hz} Hz: moves by {} screen px",
                spread(&offsets) * zoom()
            );
        }
    }

    #[test]
    fn camera_follows_the_interpolated_position_not_the_last_step() {
        let frame = PxRect {
            pos: Px { x: 0.0, y: 0.0 },
            size: Px {
                x: 4000.0,
                y: 797.0,
            },
        };
        let visible = Px {
            x: visible_width(),
            y: 810.0,
        };
        // prev_pos et pos diffèrent, alpha = 0,5 : la caméra vaut le milieu, pas pos.
        let v = view((px(2000), px(757)), (px(2009), px(757)), BODY_HEIGHT);
        let cam = camera_center(&v, 0.5, NO_OFFSET, frame, visible);
        assert_eq!(cam.x, 2004.5);
        assert_ne!(cam.x, units_to_px(v.pos.x));
        assert_eq!(cam.x, interpolated_pos(&v, 0.5).x);
        assert_eq!(camera_center(&v, 0.0, NO_OFFSET, frame, visible).x, 2000.0);
        assert_eq!(camera_center(&v, 1.0, NO_OFFSET, frame, visible).x, 2009.0);
        // Verticalement : milieu du cadre.
        assert_eq!(cam.y, 398.5);
        // Aux bouts, la valeur interpolée est elle aussi bloquée.
        let near_end = view((px(3990), px(757)), (px(3999), px(757)), BODY_HEIGHT);
        assert_eq!(
            camera_center(&near_end, 0.5, NO_OFFSET, frame, visible).x,
            4000.0 - visible.x / 2.0
        );
    }

    #[test]
    fn flash_blinks_gray_for_the_chosen_duration_then_stops() {
        // Refus au pas 100 : gris aux âges 0-2, normal 3-5, gris 6-8, ... fini à l'âge 18.
        let at = |age: u32| dash_flash_gray(100 + age, 100, 0);
        assert!(!dash_flash_gray(99, 100, 0), "not before the signal");
        assert!(at(0) && at(2) && !at(3) && !at(5) && at(6) && !at(9) && at(12) && !at(15));
        assert!(!at(DASH_FLASH_STEPS - 1), "last phase is normal");
        assert!(!at(DASH_FLASH_STEPS) && !at(500));
        assert_eq!(
            (0..DASH_FLASH_STEPS).filter(|a| at(*a)).count() as u32,
            DASH_FLASH_STEPS / 2
        );
    }

    #[test]
    fn flash_never_starts_without_a_signal_and_follows_the_latest_one() {
        for step in [0, 1, 5, 1000] {
            assert!(!dash_flash_gray(step, 0, 0), "step {step}");
        }
        // Un signal au pas 1 : à l'âge 0 il est gris (le 0 ne sert que de « jamais »).
        assert!(dash_flash_gray(1, 1, 0));
        // Deux signaux : le plus récent recommence le clignotement.
        assert!(!dash_flash_gray(103, 100, 0));
        assert!(dash_flash_gray(103, 100, 103));
        assert!(dash_flash_gray(103, 103, 100));
    }

    #[test]
    fn refusal_sound_plays_once_per_step_number() {
        let mut mark = 0;
        assert!(!refusal_sound_due(&mut mark, 0), "never refused");
        assert!(refusal_sound_due(&mut mark, 50));
        assert!(
            !refusal_sound_due(&mut mark, 50),
            "same number, no second sound"
        );
        assert!(!refusal_sound_due(&mut mark, 50));
        assert!(refusal_sound_due(&mut mark, 70), "a new refusal");
        // Deux refus dans la même image : seul le dernier numéro est vu, un seul son.
        mark = 70;
        assert!(refusal_sound_due(&mut mark, 75));
        assert!(!refusal_sound_due(&mut mark, 75));
        // Nouvelle partie : repère remis à 0.
        mark = 0;
        assert!(refusal_sound_due(&mut mark, 3));
    }

    #[test]
    fn movement_signals_read_the_pose_and_the_landing() {
        let mut v = view((0, 0), (0, 0), BODY_HEIGHT);
        v.pose_since = 40;
        v.landed_at = 33;
        assert_eq!(jump_signal(&v), 0, "idle is not a jump");
        assert_eq!(dash_signal(&v), 0);
        assert_eq!(landing_signal(&v), 33);
        v.pose = Pose::Jump;
        assert_eq!(jump_signal(&v), 40);
        assert_eq!(dash_signal(&v), 0);
        assert_eq!(double_jump_signal(&v), 0);
        v.pose = Pose::DoubleJump;
        assert_eq!(jump_signal(&v), 0, "a double jump has its own sound");
        assert_eq!(double_jump_signal(&v), 40);
        v.pose = Pose::WallJump;
        assert_eq!(jump_signal(&v), 0);
        assert_eq!(wall_jump_signal(&v), 40);
        v.pose = Pose::Slide;
        assert_eq!(jump_signal(&v), 0, "a slide jump has no jump pose");
        assert_eq!(slide_signal(&v), 40);
        v.pose = Pose::Dash;
        assert_eq!(dash_signal(&v), 40);
        assert_eq!(jump_signal(&v), 0);
    }

    fn match_at(phase: MatchPhase, phase_since: u32) -> MatchView {
        MatchView {
            phase,
            phase_since,
            round: 1,
            round_steps_left: 2000,
            sudden_death: false,
            last_round_winner: 255,
        }
    }

    #[test]
    fn round_start_and_end_follow_the_phases_once() {
        use MatchPhase::{Fighting, HitStop, Neutral, Over};
        let mut marks = MatchMarks::default();
        let mut seen = |phase, since| {
            let s = match_signals(&match_at(phase, since), &mut marks);
            (s.end, s.start)
        };
        assert_eq!(seen(Neutral, 1), (0, 0), "the match starts: no end");
        assert_eq!(seen(Neutral, 1), (0, 0));
        assert_eq!(seen(Fighting, 25), (0, 25), "the first round starts");
        assert_eq!(seen(Fighting, 25), (0, 0), "once");
        assert_eq!(seen(HitStop, 101), (0, 0));
        assert_eq!(
            seen(Fighting, 105),
            (0, 0),
            "a hit stop that resumes is no start"
        );
        assert_eq!(seen(HitStop, 301), (0, 0));
        assert_eq!(seen(Neutral, 305), (305, 0), "the round ends");
        assert_eq!(seen(Neutral, 305), (0, 0), "once");
        assert_eq!(seen(Fighting, 329), (0, 329), "the next round starts");
        assert_eq!(seen(HitStop, 501), (0, 0));
        assert_eq!(seen(Over, 505), (505, 0), "the match ends");
        assert_eq!(seen(Over, 505), (0, 0));
    }

    #[test]
    fn the_winning_touch_is_read_on_the_touched_fighter_only() {
        let fighter = |touches_left, hit_at| FighterView {
            action: sb_sim::FighterAction::Neutral,
            action_since: 0,
            touches_left,
            rounds_won: 0,
            hit_at,
            parried_at: 0,
            clashed_at: 0,
            dash_rest_left: 0,
            dash_cooldown_max: 60,
            invincible_left: 0,
        };
        // Touch at step 100: the hit stop starts at 101.
        let stop = match_at(MatchPhase::HitStop, 101);
        assert_eq!(elimination_signal(&fighter(0, 100), &stop), 100);
        assert_eq!(
            elimination_signal(&fighter(1, 100), &stop),
            0,
            "not the last"
        );
        assert_eq!(
            elimination_signal(&fighter(0, 40), &stop),
            0,
            "an old touch"
        );
        let mut sudden = stop;
        sudden.sudden_death = true;
        assert_eq!(elimination_signal(&fighter(3, 100), &sudden), 100);
        assert_eq!(elimination_signal(&fighter(3, 40), &sudden), 0);
        let over = match_at(MatchPhase::Over, 105);
        assert_eq!(elimination_signal(&fighter(0, 100), &over), 100);
        assert_eq!(elimination_signal(&fighter(2, 100), &over), 0);
        let fighting = match_at(MatchPhase::Fighting, 105);
        assert_eq!(elimination_signal(&fighter(0, 100), &fighting), 0);
    }

    #[test]
    fn match_start_signals_ready_sudden_death_and_victory_once_each() {
        use MatchPhase::{Fighting, Neutral, Over};
        let mut marks = MatchMarks::default();
        let first = match_signals(&match_at(Neutral, 0), &mut marks);
        assert_eq!(first.ready, 1, "a match that starts at step 0 is an event");
        assert_eq!(match_signals(&match_at(Neutral, 0), &mut marks).ready, 1);
        assert_eq!(match_signals(&match_at(Fighting, 24), &mut marks).ready, 0);
        let mut sudden = match_at(Fighting, 2724);
        sudden.sudden_death = true;
        assert_eq!(match_signals(&sudden, &mut marks).sudden, 2724);
        assert_eq!(
            match_signals(&sudden, &mut marks).sudden,
            0,
            "announced once"
        );
        let over = match_at(Over, 3000);
        assert_eq!(match_signals(&over, &mut marks).over, 3000);
        assert_eq!(
            match_signals(&over, &mut marks).over,
            3000,
            "the mark keeps the rule"
        );
    }

    #[test]
    fn footsteps_fall_on_the_run_cycle_contacts() {
        let mut v = view((0, 0), (0, 0), BODY_HEIGHT);
        v.pose = Pose::Run;
        v.pose_since = 100;
        assert_eq!(footstep_signal(&v, 100), 0, "no foot down yet");
        assert_eq!(footstep_signal(&v, 105), 0);
        assert_eq!(
            footstep_signal(&v, 106),
            106,
            "first contact at a quarter cycle"
        );
        assert_eq!(
            footstep_signal(&v, 117),
            106,
            "the same contact until the next"
        );
        assert_eq!(footstep_signal(&v, 118), 118, "the other foot");
        assert_eq!(footstep_signal(&v, 130), 130, "a full cycle later");
        v.pose = Pose::Idle;
        assert_eq!(footstep_signal(&v, 118), 0, "no steps without a run");
    }

    #[test]
    fn sabre_actions_signal_their_start() {
        let mut f = FighterView {
            action: FighterAction::Neutral,
            action_since: 70,
            touches_left: 3,
            rounds_won: 0,
            hit_at: 0,
            parried_at: 0,
            clashed_at: 55,
            dash_rest_left: 0,
            dash_cooldown_max: 60,
            invincible_left: 0,
        };
        assert_eq!(attack_signal(&f), 0);
        assert_eq!(clash_signal(&f), 55);
        f.action = FighterAction::Active;
        assert_eq!(attack_signal(&f), 70);
        assert_eq!(parry_missed_signal(&f), 0);
        f.action = FighterAction::ParryMissed;
        assert_eq!(parry_missed_signal(&f), 70);
        assert_eq!(attack_signal(&f), 0);
        f.action = FighterAction::Stunned;
        assert_eq!(stunned_signal(&f), 70);
    }
}

// Sons du Sabre et règles de la spec 009 (Hugo, 20/12) : l'étourdi est figé, la parade ratée est
// immobile, les murs se referment. Aucun son de mouvement (pas, glissade, saut, atterrissage) ne
// part pendant l'étourdi ni pendant la parade ratée, même direction et saut tenus, ni quand un mur
// pousse un combattant immobile. Partie jouée par les seules entrées, comme en ligne.
#[cfg(test)]
mod sabre_sound_rules {
    use super::*;
    use sb_sim::{
        Button, Direction, FighterAction, Horizontal, MiniGame, Sabre, StepInput, Vertical,
    };

    const PRESS: Button = Button {
        pressed: true,
        held: true,
    };

    fn go(h: Horizontal) -> StepInput {
        StepInput {
            direction: Direction {
                horizontal: h,
                vertical: Vertical::None,
            },
            ..StepInput::default()
        }
    }

    fn toward(game: &Sabre, slot: usize) -> Horizontal {
        if game.player_view(1 - slot).pos.x > game.player_view(slot).pos.x {
            Horizontal::Right
        } else {
            Horizontal::Left
        }
    }

    /// Les numéros des sons de mouvement du joueur `slot` au pas `step`.
    fn movement_marks(game: &Sabre, slot: usize, step: u32) -> [u32; 6] {
        let v = game.player_view(slot);
        [
            footstep_signal(&v, step),
            slide_signal(&v),
            jump_signal(&v),
            double_jump_signal(&v),
            wall_jump_signal(&v),
            landing_signal(&v),
        ]
    }

    /// Avance d'un pas ; rend le numéro du pas joué.
    fn advance(game: &mut Sabre, step: &mut u32, inputs: [StepInput; 2]) -> u32 {
        game.advance(&inputs);
        *step += 1;
        *step
    }

    /// Une suite de `steps` pas où `slot` tient la direction `h` et le saut : ses sons de
    /// mouvement ne changent pas et sa pose n'est jamais la course, tant que dure `action`.
    fn frozen_while(game: &mut Sabre, step: &mut u32, slot: usize, action: FighterAction) -> u32 {
        let h_input = StepInput {
            jump: PRESS,
            ..go(toward(game, slot))
        };
        let before = movement_marks(game, slot, *step);
        let mut frozen = 0;
        while game.fighter_view(slot).action == action {
            let mut inputs = [StepInput::default(); 2];
            inputs[slot] = h_input;
            let t = advance(game, step, inputs);
            if game.fighter_view(slot).action != action {
                break;
            }
            frozen += 1;
            assert_ne!(
                game.player_view(slot).pose,
                Pose::Run,
                "{action:?} step {t}"
            );
            let now = movement_marks(game, slot, t);
            assert_eq!(now[0], 0, "{action:?} step {t}: no footstep");
            assert_eq!(
                now[1..],
                before[1..],
                "{action:?} step {t}: no movement sound"
            );
            assert!(frozen < 60, "{action:?} never ends");
        }
        frozen
    }

    #[test]
    fn sabre_movement_sounds_follow_stun_missed_parry_and_walls() {
        let mut game = Sabre::new(2, 7);
        let mut step = 0;
        while step < 30 {
            advance(&mut game, &mut step, [StepInput::default(); 2]);
        }
        // Les deux courent l'un vers l'autre jusqu'à 80 px.
        let gap = |g: &Sabre| (g.player_view(0).pos.x - g.player_view(1).pos.x).abs();
        while gap(&game) > 80 * UNITS_PER_PIXEL {
            let inputs = [go(toward(&game, 0)), go(toward(&game, 1))];
            advance(&mut game, &mut step, inputs);
            assert!(step < 600, "they never meet");
        }
        // 0 attaque, 1 pare 6 pas plus tard : la touche tombe dans la fenêtre, 0 est étourdi.
        let attack = StepInput {
            action: PRESS,
            ..StepInput::default()
        };
        advance(&mut game, &mut step, [attack, StepInput::default()]);
        for _ in 0..5 {
            advance(&mut game, &mut step, [StepInput::default(); 2]);
        }
        let parry = StepInput {
            parry: PRESS,
            ..StepInput::default()
        };
        advance(&mut game, &mut step, [StepInput::default(), parry]);
        while game.fighter_view(0).action != FighterAction::Stunned {
            advance(&mut game, &mut step, [StepInput::default(); 2]);
            assert!(step < 900, "the attacker is never stunned");
        }
        assert_ne!(stunned_signal(&game.fighter_view(0)), 0, "the stun sound");
        let frozen = frozen_while(&mut game, &mut step, 0, FighterAction::Stunned);
        assert!(frozen >= 25, "stunned for {frozen} steps");

        // 1 court et pare dans le vide : 18 pas de parade ratée, sans un pas ni une glissade.
        for _ in 0..40 {
            advance(&mut game, &mut step, [StepInput::default(); 2]);
        }
        let away = match toward(&game, 1) {
            Horizontal::Right => Horizontal::Left,
            _ => Horizontal::Right,
        };
        for _ in 0..20 {
            advance(&mut game, &mut step, [StepInput::default(), go(away)]);
        }
        assert_eq!(game.player_view(1).pose, Pose::Run);
        let run_parry = StepInput {
            parry: PRESS,
            ..go(away)
        };
        advance(&mut game, &mut step, [StepInput::default(), run_parry]);
        while game.fighter_view(1).action == FighterAction::Parry {
            advance(&mut game, &mut step, [StepInput::default(), go(away)]);
        }
        assert_eq!(game.fighter_view(1).action, FighterAction::ParryMissed);
        assert_ne!(parry_missed_signal(&game.fighter_view(1)), 0);
        let frozen = frozen_while(&mut game, &mut step, 1, FighterAction::ParryMissed);
        assert_eq!(
            frozen, 17,
            "the 18 steps of a missed parry, the first one included"
        );

        // Chacun court jusqu'à son mur, puis reste immobile : les murs le poussent sans son.
        for _ in 0..200 {
            let inputs = [go(Horizontal::Left), go(Horizontal::Right)];
            advance(&mut game, &mut step, inputs);
        }
        for _ in 0..30 {
            advance(&mut game, &mut step, [StepInput::default(); 2]);
        }
        let start = [0, 1].map(|s| movement_marks(&game, s, step));
        let x0 = [0, 1].map(|s| game.player_view(s).pos.x);
        while game.walls_view().advance_steps < 600 {
            let t = advance(&mut game, &mut step, [StepInput::default(); 2]);
            for (s, marks) in start.iter().enumerate() {
                assert_eq!(
                    &movement_marks(&game, s, t),
                    marks,
                    "{s} step {t}: no sound"
                );
            }
            assert!(game.ranking().is_empty(), "the round goes on");
        }
        let x1 = [0, 1].map(|s| game.player_view(s).pos.x);
        assert!(
            x1[0] > x0[0] && x1[1] < x0[1],
            "the walls pushed both: {x0:?} {x1:?}"
        );
    }
}
