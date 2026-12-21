//! Squelette du stickman : points de chaque pose, étirement, écrasement, trait de recharge
//! (spec 001, critères 34 à 37 ; guide de style, « Le stickman »).
//!
//! Fonctions pures, sans Godot : testables avec `cargo test`. Godot ne fait que tracer les traits
//! rendus ici (ADR 0001). Rien n'est décidé ici : la pose, son âge, le regard, l'atterrissage et
//! la recharge viennent de `PlayerView` (ADR 0006, section 3) ; l'animation interne à une pose
//! se calcule seulement à partir de ces nombres de pas, jamais d'une horloge, pour qu'une même
//! partie donne les mêmes images.
//!
//! Repère : px de simulation, origine au milieu des pieds, y vers le bas. Les poses sont écrites
//! tournées vers la droite (+x), puis retournées en miroir pour la gauche. Les flottants sont
//! permis dans cette crate (seule `sb_sim` les interdit).
//!
//! Le signe **(H)** marque un choix provisoire de Claude (voir `docs/decisions-nuit.md`, « Tâche
//! 9 ») : valeur nommée, facile à changer.

use sb_sim::{DASH_COOLDOWN_STEPS, Facing, Horizontal, PlayerView, Pose, Vertical};

use crate::view::Px;

// ---------------------------------------------------------------- guide de style

/// Hauteur de la boîte debout, 96 px de simulation (ADR 0003). Tout le guide s'exprime en
/// fraction de cette hauteur.
pub const HEIGHT: f64 = 96.0;
/// Largeur de la boîte, 28 px.
pub const BOX_WIDTH: f64 = 28.0;
/// Hauteur de la boîte en glissade, 48 px.
#[cfg(test)]
pub const SLIDE_BOX_HEIGHT: f64 = 48.0;

/// Trait : 4,5 % de la hauteur, soit 4,32 px de simulation = 5,85 px en 1080p (critère 34 : 4 à
/// 6 px). Épaisseur constante, extrémités arrondies.
pub const STROKE: f64 = 0.045 * HEIGHT;
/// Tête : disque plein de 18 % de la hauteur de diamètre, identique dans toutes les poses.
pub const HEAD_RADIUS: f64 = 0.09 * HEIGHT;
/// Cou : 6 %, un vrai trait entre la tête et les épaules.
pub const NECK_LENGTH: f64 = 0.06 * HEIGHT;
/// Torse avant la spec 005 : 37 %, un seul trait droit.
const OLD_TORSO_LENGTH: f64 = 0.37 * HEIGHT;
/// Torse : 15 % plus court qu'avant (spec 005, critère 3 bis), un seul trait droit.
pub const TORSO_LENGTH: f64 = 0.85 * OLD_TORSO_LENGTH;
/// Ce que le torse a perdu : les jambes l'ajoutent, la hauteur totale ne change pas.
pub const TORSO_LOSS: f64 = OLD_TORSO_LENGTH - TORSO_LENGTH;
/// Bras : 33 % de l'épaule à la main, coude marqué.
pub const ARM_LENGTH: f64 = 0.33 * HEIGHT;
/// Pied : petit trait vers l'avant.
pub const TOE_LENGTH: f64 = 5.0;
/// Cheville : le bas du trait (capuchon rond compris) touche le bas de la boîte.
pub const ANKLE_Y: f64 = -STROKE / 2.0;
/// (H) Jambes : 39 % dans le guide, ramenées à ce qui reste des 96 px une fois la tête, le cou, le
/// torse et le demi-trait du pied comptés, pour que tout le dessin tienne dans la boîte.
pub const LEG_LENGTH: f64 = HEIGHT - 2.0 * HEAD_RADIUS - NECK_LENGTH - TORSO_LENGTH + ANKLE_Y;
/// Membres du côté éloigné : même teinte assombrie de 30 %, opaque.
pub const FAR_DARKEN: f64 = 0.30;

/// Palette des joueurs, ADR 0005 : J1 cyan en premier.
pub const PLAYER_COLORS: [[u8; 3]; 8] = [
    [0x22, 0xD3, 0xEE],
    [0x3B, 0x82, 0xF6],
    [0x8B, 0x5C, 0xF6],
    [0xEC, 0x48, 0x99],
    [0x22, 0xC5, 0x5E],
    [0x0E, 0xA5, 0xA4],
    [0xF9, 0x8B, 0xC2],
    [0xC4, 0xB5, 0xFD],
];

/// Teinte des membres éloignés : la couleur du joueur, assombrie de [`FAR_DARKEN`].
pub fn far_tint(rgb: [u8; 3]) -> [u8; 3] {
    rgb.map(|c| (f64::from(c) * (1.0 - FAR_DARKEN)).round() as u8)
}

// ---------------------------------------------------------------- animation interne

/// (H) Étirement au saut : 5 images (critère 35 : 4 à 6), à partir de l'image où le saut
/// commence (`pose_since`), du plus étiré au repos.
pub const STRETCH_STEPS: u32 = 5;
/// (H) Écrasement à l'atterrissage : 6 images (critère 35 : 4 à 6), comme la pose `Land` de la
/// simulation (`LAND_POSE_STEPS`), à partir de `landed_at`.
pub const SQUASH_STEPS: u32 = 6;
/// (H) Facteur de hauteur du corps à l'écrasement maximal. La tête reste ronde et le trait ne
/// change pas : seuls les points se rapprochent du sol.
pub const SQUASH_MIN_HEIGHT: f64 = 0.78;
/// (H) Cycle de course complet (deux foulées) : 24 pas, soit 2,5 cycles par seconde.
pub const RUN_CYCLE_STEPS: u32 = 24;
/// (H) Cycle de l'accroche au plafond, main sur main : 40 pas.
pub const HANG_CYCLE_STEPS: u32 = 40;
/// (H) Respiration à l'arrêt : cycle de 120 pas (2 s). La poitrine descend de 1,5 px au plus
/// (la hanche s'abaisse, les genoux fléchissent : jamais plus haut que la pose debout, qui
/// remplit la boîte), les pieds ne bougent pas
/// (spec 011, critère 1).
pub const BREATH_CYCLE_STEPS: u32 = 120;
const BREATH_DEPTH: f64 = 1.5;
/// (H) Départ de course : poussée de `idle-run` 1 à 3, fondue dans le cycle sur 5 pas.
pub const RUN_START_STEPS: u32 = 5;
/// (H) Arrêt : 5 pas (guide : 3 à 6 images), sur l'animateur (voir [`stop_rig`]).
pub const STOP_STEPS: f64 = 5.0;
/// (H) Double saut : boule pendant 12 pas, puis réouverture étirée sur 6 pas (`jump-double` 9 et
/// 10). Pas de salto (P : question 1 pour Hugo).
pub const BALL_STEPS: u32 = 12;
pub const REOPEN_STEPS: u32 = 6;
/// (H) Atterrissage : retour debout sur 6 pas, comme `LAND_POSE_STEPS`, avec un dépassement.
pub const LAND_RISE_STEPS: u32 = 6;

