//! Affichage du Last Stand : cadre fixe, plateforme, bande annoncée et textes de la manche,
//! calculés à partir de `PlatformView`, `RoundView` et `ContenderView` seulement (spec 006,
//! tâche 17 ; ADR 0015 point 5).
//!
//! Fonctions pures, sans Godot : testées avec `cargo test` sur des vues construites à la main.
//! Rien n'est décidé ici : ni la largeur de la plateforme, ni les paliers, ni les 70 s ne sont
//! recopiés, tout est lu dans la vue à chaque image. Les seules constantes sont des mesures de
//! dessin (zoom du cadre, couleur et opacité de la bande).
//!
//! Le signe **(H)** marque un choix d'affichage que la spec ne tranche pas.

use sb_sim::{
    ContenderAction, ContenderView, LastStand, LastStandArenaId, PlatformView, RoundView,
    STEPS_PER_SECOND,
};

use crate::sabre_display;
use crate::view::{Px, PxRect, units_to_px};

/// Zoom de l'arène plate du Last Stand (ADR 0003, exception) : 110 / 96. Le cadre de 1 676 × 943 px de
/// simulation tient alors exactement dans les 1 920 × 1 080 px de l'écran, sans défiler.
pub const ZOOM_NUMERATOR: u32 = 110;
pub const ZOOM_DENOMINATOR: u32 = 96;

/// Zoom du Toit suspendu (ADR 0003, exception, 27/12) : un px de simulation = un px d'écran en
/// 1080p. Un double saut depuis le toit monte la tête à 75 px au-dessus du cadre : à 110 / 96, il
/// sortait de l'écran.
const ROOF_ZOOM: f64 = 1.0;
/// Haut de l'image au Toit suspendu, en px de simulation : la tête garde quelques px d'air au
/// sommet du saut, et la plateforme reste à la même hauteur d'écran que sur l'arène plate.
const ROOF_TOP: f64 = -82.0;
/// Taille de l'écran de base (project.godot), en px.
const SCREEN: Px = Px {
    x: 1920.0,
    y: 1080.0,
};

/// Teinte de la bande annoncée : le rouge-orangé du danger du guide de style. Elle ne sert nulle
/// part ailleurs dans ce jeu (critère 33).
pub const ANNOUNCE_COLOR: [u8; 3] = [0xFF, 0x5A, 0x1F];
/// Opacité de la bande annoncée : 30 % (guide de style, critère 33).
pub const ANNOUNCE_ALPHA: f64 = 0.3;

pub fn zoom(arena: LastStandArenaId) -> f64 {
    match arena {
        LastStandArenaId::Flat => f64::from(ZOOM_NUMERATOR) / f64::from(ZOOM_DENOMINATOR),
        LastStandArenaId::HangingRoof => ROOF_ZOOM,
    }
}

/// Le cadre montré, en px de simulation : `frame`, celui de la simulation, sauf au Toit suspendu,
/// où l'image va plus haut. Affichage seulement : on est toujours éliminé au bas de `frame`.
pub fn shown_frame(arena: LastStandArenaId, frame: PxRect) -> PxRect {
    match arena {
        LastStandArenaId::Flat => frame,
        LastStandArenaId::HangingRoof => {
            let size = Px {
                x: SCREEN.x / ROOF_ZOOM,
                y: SCREEN.y / ROOF_ZOOM,
            };
            PxRect {
                pos: Px {
                    x: frame.pos.x + (frame.size.x - size.x) / 2.0,
                    y: ROOF_TOP,
                },
                size,
            }
        }
    }
}

/// Centre de la caméra : le milieu du cadre montré (`shown_frame`), toujours. Il est aussi grand
/// que l'écran, la caméra ne suit personne (ADR 0003, exception du Last Stand).
pub fn camera_center(frame: PxRect) -> Px {
    Px {
        x: frame.pos.x + frame.size.x / 2.0,
        y: frame.pos.y + frame.size.y / 2.0,
    }
}

/// La plateforme à dessiner, et la bande annoncée.
#[derive(Clone, Debug, PartialEq)]
pub struct ShownPlatform {
    pub body: PxRect,
    /// Les bandes qui vont disparaître : zéro, une ou deux, de la hauteur de la plateforme.
    pub bands: Vec<PxRect>,
}

