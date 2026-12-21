//! Poses du Last Stand (spec 006, tâche 18, critère 34) : préparation, coup et récupération des
//! trois coups, et charge.
//!
//! Fonctions pures, sans Godot. Tout se lit dans `ContenderView`, `PlayerView`, le dessus de la
//! plateforme et le numéro du pas affiché : aucune mémoire, aucun événement vu une seule fois.
//! Un rollback qui annule une action annule donc son dessin (ADR 0011).
//! Aucune règle ici : les zones de coup et les durées restent dans `sb_sim` ; les deux nombres
//! de la charge ci-dessous ne servent qu'à doser le dessin.
//!
//! Le dessin reste dans la boîte stricte du corps, 6 px de plus pour les bras (ADR 0019,
//! point 4). Repère : celui de `skeleton.rs`, poses écrites tournées vers la droite.
//!
//! Le signe **(H)** marque un choix d'affichage que ni la spec ni le guide ne tranchent.

use sb_sim::{ContenderAction, ContenderView, Facing, PlayerView, Pose, Strike};

use crate::anim_kit::{self, Kit};
use crate::sabre_display;
use crate::skeleton::{self, ANKLE_Y, Anim, BOX_WIDTH, Rig, Skeleton, p};
use crate::view::Px;

/// Pas tenus où la charge commence à monter à l'écran, et pas qu'elle met à plafonner (guide de
/// style : « la puissance monte pendant 36 images »). Dosage du dessin seulement.
const CHARGE_FROM: u32 = 6;
const CHARGE_SPAN: u32 = 30;
/// (H) La préparation s'installe en 3 pas depuis la pose du kit, comme au Sabre.
const EASE_STEPS: f64 = 3.0;
/// (H) Disque au bout du membre qui frappe : rayon au coup non chargé, et gain à pleine charge.
const FIST: f64 = 3.5;
const FIST_GAIN: f64 = 1.5;
/// (H) Disque de la charge : de ce rayon à `FIST + FIST_GAIN`.
const CHARGE_FIST: f64 = 2.5;
/// (H) Tremblement à pleine charge, en px, un côté puis l'autre tous les 2 pas.
const TREMBLE: f64 = 0.7;
/// Ce qui est montré à la place de la pose du kit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// La pose du kit, sans rien changer.
    Kit,
    Preparation(Strike),
    Charging(Strike),
    Active(Strike),
    Recovery(Strike),
}

/// Quel état montrer.
pub fn shown(c: &ContenderView) -> Shown {
    match c.action {
        ContenderAction::Neutral => Shown::Kit,
        ContenderAction::Preparation => Shown::Preparation(c.strike),
        ContenderAction::Charging => Shown::Charging(c.strike),
        ContenderAction::Active => Shown::Active(c.strike),
        ContenderAction::Recovery => Shown::Recovery(c.strike),
        ContenderAction::Parry | ContenderAction::ParryMissed => Shown::Kit,
    }
}

/// Sens du dessin : un coup part du côté du regard.
pub fn drawn_right(shown: Shown, v: &PlayerView, a: &Anim) -> bool {
    match shown {
        Shown::Kit => a.right,
        _ => v.facing == Facing::Right,
    }
}

/// Force de la charge, de 0 à 1.
pub fn charge_level(held_steps: u32) -> f64 {
    f64::from(held_steps.saturating_sub(CHARGE_FROM).min(CHARGE_SPAN)) / f64::from(CHARGE_SPAN)
}

/// Une pose écrite à la main : hanche, buste, mains (relatives à l'épaule), pieds, coudes.
/// `[0]` éloigné, `[1]` proche.
#[derive(Clone, Copy)]
struct Key {
    hip: Px,
    lean: f64,
    hands: [Px; 2],
    feet: [Px; 2],
    elbows: [f64; 2],
}

const fn q(x: f64, y: f64) -> Px {
    Px { x, y }
}

/// Appuis au sol, du plus serré au plus écarté.
const STANCE: [Px; 2] = [q(-9.0, ANKLE_Y), q(4.0, ANKLE_Y)];
const WIDE_STANCE: [Px; 2] = [q(-11.5, ANKLE_Y), q(6.0, ANKLE_Y)];
/// Appuis du joueur ramassé : le pied avant moins loin, pour que le genou tienne dans la boîte.
const CROUCH_STANCE: [Px; 2] = [q(-11.5, ANKLE_Y), q(2.5, ANKLE_Y)];

