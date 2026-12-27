//! Le perdant du match, au Sabre : il lâche son épée et tombe à genoux, tête basse. Affichage
//! seulement : tout se lit dans la vue du match, sans mémoire. Un replay rejoue donc les mêmes
//! images, et une nouvelle partie remet la garde d'elle-même.
//!
//! En ligne, la pose attend [`DELAY_STEPS`] pas après la fin du match : c'est la fenêtre de
//! prédiction, donc le résultat est déjà confirmé quand elle commence, et une correction ne peut
//! plus la faire clignoter (ADR 0011). Le même délai vaut hors ligne et en relecture ; il laisse
//! aussi finir le recul de la dernière touche.
//!
//! Le gagnant garde sa pose de garde. Un joueur arrêté en l'air ou en pleine course se repose au
//! sol, à l'écran seulement : la simulation, elle, est figée.
//!
//! Le signe **(P)** marque un choix provisoire (`docs/animations/defaite-sabre.md`).

use sb_sim::{MatchPhase, MatchView, Pose, Sabre};

use super::{BLADE_WIDTH, Blade, CROSSGUARD_HALF, lerp};
use crate::anim_kit::{Kit, fit_in_box_of};
use crate::skeleton::{
    ANKLE_Y, Anim, BOX_WIDTH, HEIGHT, LEG_LENGTH, NECK_LENGTH, Rig, Skeleton, TOE_LENGTH,
    TORSO_LENGTH, p, skeleton_of_rig, two_bone,
};
use crate::view::{self, Px, PxRect};

/// Pas entre la fin du match et le début de la défaite : la fenêtre de prédiction de GGRS.
pub const DELAY_STEPS: u32 = crate::smoothing::SIGNAL_WINDOW_STEPS;
/// (P) Un joueur arrêté en l'air retombe d'abord au sol, à l'écran seulement (la simulation fige
/// sa position à la fin du match). Accélération de cette chute, en px par pas au carré.
const DROP_GRAVITY: f64 = 0.6;
/// (P) Durée de la chute de l'épée lâchée, en pas.
const BLADE_FALL_STEPS: f64 = 10.0;
/// (P) Le perdant qui se retourne : l'épée saute par-dessus sa tête. Durée, et hauteur du milieu de
/// la lame au sommet, en px (y vers le bas).
const BLADE_TOSS_STEPS: f64 = 24.0;
const BLADE_TOSS_TOP: f64 = -136.0;
/// (P) Part de ce saut pendant laquelle elle change de côté.
const BLADE_TOSS_ACROSS: f64 = 0.85;
/// (P) Part de la chute pendant laquelle coudes et genoux changent de côté.
const TURN_SHARE: f64 = 0.4;
/// (P) Où l'épée repose, devant le perdant : la garde et la pointe touchent le sol.
const BLADE_REST_X: f64 = 20.0;
const BLADE_REST_DEGREES: f64 = 6.0;

/// (P) En dessous de cet écart entre les deux joueurs, en px, le perdant tombe du côté opposé au
/// gagnant, tête, genoux et épée : sinon on ne sait plus à qui est quoi. C'est la distance où
/// l'épée, posée devant le perdant, arriverait dans la boîte du gagnant : plus loin, elle ne le
/// touche pas.
const CLOSE_PX: f64 = BLADE_REST_X + super::BLADE_LENGTH + BOX_WIDTH / 2.0;
/// (P) Le perdant s'écarte alors un peu, à l'écran seulement, pour que sa tête dégage la main du
/// gagnant : jusqu'à être à `CLEAR_PX`, de `SHIFT_MAX_PX` au plus, en `SHIFT_STEPS` pas.
const CLEAR_PX: f64 = 24.0;
const SHIFT_MAX_PX: f64 = 12.0;
const SHIFT_STEPS: f64 = 10.0;

/// Où en est un joueur après la fin du match, à l'instant affiché.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct End {
    /// Descente à ajouter à la position affichée, en px (0 pour un joueur au sol).
    pub drop: f64,
    /// Écart horizontal à ajouter à la position affichée, en px.
    pub shift: f64,
    /// Pas écoulés depuis qu'il est au sol ; `None` tant qu'il retombe.
    pub landed: Option<f64>,
    /// Premier pas simulé où il est au sol.
    pub rest_at: u32,
    /// Le perdant seulement : tombe-t-il tourné vers la droite ?
    pub kneels_right: Option<bool>,
}

