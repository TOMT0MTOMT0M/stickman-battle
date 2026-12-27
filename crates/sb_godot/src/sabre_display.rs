//! Affichage du Sabre : ce qu'il faut dessiner pour un combattant et pour le match, calculé à
//! partir de `FighterView` et `MatchView` seulement (spec 003, critère 43 ; ADR 0009).
//!
//! Fonctions pures, sans Godot : testées avec `cargo test` sur des vues construites à la main.
//! Rien n'est décidé ici : aucune durée, distance ou fenêtre de la fiche n'est recopiée. Les
//! seules constantes sont des mesures de dessin (longueur de lame, position des barres, durée
//! d'un fondu d'affichage). Une pose du sabre se lit dans l'action et la garde de la vue ; son
//! âge (`step - action_since`) ne sert qu'à adoucir le début d'une préparation.
//!
//! Repère : celui de `skeleton.rs` (px de simulation, origine au milieu des pieds, y vers le
//! bas). Les poses sont écrites tournées vers la droite, relatives à l'épaule proche, puis mises
//! en miroir pour la gauche. Le corps garde la pose du kit : seuls les bras changent.
//!
//! Le signe **(H)** marque un choix d'affichage que la fiche ne tranche pas.

use sb_sim::{FighterAction, FighterView, MatchPhase, MatchView, Pose, STEPS_PER_SECOND};

use crate::skeleton::{self, ARM_LENGTH, HEIGHT, Skeleton, p, two_bone};
use crate::view::Px;

pub mod defeat;

/// Longueur de la lame, de la garde à la pointe, en px de simulation.
pub const BLADE_LENGTH: f64 = 48.0;
/// Longueur de la lame du coup plongeant, seule exception aux 48 px (Hugo, 20/12, réponse 12) :
/// 58 px, pour que la pointe passe nettement sous les pieds.
pub const PLUNGE_BLADE_LENGTH: f64 = 58.0;
/// Demi-largeur de la garde (la petite barre en travers de la lame).
pub const CROSSGUARD_HALF: f64 = 5.0;
/// Épaisseur de la lame : un peu moins que le trait du stickman, pour qu'elle reste une arme.
pub const BLADE_WIDTH: f64 = skeleton::STROKE * 0.75;
/// (H) Durée d'un fondu d'affichage : au début d'une préparation, la main passe de la garde à la
/// préparation en 3 pas, pour que le changement se voie. Purement
/// visuel : la durée réelle de la préparation est celle de la simulation, jamais lue ici.
pub const EASE_STEPS: u32 = 3;
/// Nombre de segments de la barre de touches (critère 43 : 3).
pub const TOUCH_SEGMENTS: usize = 3;
/// Longueur d'un segment et espace entre deux, en px de simulation.
const SEGMENT_LENGTH: f64 = 9.0;
const SEGMENT_GAP: f64 = 4.0;
/// Hauteur du trait de la barre au-dessus de la boîte debout.
const TOUCH_BAR_ABOVE: f64 = 22.0;
/// Plus de touches que de segments : le surplus ne se dessine pas.
const _: () = assert!(TOUCH_SEGMENTS >= 1);

// ---------------------------------------------------------------- sabre et bras

/// Où sont les mains et la lame, tourné vers la droite, relatif à l'épaule proche.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Grip {
    /// Main qui tient la lame (bras proche).
    near: Px,
    /// Autre main ; la même que `near` pour une prise à deux mains.
    far: Px,
    /// Direction de la lame, vecteur unitaire (y vers le bas).
    dir: Px,
    length: f64,
}