/// Durées et ampleur de l'étirement et de l'écrasement : ce que les kits d'animation font varier
/// (`anim_kit.rs`). `Shape::DEFAULT` : les valeurs ci-dessus, utilisées par les planches et les
/// tests de poses clés.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub stretch_steps: u32,
    pub squash_steps: u32,
    pub squash_min: f64,
    /// Courbe de l'écrasement : 0 linéaire, 1 entrée-sortie sinus, 2 sortie quadratique.
    pub squash_curve: u8,
    /// Amplitude des poses de mouvement élargies (ADR 0019) : foulée, bras, penché du dash.
    pub amp: f64,
    /// Rebond vertical de la hanche dans le cycle de course, en px.
    pub bob: f64,
    /// Inclinaison de plus (ou de moins) du buste dans les poses élargies, en radians.
    pub lean_add: f64,
}

impl Shape {
    pub const DEFAULT: Shape = Shape {
        stretch_steps: STRETCH_STEPS,
        squash_steps: SQUASH_STEPS,
        squash_min: SQUASH_MIN_HEIGHT,
        squash_curve: 0,
        amp: 1.0,
        bob: 2.0,
        lean_add: 0.0,
    };
}

/// Ce qu'il faut savoir d'un stickman pour le dessiner. Tout vient de `PlayerView` et du numéro
/// de pas courant (voir [`anim_of`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anim {
    pub pose: Pose,
    /// Dessiné tourné vers la droite.
    pub right: bool,
    /// Âge de la pose en pas : `step - pose_since`, 0 à la première image.
    pub age: u32,
    /// Pas écoulés depuis le dernier atterrissage (`step - landed_at`), `None` si jamais.
    pub land_age: Option<u32>,
    /// Dash : vers l'avant du dessin (sinon à la verticale).
    pub dash_forward: bool,
    /// Dash : -1 vers le haut, 0 à l'horizontale, +1 vers le bas (y vers le bas, comme l'écran).
    pub dash_vertical: i8,
}

/// Lit `PlayerView` à la fin du pas `step`. Pas d'interpolation : la pose vient du dernier pas
/// (critère 38).
pub fn anim_of(view: &PlayerView, step: u32) -> Anim {
    let facing_right = view.facing == Facing::Right;
    let dash_h = view.dash_dir.horizontal;
    let right = match view.pose {
        // J22 : la glissade est dessinée dans le sens du mouvement, du regard si la vitesse est nulle.
        Pose::Slide if view.vel.x != 0 => view.vel.x > 0,
        // Le dash est dessiné dans le sens du dash, du regard sans direction horizontale.
        Pose::Dash if dash_h != Horizontal::None => dash_h == Horizontal::Right,
        // (H) Le saut mural est dessiné selon le signe de `vel.x` (le regard si elle est nulle) : le
        // regard n'est figé que 8 images, la pose dure jusqu'au sommet.
        Pose::WallJump if view.vel.x != 0 => view.vel.x > 0,
        _ => facing_right,
    };
    Anim {
        pose: view.pose,
        right,
        age: step.saturating_sub(view.pose_since),
        land_age: (view.landed_at != 0).then(|| step.saturating_sub(view.landed_at)),
        dash_forward: dash_h != Horizontal::None,
        dash_vertical: match view.dash_dir.vertical {
            Vertical::Up => -1,
            Vertical::None => 0,
            Vertical::Down => 1,
        },
    }
}

/// Étirement dans [0, 1] : 1 à la première image du saut, 0 à partir de [`STRETCH_STEPS`].
/// Seuls le saut du sol et le saut mural s'étirent ; le double saut est une boule.
#[cfg(test)]
pub fn stretch(a: &Anim) -> f64 {
    stretch_with(a, &Shape::DEFAULT)
}

/// [`stretch`] avec la durée d'un kit.
pub fn stretch_with(a: &Anim, shape: &Shape) -> f64 {
    let n = shape.stretch_steps;
    if matches!(a.pose, Pose::Jump | Pose::WallJump) && a.age < n {
        f64::from(n - a.age) / f64::from(n)
    } else {
        0.0
    }
}

/// Écrasement dans [0, 1] : 1 à l'image de l'atterrissage, 0 à partir de [`SQUASH_STEPS`].
/// (H) Dessiné sur les poses au sol (arrêt, course, atterrissage) : une course immédiate
/// garde donc son écrasement (J20). Un dash, une glissade ou une accroche ne s'écrasent pas.
pub fn squash(a: &Anim) -> f64 {
    squash_with(a, &Shape::DEFAULT)
}

/// [`squash`] avec la durée et la courbe d'un kit : 1 à l'atterrissage, 0 après `squash_steps`.
pub fn squash_with(a: &Anim, shape: &Shape) -> f64 {
    let n = shape.squash_steps;
    match a.land_age {
        Some(age) if age < n && matches!(a.pose, Pose::Idle | Pose::Run | Pose::Land) => {
            let x = f64::from(n - age) / f64::from(n);
            match shape.squash_curve {
                1 => 0.5 - 0.5 * (std::f64::consts::PI * x).cos(),
                2 => 1.0 - (1.0 - x) * (1.0 - x),
                _ => x,
            }
        }
        _ => 0.0,
    }
}

// ---------------------------------------------------------------- géométrie

pub(crate) fn p(x: f64, y: f64) -> Px {
    Px { x, y }
}

fn add(a: Px, b: Px) -> Px {
    p(a.x + b.x, a.y + b.y)
}

fn scale(a: Px, k: f64) -> Px {
    p(a.x * k, a.y * k)
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn lerp_px(a: Px, b: Px, t: f64) -> Px {
    p(lerp(a.x, b.x, t), lerp(a.y, b.y, t))
}

/// Squelette d'un stickman, en px de simulation, relatif au milieu des pieds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skeleton {
    pub head: Px,
    /// Du bas de la tête aux épaules.
    pub neck: [Px; 2],
    /// De la hanche à l'épaule.
    pub torso: [Px; 2],
    /// `[0]` éloigné, `[1]` proche : épaule, coude, main.
    pub arms: [[Px; 3]; 2],
    /// `[0]` éloignée, `[1]` proche : hanche, genou, cheville, bout du pied.
    pub legs: [[Px; 4]; 2],
}

impl Skeleton {
    fn map(&self, f: impl Fn(Px) -> Px) -> Self {
        Self {
            head: f(self.head),
            neck: self.neck.map(&f),
            torso: self.torso.map(&f),
            arms: self.arms.map(|l| l.map(&f)),
            legs: self.legs.map(|l| l.map(&f)),
        }
    }