/// Plateforme affichée à l'avancement `alpha` du pas : bords interpolés entre le pas précédent
/// et le dernier (comme `interpolated_pos`), puis les bandes entre chaque bord et le bord annoncé
/// (`next_left`, `next_right`). Sans annonce (`change_at` à 0), aucune bande.
pub fn shown_platform(p: &PlatformView, alpha: f64) -> ShownPlatform {
    let alpha = alpha.clamp(0.0, 1.0);
    let lerp = |prev: i32, now: i32| {
        let (prev, now) = (units_to_px(prev), units_to_px(now));
        prev + (now - prev) * alpha
    };
    let (left, right) = (lerp(p.prev_left, p.left), lerp(p.prev_right, p.right));
    let (top, bottom) = (units_to_px(p.top), units_to_px(p.bottom));
    let rect = |x0: f64, x1: f64| PxRect {
        pos: Px { x: x0, y: top },
        size: Px {
            x: x1 - x0,
            y: bottom - top,
        },
    };
    let mut bands = Vec::new();
    if p.change_at != 0 {
        let (next_left, next_right) = (units_to_px(p.next_left), units_to_px(p.next_right));
        if next_left > left {
            bands.push(rect(left, next_left));
        }
        if next_right < right {
            bands.push(rect(next_right, right));
        }
    }
    ShownPlatform {
        body: rect(left, right),
        bands,
    }
}

/// Tous les sols de la partie à l'avancement `alpha` (spec 016) : la plateforme d'abord, puis
/// les sols au-dessus d'elle (le toit), dans l'ordre de la simulation. Chacun a ses bandes ; un
/// sol qui disparaît au prochain palier est couvert en entier par les deux siennes.
pub fn shown_floors(game: &LastStand, alpha: f64) -> Vec<ShownPlatform> {
    let upper = (0..).map_while(|index| game.upper_floor_view(index));
    std::iter::once(game.platform_view())
        .chain(upper)
        .map(|view| shown_platform(&view, alpha))
        .collect()
}

/// Un joueur éliminé n'est plus dessiné (critère 34 ; son éclatement est la tâche 19).
pub fn is_drawn(c: &ContenderView) -> bool {
    c.eliminated_at == 0
}

/// Ce que dit la manche.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hud {
    /// Temps restant « m:ss », ou « MORT SUBITE » quand la mort subite est en cours (H : elle
    /// prend la place du temps, comme au Sabre). Vide une fois la manche finie.
    pub clock: String,
    pub sudden_death: bool,
    /// « 5 joueurs en jeu » (H : critère 35, formulation provisoire). Vide une fois la manche
    /// finie : il ne reste que le résultat.
    pub in_play: String,
    /// Grand texte au milieu, vide pendant la manche : le gagnant à la fin.
    pub banner: String,
    pub banner_slot: Option<usize>,
    /// À la fin de la manche : (place, emplacement), de la première place à la dernière. Vide
    /// avant (H : le classement se montre au plus simple, une ligne par joueur).
    pub ranking: Vec<(u8, usize)>,
}

