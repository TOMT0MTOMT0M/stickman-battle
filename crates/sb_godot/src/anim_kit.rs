//! Kits d'animation de transition (spec 004) : le chemin d'une pose à l'autre, rien d'autre.
//!
//! Trois kits (souple, sec, lourd) partagent les mêmes poses clés (`skeleton.rs`, `sabre_display.rs`)
//! et ne diffèrent que par leurs paramètres : part du chemin faite au premier pas, durée, forme de
//! la courbe, retard d'arrivée de chaque groupe, étirement du saut, écrasement d'atterrissage,
//! réaction au choc. Les valeurs viennent des fiches `docs/animations/v2/` (PR 42).
//!
//! Affichage seulement. Rien n'est décidé ici : aucune règle, aucune boîte, aucune durée de jeu. Le
//! kit choisi est local à chaque machine et n'entre dans aucune somme ni aucun replay.
//!
//! Fonctions pures, sans Godot, testées avec `cargo test`. La seule mémoire est l'[`Animator`] :
//! la pose affichée à l'instant, et d'où part la transition en cours. Il ne garde pas d'historique
//! des vues (spec 004, question pour Tom) : à chaque changement d'état affiché, la transition
//! repart de la pose réellement à l'écran, donc une action annulée par un rollback n'y laisse
//! rien de bloqué.
//!
//! Le temps est celui de l'affichage, en pas (60 par seconde, fractionnaires) : la transition
//! reste fluide à 144 ou 240 Hz et ne dépend pas du numéro de pas.
//!
//! Le signe **(H)** marque un choix d'affichage que les fiches ne tranchent pas.

use sb_sim::{FighterAction, FighterView, Pose, STEPS_PER_SECOND};

use crate::sabre_display::{self, Blade};

use crate::skeleton::{
    self, Anim, BOX_WIDTH, HEAD_RADIUS, HEIGHT, Rig, STROKE, Shape, Skeleton, p,
};
use crate::view::Px;

// ---------------------------------------------------------------- les trois kits

/// Un kit d'animation. Le défaut est le souple (demande de Tom).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kit {
    #[default]
    Souple,
    Sec,
    Lourd,
}

impl Kit {
    /// Dans l'ordre où la touche de debug les parcourt.
    pub const ALL: [Kit; 3] = [Kit::Souple, Kit::Sec, Kit::Lourd];

    /// Nom court, tel que `--anim-kit=` l'attend.
    pub fn name(self) -> &'static str {
        match self {
            Kit::Souple => "souple",
            Kit::Sec => "sec",
            Kit::Lourd => "lourd",
        }
    }

    /// Le kit de ce nom (minuscules), `None` si inconnu.
    pub fn from_name(name: &str) -> Option<Kit> {
        Kit::ALL.into_iter().find(|k| k.name() == name.trim())
    }

    /// Le suivant : souple, sec, lourd, puis souple.
    pub fn next(self) -> Kit {
        match self {
            Kit::Souple => Kit::Sec,
            Kit::Sec => Kit::Lourd,
            Kit::Lourd => Kit::Souple,
        }
    }

    /// Étirement du saut, écrasement d'atterrissage : ce que le kit change dans les poses clés.
    pub fn body_shape(self) -> Shape {
        match self {
            Kit::Souple => Shape {
                stretch_steps: 5,
                squash_steps: 6,
                squash_min: 0.80,
                squash_curve: 1,
                amp: 1.0,
                bob: 2.0,
                lean_add: 0.0,
            },
            Kit::Sec => Shape {
                stretch_steps: 4,
                squash_steps: 4,
                squash_min: 0.84,
                squash_curve: 0,
                amp: 0.86,
                bob: 3.5,
                lean_add: -0.06,
            },
            Kit::Lourd => Shape {
                stretch_steps: 6,
                squash_steps: 6,
                squash_min: 0.76,
                squash_curve: 2,
                amp: 1.12,
                bob: 5.5,
                lean_add: 0.1,
            },
        }
    }

    /// Amplitude du recul au choc, un pas après l'autre (1 au premier pas).
    fn reaction_curve(self) -> &'static [f64] {
        match self {
            Kit::Souple => &[1.0, 0.8, 0.5, 0.25, 0.08],
            Kit::Sec => &[1.0, 0.5, 0.15],
            Kit::Lourd => &[1.0, 0.9, 0.7, 0.45, 0.25, 0.1],
        }
    }
}

/// Rôle d'un groupe du corps dans une transition (fiches, « Rôles »).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Exact : la pose clé dès le premier pas (information de combat).
    C,
    /// Porteur : ce qui fait reconnaître le nouvel état.
    P,
    /// Secondaire.
    S,
    /// Extrémité.
    X,
}

/// Les groupes du corps, dans l'ordre de `[Role; 7]` : jambe éloignée, jambe proche, hanche,
/// buste, tête, main éloignée, main proche.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    LegFar = 0,
    LegNear = 1,
    Hip = 2,
    Torso = 3,
    Head = 4,
    ArmFar = 5,
    ArmNear = 6,
    /// Bras libre du Sabre (le bras de la lame reste exact).
    FreeArm = 7,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Curve {
    Lin,
    OutCubic,
    OutQuart,
    OutQuint,
    InOutSine,
    OutBack,
    Spring,
}

/// Courbe de 0 (premier pas) à 1 (dernier pas) ; `n` : nombre de pas de la queue.
fn shape(curve: Curve, x: f64, n: f64) -> f64 {
    match curve {
        Curve::Lin => x,
        Curve::OutCubic => 1.0 - (1.0 - x).powi(3),
        Curve::OutQuart => 1.0 - (1.0 - x).powi(4),
        Curve::OutQuint => 1.0 - (1.0 - x).powi(5),
        Curve::InOutSine => 0.5 - 0.5 * (std::f64::consts::PI * x).cos(),
        // Sortie avec un léger dépassement (environ 4 % du reste du chemin).
        Curve::OutBack => {
            let (s, v) = (1.2, x - 1.0);
            1.0 + (s + 1.0) * v * v * v + s * v * v
        }
        // Ressort sous-amorti (zêta 0,55), départ sans vitesse.
        Curve::Spring => {
            let z: f64 = 0.55;
            let w = 4.6 / (z * n);
            let t = x * n;
            let wd = w * (1.0 - z * z).sqrt();
            1.0 - (-z * w * t).exp() * ((wd * t).cos() + z / (1.0 - z * z).sqrt() * (wd * t).sin())
        }
    }
}