    /// Tous les points, bras compris, dans l'ordre du dessin (utile aux tests de différence).
    #[cfg(test)]
    pub fn points(&self) -> Vec<Px> {
        let mut out = vec![self.head];
        out.extend(self.neck);
        out.extend(self.torso);
        out.extend(self.arms.iter().flatten());
        out.extend(self.legs.iter().flatten());
        out
    }

    /// Le dessin sans les bras est-il dans la boîte (critère 36) ? Tête (disque), cou, torse et
    /// jambes, épaisseur du trait comprise. `box_height` : 96 debout, 48 en glissade.
    #[cfg(test)]
    pub fn body_inside_box(&self, box_height: f64) -> bool {
        self.body_inside_box_of(box_height, BOX_WIDTH / 2.0)
    }

    /// Même vérification pour une demi-largeur donnée (boîte élargie de l'ADR 0019).
    #[cfg(test)]
    pub fn body_inside_box_of(&self, box_height: f64, half: f64) -> bool {
        const EPS: f64 = 1e-6;
        let inside = |pt: Px, margin: f64| {
            pt.x - margin >= -half - EPS
                && pt.x + margin <= half + EPS
                && pt.y - margin >= -box_height - EPS
                && pt.y + margin <= EPS
        };
        let stroke_half = STROKE / 2.0;
        inside(self.head, HEAD_RADIUS)
            && self.neck.iter().all(|&q| inside(q, stroke_half))
            && self.torso.iter().all(|&q| inside(q, stroke_half))
            && self.legs.iter().flatten().all(|&q| inside(q, stroke_half))
    }
}

/// Coude ou genou d'un membre à deux os égaux de `length / 2`, de `root` vers `target`. La cible
/// est ramenée à la portée du membre. `side` : +1 ou -1, de quel côté de l'axe le membre plie.
/// Rend (milieu, extrémité).
pub(crate) fn two_bone(root: Px, target: Px, length: f64, side: f64) -> (Px, Px) {
    let (dx, dy) = (target.x - root.x, target.y - root.y);
    let dist = (dx * dx + dy * dy).sqrt().max(1e-6);
    let (ux, uy) = (dx / dist, dy / dist);
    let reach = dist.min(length);
    let half = length / 2.0;
    let along = reach / 2.0;
    let out = (half * half - along * along).max(0.0).sqrt();
    let mid = p(
        root.x + ux * along - uy * out * side,
        root.y + uy * along + ux * out * side,
    );
    (mid, p(root.x + ux * reach, root.y + uy * reach))
}

/// Pose à reconstruire : tout ce qui varie, la pose tournée vers la droite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rig {
    pub(crate) hip: Px,
    /// Inclinaison du torse, en radians, positive vers l'avant (+x).
    pub(crate) lean: f64,
    /// Inclinaison de plus du cou et de la tête.
    pub(crate) head_lean: f64,
    /// Raccourcis du torse et du cou : pose ramassée (boule, glissade).
    pub(crate) torso_scale: f64,
    pub(crate) neck_scale: f64,
    /// Mains et chevilles visées, `[0]` éloigné, `[1]` proche.
    pub(crate) hands: [Px; 2],
    pub(crate) feet: [Px; 2],
    /// Côté du coude de chaque bras (+1 en arrière, -1 en avant, 0 bras tendu) : fixe pour les
    /// poses de la boîte stricte, choisi bras par bras pour les poses élargies (ADR 0019).
    pub(crate) elbows: [f64; 2],
}

impl Rig {
    pub(crate) fn shoulder(&self) -> Px {
        add(
            self.hip,
            scale(upward(self.lean), TORSO_LENGTH * self.torso_scale),
        )
    }

    pub(crate) fn lerp(a: &Rig, b: &Rig, t: f64) -> Rig {
        Rig {
            hip: lerp_px(a.hip, b.hip, t),
            lean: lerp(a.lean, b.lean, t),
            head_lean: lerp(a.head_lean, b.head_lean, t),
            torso_scale: lerp(a.torso_scale, b.torso_scale, t),
            neck_scale: lerp(a.neck_scale, b.neck_scale, t),
            hands: [
                lerp_px(a.hands[0], b.hands[0], t),
                lerp_px(a.hands[1], b.hands[1], t),
            ],
            feet: [
                lerp_px(a.feet[0], b.feet[0], t),
                lerp_px(a.feet[1], b.feet[1], t),
            ],
            elbows: [
                lerp(a.elbows[0], b.elbows[0], t),
                lerp(a.elbows[1], b.elbows[1], t),
            ],
        }
    }
}

/// Vecteur unitaire « vers le haut du corps » pour une inclinaison (0 = vertical, + = vers +x).
fn upward(lean: f64) -> Px {
    p(lean.sin(), -lean.cos())
}

/// Hanche placée de façon que les jambes aient la longueur voulue au-dessus des chevilles.
/// `leg_drop` est écrit pour les anciennes jambes : on le multiplie par le rapport des longueurs,
/// pour que chaque pose garde le même pli de genou, la même forme (les jambes plus longues, plus
/// pliées, sortiraient de la boîte). Les poses debout gardent ainsi l'épaule où elle était.
fn hip_at(x: f64, leg_drop: f64) -> Px {
    p(
        x,
        ANKLE_Y - leg_drop * LEG_LENGTH / (LEG_LENGTH - TORSO_LOSS),
    )
}

/// Rig sans mains ni pieds : à compléter. Mains le long du corps, pieds côte à côte.
fn rig(hip: Px, lean: f64) -> Rig {
    let mut r = Rig {
        hip,
        lean,
        head_lean: 0.0,
        torso_scale: 1.0,
        neck_scale: 1.0,
        hands: [Px { x: 0.0, y: 0.0 }; 2],
        feet: [p(-3.0, ANKLE_Y), p(3.0, ANKLE_Y)],
        elbows: [1.0, 1.0],
    };
    let s = r.shoulder();
    r.hands = [p(s.x - 2.0, s.y + 30.2), p(s.x + 3.0, s.y + 30.2)];
    r
}

fn phase(age: u32, cycle: u32) -> f64 {
    std::f64::consts::TAU * f64::from(age % cycle) / f64::from(cycle)
}

/// (H) Poussée du départ de course : buste penché de 0,34 rad (la tête reste dans la boîte),
/// jambe arrière tendue loin derrière, genou avant relevé, bras lancés en opposition.
fn run_start_rig() -> Rig {
    let mut r = rig(hip_at(-11.2, 31.0), 0.38);
    r.feet = [p(-11.5, ANKLE_Y), p(3.0, ANKLE_Y - 9.0)];
    let s = r.shoulder();
    r.hands = [p(s.x - 13.0, s.y + 5.0), p(s.x + 12.0, s.y + 8.0)];
    r
}