fn strike_key(shown: Shown, airborne: bool) -> Option<Key> {
    let feet = |ground: [Px; 2], air: [Px; 2]| if airborne { air } else { ground };
    let jump_feet = [q(-8.0, -9.0), q(0.0, -5.0)];
    Some(match shown {
        Shown::Preparation(Strike::Normal) => Key {
            hip: q(-2.0, -38.0),
            lean: -0.06,
            hands: [q(14.0, 3.0), q(-12.0, 13.0)],
            feet: feet(STANCE, jump_feet),
            elbows: [1.0, 1.0],
        },
        // Bras tendu devant, l'autre rejeté derrière, jambes en fente.
        Shown::Active(Strike::Normal) => Key {
            hip: q(-9.0, -36.0),
            lean: 0.14,
            hands: [q(-14.0, 9.0), q(20.0, -1.0)],
            feet: feet(WIDE_STANCE, jump_feet),
            elbows: [1.0, 0.0],
        },
        // Le bras retombe, le buste suit.
        Shown::Recovery(Strike::Normal) => Key {
            hip: q(-7.0, -37.0),
            lean: 0.22,
            hands: [q(-9.0, 20.0), q(15.0, 17.0)],
            feet: feet(WIDE_STANCE, jump_feet),
            elbows: [1.0, 1.0],
        },
        // Ramassé, poing bas devant la hanche.
        Shown::Preparation(Strike::Up) => Key {
            hip: q(-7.0, -31.0),
            lean: 0.18,
            hands: [q(13.0, 7.0), q(-9.0, 21.0)],
            feet: feet(STANCE, jump_feet),
            elbows: [1.0, 1.0],
        },
        // Tout le corps se déplie, poing au-dessus de la tête, tête en retrait.
        Shown::Active(Strike::Up) => Key {
            hip: q(3.0, -41.0),
            lean: -0.16,
            hands: [q(-12.0, 21.0), q(16.0, -25.0)],
            feet: feet(STANCE, [q(-7.0, -8.0), q(1.0, ANKLE_Y)]),
            elbows: [1.0, 0.0],
        },
        Shown::Recovery(Strike::Up) => Key {
            hip: q(0.0, -39.0),
            lean: -0.02,
            hands: [q(-9.0, 24.0), q(16.0, -9.0)],
            feet: feet(STANCE, jump_feet),
            elbows: [1.0, 1.0],
        },
        // En l'air : genoux remontés, bras levés.
        Shown::Preparation(Strike::Down) => Key {
            hip: q(-7.0, -42.0),
            lean: 0.18,
            hands: [q(-13.0, -19.0), q(12.0, -22.0)],
            feet: [q(-10.0, -18.0), q(0.0, -14.0)],
            elbows: [-1.0, 1.0],
        },
        // Une jambe tendue sous soi, l'autre repliée haut, bras en V.
        Shown::Active(Strike::Down) => Key {
            hip: q(-1.0, -42.0),
            lean: 0.0,
            hands: [q(-17.0, -18.0), q(17.0, -20.0)],
            feet: [q(-10.0, -30.0), q(5.0, -5.0)],
            elbows: [-1.0, 1.0],
        },
        Shown::Recovery(Strike::Down) => Key {
            hip: q(-1.0, -41.0),
            lean: 0.06,
            hands: [q(-17.0, -2.0), q(16.0, -4.0)],
            feet: [q(-9.0, -16.0), q(0.0, -7.0)],
            elbows: [-1.0, 1.0],
        },
        _ => return None,
    })
}

/// Accroupi, poing tiré en arrière : à la hauteur d'épaule (normal), bas (haut) ou levé (bas).
/// Plus la charge monte, plus le corps descend et plus le bras recule.
fn charge_key(strike: Strike, level: f64, airborne: bool) -> Key {
    let fist_y = match strike {
        Strike::Normal => 12.0 - 6.0 * level,
        Strike::Up => 19.0 + 4.0 * level,
        Strike::Down => -20.0 - 4.0 * level,
    };
    let feet = if airborne {
        [q(-10.0, -12.0), q(2.0, -9.0)]
    } else {
        CROUCH_STANCE
    };
    Key {
        hip: q(
            -7.0 - level,
            if airborne { -42.0 } else { -32.0 } + 5.0 * level,
        ),
        lean: 0.16 + 0.06 * level,
        hands: [q(15.0, 5.0), q(-10.0 - 3.0 * level, fist_y)],
        feet,
        elbows: [1.0, 1.0],
    }
}

/// Le disque au bout du membre qui frappe ou qui charge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fist {
    pub at: Px,
    pub radius: f64,
}