#[derive(Clone, Copy)]
struct RoleParams {
    /// Part du chemin faite au premier pas.
    w0: f64,
    /// Durée en pas.
    dur: u32,
    curve: Curve,
}

const fn rp(w0: f64, dur: u32, curve: Curve) -> RoleParams {
    RoleParams { w0, dur, curve }
}

fn role_params(kit: Kit, role: Role, group: Group) -> RoleParams {
    use Curve::*;
    use Group::*;
    match (kit, role) {
        (_, Role::C) => rp(1.0, 1, Lin),
        (Kit::Sec, Role::P) => rp(0.90, 2, OutQuint),
        (Kit::Sec, Role::S) => rp(0.75, 3, OutCubic),
        (Kit::Sec, Role::X) => rp(0.60, 4, OutCubic),
        (Kit::Souple, Role::P) => rp(0.80, 3, OutCubic),
        (Kit::Souple, Role::S) => rp(0.55, 5, InOutSine),
        (Kit::Souple, Role::X) => rp(0.50, 6, OutBack),
        (Kit::Lourd, Role::P) => rp(0.80, 3, OutQuart),
        // Lourd : les appuis et la hanche sont plantés vite, le haut du corps suit sur un ressort.
        (Kit::Lourd, Role::S) if matches!(group, LegFar | LegNear | Hip) => rp(0.85, 3, OutQuart),
        (Kit::Lourd, Role::X) if matches!(group, LegFar | LegNear) => rp(0.80, 3, OutQuart),
        (Kit::Lourd, Role::S) => rp(0.55, 8, Spring),
        (Kit::Lourd, Role::X) => rp(0.50, 9, Spring),
    }
}

/// Pas d'arrivée en plus, sauf pour un groupe porteur (fiches, « Décalage d'arrivée »).
fn group_delta(kit: Kit, group: Group) -> u32 {
    use Group::*;
    match (kit, group) {
        (Kit::Souple, LegFar | Torso) => 1,
        (Kit::Souple, Head | ArmNear | FreeArm) => 2,
        (Kit::Souple, ArmFar) => 3,
        (Kit::Lourd, Head | ArmFar | FreeArm) => 1,
        _ => 0,
    }
}

/// Durée de ce groupe dans ce rôle, en pas (au moins 2, sauf un groupe exact : 1).
pub fn group_steps(kit: Kit, role: Role, group: Group) -> u32 {
    if role == Role::C {
        return 1;
    }
    let delta = if role == Role::P {
        0
    } else {
        group_delta(kit, group)
    };
    (role_params(kit, role, group).dur + delta).max(2)
}

/// Part du chemin faite à l'âge `age` (en pas, fractionnaire ; 0 = premier pas du nouvel état).
/// Vaut `w0` au premier pas, rejoint exactement 1 à l'âge `steps - 1` et y reste. Peut dépasser 1
/// un instant (dépassement des extrémités).
pub fn weight(kit: Kit, role: Role, group: Group, age: f64) -> f64 {
    if role == Role::C {
        return 1.0;
    }
    let steps = group_steps(kit, role, group);
    let c = role_params(kit, role, group);
    if age + 1.0 >= f64::from(steps) {
        return 1.0;
    }
    if age <= 0.0 {
        return c.w0;
    }
    let n = f64::from(steps - 1);
    c.w0 + (1.0 - c.w0) * shape(c.curve, age / n, n)
}

/// Durée de la transition, en pas : celle du groupe le plus lent.
#[cfg(test)]
pub fn transition_steps(kit: Kit, roles: &[Role; 7]) -> u32 {
    roles
        .iter()
        .enumerate()
        .map(|(i, &r)| group_steps(kit, r, GROUPS[i]))
        .max()
        .unwrap_or(1)
}

const GROUPS: [Group; 7] = [
    Group::LegFar,
    Group::LegNear,
    Group::Hip,
    Group::Torso,
    Group::Head,
    Group::ArmFar,
    Group::ArmNear,
];

// ---------------------------------------------------------------- rôles par état d'arrivée

use Role::{C, P, S, X};

/// Rôles à l'arrivée dans `pose`, dans l'ordre jambe éloignée, jambe proche, hanche, buste, tête,
/// main éloignée, main proche (fiches : `ROLE_MOVE`).
pub fn move_roles(pose: Pose) -> [Role; 7] {
    match pose {
        Pose::Idle => [P, P, P, S, X, X, X],
        Pose::Run => [P, P, S, P, X, S, S],
        Pose::Jump => [S, S, P, S, X, P, P],
        // Exact : la boule doit se lire dès le premier pas, sous les trois kits (Hugo, 20/12).
        Pose::DoubleJump => [C, C, C, C, C, C, C],
        Pose::Fall => [S, S, S, S, X, P, P],
        Pose::Land => [P, P, P, S, X, P, P],
        Pose::Dash => [P, P, P, P, S, P, P],
        Pose::Slide => [P, P, P, P, P, S, S],
        Pose::WallSlide => [S, S, S, S, X, S, P],
        Pose::WallJump => [P, P, S, S, X, P, P],
        Pose::Ceiling => [X, X, P, S, X, P, P],
    }
}

/// Rôles pendant l'arrêt (`Idle` après `Run`, spec 011, critère 3) : tout le corps suit vite, pour
/// que le pied planté et le buste en arrière se lisent dès le premier pas.
pub const STOP_ROLES: [Role; 7] = [P, P, P, P, S, S, S];

/// Changement de sens du dessin sans changement de pose (fiches : `ROLE_TURN`).
pub const TURN_ROLES: [Role; 7] = [P, P, P, S, X, X, X];

/// Rôle du bras libre du Sabre selon l'état d'arrivée (fiches : `Me2` de `ROLE_SABRE`). (H) Les
/// fiches ont un coup haut et un coup bas ; depuis la spec 005 (tâche 4), une seule garde : celle
/// de l'ancienne garde haute.
pub fn free_arm_role(f: &FighterView, plunge: bool) -> Role {
    if plunge {
        return C;
    }
    match f.action {
        FighterAction::Neutral | FighterAction::Preparation => S,
        FighterAction::Active | FighterAction::Recovery => X,
        FighterAction::Parry | FighterAction::ParryMissed | FighterAction::Stunned => S,
    }
}