/// (H) Arrêt (spec 011, critère 3) : la pose du pas `age` (fractionnaire, 0 = premier pas
/// après la course) rend le chemin de `run-stop` 2, 3 puis 4 : pied planté devant, buste en
/// arrière, bras devant ; retour vers l'avant au-delà de la verticale ; pose debout `base`.
/// Fonction pure de l'âge : c'est l'animateur qui sait que l'arrêt suit une course (voir
/// `Animator::advance`). Au-delà de [`STOP_STEPS`], rend `base` tel quel.
pub(crate) fn stop_rig(base: &Rig, age: f64, wide: Option<Shape>) -> Rig {
    if age >= STOP_STEPS {
        return *base;
    }
    let planted = if let Some(shape) = wide {
        // Boîte élargie : pied planté loin devant, buste en arrière, bras devant (`run-stop` 2, 3).
        let amp = shape.amp;
        let mut r = rig(hip_at(6.0, 33.0), -0.32 - shape.lean_add * 0.5);
        r.feet = [p(-4.0, ANKLE_Y), p(6.0 + 18.0 * amp, ANKLE_Y)];
        let s = r.shoulder();
        r.hands = [
            p(s.x + 19.0 * amp, s.y + 6.0),
            p(s.x + 24.0 * amp, s.y + 11.0),
        ];
        r.elbows = [1.0, 1.0];
        r
    } else {
        let mut r = rig(hip_at(3.0, 33.5), -0.13);
        r.feet = [p(-5.5, ANKLE_Y), p(6.3, ANKLE_Y)];
        let s = r.shoulder();
        r.hands = [p(s.x + 12.0, s.y + 12.0), p(s.x + 16.0, s.y + 15.0)];
        r
    };
    let back = {
        let mut r = rig(hip_at(1.0, 34.0), -0.07);
        r.feet = [p(-5.0, ANKLE_Y), p(5.0, ANKLE_Y)];
        let s = r.shoulder();
        r.hands = [p(s.x + 5.0, s.y + 24.0), p(s.x + 9.0, s.y + 24.0)];
        r
    };
    let over = {
        let mut r = *base;
        r.lean = 0.09;
        r
    };
    if age <= 2.0 {
        Rig::lerp(&planted, &back, age / 2.0)
    } else if age <= 3.5 {
        Rig::lerp(&back, &over, (age - 2.0) / 1.5)
    } else {
        Rig::lerp(&over, base, (age - 3.5) / (STOP_STEPS - 3.5))
    }
}