fn unit(degrees: f64) -> Px {
    let r = degrees.to_radians();
    p(r.cos(), r.sin())
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn blend(a: &Grip, b: &Grip, t: f64) -> Grip {
    let x = lerp(a.dir.x, b.dir.x, t);
    let y = lerp(a.dir.y, b.dir.y, t);
    let n = x.hypot(y).max(1e-6);
    Grip {
        near: p(lerp(a.near.x, b.near.x, t), lerp(a.near.y, b.near.y, t)),
        far: p(lerp(a.far.x, b.far.x, t), lerp(a.far.y, b.far.y, t)),
        dir: p(x / n, y / n),
        length: lerp(a.length, b.length, t),
    }
}

const FREE_HAND: Px = Px { x: 4.0, y: 18.0 };

fn grip(near: Px, degrees: f64) -> Grip {
    Grip {
        near,
        far: FREE_HAND,
        dir: unit(degrees),
        length: BLADE_LENGTH,
    }
}

/// Garde (spec 005, critères 1 et 2) : main vers la hanche, sous l'épaule, lame en oblique devant
/// le corps, pointe vers le haut et vers l'adversaire (-50 degrés). Tenue naturellement, pas en
/// l'air. Une seule garde depuis la spec 005 (tâche 4) : la garde basse a quitté la simulation,
/// son dessin aussi.
fn guard_grip() -> Grip {
    grip(p(16.0, 14.0), -50.0)
}

/// Préparation (spec 011, critère 11 ; `garde-coup` 2 et 3) : épée tirée loin en arrière, main
/// derrière l'épaule, lame vers l'arrière et vers le haut (212 degrés), à bonne distance
/// de la tête (elle part de la garde et recule sans croiser le corps). Le corps s'arme de son
/// côté (jambes écartées, hanche basse : `anim_kit::Accents::armed`).
fn preparation_grip() -> Grip {
    Grip {
        far: p(12.0, -6.0),
        ..grip(p(-9.0, -1.0), 212.0)
    }
}

/// Coup (spec 009, réponse 74) : lame tendue devant, à hauteur de la gorge et du buste, un peu
/// descendante. Le coup porte sur la moitié haute du corps : la main est devant l'épaule, un peu
/// plus bas, le bras plié naturellement (avant, elle était au-dessus de l'épaule, coude levé). Le
/// bras libre pend, main basse derrière la hanche (le coude derrière, pas relevé : avant, le bras
/// jeté en arrière faisait un crochet à hauteur de la tête).
fn active_grip() -> Grip {
    Grip {
        far: p(-8.0, 22.0),
        ..grip(p(24.0, 4.0), 5.0)
    }
}

/// Récupération : la lame retombe devant, sortie du coup.
fn recovery_grip() -> Grip {
    grip(p(22.0, 8.0), 25.0)
}

/// Parade : lame verticale devant le corps.
fn parry_grip() -> Grip {
    grip(p(22.0, 6.0), -90.0)
}

/// Parade ratée (spec 011, critère 14 ; `parade-ratee` 5 à 7, en plus doux) : la lame part vers
/// le bas devant (62 degrés), le bras libre se jette en arrière sans trop s'ouvrir (il reste à
/// 6 px de la boîte au plus). Les pieds, eux, ne bougent pas (`Accents::planted`).
fn parry_missed_grip() -> Grip {
    Grip {
        far: p(-16.0, -2.0),
        ..grip(p(26.0, 12.0), 62.0)
    }
}

/// Nombre de pas, au début de l'étourdi, où l'épée est « arrachée » avant de retomber d'un coup
/// (le bras de la lame est exact à chaque pas : pas de fondu, qui ferait traverser le corps à la
/// lame).
pub const DISARM_JERK_STEPS: u32 = 3;

/// Étourdi, à l'impact (spec 011, critère 15 ; `coup-etourdi` 3) : l'épée est arrachée, la main
/// monte devant et la lame part en l'air vers l'avant (-60 degrés), le bras libre est jeté en
/// arrière. Le corps part en arrière, loin de la lame, donc elle ne le croise pas.
fn stunned_jerk_grip() -> Grip {
    Grip {
        far: p(-14.0, -8.0),
        ..grip(p(18.0, -10.0), -60.0)
    }
}

/// Étourdi, une fois sonné (spec 005, critère 9 ; spec 011, critère 15, `coup-etourdi` 4 à 10) :
/// la main est basse, derrière la hanche, la lame traîne vers le sol et vers l'arrière (150 degrés)
/// et le bras libre pend devant, plié. Aucune autre pose n'a la lame basse en arrière : la
/// préparation la lève (220 degrés), la parade ratée la jette vers le sol devant. Ce n'est donc
/// jamais une préparation.
fn stunned_grip() -> Grip {
    Grip {
        far: p(12.0, 12.0),
        ..grip(p(-14.0, 27.0), 158.0)
    }
}

/// L'étourdi à l'âge `age` (pas depuis `action_since`) : arraché à l'impact, puis retombé.
fn stunned_grip_at(age: u32) -> Grip {
    if age < DISARM_JERK_STEPS {
        stunned_jerk_grip()
    } else {
        stunned_grip()
    }
}

/// Désarmé (spec 011, critère 19 ; `desarme` 3 à 7 ; (P) pas de poings levés) : pas de lame ; les
/// mains, relatives à l'épaule et tournées vers la droite, au pas `age` après l'arrachement. Le
/// bras est d'abord projeté (`desarme` 3), puis il retombe : debout, mains basses. Pas encore
/// branché : la simulation n'a pas d'état « désarmé » (l'étourdi garde l'épée), voir la spec 011.
pub fn disarmed_hands(age: u32) -> [Px; 2] {
    let t = (f64::from(age) / 6.0).min(1.0);
    let thrown = [p(-14.0, -10.0), p(20.0, -14.0)];
    let low = [p(-2.0, 30.0), p(3.0, 30.0)];
    [0, 1].map(|k| {
        p(
            lerp(thrown[k].x, low[k].x, t),
            lerp(thrown[k].y, low[k].y, t),
        )
    })
}

/// Attaque plongeante (spec 009, réponse 74) : lame tenue à deux mains vers le bas, verticale.
/// Les mains sont devant le corps et bas, au bout du bras, pour que la lame descende le long de la
/// ligne de l'avant sans croiser le torse ni les jambes, et dépasse sous les pieds. (Avant, les
/// mains étaient sous l'épaule, dans l'axe du corps : la lame traversait les jambes.)
fn plunge_grip() -> Grip {
    Grip {
        near: p(22.0, 22.0),
        far: p(22.0, 22.0),
        dir: unit(90.0),
        length: PLUNGE_BLADE_LENGTH,
    }
}

/// Plongeant, préparation (spec 011, critère 17 ; `saut-plongeant` 4) : prise à deux mains au
/// sommet, devant le corps à hauteur de ceinture, lame levée vers l'avant (-62 degrés). Elle
/// s'éloigne du corps et de la tête ; au coup (`Active`) elle bascule le long de l'avant, pointe
/// sous les pieds ([`plunge_grip`]).
fn plunge_raised_grip() -> Grip {
    Grip {
        near: p(16.0, 8.0),
        far: p(16.0, 8.0),
        dir: unit(-62.0),
        length: PLUNGE_BLADE_LENGTH,
    }
}

/// Le combattant est-il en l'air, d'après la pose du kit (`PlayerView::pose`) ?
pub fn airborne(pose: Pose) -> bool {
    matches!(
        pose,
        Pose::Jump | Pose::DoubleJump | Pose::Fall | Pose::WallJump
    )
}

/// Une attaque est en cours (préparation, coup ou récupération) ?
fn attacking(action: FighterAction) -> bool {
    matches!(
        action,
        FighterAction::Preparation | FighterAction::Active | FighterAction::Recovery
    )
}

/// L'attaque en cours est-elle le coup plongeant ? La seule règle : elle choisit la pose et le
/// son du coup (spec 012).
pub fn plunging(f: &FighterView, airborne: bool) -> bool {
    airborne && attacking(f.action)
}

fn grip_of(f: &FighterView, airborne: bool, step: u32) -> Grip {
    if plunging(f, airborne) {
        return if f.action == FighterAction::Preparation {
            plunge_raised_grip()
        } else {
            plunge_grip()
        };
    }
    match f.action {
        FighterAction::Neutral => guard_grip(),
        FighterAction::Preparation => {
            let age = step.saturating_sub(f.action_since);
            let t = (f64::from(age) / f64::from(EASE_STEPS)).min(1.0);
            blend(&guard_grip(), &preparation_grip(), t)
        }
        FighterAction::Active => active_grip(),
        FighterAction::Recovery => recovery_grip(),
        FighterAction::Parry => parry_grip(),
        FighterAction::ParryMissed => parry_missed_grip(),
        FighterAction::Stunned => stunned_grip_at(step.saturating_sub(f.action_since)),
    }
}

/// La lame d'un combattant, relative au milieu des pieds (comme le squelette).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blade {
    pub hilt: Px,
    pub tip: Px,
    /// Les deux bouts de la garde, en travers de la lame.
    pub crossguard: [Px; 2],
}