// ---------------------------------------------------------------- mélange de deux poses

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn lerp_px(a: Px, b: Px, t: f64) -> Px {
    p(lerp(a.x, b.x, t), lerp(a.y, b.y, t))
}

fn sub(a: Px, b: Px) -> Px {
    p(a.x - b.x, a.y - b.y)
}

fn add(a: Px, b: Px) -> Px {
    p(a.x + b.x, a.y + b.y)
}

/// Mélange de deux vecteurs en coordonnées polaires : l'angle par le plus court chemin, la
/// longueur en ligne droite. Les extrémités suivent des arcs autour de l'épaule ou de la hanche.
fn polar_lerp(a: Px, b: Px, w: f64) -> Px {
    if w >= 1.0 {
        return b;
    }
    let (la, lb) = (a.x.hypot(a.y), b.x.hypot(b.y));
    if la < 1e-9 || lb < 1e-9 {
        return lerp_px(a, b, w);
    }
    let (ta, tb) = (a.y.atan2(a.x), b.y.atan2(b.x));
    let mut d = tb - ta;
    while d > std::f64::consts::PI {
        d -= std::f64::consts::TAU;
    }
    while d < -std::f64::consts::PI {
        d += std::f64::consts::TAU;
    }
    let (angle, len) = (ta + d * w, lerp(la, lb, w));
    p(len * angle.cos(), len * angle.sin())
}

/// La pose entre `from` et `to` à l'âge `age` : chaque groupe avance selon son rôle. Hanche,
/// buste et tête se mélangent en ligne droite, les mains autour de l'épaule et les pieds autour
/// de la hanche en arc. Au-delà de `transition_steps` la pose d'arrivée est rendue telle
/// quelle, au bit près.
pub fn blend_rig(kit: Kit, from: &Rig, to: &Rig, roles: &[Role; 7], age: f64) -> Rig {
    let w: [f64; 7] = std::array::from_fn(|i| weight(kit, roles[i], GROUPS[i], age));
    if w.iter().all(|&x| x == 1.0) {
        return *to;
    }
    let mut out = *to;
    if w[Group::Hip as usize] != 1.0 {
        out.hip = lerp_px(from.hip, to.hip, w[Group::Hip as usize]);
    }
    let wt = w[Group::Torso as usize];
    if wt != 1.0 {
        out.lean = lerp(from.lean, to.lean, wt);
        out.torso_scale = lerp(from.torso_scale, to.torso_scale, wt);
    }
    let wh = w[Group::Head as usize];
    if wh != 1.0 {
        out.head_lean = lerp(from.head_lean, to.head_lean, wh);
        out.neck_scale = lerp(from.neck_scale, to.neck_scale, wh);
    }
    let (shoulder_from, shoulder_to, shoulder) = (from.shoulder(), to.shoulder(), out.shoulder());
    #[allow(clippy::needless_range_loop)] // `k` indexe quatre tableaux
    for k in 0..2 {
        let wf = w[k]; // jambes : éloignée 0, proche 1
        if wf != 1.0 {
            out.feet[k] = add(
                out.hip,
                polar_lerp(sub(from.feet[k], from.hip), sub(to.feet[k], to.hip), wf),
            );
        }
        let wa = w[5 + k]; // mains : éloignée 5, proche 6
        if wa != 1.0 {
            out.hands[k] = add(
                shoulder,
                polar_lerp(
                    sub(from.hands[k], shoulder_from),
                    sub(to.hands[k], shoulder_to),
                    wa,
                ),
            );
        }
    }
    out
}

/// Même mélange pour la position de la main libre du Sabre, relative à l'épaule.
pub fn blend_free_hand(kit: Kit, from: Px, to: Px, role: Role, age: f64) -> Px {
    polar_lerp(from, to, weight(kit, role, Group::FreeArm, age))
}

/// Reflet gauche-droite d'une pose (x opposé, inclinaisons opposées).
fn mirror(r: &Rig) -> Rig {
    let m = |q: Px| p(-q.x, q.y);
    Rig {
        hip: m(r.hip),
        lean: -r.lean,
        head_lean: -r.head_lean,
        torso_scale: r.torso_scale,
        neck_scale: r.neck_scale,
        hands: r.hands.map(m),
        feet: r.feet.map(m),
        elbows: r.elbows,
    }
}

// ---------------------------------------------------------------- réactions au choc

/// Amplitude (0 à 1) du recul du buste et de la tête après un choc, lue dans la vue : `clashed_at`
/// est un numéro de pas, `step` le pas affiché. La lame n'est pas touchée.
pub fn reaction(kit: Kit, f: &FighterView, step: u32) -> f64 {
    let curve = kit.reaction_curve();
    let at = f.clashed_at;
    if at == 0 || step < at {
        return 0.0;
    }
    curve.get((step - at) as usize).copied().unwrap_or(0.0)
}

/// (H) Recul de la réaction, en radians et en px, dans le sens opposé à l'avant du dessin.
/// Spec 011, critère 16 (`garde-choc` 2 à 5) : le corps part en arrière plus franchement.
const REACTION_LEAN: f64 = 0.10;
const REACTION_HEAD: f64 = 0.06;
const REACTION_HIP: f64 = 1.5;

/// La pose avec le recul d'une réaction d'amplitude `amount`.
pub fn with_reaction(r: &Rig, amount: f64) -> Rig {
    if amount <= 0.0 {
        return *r;
    }
    let mut out = *r;
    out.lean -= REACTION_LEAN * amount;
    out.head_lean -= REACTION_HEAD * amount;
    out.hip.x -= REACTION_HIP * amount;
    out
}

// ---------------------------------------------------------------- accents