/// (H) Chaque pose, tournée vers la droite. Les angles et les longueurs sont des choix de dessin
/// ; seules les proportions du guide et la boîte les contraignent.
#[allow(clippy::needless_range_loop)] // deux membres, `k` donne aussi la phase
pub(crate) fn pose_rig(a: &Anim, shape: &Shape) -> Rig {
    let stretch = stretch_with(a, shape);
    match a.pose {
        Pose::Idle => {
            // Respiration : la poitrine descend puis remonte de 1,5 px au plus, les bras
            // oscillent un peu, les pieds et la hanche restent fixes. Elle commence au repos
            // (âge 0) et s'efface d'elle-même dès qu'une autre pose commence.
            let breath = 0.5 - 0.5 * phase(a.age, BREATH_CYCLE_STEPS).cos();
            let mut r = rig(hip_at(0.0, 34.7 - BREATH_DEPTH * breath), 0.04);
            r.feet = [p(-4.0, ANKLE_Y), p(4.0, ANKLE_Y)];
            let swing = phase(a.age, BREATH_CYCLE_STEPS).sin();
            let s = r.shoulder();
            r.hands = [
                p(s.x - 2.0 - 1.2 * breath, s.y + 30.2 + 0.8 * swing),
                p(s.x + 3.0 + 1.2 * breath, s.y + 30.2 - 0.8 * swing),
            ];
            r
        }
        Pose::Run => {
            let phi = phase(a.age, RUN_CYCLE_STEPS);
            let mut r = rig(hip_at(-6.0, 32.4), 0.2);
            let s = r.shoulder();
            for k in 0..2 {
                let th = phi + std::f64::consts::PI * k as f64;
                r.feet[k] = p(-2.5 + 8.5 * th.sin(), ANKLE_Y - 10.0 * th.cos().max(0.0));
                let arm = th + std::f64::consts::PI;
                r.hands[k] = p(
                    s.x + 13.0 * arm.sin(),
                    s.y + 16.0 - 5.0 * arm.cos().max(0.0),
                );
            }
            if a.age < RUN_START_STEPS {
                // Départ : poussée, buste très penché, jambe arrière tendue, bras lancés
                // (`idle-run` 1 à 3), fondue dans le cycle.
                let w = 1.0 - f64::from(a.age) / f64::from(RUN_START_STEPS);
                Rig::lerp(&r, &run_start_rig(), w)
            } else {
                r
            }
        }
        Pose::Jump => {
            let settled = {
                // Sommet suspendu et détendu : bras mi-levés et ouverts, genoux souples, jambes
                // qui pendent un peu (spec 011, critère 4 ; `idle-jump` 6 à 8 refaits).
                let mut r = rig(hip_at(0.0, 34.0), 0.03);
                r.feet = [p(-3.5, ANKLE_Y - 4.0), p(3.0, ANKLE_Y - 1.5)];
                let s = r.shoulder();
                r.hands = [p(s.x - 14.0, s.y - 26.0), p(s.x + 16.0, s.y - 24.0)];
                r
            };
            let stretched = {
                let mut r = rig(hip_at(0.0, 35.2), 0.0);
                r.feet = [p(-0.8, ANKLE_Y), p(0.8, ANKLE_Y)];
                let s = r.shoulder();
                r.hands = [p(s.x - 9.0, s.y - 28.5), p(s.x + 10.0, s.y - 28.0)];
                r
            };
            Rig::lerp(&settled, &stretched, stretch)
        }
        Pose::DoubleJump => {
            // Boule serrée dès la première image : genoux contre la poitrine, torse et cou
            // ramassés, tête rentrée, bras refermés autour des genoux (`jump-double` 4 et 5 ;
            // Hugo, 20/12). Puis réouverture étirée, bras en haut (9 et 10). Pas de salto (P).
            let mut ball = rig(p(-11.0, -36.0), 0.5);
            ball.head_lean = 0.3;
            ball.torso_scale = 0.5;
            ball.neck_scale = 0.4;
            ball.feet = [p(-8.0, -33.0), p(-6.0, -31.0)];
            ball.hands = [p(4.0, -47.0), p(7.0, -42.0)];
            if a.age < BALL_STEPS {
                ball
            } else {
                // Ouverture en deux temps (la boule se déplie, puis l'étirement) : un mélange
                // direct ferait sortir les genoux de la boîte.
                let mut half = rig(hip_at(-8.0, 30.0), 0.22);
                half.torso_scale = 0.85;
                half.neck_scale = 0.8;
                half.feet = [p(-6.0, ANKLE_Y - 7.0), p(0.0, ANKLE_Y - 5.0)];
                let s = half.shoulder();
                half.hands = [p(s.x + 4.0, s.y - 6.0), p(s.x + 9.0, s.y - 10.0)];
                let mut open = rig(hip_at(0.0, 35.0), 0.02);
                open.feet = [p(-2.5, ANKLE_Y - 3.0), p(1.5, ANKLE_Y - 1.0)];
                let s = open.shoulder();
                open.hands = [p(s.x - 9.0, s.y - 28.5), p(s.x + 10.0, s.y - 28.0)];
                let x = (f64::from(a.age - BALL_STEPS + 1) / f64::from(REOPEN_STEPS)).min(1.0);
                if x < 0.5 {
                    Rig::lerp(&ball, &half, x * 2.0)
                } else {
                    Rig::lerp(&half, &open, (x - 0.5) * 2.0)
                }
            }
        }
        Pose::Fall => {
            // Bras écartés en l'air ; en descente, les jambes cherchent le sol : une devant,
            // une derrière, de plus en plus tendues vers lui (critère 4).
            let reach = (f64::from(a.age) / 8.0).min(1.0);
            let mut r = rig(hip_at(0.0, 33.5), -0.08);
            r.feet = [
                p(lerp(-5.0, -7.0, reach), ANKLE_Y - lerp(1.0, 0.0, reach)),
                p(lerp(3.0, 6.0, reach), ANKLE_Y - lerp(2.0, 0.5, reach)),
            ];
            let s = r.shoulder();
            r.hands = [
                p(s.x - 13.5, s.y - lerp(8.0, 13.0, reach)),
                p(s.x + 15.0, s.y - lerp(12.0, 16.0, reach)),
            ];
            r
        }
        Pose::Land => {
            // Contact : accroupi, buste penché, mains vers le sol (`fall-land` 6). Puis retour
            // debout en `LAND_RISE_STEPS` pas, avec un petit dépassement (buste un peu en
            // arrière, bras ballants) avant la pose debout que l'animateur rattrape.
            let crouch = {
                let mut r = rig(hip_at(-9.0, 20.0), 0.3);
                r.feet = [p(-4.0, ANKLE_Y), p(3.0, ANKLE_Y)];
                let s = r.shoulder();
                r.hands = [p(s.x + 8.0, s.y + 30.0), p(s.x + 14.0, s.y + 30.0)];
                r
            };
            let overshoot = {
                let mut r = rig(hip_at(0.0, 34.7), -0.05);
                r.feet = [p(-4.0, ANKLE_Y), p(4.0, ANKLE_Y)];
                let s = r.shoulder();
                r.hands = [p(s.x - 5.0, s.y + 29.0), p(s.x + 1.0, s.y + 29.5)];
                r
            };
            let x = (f64::from(a.age) / f64::from(LAND_RISE_STEPS - 1)).min(1.0);
            // Sortie rapide au début (le sol repousse), douce à la fin.
            Rig::lerp(&crouch, &overshoot, 1.0 - (1.0 - x) * (1.0 - x))
        }
        Pose::Dash => dash_rig(a),
        Pose::Slide => {
            // Accroupi bas et compact, buste penché en avant, une jambe devant repliée (genou
            // levé) pour rester dans 28 x 48, l'autre dessous (`run-slide` 4 à 8). Rien de
            // plus large qu'un stickman debout.
            let mut r = rig(p(-9.0, -10.0), 0.35);
            r.torso_scale = 0.45;
            r.neck_scale = 1.0;
            r.head_lean = 0.15;
            r.feet = [p(-1.5, ANKLE_Y), p(6.3, ANKLE_Y)];
            let s = r.shoulder();
            r.hands = [p(s.x + 13.0, s.y + 16.0), p(s.x + 17.0, s.y + 13.0)];
            r
        }
        Pose::WallSlide => {
            // De côté, le mur à droite (+14) : une main plaquée contre lui, l'autre bras ouvert
            // vers le vide ; les jambes pendent le long du mur, juste fléchies, sans pieds à
            // plat contre lui (`wall-slide-jump` 1 à 5, corrigé).
            let mut r = rig(hip_at(-1.0, 33.5), 0.0);
            r.feet = [p(-5.5, ANKLE_Y - 2.0), p(0.5, ANKLE_Y - 5.0)];
            let s = r.shoulder();
            r.hands = [
                p(s.x - 17.0, s.y + 20.0),
                p(WALL_HAND_X, s.y - WALL_HAND_RISE),
            ];
            r
        }
        Pose::WallJump => {
            // Ramassé au premier instant contre le mur (à gauche, -14), puis poussée
            // diagonale, bras lancés (`wall-slide-jump` 6 à 10). `stretch` : 1 au départ.
            let thrown = {
                let mut r = rig(hip_at(-8.0, 32.5), 0.26);
                r.feet = [p(-11.0, ANKLE_Y - 9.0), p(-4.0, ANKLE_Y - 10.0)];
                let s = r.shoulder();
                r.hands = [p(s.x - 4.0, s.y - 28.0), p(s.x + 14.0, s.y - 26.0)];
                r
            };
            let gathered = {
                let mut r = rig(hip_at(-7.0, 24.0), 0.3);
                r.torso_scale = 0.9;
                r.feet = [p(-9.0, ANKLE_Y - 3.0), p(-2.0, ANKLE_Y - 1.0)];
                let s = r.shoulder();
                r.hands = [p(s.x + 4.0, s.y + 12.0), p(s.x + 9.0, s.y + 8.0)];
                r
            };
            Rig::lerp(&thrown, &gathered, stretch * stretch)
        }
        Pose::Ceiling => {
            // Pendu bras tendus au plafond (haut de la boîte, y = -96) : les mains avancent
            // l'une après l'autre et vont attraper le plafond plus loin, les jambes se
            // balancent avec du retard (`ceiling-hang` 1 à 9).
            let phi = phase(a.age, HANG_CYCLE_STEPS);
            let mut r = rig(p(-4.5, -HEIGHT + 29.5 + TORSO_LENGTH), 0.015 * phi.sin());
            let s = r.shoulder();
            r.hands = [
                p(s.x - 7.5 + 3.5 * phi.sin(), -HEIGHT),
                p(s.x + 7.5 - 3.5 * phi.sin(), -HEIGHT),
            ];
            let lag = phi - 1.0;
            r.feet = [
                p(
                    -6.0 - 5.0 * lag.sin(),
                    ANKLE_Y - 0.5 - 1.5 * (1.0 + lag.cos()),
                ),
                p(
                    -4.5 - 5.0 * lag.sin(),
                    ANKLE_Y - 2.5 - 1.5 * (1.0 + lag.cos()),
                ),
            ];
            r
        }
    }
}