/// Pose clé de la main libre (relative à l'épaule, tournée vers la droite) et vrai pour la
/// prise à deux mains du coup plongeant. C'est la cible du kit d'animation pour le bras libre ;
/// la main de la lame et la lame restent à leur pose clé (rôle « exact », spec 004).
pub fn free_hand_key(f: &FighterView, airborne: bool, step: u32) -> (Px, bool) {
    (grip_of(f, airborne, step).far, plunging(f, airborne))
}

/// Remplace les bras de `sk` par ceux du sabre et rend la lame. `right` : dessiné tourné vers la
/// droite (`Anim::right`) ; `airborne` : voir [`airborne`] ; `step` : numéro du pas affiché ;
/// `free_hand` : où est la main libre à cet instant (kit d'animation), `None` pour la pose clé.
///
/// `key` : le squelette de la pose clé (sans kit). La main qui tient la lame (et les deux mains du
/// coup plongeant) se pose à « épaule de la pose clé + décalage » : la lame et sa main sont donc
/// exactement celles du jeu sans kit, quoi que fasse le corps animé. Le bras se raccorde à
/// l'épaule animée ; si la main est hors de portée de cette épaule (quelques pixels, quelques
/// pas), l'avant-bras s'allonge d'autant plutôt que de déplacer la lame. La main libre, elle,
/// suit l'épaule animée.
pub fn arm_sabre(
    sk: &mut Skeleton,
    key: &Skeleton,
    right: bool,
    f: &FighterView,
    airborne: bool,
    step: u32,
    free_hand: Option<Px>,
) -> Blade {
    let sign = if right { 1.0 } else { -1.0 };
    let mut g = grip_of(f, airborne, step);
    let two_handed = g.near == g.far;
    if let Some(h) = free_hand {
        g.far = h;
    }
    // On travaille tourné vers la droite, puis on remet en miroir.
    let mut hands = [p(0.0, 0.0); 2];
    for (k, offset) in [g.far, g.near].into_iter().enumerate() {
        let shoulder = p(sk.arms[k][0].x * sign, sk.arms[k][0].y);
        let (elbow, hand) = if k == 1 || two_handed {
            // La main de la lame : celle de la pose clé, au bit près.
            let key_shoulder = p(key.arms[k][0].x * sign, key.arms[k][0].y);
            let key_target = p(key_shoulder.x + offset.x, key_shoulder.y + offset.y);
            let (_, hand) = two_bone(key_shoulder, key_target, ARM_LENGTH, 1.0);
            (two_bone(shoulder, hand, ARM_LENGTH, 1.0).0, hand)
        } else {
            let target = p(shoulder.x + offset.x, shoulder.y + offset.y);
            two_bone(shoulder, target, ARM_LENGTH, 1.0)
        };
        sk.arms[k] = [
            p(shoulder.x * sign, shoulder.y),
            p(elbow.x * sign, elbow.y),
            p(hand.x * sign, hand.y),
        ];
        hands[k] = hand;
    }
    let hilt = hands[1];
    let tip = p(hilt.x + g.dir.x * g.length, hilt.y + g.dir.y * g.length);
    let perp = p(-g.dir.y, g.dir.x);
    let mirror = |q: Px| p(q.x * sign, q.y);
    Blade {
        hilt: mirror(hilt),
        tip: mirror(tip),
        crossguard: [
            mirror(p(
                hilt.x - perp.x * CROSSGUARD_HALF,
                hilt.y - perp.y * CROSSGUARD_HALF,
            )),
            mirror(p(
                hilt.x + perp.x * CROSSGUARD_HALF,
                hilt.y + perp.y * CROSSGUARD_HALF,
            )),
        ],
    }
}