/// Les trois accents d'animation gardés par Hugo (spec 009, réponse 78) : poussée du saut, fente
/// de l'attaque, choc du désarmement. Chacun est une amplitude de 0 à 1.
///
/// Fonctions pures de ce que la vue expose déjà (`pose` et son âge, `action` et `action_since`,
/// numéro du pas affiché) : aucun historique des vues, aucune mémoire. Un rollback qui refait les
/// mêmes pas retrouve les mêmes amplitudes, un accent ne peut donc ni se doubler ni rester
/// bloqué (ADR 0011). Hors de son état, chacun vaut exactement 0. La pose clé, la lame et la main
/// qui la tient n'en savent rien : seul le corps bouge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Accents {
    /// Poussée des jambes à la sortie du sol : le corps bascule vers l'avant, le pied arrière
    /// claque vers l'arrière. Les premiers pas de `Pose::Jump`.
    pub push: f64,
    /// Fente : le corps part vers l'avant sous le coup (jambes écartées, buste incliné). Pendant
    /// l'action `Active`, puis s'efface pendant `Recovery`. Pas en l'air (c'est le plongeant).
    pub lunge: f64,
    /// Choc du désarmement : l'attaquant paré est rejeté en arrière, plus fort que le recul du
    /// choc. Les premiers pas de l'action `Stunned`.
    pub shock: f64,
    /// Corps armé de la préparation (spec 011, critère 11) : jambes écartées, hanche basse. Pas en
    /// l'air.
    pub armed: f64,
    /// Léger pas en arrière de la parade (critère 13).
    pub back_step: f64,
    /// Déséquilibre vers l'avant de la parade ratée (critère 14), qui plante aussi les pieds.
    pub off_balance: f64,
    /// Étourdi figé, penché en avant une fois le choc passé (critère 15).
    pub stagger: f64,
    /// Recul d'une touche reçue : tête en arrière, buste qui recule, jambe levée (critère 18).
    pub hurt: f64,
    /// Les pieds sont plantés : parade ratée ou étourdi, au sol. Ils ne bougent pas.
    pub planted: Option<Planted>,
    /// Le recul de la touche lève aussi une jambe : corps debout seulement (en l'air, on garde
    /// les jambes du saut).
    pub hurt_legs: bool,
}

/// Position fixe des pieds d'un combattant dont les jambes ne bougent pas (spec 011, critère 14 :
/// « pieds immobiles », série 2 de Hugo, n° 7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Planted {
    /// Parade ratée : pied avant devant, poids vers l'avant.
    Missed,
    /// Étourdi : jambes écartées, figé.
    Stunned,
}

impl Kit {
    /// Recul d'une touche reçue, un pas après l'autre (les 4 premiers sont l'arrêt sur image).
    fn hurt_curve(self) -> &'static [f64] {
        match self {
            Kit::Souple => &[1.0, 1.0, 1.0, 1.0, 0.85, 0.65, 0.45, 0.3, 0.15],
            Kit::Sec => &[1.0, 1.0, 1.0, 1.0, 0.5, 0.2],
            Kit::Lourd => &[1.0, 1.0, 1.0, 1.0, 0.9, 0.75, 0.6, 0.45, 0.3, 0.15, 0.08],
        }
    }

    /// Pas en arrière de la parade, un pas après l'autre. Réglé quand la fenêtre durait 7 pas ; elle
    /// en dure 14 depuis `SIM_VERSION` 11 : le corps se replace avant la fin, la lame reste en
    /// position de parade.
    fn back_step_curve(self) -> &'static [f64] {
        match self {
            Kit::Souple => &[0.5, 0.9, 1.0, 1.0, 0.8, 0.5, 0.25],
            Kit::Sec => &[1.0, 1.0, 1.0, 1.0, 0.6, 0.2],
            Kit::Lourd => &[0.4, 0.75, 1.0, 1.0, 1.0, 0.8, 0.55, 0.3],
        }
    }
}

impl Kit {
    /// Amplitude de la poussée du saut, un pas après l'autre.
    fn push_curve(self) -> &'static [f64] {
        match self {
            Kit::Souple => &[1.0, 0.8, 0.55, 0.3, 0.1],
            Kit::Sec => &[1.0, 0.5, 0.15],
            Kit::Lourd => &[1.0, 0.9, 0.7, 0.5, 0.3, 0.1],
        }
    }

    /// Entrée dans la fente, un pas de `Active` après l'autre (ensuite : 1).
    fn lunge_in_curve(self) -> &'static [f64] {
        match self {
            Kit::Souple => &[0.6, 1.0],
            Kit::Sec => &[1.0],
            Kit::Lourd => &[0.5, 0.8, 1.0],
        }
    }

    /// Sortie de la fente, un pas de `Recovery` après l'autre (ensuite : 0).
    fn lunge_out_curve(self) -> &'static [f64] {
        match self {
            Kit::Souple => &[0.8, 0.6, 0.4, 0.25, 0.1],
            Kit::Sec => &[0.6, 0.3, 0.1],
            Kit::Lourd => &[0.9, 0.8, 0.65, 0.5, 0.35, 0.2, 0.1],
        }
    }

    /// Choc du désarmement, un pas de `Stunned` après l'autre (ensuite : 0).
    fn shock_curve(self) -> &'static [f64] {
        match self {
            Kit::Souple => &[1.0, 0.9, 0.7, 0.45, 0.25, 0.1],
            Kit::Sec => &[1.0, 0.6, 0.25, 0.1],
            Kit::Lourd => &[1.0, 1.0, 0.85, 0.65, 0.45, 0.28, 0.12],
        }
    }
}

/// Âge d'un état dans la vue, en pas : `None` avant son début (pas affiché en arrière du pas où
/// l'état a commencé, après un rollback par exemple).
fn age_since(step: u32, since: u32) -> Option<usize> {
    step.checked_sub(since).map(|a| a as usize)
}