/// Coudes d'un bras levé ou ouvert : le bras éloigné plie vers l'extérieur (-1), le proche aussi
/// (+1). Les bras sont presque tendus, sans V contre la tête (spec 011, ADR 0019).
const OUT_ELBOWS: [f64; 2] = [-1.0, 1.0];

/// Demi-largeur de la boîte élargie du dessin pendant le mouvement, hors Sabre (spec 011, ADR 0019) :
/// 48 px de chaque côté du centre de la boîte du corps, soit 96 px de large.
pub const WIDE_HALF_WIDTH: f64 = 48.0;

/// (H) Pose du mouvement dans la boîte ÉLARGIE (ADR 0019, hors Sabre) : 96 px de large, de la
/// hauteur de la boîte de la pose. Reprend les planches Gemini sans la contrainte de 28 px. Les
/// poses qui n'ont pas besoin de plus de place (respiration, atterrissage, boule, glissade
/// murale du corps) sont celles de [`pose_rig`]. Au Sabre, on n'appelle jamais cette fonction.
#[allow(clippy::needless_range_loop)]
pub(crate) fn pose_rig_wide(a: &Anim, shape: &Shape) -> Rig {
    let (amp, lean_add) = (shape.amp, shape.lean_add);
    match a.pose {
        Pose::Run => {
            let phi = phase(a.age, RUN_CYCLE_STEPS);
            let lean = 0.34 + lean_add;
            let bob = shape.bob * (0.5 + 0.5 * (2.0 * phi).cos());
            let mut r = rig(hip_at(-7.0, 31.5 + bob), lean);
            let s = r.shoulder();
            for k in 0..2 {
                let th = phi + std::f64::consts::PI * k as f64;
                // Contact : pied loin devant, jambe presque tendue ; pleine foulée : pied
                // arrière qui part loin derrière, genou relevé à la reprise (`idle-run` 4, 5, 8, 9).
                r.feet[k] = p(
                    -4.0 + 19.0 * amp * th.sin(),
                    ANKLE_Y - 15.0 * amp * th.cos().max(0.0),
                );
                let arm = th + std::f64::consts::PI;
                r.hands[k] = p(
                    s.x + 17.0 * amp * arm.sin(),
                    s.y + 15.0 - 9.0 * amp * arm.cos().max(0.0),
                );
            }
            r.elbows = [1.0, 1.0];
            if a.age < RUN_START_STEPS {
                // Poussée : buste très penché, jambe arrière tendue loin derrière, bras lancés
                // (`idle-run` 1 à 3).
                let mut push = rig(hip_at(-13.0, 31.0), 0.72 + lean_add);
                push.head_lean = -0.12;
                push.feet = [p(-29.0 * amp, ANKLE_Y), p(2.0, ANKLE_Y - 13.0)];
                let s = push.shoulder();
                push.hands = [
                    p(s.x - 17.0 * amp, s.y + 3.0),
                    p(s.x + 15.0 * amp, s.y - 4.0),
                ];
                let w = 1.0 - f64::from(a.age) / f64::from(RUN_START_STEPS);
                Rig::lerp(&r, &push, w)
            } else {
                r
            }
        }
        Pose::Jump => {
            let mut settled = rig(hip_at(0.0, 34.0), 0.03);
            settled.feet = [p(-3.5, ANKLE_Y - 4.0), p(3.0, ANKLE_Y - 1.5)];
            let s = settled.shoulder();
            settled.hands = [
                p(s.x - 21.0 * amp, s.y - 21.0),
                p(s.x + 23.0 * amp, s.y - 19.0),
            ];
            settled.elbows = OUT_ELBOWS;
            let mut stretched = rig(hip_at(0.0, 35.2), 0.0);
            stretched.feet = [p(-0.8, ANKLE_Y), p(0.8, ANKLE_Y)];
            let s = stretched.shoulder();
            stretched.hands = [p(s.x - 11.0, s.y - 29.0), p(s.x + 12.0, s.y - 28.0)];
            stretched.elbows = OUT_ELBOWS;
            Rig::lerp(&settled, &stretched, stretch_with(a, shape))
        }
        Pose::DoubleJump if a.age >= BALL_STEPS => {
            let mut r = pose_rig(a, shape);
            // Réouverture : les bras finissent droits et écartés.
            r.elbows = OUT_ELBOWS;
            let s = r.shoulder();
            let x = (f64::from(a.age - BALL_STEPS + 1) / f64::from(REOPEN_STEPS)).min(1.0);
            r.hands = [
                lerp_px(r.hands[0], p(s.x - 11.0, s.y - 29.0), x),
                lerp_px(r.hands[1], p(s.x + 12.0, s.y - 28.0), x),
            ];
            r
        }
        Pose::Fall => {
            let mut r = pose_rig(a, shape);
            let reach = (f64::from(a.age) / 8.0).min(1.0);
            let s = r.shoulder();
            r.hands = [
                p(s.x - 24.0 * amp, s.y - lerp(7.0, 11.0, reach)),
                p(s.x + 25.0 * amp, s.y - lerp(11.0, 15.0, reach)),
            ];
            r.elbows = OUT_ELBOWS;
            r
        }
        Pose::WallSlide => {
            let mut r = pose_rig(a, shape);
            let s = r.shoulder();
            r.hands[0] = p(s.x - 24.0 * amp, s.y + 4.0);
            r.elbows = [-1.0, 1.0];
            r
        }
        Pose::WallJump => {
            let mut gathered = pose_rig(&Anim { age: 0, ..*a }, shape);
            gathered.elbows = [1.0, 1.0];
            let mut thrown = rig(hip_at(-9.0, 32.5), 0.3 + lean_add);
            thrown.feet = [p(-17.0 * amp, ANKLE_Y - 8.0), p(-8.0, ANKLE_Y - 12.0)];
            let s = thrown.shoulder();
            thrown.hands = [p(s.x - 4.0, s.y - 30.0), p(s.x + 15.0 * amp, s.y - 27.0)];
            thrown.elbows = OUT_ELBOWS;
            let st = stretch_with(a, shape);
            Rig::lerp(&thrown, &gathered, st * st)
        }
        Pose::Dash if a.dash_forward && a.age < DASH_BRAKE_AGE => {
            // Une seule ligne du talon à la tête, jambes tendues, bras rabattus le long du
            // corps (`idle-dash` 3 à 7), couchée : la tête dépasse largement la boîte de 28 px.
            let lean = match a.dash_vertical {
                v if v < 0 => 0.8,
                0 => 1.05,
                _ => 1.2,
            } + lean_add;
            let up = upward(lean);
            let reach = (LEG_LENGTH + TORSO_LENGTH + NECK_LENGTH + HEAD_RADIUS) * lean.sin();
            let heel = p(-0.55 * reach, ANKLE_Y - 3.0);
            let mut r = rig(add(heel, scale(up, LEG_LENGTH)), lean);
            r.feet = [p(heel.x, heel.y), p(heel.x + 0.9, heel.y - 0.3)];
            let s = r.shoulder();
            let side = p(-up.y, up.x);
            for k in 0..2 {
                let sign = if k == 0 { -1.0 } else { 1.0 };
                r.hands[k] = add(add(s, scale(up, -30.0)), scale(side, sign * 2.0));
            }
            r.elbows = [0.3, 0.3];
            r
        }
        Pose::Slide => {
            // Accroupi bas, buste penché, jambe avant tendue loin devant, l'autre repliée dessous
            // (`run-slide` 4 à 8), mains vers le sol.
            let mut r = rig(p(-10.0, -12.0), 0.55 + lean_add * 0.5);
            r.torso_scale = 0.6;
            r.head_lean = 0.15;
            r.feet = [
                p(-1.0, ANKLE_Y),
                p((-10.0 + 38.0 * amp.min(1.04)).min(30.0), ANKLE_Y),
            ];
            let s = r.shoulder();
            r.hands = [p(s.x + 4.0, s.y + 22.0), p(s.x + 13.0, s.y + 19.0)];
            r
        }
        Pose::Ceiling => {
            // Pendu bras tendus, tête bien sous le plafond ; les mains avancent l'une après
            // l'autre, le corps suit, les jambes se balancent avec du retard (`ceiling-hang`).
            let phi = phase(a.age, HANG_CYCLE_STEPS);
            let sway = 3.0 * amp * phi.sin();
            let mut r = rig(
                p(-2.0 + sway, -HEIGHT + 30.3 + TORSO_LENGTH),
                0.02 * phi.sin(),
            );
            let s = r.shoulder();
            r.hands = [
                p(s.x - 7.0 - phi.sin(), -HEIGHT),
                p(s.x + 7.0 + phi.sin(), -HEIGHT),
            ];
            r.elbows = OUT_ELBOWS;
            let lag = phi - 1.1;
            let bob = 0.5 + 0.5 * lag.cos();
            r.feet = [
                p(
                    -8.0 - 11.0 * amp * lag.sin(),
                    ANKLE_Y - 2.0 - 6.0 * amp * bob,
                ),
                p(
                    -4.0 - 11.0 * amp * lag.sin(),
                    ANKLE_Y - 5.0 - 6.0 * amp * bob,
                ),
            ];
            r
        }
        _ => pose_rig(a, shape),
    }
}

