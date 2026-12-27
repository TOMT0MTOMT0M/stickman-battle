//! Affichage de Flow (spec 007, critères 34 et 35) : textes du HUD, caméra qui suit, forme des
//! piques. Fonctions pures, sans Godot, testées avec `cargo test`. Rien n'est décidé ici : le
//! temps, la phase et le parcours viennent de `sb_sim`.
//!
//! Le signe **(H)** marque un choix d'affichage que la spec ne tranche pas.

use sb_sim::{PARKOUR_RESTART_STEPS, RunView, STEPS_PER_SECOND, Side, SoloPhase};

use crate::last_stand_display;
use crate::last_stand_poses::{self, Burst};
use crate::view::{Px, PxRect, camera_center_x};

/// Rouge-orangé du danger (ADR 0005, point 4) : les piques.
pub const SPIKE_COLOR: [u8; 3] = last_stand_display::ANNOUNCE_COLOR;
/// Jaune des objectifs (guide de style) : la ligne d'arrivée.
pub const FINISH_COLOR: [u8; 3] = [0xFF, 0xD2, 0x3F];
/// Largeur visée d'une pointe, en px de simulation (H).
pub const TOOTH_PX: f64 = 20.0;

/// Temps « m:ss,mmm » (H). Un essai dure au plus 5 minutes.
pub fn time_text(ms: i32) -> String {
    let ms = ms.max(0);
    format!("{}:{:02},{:03}", ms / 60_000, ms / 1000 % 60, ms % 1000)
}

/// « 3 », « 2 », « 1 » pendant le compte à rebours, vide ensuite.
pub fn countdown_text(phase: SoloPhase) -> String {
    match phase {
        SoloPhase::Countdown { left } => u32::from(left)
            .div_ceil(STEPS_PER_SECOND.unsigned_abs())
            .to_string(),
        _ => String::new(),
    }
}

/// Temps de passage qui ont un sens : les `gates_passed` premiers, jamais au-delà.
pub fn passed_splits(run: &RunView) -> &[i32] {
    let passed = usize::from(run.gates_passed).min(run.gate_ms.len());
    &run.gate_ms[..passed]
}

/// Les valeurs du HUD. Les mots (« ARRIVÉE », « Recommencer ») sont dans les catalogues de Godot.
/// Les champs vides ne sont pas dessinés.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hud {
    /// En haut au centre : le chrono, figé à la fin d'un essai ; caché à l'arrivée, où le temps
    /// final le remplace.
    pub clock: String,
    /// Grand chiffre au milieu.
    pub countdown: String,
    pub finished: bool,
    /// À l'arrivée seulement.
    pub final_time: String,
}

pub fn hud(phase: SoloPhase, run: &RunView) -> Hud {
    let time = time_text(run.elapsed_ms);
    let finished = phase == SoloPhase::Finished;
    Hud {
        clock: if finished {
            String::new()
        } else {
            time.clone()
        },
        countdown: countdown_text(phase),
        finished,
        final_time: if finished { time } else { String::new() },
    }
}

/// Éclatement en traits d'une mort dans les piques, `age` pas après elle. C'est celui du Last
/// Stand, resserré pour finir au retour au départ (H) : les 0,3 s ne changent pas.
pub fn death_burst(age: f64, feet: Px, right: bool) -> Option<Burst> {
    let scale = f64::from(last_stand_poses::BURST_STEPS) / f64::from(PARKOUR_RESTART_STEPS);
    last_stand_poses::burst_at(feet, right, age * scale)
}

/// Centre de la caméra : elle suit le milieu du corps affiché, en largeur et en hauteur, sans
/// sortir du cadre du parcours. Un cadre plus petit que la zone visible est centré.
pub fn follow_camera(feet: Px, body_height: f64, frame: PxRect, visible: Px) -> Px {
    Px {
        x: camera_center_x(feet.x, frame.pos.x, frame.size.x, visible.x),
        y: camera_center_x(
            feet.y - body_height / 2.0,
            frame.pos.y,
            frame.size.y,
            visible.y,
        ),
    }
}

/// Les pointes d'une zone de piques : un triangle par pointe, base sur le bord opposé à `side`,
/// sommet sur le bord `side`. Ensemble elles couvrent la zone qui tue, sans en sortir.
pub fn spike_teeth(zone: PxRect, side: Side) -> Vec<[Px; 3]> {
    let (x0, y0) = (zone.pos.x, zone.pos.y);
    let (x1, y1) = (x0 + zone.size.x, y0 + zone.size.y);
    let upright = matches!(side, Side::Up | Side::Down);
    let length = if upright { zone.size.x } else { zone.size.y };
    let count = (length / TOOTH_PX).round().max(1.0);
    let width = length / count;
    (0..count as u32)
        .map(|i| {
            let a = f64::from(i) * width;
            let (b, mid) = (a + width, a + width / 2.0);
            let p = |x: f64, y: f64| Px { x, y };
            match side {
                Side::Up => [p(x0 + a, y1), p(x0 + mid, y0), p(x0 + b, y1)],
                Side::Down => [p(x0 + a, y0), p(x0 + b, y0), p(x0 + mid, y1)],
                Side::Left => [p(x1, y0 + a), p(x1, y0 + b), p(x0, y0 + mid)],
                Side::Right => [p(x0, y0 + a), p(x1, y0 + mid), p(x0, y0 + b)],
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
