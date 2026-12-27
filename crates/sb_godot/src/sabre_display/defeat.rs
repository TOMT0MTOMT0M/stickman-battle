//! Le perdant du match, au Sabre : il lâche son épée et tombe à genoux, tête basse. Affichage
//! seulement : tout se lit dans la vue du match, sans mémoire. Un replay rejoue donc les mêmes
//! images, et une nouvelle partie remet la garde d'elle-même.
//!
//! En ligne, la pose attend [`DELAY_STEPS`] pas après la fin du match : c'est la fenêtre de
//! prédiction, donc le résultat est déjà confirmé quand elle commence, et une correction ne peut
//! plus la faire clignoter (ADR 0011). Le même délai vaut hors ligne et en relecture ; il laisse
//! aussi finir le recul de la dernière touche.
//!
//! Le signe **(P)** marque un choix provisoire (`docs/animations/defaite-sabre.md`).

use sb_sim::{MatchPhase, MatchView, Sabre};

use super::{BLADE_WIDTH, Blade, CROSSGUARD_HALF, lerp};
use crate::anim_kit::{Kit, fit_in_box_of};
use crate::skeleton::{
    ANKLE_Y, BOX_WIDTH, HEIGHT, NECK_LENGTH, Rig, Skeleton, TORSO_LENGTH, p, skeleton_of_rig,
};
use crate::view::{self, Px, PxRect};

/// Pas entre la fin du match et le début de la défaite : la fenêtre de prédiction de GGRS.
pub const DELAY_STEPS: u32 = crate::smoothing::SIGNAL_WINDOW_STEPS;
/// (P) Un perdant battu en l'air retombe d'abord au sol, à l'écran seulement (la simulation fige
/// sa position à la fin du match). Accélération de cette chute, en px par pas au carré.
const DROP_GRAVITY: f64 = 0.6;
/// (P) Durée de la chute de l'épée lâchée, en pas.
const BLADE_FALL_STEPS: f64 = 10.0;
/// (P) Où l'épée repose, devant le perdant : la garde et la pointe touchent le sol.
const BLADE_REST_X: f64 = 20.0;
const BLADE_REST_DEGREES: f64 = 6.0;

/// Où en est la défaite d'un joueur à l'instant affiché.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Defeat {
    /// Descente à ajouter à la position affichée, en px (0 pour un perdant au sol).
    pub drop: f64,
    /// Âge de la chute à genoux, en pas ; `None` tant qu'il n'a pas touché le sol.
    pub kneel_age: Option<f64>,
}

/// La défaite du joueur `slot`, `None` pour le gagnant et tant que le match n'est pas perdu pour
/// de bon. `settled` : dernier pas qui ne changera plus (`Host::settled_step`).
pub fn of(sabre: &Sabre, slot: usize, settled: u32, alpha: f64) -> Option<Defeat> {
    if slot >= Sabre::PLAYERS {
        return None;
    }
    let won = [0, 1].map(|i| sabre.fighter_view(i).rounds_won);
    // L'instant montré est entre le pas précédent et le dernier pas simulé, comme les positions.
    let instant = f64::from(sb_sim::MiniGame::step(sabre)) - 1.0 + alpha;
    let age = age(&sabre.match_view(), won, slot, settled, instant)?;
    let feet = view::interpolated_pos(&sabre.player_view(slot), 1.0);
    Some(fall(
        ground_gap(feet, &sabre.solids().map(view::rect_to_px)),
        age,
    ))
}

/// Pas écoulés depuis le début de la défaite de `slot`.
fn age(m: &MatchView, won: [u8; 2], slot: usize, settled: u32, instant: f64) -> Option<f64> {
    let lost = m.phase == MatchPhase::Over && m.phase_since <= settled && won[slot] < won[1 - slot];
    let age = instant - f64::from(m.phase_since) - f64::from(DELAY_STEPS);
    (lost && age >= 0.0).then_some(age)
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

/// Descente jusqu'au sol, `gap` px plus bas, puis chute à genoux.
fn fall(gap: f64, age: f64) -> Defeat {
    let landing = (2.0 * gap / DROP_GRAVITY).sqrt();
    if age < landing {
        Defeat {
            drop: (0.5 * DROP_GRAVITY * age * age).min(gap),
            kneel_age: None,
        }
    } else {
        Defeat {
            drop: gap,
            kneel_age: Some(age - landing),
        }
    }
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
/// `blade`). Les genoux cèdent d'abord, puis le buste et la tête s'affaissent ; l'épée, lâchée
/// tout de suite, tombe à plat devant lui. Fonction pure.
pub fn kneel(kit: Kit, sk: &Skeleton, blade: &Blade, right: bool, age: f64) -> (Skeleton, Blade) {
    let t = (age / kneel_steps(kit)).clamp(0.0, 1.0);
    let legs = (t / 0.6).min(1.0).powi(2);
    let late = ((t - 0.25) / 0.75).max(0.0);
    let body = late * late * (3.0 - 2.0 * late);
    let (from, to) = (rig_of(sk, right), kneel_rig());
    let mut r = Rig::lerp(&from, &to, legs);
    r.lean = lerp(from.lean, to.lean, body);
    r.head_lean = lerp(from.head_lean, to.head_lean, body);
    // Les mains suivent l'épaule, pas le sol.
    let (s0, s1, s) = (from.shoulder(), to.shoulder(), r.shoulder());
    for k in 0..2 {
        let (a, b) = (from.hands[k], to.hands[k]);
        r.hands[k] = p(
            s.x + lerp(a.x - s0.x, b.x - s1.x, body),
            s.y + lerp(a.y - s0.y, b.y - s1.y, body),
        );
    }
    let mut out = skeleton_of_rig(&r, right, 0.0, 1.0);
    // L'épée est lâchée : aucun bras n'est plus exempt de la boîte.
    fit_in_box_of(&mut out, HEIGHT, BOX_WIDTH / 2.0, None);
    (out, dropped_blade(blade, right, age))
}

/// L'épée lâchée : elle tombe en basculant vers l'avant, donc loin du corps, puis reste à plat.
fn dropped_blade(held: &Blade, right: bool, age: f64) -> Blade {
    let sign = if right { 1.0 } else { -1.0 };
    let t = (age / BLADE_FALL_STEPS).clamp(0.0, 1.0);
    let (dx, dy) = ((held.tip.x - held.hilt.x) * sign, held.tip.y - held.hilt.y);
    let rest = BLADE_REST_DEGREES.to_radians();
    let rest_y = -CROSSGUARD_HALF * rest.cos() - BLADE_WIDTH / 2.0;
    let hilt = p(
        lerp(held.hilt.x * sign, BLADE_REST_X, t),
        lerp(held.hilt.y, rest_y, t * t),
    );
    let angle = lerp(dy.atan2(dx), rest, t);
    let (dir, length) = (p(angle.cos(), angle.sin()), dx.hypot(dy));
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