// ---------------------------------------------------------------- traînée du coup

/// (P) Traînée du coup (spec 011, critère 12) : un arc clair derrière la lame, sur les deux
/// premiers pas du coup. Couleur [`TRAIL_COLOR`] à faible opacité : jamais grise, jamais rouge-orangé
/// (danger) ni jaune (objectifs). Choix provisoire à valider par Hugo.
pub const TRAIL_COLOR: [u8; 3] = [0xD9, 0xDE, 0xE8];
/// Opacité de la traînée au premier et au deuxième pas du coup ; ensuite elle a disparu.
pub const TRAIL_ALPHA: [f64; 2] = [0.35, 0.2];
/// Nombre de points de l'arc.
pub const TRAIL_POINTS: usize = 7;
/// Où la lame était, en degrés, au début du balayage (levée devant, avant de s'abaisser).
const TRAIL_FROM_DEGREES: f64 = -62.0;

/// La traînée : une ligne brisée relative au milieu des pieds, et son opacité.
#[derive(Clone, Debug, PartialEq)]
pub struct Trail {
    pub points: Vec<Px>,
    pub alpha: f64,
}

/// La traînée du coup à ce pas, `None` hors des deux premiers pas de `Active` ou en l'air (le
/// plongeant n'en a pas). Fonction de la vue, du pas et de la lame seulement. L'arc est centré sur
/// la main ; il part de la lame levée et finit sur la pointe, donc il ne traverse pas le corps.
pub fn slash_trail(f: &FighterView, airborne: bool, step: u32, blade: &Blade) -> Option<Trail> {
    if airborne || f.action != FighterAction::Active {
        return None;
    }
    let age = usize::try_from(step.checked_sub(f.action_since)?).ok()?;
    let alpha = *TRAIL_ALPHA.get(age)?;
    let (dx, dy) = (blade.tip.x - blade.hilt.x, blade.tip.y - blade.hilt.y);
    let radius = dx.hypot(dy);
    let end = dy.atan2(dx.abs()).to_degrees();
    let side = if dx >= 0.0 { 1.0 } else { -1.0 };
    let points = (0..TRAIL_POINTS)
        .map(|i| {
            let k = i as f64 / (TRAIL_POINTS - 1) as f64;
            let r = (lerp(TRAIL_FROM_DEGREES, end, k)).to_radians();
            p(
                blade.hilt.x + side * r.cos() * radius,
                blade.hilt.y + r.sin() * radius,
            )
        })
        .collect();
    Some(Trail { points, alpha })
}

