//! Pont d'affichage : Godot y lit le cadre, les solides et la boîte des joueurs, déjà en px de
//! simulation. Aucune valeur d'arène n'est recopiée côté Godot, aucune règle non plus (ADR 0001).

use godot::prelude::*;
use sb_sim::{ArenaId, Button, Direction, Horizontal, MiniGame, Sandbox, StepInput, Vertical};

use crate::skeleton;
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

    // ------------------------------------------------------------------ dessin du stickman
    //
    // Tout ce qui suit lit `PlayerView` (dernier pas, sans interpolation, sauf la position) et
    // le met sous une forme simple pour GDScript. La géométrie est dans `skeleton.rs`. Aucune
    // règle de jeu : Godot trace ce qu'il reçoit (ADR 0001).

    /// Numéro du dernier pas simulé (0 avant le premier).
    #[func]
    fn step_count(&self) -> i64 {
        self.game.as_ref().map_or(0, |g| i64::from(g.step()))
    }

    /// Pose du dernier pas : index de `Pose` (0 arrêt, 1 course, 2 saut, 3 double saut, 4 chute,
    /// 5 atterrissage, 6 dash, 7 glissade, 8 glissade murale, 9 saut mural, 10 plafond). -1 sans
    /// partie ou joueur inconnu.
    #[func]
    fn player_pose(&self, slot: i64) -> i64 {
        self.view_of(slot).map_or(-1, |v| i64::from(v.pose as u8))
    }

    /// Nom de la pose `pose` (pour les traces et les planches), vide si l'index est inconnu.
    #[func]
    fn pose_name(pose: i64) -> GString {
        skeleton::pose_from_index(pose).map_or(GString::new(), |p| GString::from(&format!("{p:?}")))
    }

    /// Âge de la pose en pas (0 à la première image), -1 sans joueur.
    #[func]
    fn player_pose_age(&self, slot: i64) -> i64 {
        self.anim_of(slot).map_or(-1, |a| i64::from(a.age))
    }

    /// Sens du regard : +1 droite, -1 gauche (0 sans joueur).
    #[func]
    fn player_facing(&self, slot: i64) -> i64 {
        self.view_of(slot).map_or(0, |v| {
            if v.facing == sb_sim::Facing::Right {
                1
            } else {
                -1
            }
        })
    }

    /// Sens dans lequel le corps est dessiné : +1 droite, -1 gauche. Le regard, sauf en glissade
    /// (sens du mouvement, J22) et en dash (sens du dash).
    #[func]
    fn player_draw_dir(&self, slot: i64) -> i64 {
        self.anim_of(slot)
            .map_or(0, |a| if a.right { 1 } else { -1 })
    }

    /// Pas écoulés depuis le dernier atterrissage (`step - landed_at`), -1 si jamais.
    #[func]
    fn player_landed_age(&self, slot: i64) -> i64 {
        self.anim_of(slot)
            .and_then(|a| a.land_age)
            .map_or(-1, i64::from)
    }

    /// Direction du dernier dash, en coordonnées d'écran : x -1 gauche, +1 droite ; y -1 haut,
    /// +1 bas.
    #[func]
    fn player_dash_dir(&self, slot: i64) -> Vector2i {
        self.view_of(slot).map_or(Vector2i::ZERO, |v| {
            let x = match v.dash_dir.horizontal {
                Horizontal::Left => -1,
                Horizontal::None => 0,
                Horizontal::Right => 1,
            };
            let y = match v.dash_dir.vertical {
                Vertical::Up => -1,
                Vertical::None => 0,
                Vertical::Down => 1,
            };
            Vector2i::new(x, y)
        })
    }

    /// Pas de recharge restants du dash (0 = prêt). Pour un joueur inconnu, rend 0 comme un joueur
    /// prêt : l'appelant vérifie `player_count` d'abord.
    #[func]
    fn player_dash_cooldown(&self, slot: i64) -> i64 {
        self.view_of(slot).map_or(0, |v| i64::from(v.dash_cooldown))
    }

    /// Remplissage du trait de recharge, dans [0, 1] : 1 quand le dash est prêt. Pour un joueur
    /// inconnu, rend 1.0 comme un joueur prêt : l'appelant vérifie `player_count` d'abord.
    #[func]
    fn player_recharge_fill(&self, slot: i64) -> f64 {
        self.view_of(slot)
            .map_or(1.0, |v| skeleton::recharge_fill(v.dash_cooldown))
    }

    /// Numéro du pas du dernier dash refusé faute de place (0 = jamais). Le clignotement gris du
    /// trait et le son sont à la tâche 11 (ADR 0006, section 3).
    #[func]
    fn player_dash_refused_at(&self, slot: i64) -> i64 {
        self.view_of(slot)
            .map_or(0, |v| i64::from(v.dash_refused_at))
    }

    /// Numéro du pas du dernier dash pressé pendant la recharge (0 = jamais).
    #[func]
    fn player_dash_early_at(&self, slot: i64) -> i64 {
        self.view_of(slot).map_or(0, |v| i64::from(v.dash_early_at))
    }

    /// Trait de recharge sous le stickman : `[début, fin]`, en px de simulation, à la position
    /// AFFICHÉE. Le trait plein va du début à la fin ; le remplissage est `player_recharge_fill`.
    #[func]
    fn player_recharge_bar_px(&self, slot: i64) -> PackedVector2Array {
        self.view_of(slot).map_or(PackedVector2Array::new(), |v| {
            let feet = view::interpolated_pos(&v, self.clock.alpha());
            let [a, b] = skeleton::recharge_bar(feet);
            PackedVector2Array::from([vector(a), vector(b)].as_slice())
        })
    }

    /// Épaisseur du trait du stickman et du trait de recharge, en px de simulation.
    #[func]
    fn stroke_px() -> f64 {
        skeleton::STROKE
    }

    /// Couleur du stickman du joueur `slot` (palette de l'ADR 0005, J1 cyan).
    #[func]
    fn slot_color(slot: i64) -> Color {
        let i = usize::try_from(slot).unwrap_or(0) % skeleton::PLAYER_COLORS.len();
        rgb(skeleton::PLAYER_COLORS[i])
    }

    /// Teinte des membres éloignés du joueur `slot` : sa couleur assombrie, opaque.
    #[func]
    fn slot_far_color(slot: i64) -> Color {
        let i = usize::try_from(slot).unwrap_or(0) % skeleton::PLAYER_COLORS.len();
        rgb(skeleton::far_tint(skeleton::PLAYER_COLORS[i]))
    }

    /// Squelette du joueur `slot`, aux coordonnées AFFICHÉES (position interpolée, pose du dernier
    /// pas), en px de simulation. Dictionnaire :
    /// `head` (Vector2), `head_radius` (float), `stroke` (float), puis trois listes de polylignes
    /// (`PackedVector2Array`) à tracer dans cet ordre : `far` (bras et jambe éloignés, teinte
    /// sombre), `body` (cou, torse), `near` (jambe et bras proches). La tête se dessine après
    /// `body`, avant `near`.
    #[func]
    fn player_skeleton(&self, slot: i64) -> VarDictionary {
        let (Some(v), Some(a)) = (self.view_of(slot), self.anim_of(slot)) else {
            return VarDictionary::new();
        };
        let feet = view::interpolated_pos(&v, self.clock.alpha());
        skeleton_to_dict(&skeleton::skeleton(&a), feet)
    }

    /// Squelette d'une pose donnée, relatif au milieu des pieds (même code que
    /// `player_skeleton`), pour les planches de capture et les tests. `right` : tourné à droite.
    /// `age` : âge de la pose en pas ; `land_age` : pas depuis l'atterrissage (-1 = jamais) ;
    /// `dash` : direction du dash en coordonnées d'écran (voir `player_dash_dir`). Dictionnaire
    /// vide si la pose est inconnue.
    #[func]
    fn preview_skeleton(
        pose: i64,
        right: bool,
        age: i64,
        land_age: i64,
        dash: Vector2i,
    ) -> VarDictionary {
        let Some(pose) = skeleton::pose_from_index(pose) else {
            return VarDictionary::new();
        };
        let a = skeleton::Anim {
            pose,
            right,
            age: u32::try_from(age).unwrap_or(0),
            land_age: u32::try_from(land_age).ok(),
            dash_forward: dash.x != 0,
            dash_vertical: dash.y.signum() as i8,
        };
        skeleton_to_dict(&skeleton::skeleton(&a), Px { x: 0.0, y: 0.0 })
    }

    /// Remplissage du trait pour une recharge restante de `cooldown` pas (planches de capture et
    /// tests ; même calcul que `player_recharge_fill`).
    #[func]
    fn recharge_fill_for(cooldown: i64) -> f64 {
        skeleton::recharge_fill(u8::try_from(cooldown.max(0)).unwrap_or(u8::MAX))
    }

    /// Trait de recharge d'un stickman dont les pieds sont en `feet` (planches de capture).
    #[func]
    fn preview_recharge_bar(feet: Vector2) -> PackedVector2Array {
        let [a, b] = skeleton::recharge_bar(Px {
            x: f64::from(feet.x),
            y: f64::from(feet.y),
        });
        PackedVector2Array::from([vector(a), vector(b)].as_slice())
    }
}