/// Temps restant, arrondi à la seconde supérieure : « 1:10 » au départ.
pub fn clock_text(steps_left: u16) -> String {
    let seconds = u32::from(steps_left).div_ceil(STEPS_PER_SECOND.unsigned_abs());
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// « 1 joueur en jeu », « 5 joueurs en jeu ».
pub fn in_play_text(in_play: u8) -> String {
    if in_play == 1 {
        "1 joueur en jeu".to_owned()
    } else {
        format!("{in_play} joueurs en jeu")
    }
}

/// Les textes de la manche : `contenders` dans l'ordre des emplacements.
pub fn hud(round: &RoundView, contenders: &[ContenderView]) -> Hud {
    let over = round.over_at != 0;
    // La mort subite ne s'annonce que s'il reste plusieurs survivants (critère 35).
    let sudden = round.sudden_death && round.in_play > 1;
    let clock = if over {
        String::new()
    } else if sudden {
        "MORT SUBITE".to_owned()
    } else {
        clock_text(round.steps_left)
    };
    let mut ranking: Vec<(u8, usize)> = Vec::new();
    let (mut banner, mut banner_slot) = (String::new(), None);
    if over {
        ranking = contenders
            .iter()
            .enumerate()
            .filter(|(_, c)| c.place != 0)
            .map(|(slot, c)| (c.place, slot))
            .collect();
        ranking.sort_unstable();
        match ranking.first() {
            Some(&(_, slot)) => {
                banner = format!("JOUEUR {} GAGNE", slot + 1);
                banner_slot = Some(slot);
            }
            None => banner = "FIN DE MANCHE".to_owned(),
        }
    }
    Hud {
        clock,
        sudden_death: sudden,
        in_play: if over {
            String::new()
        } else {
            in_play_text(round.in_play)
        },
        banner,
        banner_slot,
        ranking,
    }
}

/// Numéro de pas du coup en cours : le premier pas où il touche (`Active`), puis le premier de
/// sa récupération, 0 hors d'un coup. `Active` ne dure que 4 pas : un rollback peut le découvrir
/// déjà passé, et le son part alors à la récupération au lieu d'être perdu. En ligne seulement :
/// les deux numéros sont à moins de 9 pas, donc un seul son par coup (ADR 0011). Hors ligne
/// (`online` faux), la règle de l'ADR 0006 jouerait les deux : seul `Active` compte.
/// Les trois coups et la charge relâchée ont le même son provisoire (H).
pub fn strike_signal(c: &ContenderView, online: bool) -> u32 {
    match c.action {
        ContenderAction::Active => c.action_since,
        ContenderAction::Recovery if online => c.action_since,
        _ => 0,
    }
}

/// Le dernier recul du joueur `slot` vient-il seulement de parades ? Le simulateur le note alors
/// comme une touche (`hit_at`), mais il n'a pas de son de touche : celui de la parade suffit.
pub fn knocked_by_parry(contenders: &[ContenderView], slot: usize) -> bool {
    all_authors(contenders, slot, |parried_at, hit_at| parried_at == hit_at)
}

/// La même question pour le flash en ligne, qui la repose bien après le pas du recul : la vue ne
/// garde que la dernière parade de chacun, donc une parade plus récente d'un auteur vaut encore
/// (sinon le joueur paré flasherait sans avoir été touché).
///
/// `>=` suppose qu'un attaquant qui touche vraiment ne peut pas parer avant que sa touche soit
/// découverte : de son dernier pas actif à sa première parade il y a 13 pas (12 de récupération),
/// et une touche est lue au plus 12 pas après le sien (7 pas non confirmés, plus 5 pas rattrapés
/// dans la même image). `no_parry_before_a_hit_is_discovered` casse si l'une des durées change.
pub fn knocked_by_parry_since(contenders: &[ContenderView], slot: usize) -> bool {
    all_authors(contenders, slot, |parried_at, hit_at| parried_at >= hit_at)
}

/// Le joueur `slot` a-t-il reculé, et `parry` est-il vrai de chaque auteur de ce recul ?
fn all_authors(
    contenders: &[ContenderView],
    slot: usize,
    parry: impl Fn(u32, u32) -> bool,
) -> bool {
    let c = &contenders[slot];
    c.hit_at != 0
        && contenders
            .iter()
            .enumerate()
            .filter(|&(author, _)| c.hit_by & (1 << author) != 0)
            .all(|(_, author)| parry(author.parried_at, c.hit_at))
}

/// Flash blanc d'un pas sur le joueur `slot` touché, même règle qu'au Sabre. Un recul qui ne
/// vient que de parades n'est pas une touche (critère 17) : pas de flash.
pub fn hit_flash(contenders: &[ContenderView], slot: usize, step: u32) -> bool {
    contenders.get(slot).is_some_and(|c| {
        sabre_display::touched_at(c.hit_at, step) && !knocked_by_parry(contenders, slot)
    })
}

/// Repère d'un événement de la manche qui n'a pas de numéro de pas dans la vue : il part une
/// fois, quand le pas où il a été vu la première fois est confirmé (`due`). Une prédiction
/// démentie l'efface avant : aucun son pour un événement annulé.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SettledMark {
    /// Clé de l'événement en vue (0 : aucun), et pas où il a été vu en premier.
    seen: (u32, u32),
    /// Clé du dernier événement joué.
    played: u32,
}

impl SettledMark {
    /// `key` : ce qui distingue l'événement affiché (0 : aucun) ; `step` : pas affiché ;
    /// `settled` : dernier pas qui ne changera plus.
    pub fn due(&mut self, key: u32, step: u32, settled: u32) -> bool {
        if key == 0 {
            self.seen = (0, 0);
            return false;
        }
        if self.seen.0 != key {
            self.seen = (key, step);
        }
        if key == self.played || self.seen.1 > settled {
            return false;
        }
        self.played = key;
        true
    }
}

#[cfg(test)]
mod tests;