// ---------------------------------------------------------------- flash, barre de touches

/// Flash blanc d'une image sur le joueur touché : vrai au pas où la touche est reçue.
pub fn hit_flash(f: &FighterView, step: u32) -> bool {
    touched_at(f.hit_at, step)
}

/// La règle du flash, commune aux jeux à coups : `hit_at` (0 = jamais touché) est le pas affiché.
pub fn touched_at(hit_at: u32, step: u32) -> bool {
    hit_at != 0 && hit_at == step
}

/// (P) Cadence du clignotement d'invincibilité, en pas de simulation : 3 pas atténué, 3 pas plein.
pub const BLINK_PHASE_STEPS: u8 = 3;
/// (P) Opacité du corps et de la lame pendant un pas atténué. Seule l'opacité de la couleur du
/// joueur change : jamais de rouge-orangé (danger) ni de jaune (objectifs), aucune couleur neuve.
pub const BLINK_DIM_ALPHA: f64 = 0.35;

/// Le joueur invincible est-il atténué à ce pas ? Fonction du seul `invincible_left` de la vue
/// (aucune mémoire côté affichage, donc sans effet de bord sous rollback). Les phases se comptent
/// depuis la fin : `invincible_left` 1 à 3 (derniers pas) plein, 4 à 6 atténué, etc. Pour une
/// touche, les pas 100 à 104 valent 30 (atténués, le flash blanc du pas 100 passe avant), puis
/// 29 et 28 (atténués), 27 à 25 plein... jusqu'à 0 (plein, hors invincibilité).
pub fn invincible_dim(f: &FighterView) -> bool {
    f.invincible_left != 0 && ((f.invincible_left - 1) / BLINK_PHASE_STEPS) % 2 == 1
}