/// La fin du match pour le joueur `slot`, `None` tant qu'elle n'est pas acquise. `settled` :
/// dernier pas qui ne changera plus (`Host::settled_step`).
pub fn of(sabre: &Sabre, slot: usize, settled: u32, alpha: f64) -> Option<End> {
    if slot >= Sabre::PLAYERS {
        return None;
    }
    // L'instant montré est entre le pas précédent et le dernier pas simulé, comme les positions.
    let instant = f64::from(sb_sim::MiniGame::step(sabre)) - 1.0 + alpha;
    let age = age(&sabre.match_view(), settled, instant)?;
    let solids = sabre.solids().map(view::rect_to_px);
    let feet = [0, 1].map(|i| view::interpolated_pos(&sabre.player_view(i), 1.0));
    let gap = ground_gap(feet[slot], &solids);
    let landing = (2.0 * gap / DROP_GRAVITY).sqrt();
    let start = sabre.match_view().phase_since + DELAY_STEPS;
    let landed = (age >= landing).then_some(age - landing);
    let mut end = End {
        drop: (0.5 * DROP_GRAVITY * age * age).min(gap),
        shift: 0.0,
        landed,
        rest_at: start + landing.ceil() as u32,
        kneels_right: None,
    };
    let won = [0, 1].map(|i| sabre.fighter_view(i).rounds_won);
    if won[slot] < won[1 - slot] {
        let ground = p(feet[slot].x, feet[slot].y + gap);
        let faces_right = |i: usize| sabre.player_view(i).facing == sb_sim::Facing::Right;
        let (right, shift) = side(
            ground,
            feet[1 - slot].x,
            faces_right(slot),
            faces_right(1 - slot),
            &solids,
        );
        end.kneels_right = Some(right);
        end.shift = shift * smooth(landed.unwrap_or(0.0) / SHIFT_STEPS);
    }
    Some(end)
}

/// Pas écoulés depuis que la fin du match peut se montrer.
fn age(m: &MatchView, settled: u32, instant: f64) -> Option<f64> {
    let over = m.phase == MatchPhase::Over && m.phase_since <= settled;
    let age = instant - f64::from(m.phase_since) - f64::from(DELAY_STEPS);
    (over && age >= 0.0).then_some(age)
}

/// De quel côté le perdant tombe (vrai : tourné vers la droite) et de combien il s'écarte. Près
/// du gagnant, à l'opposé ; sinon devant lui. S'il n'y a pas la place d'y poser l'épée avant un
/// mur, de l'autre côté.
fn side(
    ground: Px,
    winner_x: f64,
    faces_right: bool,
    winner_faces_right: bool,
    solids: &[PxRect],
) -> (bool, f64) {
    let dx = ground.x - winner_x;
    let close = dx.abs() < CLOSE_PX;
    // Exactement l'un sur l'autre : dans le dos du gagnant, loin de sa lame.
    let away = if dx == 0.0 {
        !winner_faces_right
    } else {
        dx > 0.0
    };
    let right = if close { away } else { faces_right };
    let shift = if close {
        (CLEAR_PX - dx.abs()).clamp(0.0, SHIFT_MAX_PX)
    } else {
        0.0
    };
    let needed = BLADE_REST_X + super::BLADE_LENGTH + BLADE_WIDTH + shift;
    if room(ground, right, solids) < needed {
        (!right, 0.0)
    } else {
        (right, if right { shift } else { -shift })
    }
}

/// Place libre au ras du sol avant un mur, à droite ou à gauche des pieds, en px.
fn room(ground: Px, right: bool, solids: &[PxRect]) -> f64 {
    solids
        .iter()
        .filter(|s| s.pos.y < ground.y - 1.0 && s.pos.y + s.size.y > ground.y - 10.0)
        .map(|s| {
            if right {
                s.pos.x - ground.x
            } else {
                ground.x - s.pos.x - s.size.x
            }
        })
        .filter(|&free| free >= 0.0)
        .fold(f64::INFINITY, f64::min)
}

/// L'ordre du dessin : le perdant d'abord, une fois la fin acquise, pour que le gagnant, sa lame
/// et sa barre de touches passent devant.
pub fn draw_order(kneels: &[bool]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..kneels.len()).collect();
    order.sort_by_key(|&slot| !kneels[slot]);
    order
}