/// Les accents à ce pas. `a` : la pose du kit de mouvement ; `fighter` : le combattant au Sabre,
/// `None` ailleurs ; `airborne` : voir [`sabre_display::airborne`].
pub fn accents(
    kit: Kit,
    a: &Anim,
    fighter: Option<&FighterView>,
    airborne: bool,
    step: u32,
) -> Accents {
    let mut out = Accents::default();
    if a.pose == Pose::Jump {
        out.push = kit.push_curve().get(a.age as usize).copied().unwrap_or(0.0);
    }
    let Some(f) = fighter else {
        return out;
    };
    // La fente est pour un corps debout : ni en l'air (plongeant), ni en glissade, dash ou
    // atterrissage (boîte de 48 px, poses propres).
    let standing = !airborne && matches!(a.pose, Pose::Idle | Pose::Run);
    // Pieds plantés : aussi juste après un atterrissage (la parade ratée peut suivre un saut).
    let grounded = standing || (!airborne && a.pose == Pose::Land);
    // Touche reçue : lue dans `hit_at`, indépendante de l'action. Pendant une préparation, la
    // lame est loin derrière la tête : le recul est réduit pour ne pas la lui faire traverser.
    if let Some(hit_age) = age_since(step, f.hit_at).filter(|_| f.hit_at != 0) {
        let k = kit.hurt_curve().get(hit_age).copied().unwrap_or(0.0);
        // Le pied levé fait saillir le genou : pas pendant une attaque (fente, armé), dont les
        // jambes occupent déjà la boîte.
        out.hurt_legs =
            standing && matches!(f.action, FighterAction::Neutral | FighterAction::Parry);
        out.hurt = match f.action {
            _ if !standing => k * HURT_OFF_STANDING,
            FighterAction::Preparation => k * HURT_IN_PREPARATION,
            // Un étourdi touché (le contre), ou une parade qui recule déjà d'un pas : les reculs ne
            // s'additionnent pas.
            FighterAction::Stunned | FighterAction::Parry => k * HURT_IN_STUN,
            // Poses déjà penchées ou ramassées (atterrissage, dash, glissade, mur, plafond) : le
            // recul est réduit pour que la tête reste dans la boîte.
            _ => k,
        };
    }
    let Some(age) = age_since(step, f.action_since) else {
        return out;
    };
    match f.action {
        FighterAction::Preparation if standing => {
            out.armed = (age as f64 / f64::from(sabre_display::EASE_STEPS)).min(1.0);
        }
        FighterAction::Parry if standing => {
            out.back_step = kit.back_step_curve().get(age).copied().unwrap_or(0.0);
        }
        FighterAction::ParryMissed if grounded => {
            out.off_balance = ((age + 1) as f64 / 3.0).min(1.0);
            out.planted = Some(Planted::Missed);
        }
        FighterAction::Active if standing => {
            out.lunge = kit.lunge_in_curve().get(age).copied().unwrap_or(1.0);
        }
        FighterAction::Recovery if standing => {
            out.lunge = kit.lunge_out_curve().get(age).copied().unwrap_or(0.0);
        }
        FighterAction::Stunned => {
            // Hors du corps debout (air, atterrissage, mur...), le recul est réduit au cinquième : la lame
            // traînante est celle du corps debout et le buste ne doit pas s'y rabattre.
            let in_air = if standing { 1.0 } else { 0.2 };
            out.shock = kit.shock_curve().get(age).copied().unwrap_or(0.0) * in_air;
            if grounded {
                // Le choc passe, puis le corps se fige penché en avant (`coup-etourdi` 4 à 10).
                out.stagger = ((age as f64 - 2.0) / 4.0).clamp(0.0, 1.0);
                out.planted = Some(Planted::Stunned);
            }
        }
        _ => {}
    }
    out
}

/// (H) Valeurs des accents : radians pour les inclinaisons, px de simulation pour le reste.
const PUSH_LEAN: f64 = 0.14;
const PUSH_HIP: f64 = 1.5;
const PUSH_BACK_FOOT: f64 = 3.0;
/// Le buste penché et la hanche avancée restent assez courts pour que la tête tienne dans les 28 px
/// sans recadrage (la fente se lit surtout aux jambes) ; la tête se redresse un peu.
const LUNGE_LEAN: f64 = 0.06;
const LUNGE_HEAD: f64 = 0.04;
const LUNGE_HIP: f64 = -1.0;
const LUNGE_DROP: f64 = 1.0;
const LUNGE_FRONT_FOOT: f64 = 2.5;
const LUNGE_BACK_FOOT: f64 = 6.0;
/// Le buste se cambre vers l'arrière, la hanche part un peu en avant : la tête reste dans les 28 px
/// sans recadrage.
const SHOCK_LEAN: f64 = 0.13;
const SHOCK_HEAD: f64 = 0.08;
const SHOCK_HIP: f64 = 2.0;
const ARMED_BACK_FOOT: f64 = 3.0;
const ARMED_FRONT_FOOT: f64 = 2.0;
const ARMED_DROP: f64 = 2.0;
const BACK_STEP_HIP: f64 = 2.0;
const BACK_STEP_FEET: f64 = 0.0;
const BACK_STEP_LEAN: f64 = 0.03;
const OFF_BALANCE_LEAN: f64 = 0.08;
const OFF_BALANCE_HEAD: f64 = 0.04;
const OFF_BALANCE_HIP: f64 = -4.0;
const STAGGER_LEAN: f64 = 0.12;
const STAGGER_HEAD: f64 = 0.08;
const STAGGER_HIP: f64 = -3.0;
const HURT_LEAN: f64 = 0.08;
const HURT_HEAD: f64 = 0.14;
const HURT_HIP: f64 = 1.5;
const HURT_LEG_UP: f64 = 4.0;
const HURT_LEG_OUT: f64 = 0.0;
/// Part du recul d'une touche gardée pendant une préparation.
const HURT_IN_PREPARATION: f64 = 0.4;
/// Part du recul d'une touche gardée pendant l'étourdi (le choc recule déjà).
const HURT_IN_STUN: f64 = 0.0;
/// Part du recul d'une touche gardée dans une pose au sol ni debout ni en course.
const HURT_OFF_STANDING: f64 = 0.05;
/// Pieds plantés (x, relatifs au milieu du corps) de la parade ratée et de l'étourdi.
const PLANTED_HIP_REACH: f64 = 8.0;
const PLANTED_MAX_LEAN: f64 = 0.12;
const PLANTED_MISSED: [f64; 2] = [-5.0, 6.5];
const PLANTED_STUNNED: [f64; 2] = [-7.0, 5.0];

