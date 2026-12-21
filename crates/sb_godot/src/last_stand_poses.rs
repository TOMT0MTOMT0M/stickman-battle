//! Poses du Last Stand (spec 006, tâches 18 et 19, critère 34) : préparation, coup et
//! récupération des trois coups, charge, parade, parade ratée, projeté, accroche au rebord et
//! éclatement d'un éliminé.
//!
//! Fonctions pures, sans Godot. Tout se lit dans `ContenderView`, `PlayerView`, le dessus de la
//! plateforme et le numéro du pas affiché : aucune mémoire, aucun événement vu une seule fois.
//! Un rollback qui annule une action ou une élimination annule donc son dessin (ADR 0011).
//! Aucune règle ici : les zones de coup et les durées restent dans `sb_sim` ; les deux nombres
//! de la charge ci-dessous ne servent qu'à doser le dessin.
//!
//! Le dessin reste dans la boîte stricte du corps, 6 px de plus pour les bras (ADR 0019,
//! point 4). Repère : celui de `skeleton.rs`, poses écrites tournées vers la droite.
//!
//! Le signe **(H)** marque un choix d'affichage que ni la spec ni le guide ne tranchent.

use sb_sim::{ContenderAction, ContenderView, Facing, LedgeSide, PlayerView, Pose, Strike};

use crate::anim_kit::{self, Kit};
use crate::sabre_display;
use crate::skeleton::{self, ANKLE_Y, Anim, BOX_WIDTH, Rig, Skeleton, p};
use crate::view::{Px, PxRect, units_to_px};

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
/// La main d'un joueur accroché ne monte pas plus haut : la boîte, plus les 6 px des bras.
const HANG_HAND_TOP: f64 = -101.0;

/// Ce qui est montré à la place de la pose du kit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// La pose du kit, sans rien changer.
    Kit,
    Preparation(Strike),
    Charging(Strike),
    Active(Strike),
    Recovery(Strike),
    Parry,
    ParryMissed,
    /// Projeté ; `straight_down` : il tombe droit, sans vitesse horizontale.
    Knocked {
        straight_down: bool,
    },
    Hang(LedgeSide),
}

/// Quel état montrer. L'accroche passe avant la perte de contrôle, qui passe avant l'action.
pub fn shown(c: &ContenderView, v: &PlayerView) -> Shown {
    if c.ledge_side != LedgeSide::None {
        return Shown::Hang(c.ledge_side);
    }
    if c.knocked_left > 0 {
        return Shown::Knocked {
            straight_down: v.vel.x == 0 && v.vel.y > 0,
        };
    }
    match c.action {
        ContenderAction::Neutral => Shown::Kit,
        ContenderAction::Preparation => Shown::Preparation(c.strike),
        ContenderAction::Charging => Shown::Charging(c.strike),
        ContenderAction::Active => Shown::Active(c.strike),
        ContenderAction::Recovery => Shown::Recovery(c.strike),
        ContenderAction::Parry => Shown::Parry,
        ContenderAction::ParryMissed => Shown::ParryMissed,
    }
}