/// La pose de repos d'un joueur au sol après la fin : la simulation est figée, il ne court plus
/// sur place et ne reste plus en pose de saut. Au pas simulé `step`.
pub fn resting(a: Anim, end: &End, step: u32) -> Anim {
    match step.checked_sub(end.rest_at) {
        Some(age) if a.pose != Pose::Idle => Anim {
            pose: Pose::Idle,
            right: a.right,
            age,
            land_age: (end.drop > 0.0).then_some(age),
            dash_forward: false,
            dash_vertical: 0,
        },
        _ => a,
    }
}

/// Départ et arrivée en douceur, de 0 à 1.
fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Hauteur des pieds au-dessus du premier solide sous le corps, 0 s'il n'y en a pas.
fn ground_gap(feet: Px, solids: &[PxRect]) -> f64 {
    let half = BOX_WIDTH / 2.0;
    solids
        .iter()
        .filter(|s| feet.x + half > s.pos.x && feet.x - half < s.pos.x + s.size.x)
        .map(|s| s.pos.y - feet.y)
        .filter(|&gap| gap >= 0.0)
        .min_by(f64::total_cmp)
        .unwrap_or(0.0)
}

/// (P) Durée de la chute à genoux, en pas : chaque kit garde son caractère.
pub fn kneel_steps(kit: Kit) -> f64 {
    match kit {
        Kit::Souple => 18.0,
        Kit::Sec => 12.0,
        Kit::Lourd => 22.0,
    }
}

/// (P) Pose finale, tournée vers la droite : assis sur les talons, buste affaissé, tête basse,
/// mains sur les cuisses. Le corps ne fait plus que les deux tiers d'un stickman debout : c'est
/// ce qui se lit en miniature. Elle tient dans la boîte stricte du corps (ADR 0019).
fn kneel_rig() -> Rig {
    let mut r = Rig {
        hip: p(-9.0, -10.6),
        lean: 0.2,
        head_lean: 0.4,
        torso_scale: 1.0,
        neck_scale: 1.0,
        hands: [p(0.0, 0.0); 2],
        feet: [p(-10.8, ANKLE_Y), p(-10.0, ANKLE_Y)],
        elbows: [1.0, 1.0],
    };
    let s = r.shoulder();
    r.hands = [p(s.x + 6.0, s.y + 30.0), p(s.x + 11.0, s.y + 28.0)];
    r
}

/// La pose qui redonne ce squelette, tournée vers la droite : la défaite part de ce qui est
/// dessiné, quelle que soit la pose où le match s'est arrêté.
fn rig_of(sk: &Skeleton, right: bool) -> Rig {
    let sign = if right { 1.0 } else { -1.0 };
    let m = |q: Px| p(q.x * sign, q.y);
    let (hip, shoulder, neck) = (m(sk.torso[0]), m(sk.torso[1]), m(sk.neck[0]));
    let (tx, ty) = (shoulder.x - hip.x, shoulder.y - hip.y);
    let (nx, ny) = (neck.x - shoulder.x, neck.y - shoulder.y);
    let lean = tx.atan2(-ty);
    Rig {
        hip,
        lean,
        head_lean: nx.atan2(-ny) - lean,
        torso_scale: tx.hypot(ty) / TORSO_LENGTH,
        neck_scale: nx.hypot(ny) / NECK_LENGTH,
        hands: sk.arms.map(|arm| m(arm[2])),
        feet: sk.legs.map(|leg| m(leg[2])),
        elbows: [1.0, 1.0],
    }
}