/// La pose avec ses accents. Rend `*r` tel quel (au bit près) quand tous valent 0.
pub fn with_accents(r: &Rig, acc: &Accents) -> Rig {
    let mut out = *r;
    if acc.push > 0.0 {
        out.lean += PUSH_LEAN * acc.push;
        out.hip.x += PUSH_HIP * acc.push;
        out.feet[0].x -= PUSH_BACK_FOOT * acc.push;
    }
    if acc.lunge > 0.0 {
        out.lean += LUNGE_LEAN * acc.lunge;
        out.hip.x += LUNGE_HIP * acc.lunge;
        out.head_lean -= LUNGE_HEAD * acc.lunge;
        out.hip.y += LUNGE_DROP * acc.lunge;
        out.feet[1].x += LUNGE_FRONT_FOOT * acc.lunge;
        out.feet[0].x -= LUNGE_BACK_FOOT * acc.lunge;
    }
    if acc.shock > 0.0 {
        out.lean -= SHOCK_LEAN * acc.shock;
        out.head_lean -= SHOCK_HEAD * acc.shock;
        out.hip.x += SHOCK_HIP * acc.shock;
    }
    if acc.armed > 0.0 {
        out.feet[0].x -= ARMED_BACK_FOOT * acc.armed;
        out.feet[1].x += ARMED_FRONT_FOOT * acc.armed;
        out.hip.y += ARMED_DROP * acc.armed;
    }
    if acc.back_step > 0.0 {
        out.hip.x -= BACK_STEP_HIP * acc.back_step;
        out.lean -= BACK_STEP_LEAN * acc.back_step;
        for foot in &mut out.feet {
            foot.x -= BACK_STEP_FEET * acc.back_step;
        }
    }
    if acc.off_balance > 0.0 {
        out.lean += OFF_BALANCE_LEAN * acc.off_balance;
        out.head_lean += OFF_BALANCE_HEAD * acc.off_balance;
        out.hip.x += OFF_BALANCE_HIP * acc.off_balance;
    }
    if acc.stagger > 0.0 {
        out.lean += STAGGER_LEAN * acc.stagger;
        out.head_lean += STAGGER_HEAD * acc.stagger;
        out.hip.x += STAGGER_HIP * acc.stagger;
    }
    if acc.hurt > 0.0 {
        out.lean -= HURT_LEAN * acc.hurt;
        out.head_lean -= HURT_HEAD * acc.hurt;
        out.hip.x -= HURT_HIP * acc.hurt;
    }
    // Les pieds plantés priment sur tout le reste : les jambes ne bougent pas du tout.
    if let Some(planted) = acc.planted {
        let xs = match planted {
            Planted::Missed => PLANTED_MISSED,
            Planted::Stunned => PLANTED_STUNNED,
        };
        out.feet = [p(xs[0], skeleton::ANKLE_Y), p(xs[1], skeleton::ANKLE_Y)];
        // La hanche reste assez près des pieds pour que les jambes les atteignent (une hanche de
        // course, loin derrière, raccourcirait la jambe et ferait bouger le pied).
        out.hip.x = out
            .hip
            .x
            .clamp(xs[1] - PLANTED_HIP_REACH, xs[0] + PLANTED_HIP_REACH);
        // Debout sur place : le buste d'une course ne penche pas plus qu'un déséquilibre.
        out.lean = out.lean.min(PLANTED_MAX_LEAN);
    } else if acc.hurt > 0.0 && acc.hurt_legs {
        out.feet[1].x += HURT_LEG_OUT * acc.hurt;
        out.feet[1].y -= HURT_LEG_UP * acc.hurt;
    }
    out
}

// ---------------------------------------------------------------- garde-fou de la boîte

/// Combien les bras libres ont le droit de dépasser la boîte, en px de simulation (fiches).
pub const ARM_OVERSHOOT: f64 = 6.0;

/// Ramène le dessin dans les limites de la boîte `box_h` de haut : tête, cou, torse et jambes à
/// 0 px dehors, bras à [`ARM_OVERSHOOT`] au plus. `blade_arm` : le bras de la lame (Sabre), exempt
/// parce qu'il dessine la portée du coup. Un point qui sortirait est ramené au bord ; une pose
/// clé n'est jamais touchée, seul un mélange peut sortir.
#[cfg(test)]
pub fn fit_in_box(sk: &mut Skeleton, box_h: f64, blade_arm: Option<usize>) {
    fit_in_box_of(sk, box_h, BOX_WIDTH / 2.0, blade_arm);
}

/// [`fit_in_box`] avec une demi-largeur choisie : [`BOX_WIDTH`] / 2 au Sabre, la boîte élargie de
/// l'ADR 0019 ([`skeleton::WIDE_HALF_WIDTH`]) hors Sabre, pendant le mouvement.
pub fn fit_in_box_of(sk: &mut Skeleton, box_h: f64, half: f64, blade_arm: Option<usize>) {
    // Un point déjà dedans, à l'arrondi près, n'est pas touché.
    let fit = |v: f64, lo: f64, hi: f64| {
        if v < lo - 1e-9 {
            lo
        } else if v > hi + 1e-9 {
            hi
        } else {
            v
        }
    };
    let inside = |q: &mut Px, margin: f64| {
        q.x = fit(q.x, -half + margin, half - margin);
        q.y = fit(q.y, -box_h + margin, -margin);
    };
    let sh = STROKE / 2.0;
    inside(&mut sk.head, HEAD_RADIUS);
    for q in sk.neck.iter_mut().chain(sk.torso.iter_mut()) {
        inside(q, sh);
    }
    for q in sk.legs.iter_mut().flatten() {
        inside(q, sh);
    }
    // Les bras partent de l'épaule recadrée : un recul cumulé (étourdi touché pendant un choc) peut
    // pousser le torse hors de la boîte, et le bras ne doit pas rester accroché à l'ancien point.
    let shoulder = sk.torso[1];
    for arm in &mut sk.arms {
        arm[0] = shoulder;
    }
    for (k, arm) in sk.arms.iter_mut().enumerate() {
        if blade_arm == Some(k) {
            continue;
        }
        for q in arm.iter_mut().skip(1) {
            q.x = fit(q.x, -half - ARM_OVERSHOOT, half + ARM_OVERSHOOT);
            q.y = fit(q.y, -box_h - ARM_OVERSHOOT, ARM_OVERSHOOT);
        }
    }
}

/// Hauteur de la boîte d'après la pose : 48 px en glissade, 96 sinon (ADR 0006).
pub fn box_height(pose: Pose) -> f64 {
    if pose == Pose::Slide { 48.0 } else { HEIGHT }
}

// ---------------------------------------------------------------- assemblage

/// Pas d'animation à ajouter pour `delta` secondes d'affichage : 6 pas au plus par image, et 0
/// pour un `delta` négatif ou qui n'est pas un nombre fini (il empoisonnerait l'horloge).
pub fn clock_advance(delta: f64) -> f64 {
    if delta.is_finite() {
        (delta * f64::from(STEPS_PER_SECOND)).clamp(0.0, 6.0)
    } else {
        0.0
    }
}