/// Opacité à dessiner pour le corps et la lame : 1 sauf pendant un pas atténué.
pub fn blink_alpha(f: &FighterView) -> f64 {
    if invincible_dim(f) {
        BLINK_DIM_ALPHA
    } else {
        1.0
    }
}

/// Un segment de la barre de touches, relatif au milieu des pieds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub a: Px,
    pub b: Px,
    pub filled: bool,
}

/// Barre de [`TOUCH_SEGMENTS`] segments au-dessus de la tête : les `touches_left` premiers sont
/// pleins, les autres vides (touches perdues).
pub fn touch_bar(touches_left: u8) -> [Segment; TOUCH_SEGMENTS] {
    let total = TOUCH_SEGMENTS as f64 * SEGMENT_LENGTH + (TOUCH_SEGMENTS - 1) as f64 * SEGMENT_GAP;
    let y = -HEIGHT - TOUCH_BAR_ABOVE;
    std::array::from_fn(|i| {
        let x = -total / 2.0 + i as f64 * (SEGMENT_LENGTH + SEGMENT_GAP);
        Segment {
            a: p(x, y),
            b: p(x + SEGMENT_LENGTH, y),
            filled: i < usize::from(touches_left),
        }
    })
}

// ---------------------------------------------------------------- match

/// Les textes et nombres du match à afficher en haut et au milieu de l'écran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hud {
    /// Manches gagnées par chaque emplacement.
    pub score: [u8; 2],
    /// « MANCHE 2 ». Vide une fois le match fini, comme le chrono : il ne reste que le score.
    pub round_text: String,
    /// Chrono « 0:45 », ou « MORT SUBITE » (plus de chrono).
    pub clock: String,
    /// Grand texte au milieu : début de manche, fin de match. Vide sinon.
    pub banner: String,
    /// Emplacement dont la couleur teinte le grand texte, `None` : couleur neutre.
    pub banner_slot: Option<usize>,
}

/// Chrono : secondes entières restantes, arrondies vers le haut (« 0:00 » seulement à zéro).
pub fn clock_text(steps_left: u16) -> String {
    let per_second = STEPS_PER_SECOND.unsigned_abs();
    let seconds = u32::from(steps_left).div_ceil(per_second);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// Ce que dit le match : `fighters` dans l'ordre des emplacements.
pub fn hud(m: &MatchView, fighters: &[FighterView; 2]) -> Hud {
    let over = m.phase == MatchPhase::Over;
    let clock = if over {
        String::new()
    } else if m.sudden_death {
        "MORT SUBITE".to_owned()
    } else {
        clock_text(m.round_steps_left)
    };
    let (banner, banner_slot) = match m.phase {
        // Le gagnant : celui qui a gagné le plus de manches (`last_round_winner` n'est pas défini
        // à la fin du match par l'ADR 0009). Égalité : pas de gagnant.
        MatchPhase::Over => match fighters[0].rounds_won.cmp(&fighters[1].rounds_won) {
            std::cmp::Ordering::Greater => ("JOUEUR 1 GAGNE LE MATCH".to_owned(), Some(0)),
            std::cmp::Ordering::Less => ("JOUEUR 2 GAGNE LE MATCH".to_owned(), Some(1)),
            std::cmp::Ordering::Equal => ("FIN DU MATCH".to_owned(), None),
        },
        // (H) Le neutre suit aussi chaque touche : le texte de manche ne se montre qu'au début
        // d'une manche, quand les deux joueurs ont leurs touches pleines.
        MatchPhase::Neutral
            if fighters
                .iter()
                .all(|f| usize::from(f.touches_left) >= TOUCH_SEGMENTS) =>
        {
            (format!("MANCHE {}", m.round), None)
        }
        _ => (String::new(), None),
    };
    Hud {
        score: [fighters[0].rounds_won, fighters[1].rounds_won],
        round_text: if over {
            String::new()
        } else {
            format!("MANCHE {}", m.round)
        },
        clock,
        banner,
        banner_slot,
    }
}

#[cfg(test)]
mod tests;