/// (H) Dash : une seule ligne du talon à la tête, jambes serrées et tendues, bras rabattus le
/// long du corps (`idle-dash` 3 à 7). Vers l'avant, l'inclinaison est la plus forte que la boîte
/// debout de 28 x 96 laisse (ADR 0003, ADR 0019, validé par Hugo le 21/12) : [`DASH_LEAN`]. Au dernier pas,
/// freinage net, buste en arrière, pied planté devant (8).
#[allow(clippy::needless_range_loop)]
fn dash_rig(a: &Anim) -> Rig {
    if a.dash_forward {
        if a.age >= DASH_BRAKE_AGE {
            let mut r = rig(hip_at(1.0, 33.5), -0.12);
            r.feet = [p(-4.0, ANKLE_Y), p(6.3, ANKLE_Y)];
            let s = r.shoulder();
            r.hands = [p(s.x + 10.0, s.y + 14.0), p(s.x + 14.0, s.y + 16.0)];
            return r;
        }
        // Diagonale vers le bas : un peu moins penché, le talon plus près du centre.
        let down = a.dash_vertical > 0;
        let (lean, heel_x) = if down {
            (0.05, -6.0)
        } else {
            (DASH_LEAN, DASH_HEEL_X)
        };
        let up = upward(lean);
        let heel = p(heel_x, ANKLE_Y);
        let mut r = rig(add(heel, scale(up, LEG_LENGTH)), lean);
        r.feet = [p(heel.x, ANKLE_Y), p(heel.x + 0.8, ANKLE_Y - 0.2)];
        let s = r.shoulder();
        let side = p(-up.y, up.x);
        for k in 0..2 {
            let sign = if k == 0 { -1.0 } else { 1.0 };
            r.hands[k] = if a.dash_vertical < 0 {
                // Diagonale vers le haut : les bras partent devant, vers le haut.
                add(add(s, p(12.0, -27.0)), p(sign * 1.5, 0.0))
            } else {
                // Bras le long du torse, vers les hanches, un peu écartés pour voir les deux.
                add(add(s, scale(up, -31.0)), scale(side, sign * 1.6))
            };
        }
        return r;
    }
    // Dash vertical : debout, jambes serrées, bras en V derrière.
    let dy = f64::from(a.dash_vertical);
    let mut r = rig(hip_at(0.0, 35.0), 0.0);
    r.feet = [p(-0.6, ANKLE_Y), p(0.6, ANKLE_Y)];
    let s = r.shoulder();
    let norm = dy.abs().max(1e-6);
    let trail = p(0.0, -dy / norm);
    for k in 0..2 {
        let sign = if k == 0 { -1.0 } else { 1.0 };
        r.hands[k] = add(add(s, scale(trail, 29.0)), p(sign * 9.0, 0.0));
    }
    r
}

/// (H) Inclinaison du dash vers l'avant, en radians, et x du talon : la ligne talon-tête la plus
/// penchée qui reste dans 28 x 96 (tête disque comprise, mesuré par le test de la boîte).
const DASH_LEAN: f64 = 0.19;
const DASH_HEEL_X: f64 = -11.6;
/// Âge (en pas) du dernier pas du dash : le freinage.
const DASH_BRAKE_AGE: u32 = 8;

/// Construit le squelette de `a`, tourné vers la droite ou la gauche, écrasement compris. Poses
/// clés, sans kit d'animation (planches, tests).
pub fn skeleton(a: &Anim) -> Skeleton {
    skeleton_of_rig(
        &pose_rig(a, &Shape::DEFAULT),
        a.right,
        squash(a),
        SQUASH_MIN_HEIGHT,
    )
}