/// Avance le bras libre d'un combattant du Sabre (clé et rôle lus dans sa vue).
pub fn advance_sabre(
    an: &mut Animator,
    now: f64,
    kit: Kit,
    f: &FighterView,
    airborne: bool,
    step: u32,
) {
    let (target, plunge) = sabre_display::free_hand_key(f, airborne, step);
    let key = FreeKey {
        action: f.action,
        since: f.action_since,
        plunge,
    };
    an.advance_free_hand(now, kit, key, free_arm_role(f, plunge), target);
}

/// Le dessin d'un stickman à cet instant : la pose animée (`rig`, ou la pose clé sans animateur),
/// le recul d'une réaction, l'écrasement du kit, puis au Sabre les bras et la lame. La lame et la
/// main qui la tient sont celles de la pose clé sans kit, à chaque pas (spec 004, critère 8) ;
/// le garde-fou de la boîte ne touche jamais le bras de la lame.
pub fn compose(
    kit: Kit,
    rig: Option<Rig>,
    free_hand: Option<Px>,
    a: &Anim,
    fighter: Option<&FighterView>,
    airborne: bool,
    step: u32,
) -> (Skeleton, Option<Blade>) {
    compose_in(kit, rig, free_hand, a, fighter, airborne, step, false)
}

/// [`compose`] avec le choix de la boîte : `wide` pour un jeu sans coups (ADR 0019), la pose
/// clé élargie et la boîte de 96 px de large ; sinon la boîte du corps (Sabre).
#[allow(clippy::too_many_arguments)]
pub fn compose_in(
    kit: Kit,
    rig: Option<Rig>,
    free_hand: Option<Px>,
    a: &Anim,
    fighter: Option<&FighterView>,
    airborne: bool,
    step: u32,
    wide: bool,
) -> (Skeleton, Option<Blade>) {
    let (mut sk, blade) = compose_raw(kit, rig, free_hand, a, fighter, airborne, step, wide);
    let half = if wide {
        skeleton::WIDE_HALF_WIDTH
    } else {
        BOX_WIDTH / 2.0
    };
    fit_in_box_of(
        &mut sk,
        box_height(a.pose),
        half,
        blade.is_some().then_some(1),
    );
    (sk, blade)
}

/// [`compose_in`] sans le garde-fou de la boîte : ce que les poses et leurs accents dessinent
/// d'eux-mêmes (les tests vérifient qu'ils tiennent dans la boîte sans le recadrage).
#[allow(clippy::too_many_arguments)]
pub(crate) fn compose_raw(
    kit: Kit,
    rig: Option<Rig>,
    free_hand: Option<Px>,
    a: &Anim,
    fighter: Option<&FighterView>,
    airborne: bool,
    step: u32,
    wide: bool,
) -> (Skeleton, Option<Blade>) {
    let shape = kit.body_shape();
    let mut rig = rig.unwrap_or_else(|| {
        if wide {
            skeleton::pose_rig_wide(a, &shape)
        } else {
            skeleton::pose_rig(a, &shape)
        }
    });
    if let Some(f) = fighter {
        // Une parade qui recule déjà d'un pas ne reçoit que la moitié du recul du choc.
        let share = match f.action {
            FighterAction::Parry => 0.5,
            // Un étourdi ne peut pas être au choc : le recul du choc de lames ne s'y ajoute pas.
            FighterAction::Stunned => 0.1,
            _ => 1.0,
        } * if matches!(a.pose, Pose::Idle | Pose::Run) {
            1.0
        } else {
            // Poses ramassées ou penchées (atterrissage, dash...) : recul réduit.
            0.25
        };
        rig = with_reaction(&rig, reaction(kit, f, step) * share);
    }
    rig = with_accents(&rig, &accents(kit, a, fighter, airborne, step));
    let mut sk = skeleton::skeleton_of_rig(
        &rig,
        a.right,
        skeleton::squash_with(a, &shape),
        shape.squash_min,
    );
    let blade = fighter.map(|f| {
        let key = skeleton::skeleton(a);
        sabre_display::arm_sabre(&mut sk, &key, a.right, f, airborne, step, free_hand)
    });
    (sk, blade)
}

/// Désarmé (spec 011, critère 19 ; `desarme` 3 à 7), `age` pas après l'arrachement : pas d'épée,
/// le bras est projeté puis retombe, le corps titube (tête et buste en arrière, pieds plantés)
/// puis se redresse. (P) Pose finale : debout, mains basses, jamais de poings levés. Pas encore
/// branché dans le jeu (la simulation n'a pas d'état « désarmé ») : la planche de capture et les
/// tests l'utilisent, pour qu'elle soit prête le jour où la vue l'expose.
pub fn disarmed_skeleton(kit: Kit, a: &Anim, age: u32) -> Skeleton {
    let shape = kit.body_shape();
    let mut rig = skeleton::pose_rig(a, &shape);
    let t = (f64::from(age) / 6.0).min(1.0);
    rig.lean -= 0.14 * (1.0 - t);
    rig.head_lean -= 0.12 * (1.0 - t);
    rig.hip.x -= 2.0 * (1.0 - t);
    let s = rig.shoulder();
    let hands = sabre_display::disarmed_hands(age);
    rig.hands = [
        p(s.x + hands[0].x, s.y + hands[0].y),
        p(s.x + hands[1].x, s.y + hands[1].y),
    ];
    if age < 6 {
        rig.feet = [
            p(PLANTED_STUNNED[0], skeleton::ANKLE_Y),
            p(PLANTED_STUNNED[1], skeleton::ANKLE_Y),
        ];
    }
    let mut sk = skeleton::skeleton_of_rig(&rig, a.right, 0.0, shape.squash_min);
    fit_in_box_of(&mut sk, HEIGHT, BOX_WIDTH / 2.0, None);
    sk
}

// ---------------------------------------------------------------- l'animateur

/// Ce qui identifie l'état affiché d'un stickman : quand elle change, une transition démarre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MoveKey {
    pose: Pose,
    /// Pas où la pose a commencé (`pose_since`).
    since: u32,
    right: bool,
}

/// Ce qui identifie l'état du bras libre au Sabre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreeKey {
    pub action: FighterAction,
    pub since: u32,
    pub plunge: bool,
}