/// Le perdant `age` pas après le début de sa chute à genoux, à partir du dessin en garde (`sk`,
/// `blade`, tourné vers `from_right`), jusqu'à la pose finale tournée vers `to_right`. S'il doit
/// se retourner, coudes et genoux passent d'un côté à l'autre pendant les premiers pas. Les genoux
/// cèdent d'abord, puis le buste et la tête s'affaissent ; l'épée est lâchée tout de suite.
/// Fonction pure.
pub fn kneel(
    kit: Kit,
    sk: &Skeleton,
    blade: &Blade,
    from_right: bool,
    to_right: bool,
    age: f64,
) -> (Skeleton, Blade) {
    let t = (age / kneel_steps(kit)).clamp(0.0, 1.0);
    let legs = (t / 0.6).min(1.0).powi(2);
    let body = smooth((t - 0.25) / 0.75);
    let turns = from_right != to_right;
    // 1 : membres pliés du bon côté ; -1 : encore de l'autre côté.
    let bend = if turns {
        lerp(-1.0, 1.0, smooth(t / TURN_SHARE))
    } else {
        1.0
    };
    let (from, to) = (rig_of(sk, to_right), kneel_rig());
    let mut r = Rig::lerp(&from, &to, legs);
    r.lean = lerp(from.lean, to.lean, body);
    r.head_lean = lerp(from.head_lean, to.head_lean, body);
    r.elbows = [bend; 2];
    // Les mains suivent l'épaule, pas le sol.
    let (s0, s1, s) = (from.shoulder(), to.shoulder(), r.shoulder());
    for k in 0..2 {
        let (a, b) = (from.hands[k], to.hands[k]);
        r.hands[k] = p(
            s.x + lerp(a.x - s0.x, b.x - s1.x, body),
            s.y + lerp(a.y - s0.y, b.y - s1.y, body),
        );
    }
    let mut out = skeleton_of_rig(&r, to_right, 0.0, 1.0);
    if bend < 1.0 {
        let sign = if to_right { 1.0 } else { -1.0 };
        for (leg, foot) in out.legs.iter_mut().zip(r.feet) {
            let (knee, ankle) = two_bone(r.hip, foot, LEG_LENGTH, -bend);
            leg[1] = p(knee.x * sign, knee.y);
            leg[3] = p((ankle.x + TOE_LENGTH * bend) * sign, ankle.y);
        }
    }
    // L'épée est lâchée : aucun bras n'est plus exempt de la boîte.
    fit_in_box_of(&mut out, HEIGHT, BOX_WIDTH / 2.0, None);
    (out, dropped_blade(blade, turns, to_right, age))
}

/// L'épée lâchée, jusqu'à plat devant le perdant. Elle tombe en basculant vers l'avant, donc loin
/// du corps ; s'il se retourne (`turns`), elle saute par-dessus sa tête : jamais à travers le corps.
fn dropped_blade(held: &Blade, turns: bool, to_right: bool, age: f64) -> Blade {
    let sign = if to_right { 1.0 } else { -1.0 };
    let (dx, dy) = ((held.tip.x - held.hilt.x) * sign, held.tip.y - held.hilt.y);
    let (length, held_angle) = (dx.hypot(dy), dy.atan2(dx));
    let rest = BLADE_REST_DEGREES.to_radians();
    let rest_y = -CROSSGUARD_HALF * rest.cos() - BLADE_WIDTH / 2.0;
    let (hilt, angle) = if turns {
        let t = (age / BLADE_TOSS_STEPS).clamp(0.0, 1.0);
        let angle = lerp(held_angle, rest, t);
        let middle = |hilt: Px, angle: f64| {
            let half = length / 2.0;
            p(hilt.x + angle.cos() * half, hilt.y + angle.sin() * half)
        };
        let from = middle(p(held.hilt.x * sign, held.hilt.y), held_angle);
        let to = middle(p(BLADE_REST_X, rest_y), rest);
        // Une parabole par le sommet : montée et descente sous la même pesanteur.
        let top = BLADE_TOSS_TOP.min(from.y);
        let (up, down) = ((from.y - top).sqrt(), (to.y - top).sqrt());
        let y = top + (t * (up + down) - up).powi(2);
        // Elle est passée devant les genoux avant de redescendre à leur hauteur.
        let x = lerp(from.x, to.x, smooth(t / BLADE_TOSS_ACROSS));
        let half = length / 2.0;
        (p(x - angle.cos() * half, y - angle.sin() * half), angle)
    } else {
        let t = (age / BLADE_FALL_STEPS).clamp(0.0, 1.0);
        let hilt = p(
            lerp(held.hilt.x * sign, BLADE_REST_X, t),
            lerp(held.hilt.y, rest_y, t * t),
        );
        (hilt, lerp(held_angle, rest, t))
    };
    let dir = p(angle.cos(), angle.sin());
    let at = |along: f64, across: f64| {
        p(
            (hilt.x + dir.x * along - dir.y * across) * sign,
            hilt.y + dir.y * along + dir.x * across,
        )
    };
    Blade {
        hilt: at(0.0, 0.0),
        tip: at(length, 0.0),
        crossguard: [at(0.0, -CROSSGUARD_HALF), at(0.0, CROSSGUARD_HALF)],
    }
}

#[cfg(test)]
mod tests;
