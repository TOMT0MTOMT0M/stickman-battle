//! Pont d'affichage : Godot y lit le cadre, les solides et la boîte des joueurs, déjà en px de
//! simulation. Aucune valeur d'arène n'est recopiée côté Godot, aucune règle non plus (ADR 0001).

use godot::prelude::*;
use sb_sim::{ArenaId, Button, Direction, Horizontal, MiniGame, Sandbox, StepInput, Vertical};

use crate::view::{self, Px, PxRect, StepClock};

fn vector(p: Px) -> Vector2 {
    Vector2::new(p.x as f32, p.y as f32)
}

fn rect2(r: PxRect) -> Rect2 {
    Rect2::new(vector(r.pos), vector(r.size))
}

/// Partie affichée par la scène principale. Provisoire (tâche 8) : la boucle à 60 pas et le
/// vrai branchement des entrées sont les tâches 10 et 11.
#[derive(GodotClass)]
#[class(init, base = RefCounted)]
struct SimDisplay {
    game: Option<Sandbox>,
    arena: Option<ArenaId>,
    clock: StepClock,
    base: Base<RefCounted>,
}

#[godot_api]
impl SimDisplay {
    /// Zoom d'affichage (130/96), constante unique de `view.rs`.
    #[func]
    fn display_zoom() -> f64 {
        view::zoom()
    }

    /// Crée la partie. `arena` : 0 = arène de test, 1 = piste de test. Faux si les paramètres
    /// sont refusés (1 à 8 joueurs, arène connue).
    #[func]
    fn start(&mut self, players: i64, seed: i64, arena: i64) -> bool {
        let id = match arena {
            0 => ArenaId::TestArena,
            1 => ArenaId::TestTrack,
            _ => return false,
        };
        let Ok(players) = usize::try_from(players) else {
            return false;
        };
        if !(1..=sb_sim::MAX_PLAYERS).contains(&players) {
            return false;
        }
        self.game = Some(Sandbox::new(players, seed as u64, id));
        self.arena = Some(id);
        self.clock = StepClock::default();
        true
    }

    /// Avance l'horloge de `delta` secondes et simule les pas dus. PROVISOIRE : les entrées sont
    /// scriptées (droite, puis gauche, puis un saut ; 120 pas par sens sur l'arène, 480 sur la piste), pour montrer
    /// l'interpolation. La vraie boucle et les vraies entrées arrivent aux tâches 10 et 11.
    #[func]
    fn update(&mut self, delta: f64) {
        let steps = self.clock.push(delta);
        let (Some(game), Some(arena)) = (self.game.as_mut(), self.arena) else {
            return;
        };
        for _ in 0..steps {
            let input = scripted_input(game.step(), arena);
            let inputs = vec![input; game.player_count()];
            game.advance(&inputs);
        }
    }

    /// Cadre de l'arène (zone que la caméra peut montrer), en px de simulation.
    #[func]
    fn frame_px(&self) -> Rect2 {
        self.game.as_ref().map_or(Rect2::default(), |g| {
            rect2(view::rect_to_px(g.arena().frame))
        })
    }

    /// Avancement dans le pas courant, dans [0, 1] : l'alpha de l'interpolation (lecture seule,
    /// pour les tests d'affichage).
    #[func]
    fn display_alpha(&self) -> f64 {
        self.clock.alpha()
    }

    /// Centre de la caméra, en px de simulation (critère 33). `visible` : taille de la zone
    /// montrée, en px de simulation (taille du viewport divisée par le zoom). Horizontalement,
    /// elle suit la position AFFICHÉE du joueur 0 (même alpha que le dessin), bloquée aux bouts
    /// du cadre ; verticalement, elle reste au milieu du cadre. Calcul dans `view.rs`.
    #[func]
    fn camera_center_px(&self, visible: Vector2) -> Vector2 {
        let Some(game) = self.game.as_ref() else {
            return Vector2::ZERO;
        };
        let Some(v) = self.view_of(0) else {
            return Vector2::ZERO;
        };
        let frame = view::rect_to_px(game.arena().frame);
        let visible = Px {
            x: f64::from(visible.x),
            y: f64::from(visible.y),
        };
        vector(view::camera_center(&v, self.clock.alpha(), frame, visible))
    }

    /// Solides de l'arène, en px de simulation.
    #[func]
    fn solids_px(&self) -> Array<Rect2> {
        let mut out = Array::new();
        if let Some(game) = &self.game {
            for solid in game.arena().solids {
                out.push(rect2(view::rect_to_px(*solid)));
            }
        }
        out
    }

    #[func]
    fn player_count(&self) -> i64 {
        self.game.as_ref().map_or(0, |g| g.player_count() as i64)
    }

    /// Milieu des pieds affiché (interpolé), en px de simulation.
    #[func]
    fn player_feet_px(&self, slot: i64) -> Vector2 {
        self.view_of(slot).map_or(Vector2::ZERO, |v| {
            vector(view::interpolated_pos(&v, self.clock.alpha()))
        })
    }

    /// Boîte du corps affichée : position interpolée, taille du dernier pas.
    #[func]
    fn player_box_px(&self, slot: i64) -> Rect2 {
        self.view_of(slot).map_or(Rect2::default(), |v| {
            rect2(view::body_box(&v, self.clock.alpha()))
        })
    }
}

impl SimDisplay {
    fn view_of(&self, slot: i64) -> Option<sb_sim::PlayerView> {
        let game = self.game.as_ref()?;
        let slot = usize::try_from(slot).ok()?;
        (slot < game.player_count()).then(|| game.view(slot))
    }
}

/// Entrée scriptée provisoire, en fonction du numéro de pas déjà simulé (tâche 11 : à remplacer
/// par les vraies entrées). Elle va à droite, puis à gauche, puis saute. Sur la
/// piste, chaque trajet dure 480 pas (4 320 px à 9 px par pas) : assez pour traverser les 4 000 px
/// et atteindre chaque bout, où la caméra se bloque. Depuis la tâche 5, le stickman sort alors des
/// limites et revient au départ.
fn scripted_input(step: u32, arena: ArenaId) -> StepInput {
    let leg = match arena {
        ArenaId::TestArena => 120,
        ArenaId::TestTrack => 480,
    };
    let phase = step % (2 * leg);
    let horizontal = if phase < leg {
        Horizontal::Right
    } else {
        Horizontal::Left
    };
    let respawn = step > 0 && phase == 0;
    StepInput {
        direction: Direction {
            horizontal,
            vertical: Vertical::None,
        },
        jump: Button {
            pressed: respawn,
            held: respawn,
        },
        ..StepInput::default()
    }
}