/// L'animation d'un stickman : la pose affichée à l'instant et d'où part la transition en cours.
/// Une seule pose mémorisée, pas d'historique : tout le reste se lit dans l'état affiché.
#[derive(Clone, Debug)]
pub struct Animator {
    kit: Kit,
    key: Option<MoveKey>,
    from: Rig,
    shown: Option<Rig>,
    roles: [Role; 7],
    started: f64,
    free_key: Option<FreeKey>,
    free_from: Px,
    free_shown: Px,
    free_role: Role,
    free_started: f64,
    free_kit: Kit,
    /// Dernière position des pieds vue (px), pour reconnaître une téléportation.
    last_feet: Option<Px>,
    /// Instant (en pas d'affichage) où un `Idle` a suivi un `Run` : l'arrêt est en cours
    /// (spec 011, critère 3). Hors de l'arrêt, `None`.
    stop_started: Option<f64>,
    /// Poses de la boîte élargie (ADR 0019) : jeux sans coups. Faux au Sabre.
    wide: bool,
}

impl Default for Animator {
    fn default() -> Self {
        let zero = p(0.0, 0.0);
        Self {
            kit: Kit::default(),
            key: None,
            from: skeleton::pose_rig(&idle_anim(), &Shape::DEFAULT),
            shown: None,
            roles: TURN_ROLES,
            started: 0.0,
            free_key: None,
            free_from: zero,
            free_shown: zero,
            free_role: S,
            free_started: 0.0,
            free_kit: Kit::default(),
            last_feet: None,
            stop_started: None,
            wide: false,
        }
    }
}

fn idle_anim() -> Anim {
    Anim {
        pose: Pose::Idle,
        right: true,
        age: 0,
        land_age: None,
        dash_forward: false,
        dash_vertical: 0,
    }
}

/// Une téléportation (replacement, réapparition) au-delà de laquelle le dessin repart de la pose
/// clé, comme le lissage de l'ADR 0011 : 96 px.
const SNAP_DISTANCE: f64 = 96.0;

impl Animator {
    /// Choisit les poses de la boîte élargie (jeux sans coups) ou de la boîte stricte (Sabre).
    pub fn set_wide(&mut self, wide: bool) {
        self.wide = wide;
    }

    /// La pose affichée en ce moment, si le corps a déjà été avancé.
    pub fn shown(&self) -> Option<&Rig> {
        self.shown.as_ref()
    }

    /// L'arrêt (`Idle` après `Run`) est-il en cours à l'instant `now` ?
    #[cfg(test)]
    pub fn stopping(&self, now: f64) -> bool {
        self.stop_started
            .is_some_and(|t0| now - t0 < skeleton::STOP_STEPS)
    }

    /// Position affichée du bras libre, relative à l'épaule (Sabre).
    pub fn free_hand(&self) -> Option<Px> {
        self.free_key.map(|_| self.free_shown)
    }

    /// Avance le corps à l'instant `now` (en pas d'affichage) vers la pose clé de `a`. `step` : le
    /// pas affiché, `feet` : la position des pieds en px. Rend la pose à dessiner.
    pub fn advance(&mut self, now: f64, kit: Kit, a: &Anim, step: u32, feet: Px) -> Rig {
        let mut target = if self.wide {
            skeleton::pose_rig_wide(a, &kit.body_shape())
        } else {
            skeleton::pose_rig(a, &kit.body_shape())
        };
        let key = MoveKey {
            pose: a.pose,
            since: step.saturating_sub(a.age),
            right: a.right,
        };
        let teleported = self
            .last_feet
            .is_some_and(|f| (f.x - feet.x).hypot(f.y - feet.y) > SNAP_DISTANCE);
        self.last_feet = Some(feet);
        let shown = match self.shown {
            Some(s) if !teleported && self.key.is_some() => s,
            _ => {
                // Premier dessin, ou réapparition : la pose clé tout de suite.
                self.key = Some(key);
                self.kit = kit;
                self.stop_started = None;
                self.from = target;
                self.roles = TURN_ROLES;
                self.started = now - 1000.0;
                self.shown = Some(target);
                return target;
            }
        };
        let old = self.key.unwrap_or(key);
        if old != key || self.kit != kit {
            // Une transition démarre : elle part de la pose réellement à l'écran. Un changement
            // de sens garde l'image à l'écran (miroir de la pose), il ne la fait pas sauter.
            self.from = if old.right == key.right {
                shown
            } else {
                mirror(&shown)
            };
            self.roles = if old.pose == key.pose && old.since == key.since {
                TURN_ROLES
            } else {
                move_roles(key.pose)
            };
            // L'arrêt : seulement un `Idle` qui suit un `Run` (jamais après `Land` ou `Dash`).
            self.stop_started = (old.pose == Pose::Run && key.pose == Pose::Idle).then_some(now);
            if self.stop_started.is_some() {
                self.roles = STOP_ROLES;
            }
            self.started = now;
            self.key = Some(key);
            self.kit = kit;
        }
        if key.pose != Pose::Idle {
            self.stop_started = None;
        }
        if let Some(t0) = self.stop_started {
            // Le but bouge pendant l'arrêt : pied planté, retour vers l'avant, puis debout.
            target = skeleton::stop_rig(&target, now - t0, self.wide.then(|| kit.body_shape()));
        }
        let out = blend_rig(kit, &self.from, &target, &self.roles, now - self.started);
        self.shown = Some(out);
        out
    }

    /// Avance la main libre du Sabre vers `target` (relative à l'épaule, tournée vers la droite).
    pub fn advance_free_hand(
        &mut self,
        now: f64,
        kit: Kit,
        key: FreeKey,
        role: Role,
        target: Px,
    ) -> Px {
        match self.free_key {
            None => {
                self.free_from = target;
                self.free_shown = target;
                self.free_role = role;
                self.free_started = now - 1000.0;
            }
            Some(old) if old != key || self.free_kit != kit => {
                self.free_from = self.free_shown;
                self.free_role = role;
                self.free_started = now;
            }
            Some(_) => {}
        }
        self.free_key = Some(key);
        self.free_kit = kit;
        self.free_shown = blend_free_hand(
            kit,
            self.free_from,
            target,
            self.free_role,
            now - self.free_started,
        );
        self.free_shown
    }

    /// Oublie le bras libre (retour hors du Sabre).
    pub fn clear_free_hand(&mut self) {
        self.free_key = None;
    }
}

#[cfg(test)]
mod tests;