/// Le squelette d'une `Rig` : os, cou, tête, écrasement (`squash` dans [0, 1], jusqu'à la hauteur
/// `squash_min`), puis miroir si le dessin est tourné vers la gauche.
#[allow(clippy::needless_range_loop)]
pub(crate) fn skeleton_of_rig(r: &Rig, right: bool, squash: f64, squash_min: f64) -> Skeleton {
    let up = upward(r.lean);
    let shoulder = add(r.hip, scale(up, TORSO_LENGTH * r.torso_scale));
    let head_up = upward(r.lean + r.head_lean);
    let neck_top = add(shoulder, scale(head_up, NECK_LENGTH * r.neck_scale));
    let head = add(neck_top, scale(head_up, HEAD_RADIUS));

    let mut arms = [[Px { x: 0.0, y: 0.0 }; 3]; 2];
    let mut legs = [[Px { x: 0.0, y: 0.0 }; 4]; 2];
    for k in 0..2 {
        // Coude vers l'arrière, genou vers l'avant.
        let (elbow, hand) = two_bone(shoulder, r.hands[k], ARM_LENGTH, r.elbows[k]);
        arms[k] = [shoulder, elbow, hand];
        let (knee, ankle) = two_bone(r.hip, r.feet[k], LEG_LENGTH, -1.0);
        legs[k] = [r.hip, knee, ankle, p(ankle.x + TOE_LENGTH, ankle.y)];
    }
    let mut sk = Skeleton {
        head,
        neck: [neck_top, shoulder],
        torso: [r.hip, shoulder],
        arms,
        legs,
    };

    if squash > 0.0 {
        let k = 1.0 - (1.0 - squash_min) * squash;
        sk = sk.map(|q| p(q.x, ANKLE_Y + (q.y - ANKLE_Y) * k));
    }
    if !right {
        sk = sk.map(|q| p(-q.x, q.y));
    }
    sk
}

// ---------------------------------------------------------------- poussière de la glissade murale

/// Le mur est à ce x de la pose (bord de la boîte). La main s'y plaque, un peu au-dessus de
/// l'épaule, le bras levé : on ne le lit plus comme « grimper » (Hugo, 20/12).
const WALL_X: f64 = BOX_WIDTH / 2.0;
const WALL_HAND_X: f64 = WALL_X + 0.5;
const WALL_HAND_RISE: f64 = 16.0;

/// Bouffées de poussière au plus à la fois (Hugo, 20/12).
pub const WALL_DUST_PUFFS: usize = 3;
/// (H) Durée de vie d'une bouffée, en pas, et décalage entre deux bouffées (un tiers de la vie).
const DUST_LIFE: f64 = 21.0;
const DUST_STAGGER: f64 = 7.0;
/// (H) Hauteur de départ de chaque bouffée au-dessus des pieds (main, épaule, hanche).
const DUST_HEIGHTS: [f64; WALL_DUST_PUFFS] = [52.0, 34.0, 64.0];
/// (H) Dérive en px par pas : loin du mur, et vers le haut par rapport au corps qui descend.
const DUST_DRIFT_X: f64 = 0.7;
const DUST_DRIFT_UP: f64 = 0.4;

/// Poussière qui part du mur pendant la glissade murale : `(position, rayon)` relatifs aux
/// pieds, dans le repère de la pose (le dessin est déjà retourné pour la gauche). Au plus
/// [`WALL_DUST_PUFFS`] bouffées. Pur calcul sur l'âge de la pose (`step - pose_since`, plus la
/// part d'interpolation `frac`), sans mémoire : un rollback ne peut ni doubler ni oublier un
/// effet. Vide hors de la glissade murale.
pub fn wall_dust(a: &Anim, frac: f64) -> Vec<(Px, f64)> {
    if a.pose != Pose::WallSlide {
        return Vec::new();
    }
    let age = f64::from(a.age) + frac.clamp(0.0, 1.0);
    let side = if a.right { 1.0 } else { -1.0 };
    let mut puffs = Vec::new();
    for (i, height) in DUST_HEIGHTS.iter().enumerate() {
        let local = age - DUST_STAGGER * i as f64;
        if local < 0.0 {
            continue;
        }
        let t = (local % DUST_LIFE) / DUST_LIFE;
        let x = WALL_X + 1.0 - DUST_DRIFT_X * (local % DUST_LIFE);
        let y = -height - DUST_DRIFT_UP * (local % DUST_LIFE);
        // Plus grosse au départ, elle rétrécit en s'éloignant (aplat opaque, pas de fondu).
        puffs.push((p(side * x, y), 2.5 + 3.5 * (1.0 - t)));
    }
    puffs
}

// ---------------------------------------------------------------- trait de recharge

/// (H) Trait de recharge du dash (critère 37) : aussi long que la boîte, sous les pieds.
pub const BAR_LENGTH: f64 = BOX_WIDTH;
/// (H) Distance entre les pieds et le milieu du trait : sous le sol, assez près pour se lire avec
/// le stickman.
pub const BAR_OFFSET: f64 = 8.0;

/// Remplissage du trait dans [0, 1] : plein (1) quand le dash est prêt (`dash_cooldown` = 0),
/// proportionnel sinon (ADR 0006 : `(90 - dash_cooldown) / 90`).
pub fn recharge_fill(dash_cooldown: u8) -> f64 {
    recharge_fill_of(dash_cooldown, DASH_COOLDOWN_STEPS)
}

/// Même remplissage pour une recharge totale de `max` pas (`dash_cooldown_max` de la vue du
/// combattant au Sabre : 60). Un `max` nul rend 1 (rien à attendre).
pub fn recharge_fill_of(dash_cooldown: u8, max: u8) -> f64 {
    if max == 0 {
        return 1.0;
    }
    let total = f64::from(max);
    (total - f64::from(dash_cooldown.min(max))) / total
}

/// Extrémités du trait de recharge pour un stickman dont les pieds sont en `feet`.
pub fn recharge_bar(feet: Px) -> [Px; 2] {
    let y = feet.y + BAR_OFFSET;
    [
        p(feet.x - BAR_LENGTH / 2.0, y),
        p(feet.x + BAR_LENGTH / 2.0, y),
    ]
}

/// Index de pose (`Pose as u8`) vers la pose, `None` hors de 0 à 10.
pub fn pose_from_index(i: i64) -> Option<Pose> {
    Some(match i {
        0 => Pose::Idle,
        1 => Pose::Run,
        2 => Pose::Jump,
        3 => Pose::DoubleJump,
        4 => Pose::Fall,
        5 => Pose::Land,
        6 => Pose::Dash,
        7 => Pose::Slide,
        8 => Pose::WallSlide,
        9 => Pose::WallJump,
        10 => Pose::Ceiling,
        _ => return None,
    })
}

/// Les onze poses, dans l'ordre de `Pose as u8` (tests).
#[cfg(test)]
pub const ALL_POSES: [Pose; 11] = [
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
];

#[cfg(test)]
mod tests;