/// La pose à dessiner pour l'état `shown`, à partir de la pose du kit `base` (tournée vers la
/// droite).
fn rig_of(shown: Shown, base: &Rig, a: &Anim, c: &ContenderView, step: u32) -> Option<Rig> {
    let airborne = sabre_display::airborne(a.pose) || a.pose == Pose::WallSlide;
    let key = match shown {
        Shown::Kit => return None,
        Shown::Charging(strike) => charge_key(strike, charge_level(c.held_steps), airborne),
        _ => strike_key(shown, airborne)?,
    };
    let mut r = Rig {
        hip: key.hip,
        lean: key.lean,
        head_lean: 0.0,
        torso_scale: 1.0,
        neck_scale: 1.0,
        hands: [q(0.0, 0.0); 2],
        feet: key.feet,
        elbows: key.elbows,
    };
    // En course, les jambes continuent leur cycle sous le coup ; en glissade, tout le bas du
    // corps reste celui de la glissade (boîte de 48 px).
    if a.pose == Pose::Run {
        r.feet = base.feet;
    }
    if a.pose == Pose::Slide {
        r = *base;
    }
    let s = r.shoulder();
    r.hands = key.hands.map(|h| p(s.x + h.x, s.y + h.y));
    if let Shown::Preparation(_) = shown {
        let age = f64::from(step.saturating_sub(c.action_since));
        r = Rig::lerp(base, &r, ((age + 1.0) / EASE_STEPS).min(1.0));
    }
    if matches!(shown, Shown::Charging(_)) && charge_level(c.held_steps) >= 1.0 {
        r.hip.x += if (step / 2).is_multiple_of(2) {
            TREMBLE
        } else {
            -TREMBLE
        };
    }
    Some(r)
}

/// Le disque de la pose, posé sur le squelette déjà tracé.
fn fist_of(shown: Shown, sk: &Skeleton, c: &ContenderView) -> Option<Fist> {
    let level = charge_level(c.held_steps);
    match shown {
        Shown::Charging(_) => Some(Fist {
            at: sk.arms[1][2],
            radius: CHARGE_FIST + (FIST + FIST_GAIN - CHARGE_FIST) * level,
        }),
        Shown::Active(strike) => Some(Fist {
            // Le coup vers le bas frappe du pied, les autres du poing.
            at: if strike == Strike::Down {
                sk.legs[1][2]
            } else {
                sk.arms[1][2]
            },
            radius: FIST + FIST_GAIN * level,
        }),
        _ => None,
    }
}

/// Le stickman d'un joueur du Last Stand à cet instant. `rig` : la pose animée du kit (`None` :
/// la pose clé).
pub fn compose(
    kit: Kit,
    rig: Option<Rig>,
    a: &Anim,
    v: &PlayerView,
    c: &ContenderView,
    step: u32,
) -> (Skeleton, Option<Fist>) {
    let shown = shown(c);
    let (mut sk, fist) = compose_raw(kit, rig, a, v, c, step);
    if shown != Shown::Kit {
        anim_kit::fit_in_box_of(&mut sk, anim_kit::box_height(a.pose), BOX_WIDTH / 2.0, None);
    }
    // Le disque suit le membre après le recadrage. Il reste lui aussi dans la boîte plus les
    // 6 px des bras : au besoin (mains d'une glissade), la main recule de son rayon.
    if let Some(f) = fist {
        let reach = BOX_WIDTH / 2.0 + anim_kit::ARM_OVERSHOOT - f.radius;
        let hand = &mut sk.arms[1][2];
        hand.x = hand.x.clamp(-reach, reach);
    }
    let fist = fist.and_then(|_| fist_of(shown, &sk, c));
    (sk, fist)
}

/// [`compose`] sans le garde-fou de la boîte (les tests vérifient que les poses y tiennent
/// d'elles-mêmes).
pub(crate) fn compose_raw(
    kit: Kit,
    rig: Option<Rig>,
    a: &Anim,
    v: &PlayerView,
    c: &ContenderView,
    step: u32,
) -> (Skeleton, Option<Fist>) {
    let shown = shown(c);
    let shape = kit.body_shape();
    let base = rig.unwrap_or_else(|| skeleton::pose_rig(a, &shape));
    let Some(posed) = rig_of(shown, &base, a, c, step) else {
        let (sk, _) = anim_kit::compose(kit, rig, None, a, None, false, step);
        return (sk, None);
    };
    let sk = skeleton::skeleton_of_rig(
        &posed,
        drawn_right(shown, v, a),
        skeleton::squash_with(a, &shape),
        shape.squash_min,
    );
    let fist = fist_of(shown, &sk, c);
    (sk, fist)
}

#[cfg(test)]
mod tests;