/// Sens du dessin. Un coup part du côté du regard ; un accroché regarde la plateforme ; un
/// projeté fait face à celui qui l'envoie (il part le dos devant).
pub fn drawn_right(shown: Shown, v: &PlayerView, a: &Anim) -> bool {
    match shown {
        Shown::Kit => a.right,
        Shown::Hang(side) => side == LedgeSide::Left,
        Shown::Knocked { .. } if v.vel.x != 0 => v.vel.x < 0,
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

fn defence_key(shown: Shown, airborne: bool) -> Option<Key> {
    let feet = |ground: [Px; 2]| {
        if airborne {
            [q(-8.0, -9.0), q(0.0, -5.0)]
        } else {
            ground
        }
    };
    Some(match shown {
        // Les deux avant-bras dressés devant le visage, buste un peu en arrière.
        Shown::Parry => Key {
            hip: q(-3.0, -39.0),
            lean: -0.04,
            hands: [q(14.0, -5.0), q(19.0, -13.0)],
            feet: feet(STANCE),
            elbows: [1.0, 1.0],
        },
        // Emporté vers l'avant : buste cassé, un bras pend devant, l'autre derrière.
        Shown::ParryMissed => Key {
            hip: q(-10.0, -36.0),
            lean: 0.34,
            hands: [q(-17.0, -3.0), q(13.0, 24.0)],
            feet: feet(WIDE_STANCE),
            elbows: [1.0, 1.0],
        },
        // Envoyé en arrière (vers -x) : corps arqué, hanche devant, tête renversée, bras et
        // jambes à la traîne.
        Shown::Knocked {
            straight_down: false,
        } => Key {
            hip: q(8.0, -42.0),
            lean: -0.3,
            hands: [q(18.0, 6.0), q(17.0, -16.0)],
            feet: [q(-10.0, -14.0), q(-4.0, -5.0)],
            elbows: [0.4, 0.4],
        },
        // Envoyé droit vers le bas : bras et jambes restent en l'air.
        Shown::Knocked {
            straight_down: true,
        } => Key {
            hip: q(-3.0, -40.0),
            lean: -0.02,
            hands: [q(-16.0, -22.0), q(16.0, -23.0)],
            feet: [q(-11.0, -12.0), q(2.0, -6.0)],
            elbows: [-1.0, 1.0],
        },
        _ => return None,
    })
}

/// Suspendu d'une main au rebord. `ledge_y` : dessus de la plateforme, au-dessus des pieds
/// (négatif). La main proche va à l'angle ; s'il est plus haut que la boîte ne le permet, elle
/// monte le plus haut possible contre le flanc.
fn hang_key(ledge_y: f64) -> Key {
    const HIP: Px = q(4.0, -41.0);
    const LEAN: f64 = -0.12;
    let shoulder = Rig {
        hip: HIP,
        lean: LEAN,
        head_lean: 0.0,
        torso_scale: 1.0,
        neck_scale: 1.0,
        hands: [q(0.0, 0.0); 2],
        feet: [q(0.0, 0.0); 2],
        elbows: [1.0; 2],
    }
    .shoulder();
    let hand_y = HANG_HAND_TOP
        .clamp(ledge_y, ledge_y + 16.0)
        .max(HANG_HAND_TOP);
    Key {
        hip: HIP,
        lean: LEAN,
        hands: [
            q(-8.0, 29.0),
            q(BOX_WIDTH / 2.0 + 1.0 - shoulder.x, hand_y - shoulder.y),
        ],
        feet: [q(-10.0, -4.0), q(-2.0, -7.0)],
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
/// droite). `ledge_y` ne sert qu'à l'accroche.
fn rig_of(
    shown: Shown,
    base: &Rig,
    a: &Anim,
    c: &ContenderView,
    step: u32,
    ledge_y: f64,
) -> Option<Rig> {
    let airborne = sabre_display::airborne(a.pose) || a.pose == Pose::WallSlide;
    let key = match shown {
        Shown::Kit => return None,
        Shown::Hang(_) => hang_key(ledge_y),
        Shown::Charging(strike) => charge_key(strike, charge_level(c.held_steps), airborne),
        _ => strike_key(shown, airborne).or_else(|| defence_key(shown, airborne))?,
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
    if matches!(shown, Shown::Hang(_)) {
        r.head_lean = -0.15;
    }
    // En course, les jambes continuent leur cycle sous le coup ; en glissade, tout le bas du
    // corps reste celui de la glissade (boîte de 48 px).
    if a.pose == Pose::Run && !matches!(shown, Shown::ParryMissed | Shown::Knocked { .. }) {
        r.feet = base.feet;
    }
    if a.pose == Pose::Slide && !matches!(shown, Shown::Hang(_)) {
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
/// la pose clé) ; `ledge_y` : dessus de la plateforme, moins la hauteur des pieds (px).
#[allow(clippy::too_many_arguments)]
pub fn compose(
    kit: Kit,
    rig: Option<Rig>,
    a: &Anim,
    v: &PlayerView,
    c: &ContenderView,
    step: u32,
    ledge_y: f64,
) -> (Skeleton, Option<Fist>) {
    let shown = shown(c, v);
    let (mut sk, fist) = compose_raw(kit, rig, a, v, c, step, ledge_y);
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
#[allow(clippy::too_many_arguments)]
pub(crate) fn compose_raw(
    kit: Kit,
    rig: Option<Rig>,
    a: &Anim,
    v: &PlayerView,
    c: &ContenderView,
    step: u32,
    ledge_y: f64,
) -> (Skeleton, Option<Fist>) {
    let shown = shown(c, v);
    let shape = kit.body_shape();
    let base = rig.unwrap_or_else(|| skeleton::pose_rig(a, &shape));
    let Some(posed) = rig_of(shown, &base, a, c, step, ledge_y) else {
        let (sk, _) = anim_kit::compose(kit, rig, None, a, None, false, step);
        return (sk, None);
    };
    let squash = if matches!(shown, Shown::Hang(_)) {
        0.0
    } else {
        skeleton::squash_with(a, &shape)
    };
    let sk = skeleton::skeleton_of_rig(&posed, drawn_right(shown, v, a), squash, shape.squash_min);
    let fist = fist_of(shown, &sk, c);
    (sk, fist)
}

// ---------------------------------------------------------------- éclatement

/// Durée de l'éclatement, en pas (guide de style : « totalement disparu à 500 ms »).
pub const BURST_STEPS: u32 = 30;
/// (H) Vitesse de chaque morceau (px par pas, vers le haut négatif) et sa rotation (radians par
/// pas) : la tête d'abord, puis cou, torse, bras et jambes. Une gerbe qui remonte du bord.
const BURST_PIECES: [(f64, f64, f64); 11] = [
    (0.6, -17.0, 0.0),
    (-2.5, -13.0, 0.25),
    (1.5, -11.0, -0.18),
    (-6.5, -12.5, -0.3),
    (-8.0, -8.5, 0.35),
    (6.0, -13.5, 0.28),
    (8.5, -9.0, -0.33),
    (-4.0, -15.5, 0.22),
    (-5.0, -6.5, -0.27),
    (4.5, -16.0, -0.24),
    (3.5, -7.0, 0.31),
];
const BURST_GRAVITY: f64 = 0.7;
/// (H) Part des vitesses horizontales ci-dessus : la gerbe reste dans l'image près d'un bord.
const BURST_SPREAD: f64 = 0.6;
/// (H) Le centre de l'éclatement reste à cette distance au moins des côtés du cadre.
const BURST_MARGIN: f64 = 90.0;
/// Âge à partir duquel les morceaux s'effacent.
const BURST_FADE_FROM: f64 = 18.0;

/// Les morceaux d'un stickman qui éclate, en px de simulation (coordonnées de l'arène).
#[derive(Clone, Debug, PartialEq)]
pub struct Burst {
    pub head: Px,
    pub lines: Vec<[Px; 2]>,
    pub alpha: f64,
}

/// L'éclatement d'un éliminé à l'instant affiché, `None` s'il est en jeu ou une fois fini.
/// Fonction du seul état : un rollback qui annule l'élimination (`eliminated_at` à 0) l'efface,
/// un rollback qui la confirme ne le rejoue pas. Le corps est sous le cadre à cet instant : la
/// gerbe part du bord bas, à sa verticale, et remonte dans la marge.
pub fn burst(
    c: &ContenderView,
    v: &PlayerView,
    step: u32,
    alpha: f64,
    frame: PxRect,
) -> Option<Burst> {
    if c.eliminated_at == 0 {
        return None;
    }
    let age = f64::from(step.checked_sub(c.eliminated_at)?) + alpha.clamp(0.0, 1.0);
    if age >= f64::from(BURST_STEPS) {
        return None;
    }
    let left = frame.pos.x + BURST_MARGIN;
    let right = frame.pos.x + frame.size.x - BURST_MARGIN;
    let origin = p(
        units_to_px(v.pos.x).clamp(left, right),
        frame.pos.y + frame.size.y,
    );
    let body = skeleton::skeleton(&Anim {
        pose: Pose::Jump,
        right: v.facing == Facing::Right,
        age: skeleton::STRETCH_STEPS,
        land_age: None,
        dash_forward: false,
        dash_vertical: 0,
    });
    let limbs = body.arms.iter().map(|l| &l[..]);
    let limbs = limbs.chain(body.legs.iter().map(|l| &l[..3]));
    let mut segments = vec![body.neck, body.torso];
    segments.extend(limbs.flat_map(|l| l.windows(2).map(|w| [w[0], w[1]])));

    let fly = |point: Px, (vx, vy, _): (f64, f64, f64)| {
        p(
            origin.x + point.x + BURST_SPREAD * vx * age,
            origin.y + point.y * 0.5 + vy * age + 0.5 * BURST_GRAVITY * age * age,
        )
    };
    let lines = segments
        .iter()
        .zip(&BURST_PIECES[1..])
        .map(|(&[a, b], &piece)| {
            let middle = p((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
            let (sin, cos) = (piece.2 * age).sin_cos();
            let at = fly(middle, piece);
            let half = p((b.x - a.x) / 2.0, (b.y - a.y) / 2.0);
            let turned = p(half.x * cos - half.y * sin, half.x * sin + half.y * cos);
            [
                p(at.x - turned.x, at.y - turned.y),
                p(at.x + turned.x, at.y + turned.y),
            ]
        })
        .collect();
    let fade = (age - BURST_FADE_FROM).max(0.0) / (f64::from(BURST_STEPS) - BURST_FADE_FROM);
    Some(Burst {
        head: fly(body.head, BURST_PIECES[0]),
        lines,
        alpha: 1.0 - fade,
    })
}

#[cfg(test)]
mod tests;