impl SimDisplay {
    fn view_of(&self, slot: i64) -> Option<sb_sim::PlayerView> {
        let game = self.game.as_ref()?;
        let slot = usize::try_from(slot).ok()?;
        (slot < game.player_count()).then(|| game.view(slot))
    }

    /// Ce qu'il faut pour dessiner `slot`, lu sur le dernier pas.
    fn anim_of(&self, slot: i64) -> Option<skeleton::Anim> {
        let game = self.game.as_ref()?;
        Some(skeleton::anim_of(&self.view_of(slot)?, game.step()))
    }
}

fn rgb(c: [u8; 3]) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], 255)
}

fn polyline(points: &[Px], origin: Px) -> PackedVector2Array {
    let shifted: Vec<Vector2> = points
        .iter()
        .map(|q| {
            vector(Px {
                x: q.x + origin.x,
                y: q.y + origin.y,
            })
        })
        .collect();
    PackedVector2Array::from(shifted.as_slice())
}

/// Squelette en dictionnaire pour GDScript, déplacé en `origin` (milieu des pieds).
fn skeleton_to_dict(sk: &skeleton::Skeleton, origin: Px) -> VarDictionary {
    let list = |lines: [&[Px]; 2]| -> VarArray {
        lines
            .iter()
            .map(|l| polyline(l, origin).to_variant())
            .collect()
    };
    let mut d = VarDictionary::new();
    d.set(
        "head",
        vector(Px {
            x: sk.head.x + origin.x,
            y: sk.head.y + origin.y,
        }),
    );
    d.set("head_radius", skeleton::HEAD_RADIUS);
    d.set("stroke", skeleton::STROKE);
    d.set("far", &list([&sk.arms[0], &sk.legs[0]]).to_variant());
    d.set("body", &list([&sk.neck, &sk.torso]).to_variant());
    d.set("near", &list([&sk.legs[1], &sk.arms[1]]).to_variant());
    d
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
