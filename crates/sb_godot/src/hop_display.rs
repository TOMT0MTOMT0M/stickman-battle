//! Affichage de Hop (spec 017, tâche 5) : les deux lasers en perspective, le sol, les textes de la
//! manche et l'éclatement d'un éliminé, calculés à partir des vues de `Hop` seulement.
//!
//! Fonctions pures, testées avec `cargo test` sur des vues construites à la main ; seules les deux
//! dernières (`scene_dict`, `hud_dict`) parlent à Godot. Rien n'est décidé ici : ni une hauteur de
//! laser, ni une mesure de la piste, ni un seuil de règle n'est recopié. Les seules constantes sont
//! des mesures de dessin.
//!
//! Le signe **(P)** marque un choix d'affichage que la spec ne tranche pas.

use std::f64::consts::TAU;

use godot::prelude::*;
use sb_sim::{Arena, Beam, BeamView, Hop, HopRoundView, HopperView, MiniGame, PlayerView};

use crate::last_stand_display::{ANNOUNCE_ALPHA, ANNOUNCE_COLOR};
use crate::last_stand_poses::Burst;
use crate::skeleton;
use crate::view::{Px, PxRect, rect_to_px, units_to_px, vec_to_px};

/// Un tour, dans l'unité des angles de `BeamView`.
const TURN: f64 = 4096.0;
/// Part de la profondeur qui se voit à l'écran (spec 017, « La géométrie »). Repli prévu si la
/// barre se lit mal : 0,25.
const DEPTH: f64 = 0.15;
/// En dessous, la barre est dans le plan des joueurs.
const IN_PLANE: f64 = 1e-6;
/// Points du bord du disque.
const DISC_POINTS: usize = 96;
/// (P) Le poteau : largeur, et ce qui dépasse au-dessus du laser le plus haut.
const POST_WIDTH: f64 = 10.0;
const POST_RISE: f64 = 14.0;
/// (P) Demi-largeur de l'ombre d'une barre, dans le sens de la profondeur, au moins.
const SHADOW_HALF_DEPTH: f64 = 1.5;
/// (P) La traînée au sol montre le chemin des derniers pas, un quart de tour au plus, et jamais
/// au-delà du dernier demi-tour (`Headings`).
const TRAIL_STEPS: f64 = 10.0;
const TRAIL_POINTS: usize = 12;

/// Opacité des autres joueurs (spec 017 : 60 %, comme les courses à plusieurs).
pub const OTHERS_ALPHA: f64 = 0.6;

/// Opacité du joueur `slot` vu par `local` ; sans joueur local (relecture), tous sont pleins.
pub fn player_alpha(slot: usize, local: Option<usize>) -> f64 {
    match local {
        Some(local) if local != slot => OTHERS_ALPHA,
        _ => 1.0,
    }
}

/// Un joueur éliminé n'est plus dessiné : il éclate.
pub fn is_drawn(h: &HopperView) -> bool {
    h.eliminated_at == 0
}

// ---------------------------------------------------------------- lasers

/// Angle affiché, en radians : en ligne droite de `prev_angle` à `angle`. `prev_angle` peut sortir
/// d'un tour, l'écart est le chemin réellement parcouru : ni le passage par 0 ni un demi-tour ne
/// saute.
pub fn shown_angle(b: &BeamView, alpha: f64) -> f64 {
    let (prev, now) = (f64::from(b.prev_angle), f64::from(b.angle));
    (prev + (now - prev) * alpha.clamp(0.0, 1.0)) / TURN * TAU
}

/// Remplissage d'un laser (code couleur du GDD, ADR 0005).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// Contour seul.
    Outline,
    /// Tue dans moins d'une seconde : contour et 30 %.
    Warning,
    /// Autour du passage : plein.
    Full,
}

impl Fill {
    /// (P) Plein de tant de pas avant le passage à tant de pas après : un seul pas ne se voit pas.
    const FULL_BEFORE: u32 = 2;
    const FULL_AFTER: u32 = 4;
    const WARNING_BEFORE: u32 = sb_sim::STEPS_PER_SECOND.unsigned_abs();

    pub fn opacity(self) -> f64 {
        match self {
            Fill::Outline => 0.0,
            Fill::Warning => ANNOUNCE_ALPHA,
            Fill::Full => 1.0,
        }
    }
}

/// Remplissage à la fin du pas `step`. Une fois la manche finie, celui de son dernier pas.
pub fn fill(b: &BeamView, round: &HopRoundView, step: u32) -> Fill {
    let step = if round.over_at == 0 {
        step
    } else {
        step.min(round.over_at)
    };
    let since = (b.last_pass != 0).then(|| step.checked_sub(b.last_pass));
    let left = (b.next_pass != 0).then(|| b.next_pass.checked_sub(step));
    let within = |gap: Option<Option<u32>>, most: u32| gap.flatten().is_some_and(|g| g <= most);
    if within(since, Fill::FULL_AFTER) || within(left, Fill::FULL_BEFORE) {
        Fill::Full
    } else if within(left, Fill::WARNING_BEFORE) {
        Fill::Warning
    } else {
        Fill::Outline
    }
}

/// Depuis quand chaque laser va dans le même sens. Les vues ne le disent pas : après un demi-tour,
/// un laser a les mêmes angles qu'un laser régulier venu de l'autre côté. Sans cela, la traînée
/// montrerait un arc que la barre n'a jamais parcouru. Affichage seulement ; les angles ne sont
/// jamais corrigés en ligne (spec 017, « En ligne »), donc ce repère non plus.
#[derive(Clone, Copy, Debug, Default)]
pub struct Headings([Heading; 2]);

#[derive(Clone, Copy, Debug, Default)]
struct Heading {
    /// Vu en jeu au dernier relevé.
    in_play: bool,
    /// L'angle monte (`None` : il n'a pas encore bougé).
    up: Option<bool>,
    /// Pas du départ dans ce sens.
    since: u32,
}

impl Headings {
    fn index(beam: Beam) -> usize {
        match beam {
            Beam::Low => 0,
            Beam::High => 1,
        }
    }

    /// Relève les lasers de la partie, une fois par image.
    pub fn watch(&mut self, game: &Hop) {
        for beam in [Beam::Low, Beam::High] {
            self.observe(beam, game.beam_view(beam), game.step());
        }
    }

    fn observe(&mut self, beam: Beam, view: Option<BeamView>, step: u32) {
        let heading = &mut self.0[Self::index(beam)];
        let Some(view) = view else {
            *heading = Heading::default();
            return;
        };
        if !heading.in_play || step < heading.since {
            *heading = Heading {
                in_play: true,
                up: None,
                since: step,
            };
        }
        let up = match view.angle - view.prev_angle {
            0 => return,
            turned => turned > 0,
        };
        if heading.up.is_some_and(|before| before != up) {
            heading.since = step.saturating_sub(1);
        }
        heading.up = Some(up);
    }

    /// Longueur de la traînée, en pas.
    fn trail_steps(&self, beam: Beam, step: u32, alpha: f64) -> f64 {
        let since = self.0[Self::index(beam)].since;
        (f64::from(step.saturating_sub(since)) - 1.0 + alpha.clamp(0.0, 1.0))
            .clamp(0.0, TRAIL_STEPS)
    }
}

/// La piste vue très légèrement de haut, lue dans l'arène.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Track {
    /// Pied du poteau, sur le sol.
    center: Px,
    /// Demi-longueur des barres.
    reach: f64,
    floor: PxRect,
}

impl Track {
    fn of(arena: &Arena) -> Self {
        let floor = rect_to_px(arena.solids[0]);
        Self {
            center: vec_to_px(arena.spawn),
            reach: floor.size.x / 2.0,
            floor,
        }
    }

    /// Un point au rayon `r`, à l'angle `angle` et à la hauteur `height` au-dessus du sol.
    fn point(&self, r: f64, angle: f64, height: f64) -> Px {
        Px {
            x: self.center.x + r * angle.cos(),
            y: self.center.y - height - DEPTH * r * angle.sin(),
        }
    }
}

/// Une moitié de barre, du poteau à un bout.
#[derive(Clone, Debug, PartialEq)]
pub struct Half {
    /// Devant les joueurs, ou derrière eux. Dans le plan, les deux moitiés sont devant.
    pub front: bool,
    /// Un polygone convexe par trait : un pour le bas, trois pour la herse. Dans le plan, il est
    /// exactement la zone qui tue.
    pub bars: Vec<Vec<Px>>,
    /// Son ombre sur le disque.
    pub shadow: Vec<Px>,
    /// Fil à plomb du bout de la barre à son ombre : il donne la hauteur.
    pub plumb: [Px; 2],
    /// Chemin du bout au sol pendant les derniers pas, de l'ancien au présent ; vide à l'arrêt.
    pub trail: Vec<Px>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShownBeam {
    pub beam: Beam,
    pub fill: Fill,
    pub halves: [Half; 2],
}

/// Tout ce qui se dessine autour des joueurs, en px de simulation.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub floor: PxRect,
    pub post: PxRect,
    pub beams: Vec<ShownBeam>,
}

/// Le bord du disque du sol, que les bouts des barres suivent. Il ne change pas de la partie.
pub fn disc(arena: &Arena) -> Vec<Px> {
    let track = Track::of(arena);
    (0..DISC_POINTS)
        .map(|i| track.point(track.reach, TAU * i as f64 / DISC_POINTS as f64, 0.0))
        .collect()
}

/// La scène à l'avancement `alpha` du pas `step`. `beams` : les lasers en jeu.
pub fn scene(
    arena: &Arena,
    beams: &[(Beam, BeamView)],
    headings: &Headings,
    round: &HopRoundView,
    step: u32,
    alpha: f64,
) -> Scene {
    let track = Track::of(arena);
    let top = [Beam::Low, Beam::High]
        .iter()
        .flat_map(|&b| Hop::beam_bands(b))
        .map(|&(_, top)| units_to_px(top))
        .fold(0.0, f64::max);
    let height = top + POST_RISE;
    Scene {
        floor: track.floor,
        post: PxRect {
            pos: Px {
                x: track.center.x - POST_WIDTH / 2.0,
                y: track.center.y - height,
            },
            size: Px {
                x: POST_WIDTH,
                y: height,
            },
        },
        beams: beams
            .iter()
            .map(|(beam, view)| {
                let angle = shown_angle(view, alpha);
                let turned = f64::from(view.angle - view.prev_angle) / TURN * TAU;
                let trail = turned * headings.trail_steps(*beam, step, alpha);
                ShownBeam {
                    beam: *beam,
                    fill: fill(view, round, step),
                    halves: [1.0, -1.0].map(|side| half(&track, *beam, angle, trail, side)),
                }
            })
            .collect(),
    }
}

/// La moitié de barre du côté `side` (1 : rayon positif, -1 : négatif). `trail` : chemin que
/// montre la traînée, en radians.
fn half(track: &Track, beam: Beam, angle: f64, trail: f64, side: f64) -> Half {
    let r = side * track.reach;
    let sin = angle.sin();
    let bands = Hop::beam_bands(beam);
    let bars = bands
        .iter()
        .map(|&(low, high)| {
            let (low, high) = (units_to_px(low), units_to_px(high));
            let (middle, half_height) = ((low + high) / 2.0, (high - low) / 2.0);
            // Aussi large que haute quand elle vient vers nous ; aucun débord dans le plan.
            let section = Px {
                x: half_height * sin.abs(),
                y: half_height,
            };
            swept(
                track.point(0.0, angle, middle),
                track.point(r, angle, middle),
                section,
            )
        })
        .collect();
    let thickness = bands
        .first()
        .map_or(0.0, |&(low, high)| units_to_px(high - low) / 2.0);
    let lowest = bands
        .iter()
        .map(|&(low, _)| units_to_px(low))
        .fold(f64::INFINITY, f64::min);
    let back = trail.clamp(-TAU / 4.0, TAU / 4.0);
    Half {
        front: side * sin < IN_PLANE,
        bars,
        shadow: swept(
            track.point(0.0, angle, 0.0),
            track.point(r, angle, 0.0),
            Px {
                x: thickness * sin.abs(),
                y: SHADOW_HALF_DEPTH.max(DEPTH * thickness * angle.cos().abs()),
            },
        ),
        plumb: [track.point(r, angle, lowest), track.point(r, angle, 0.0)],
        trail: if trail == 0.0 {
            Vec::new()
        } else {
            (0..=TRAIL_POINTS)
                .map(|i| {
                    let left = 1.0 - i as f64 / TRAIL_POINTS as f64;
                    track.point(r, angle - back * left, 0.0)
                })
                .collect()
        },
    }
}

/// Contour, dans le sens des aiguilles d'une montre, d'un rectangle de demi-taille `section`
/// promené en ligne droite de `a` à `b`.
fn swept(a: Px, b: Px, section: Px) -> Vec<Px> {
    let (a, b) = if a.x <= b.x { (a, b) } else { (b, a) };
    let corner = |p: Px, x: f64, y: f64| Px {
        x: p.x + x * section.x,
        y: p.y + y * section.y,
    };
    let (tl, tr) = (corner(a, -1.0, -1.0), corner(b, 1.0, -1.0));
    let (br, bl) = (corner(b, 1.0, 1.0), corner(a, -1.0, 1.0));
    let points = if b.y >= a.y {
        let (a_tr, b_bl) = (corner(a, 1.0, -1.0), corner(b, -1.0, 1.0));
        [tl, a_tr, tr, br, b_bl, bl]
    } else {
        let (b_tl, a_br) = (corner(b, -1.0, -1.0), corner(a, 1.0, 1.0));
        [tl, b_tl, tr, br, a_br, bl]
    };
    // Sans largeur (dans le plan), des coins se confondent : Godot ne trace pas un côté nul.
    let mut out: Vec<Px> = Vec::new();
    for p in points {
        if out.last().is_none_or(|q| apart(*q, p)) {
            out.push(p);
        }
    }
    if out.len() > 1 && !apart(out[0], out[out.len() - 1]) {
        out.pop();
    }
    out
}

fn apart(p: Px, q: Px) -> bool {
    (p.x - q.x).abs().max((p.y - q.y).abs()) > 0.01
}

// ---------------------------------------------------------------- textes

/// Le résultat, une fois la manche finie. Les mots sont dans le catalogue, pas ici.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Banner {
    None,
    Winner(usize),
    /// Plusieurs premiers.
    Draw,
    /// Seul : le temps tenu.
    Time(String),
}

/// Une ligne du classement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub slot: usize,
    /// 0 = encore debout, pas de place.
    pub place: u8,
    /// Temps tenu par un éliminé, vide pour un survivant.
    pub time: String,
}

/// Ce que dit la manche au joueur `local`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hud {
    pub over: bool,
    /// Temps tenu, figé pour un éliminé et à la fin ; vide quand le résultat le montre en grand.
    pub clock: String,
    /// À versus, tant que la manche court et qu'il en reste.
    pub survivors: Option<u8>,
    pub sudden_death: bool,
    /// En direct pour un éliminé, puis pour tous à la fin ; vide sinon, et toujours vide en solo.
    pub ranking: Vec<Row>,
    pub banner: Banner,
}

/// « 1:05 » : le temps qui court.
pub fn clock_text(steps: u32) -> String {
    let seconds = steps / sb_sim::STEPS_PER_SECOND.unsigned_abs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// « 1:05.016 » : un temps tenu, à la milliseconde, comme au Parkour (pas × 50 / 3).
pub fn time_text(steps: u32) -> String {
    let ms = u64::from(steps) * 50 / 3;
    format!("{}:{:02}.{:03}", ms / 60_000, ms / 1000 % 60, ms % 1000)
}

/// Survivants d'abord, dans l'ordre des emplacements, puis les tombés du dernier au premier. À la
/// fin chacun a sa place : c'est alors l'ordre des places.
fn ranking(hoppers: &[HopperView]) -> Vec<Row> {
    let mut rows: Vec<Row> = hoppers
        .iter()
        .enumerate()
        .map(|(slot, h)| Row {
            slot,
            place: h.place,
            time: if h.eliminated_at == 0 {
                String::new()
            } else {
                time_text(h.eliminated_at)
            },
        })
        .collect();
    rows.sort_by_key(|r| (r.place, r.slot));
    rows
}

/// Les textes de la manche. `hoppers` dans l'ordre des emplacements ; `local` : le joueur de cet
/// écran, `None` pour un simple spectateur ; `settled` : dernier pas qui ne changera plus.
///
/// Une prédiction peut éliminer un autre joueur à tort : le nombre de survivants, les places et le
/// gagnant ne comptent donc que les éliminations confirmées. Le temps du joueur de cet écran se fige
/// tout de suite : sa propre élimination ne change jamais.
pub fn hud(
    round: &HopRoundView,
    hoppers: &[HopperView],
    step: u32,
    local: Option<usize>,
    settled: u32,
) -> Hud {
    let over = round.over_at != 0 && round.over_at <= settled;
    let versus = hoppers.len() > 1;
    let sure: Vec<HopperView> = hoppers
        .iter()
        .map(|&h| match h.eliminated_at {
            // La place 1 d'un survivant arrive avec la fin.
            0 if over => h,
            at if at != 0 && at <= settled => h,
            _ => HopperView {
                eliminated_at: 0,
                place: 0,
            },
        })
        .collect();
    let left = sure.iter().filter(|h| h.eliminated_at == 0).count();
    let fallen_at = |hoppers: &[HopperView]| {
        local
            .and_then(|slot| hoppers.get(slot))
            .map_or(0, |h| h.eliminated_at)
    };
    let mine = fallen_at(hoppers);
    // La fin connue mais pas confirmée arrête déjà le temps.
    let now = match round.over_at {
        0 => step,
        over_at => step.min(over_at),
    };
    let clock = if mine != 0 {
        time_text(mine)
    } else if over || !versus {
        // Seul, le temps est le score : il court à la milliseconde.
        time_text(now)
    } else {
        clock_text(now)
    };
    let mut firsts = (0..sure.len()).filter(|&slot| sure[slot].place == 1);
    let (clock, banner) = match (over, versus) {
        (false, _) => (clock, Banner::None),
        (true, false) => (String::new(), Banner::Time(clock)),
        (true, true) => match (firsts.next(), firsts.next()) {
            (None, _) => (clock, Banner::None),
            (Some(slot), None) => (clock, Banner::Winner(slot)),
            (Some(_), Some(_)) => (clock, Banner::Draw),
        },
    };
    Hud {
        over,
        clock,
        // Pendant la clôture, quand les derniers sont tombés ensemble : rien plutôt que « 0 ».
        survivors: (versus && !over && left > 0).then_some(left as u8),
        // Comme au Last Stand : elle ne s'annonce que s'il reste plusieurs survivants.
        sudden_death: round.sudden_death && !over && left > 1,
        ranking: if versus && (over || fallen_at(&sure) != 0) {
            ranking(&sure)
        } else {
            Vec::new()
        },
        banner,
    }
}

// ---------------------------------------------------------------- sons

/// Le signal de glissade de Hop : l'accroupi sur place a aussi la pose `Slide`, sans bruit. (P) Il
/// ne part que si le joueur se déplace.
pub fn slide_signal(v: &PlayerView) -> u32 {
    if v.pos.x == v.prev_pos.x {
        0
    } else {
        crate::view::slide_signal(v)
    }
}

// ---------------------------------------------------------------- éclatement

/// Durée de l'éclatement, en pas (guide de style : « totalement disparu à 500 ms »).
pub const BURST_STEPS: u32 = 30;
/// Âge à partir duquel les morceaux s'effacent.
const BURST_FADE_FROM: f64 = 18.0;
const BURST_GRAVITY: f64 = 0.45;
/// (P) Vitesse de chaque morceau (px par pas, vers le haut négatif) et sa rotation (radians par
/// pas) : la tête, puis cou, torse, bras et jambes. Tous montent d'abord d'au moins 7 px par pas :
/// avec cette gravité, aucun ne repasse sous sa place de départ, donc sous le sol, avant la fin.
const BURST_PIECES: [(f64, f64, f64); 11] = [
    (0.8, -13.0, 0.0),
    (-1.8, -11.5, 0.25),
    (1.2, -9.0, -0.18),
    (-5.5, -10.0, -0.3),
    (-7.0, -8.0, 0.35),
    (5.0, -11.0, 0.28),
    (7.5, -8.5, -0.33),
    (-3.0, -8.0, 0.22),
    (-4.5, -7.0, -0.27),
    (3.5, -8.5, -0.24),
    (5.0, -7.0, 0.31),
];

/// L'éclatement d'un éliminé, parti de son corps là où le laser l'a pris ; `None` s'il est en jeu
/// ou une fois fini. `feet` : ses pieds affichés, lissage des corrections compris. Fonction du seul
/// état : un rollback qui annule l'élimination l'efface, un rollback qui la confirme ne le rejoue
/// pas.
pub fn burst(h: &HopperView, v: &PlayerView, feet: Px, step: u32, alpha: f64) -> Option<Burst> {
    if h.eliminated_at == 0 {
        return None;
    }
    let age = f64::from(step.checked_sub(h.eliminated_at)?) + alpha.clamp(0.0, 1.0);
    if age >= f64::from(BURST_STEPS) {
        return None;
    }
    // La pose du pas de la touche : le corps est figé depuis.
    let body = skeleton::skeleton(&skeleton::anim_of(v, h.eliminated_at));
    let limbs = body.arms.iter().map(|l| &l[..]);
    let limbs = limbs.chain(body.legs.iter().map(|l| &l[..3]));
    let mut segments = vec![body.neck, body.torso];
    segments.extend(limbs.flat_map(|l| l.windows(2).map(|w| [w[0], w[1]])));

    let fly = |point: Px, (vx, vy, _): (f64, f64, f64)| Px {
        x: feet.x + point.x + vx * age,
        y: feet.y + point.y + vy * age + 0.5 * BURST_GRAVITY * age * age,
    };
    let lines = segments
        .iter()
        .zip(&BURST_PIECES[1..])
        .map(|(&[a, b], &piece)| {
            let at = fly(
                Px {
                    x: (a.x + b.x) / 2.0,
                    y: (a.y + b.y) / 2.0,
                },
                piece,
            );
            let (sin, cos) = (piece.2 * age).sin_cos();
            let (hx, hy) = ((b.x - a.x) / 2.0, (b.y - a.y) / 2.0);
            let (x, y) = (hx * cos - hy * sin, hx * sin + hy * cos);
            [-1.0, 1.0].map(|end| Px {
                x: at.x + end * x,
                y: at.y + end * y,
            })
        })
        .collect();
    let fade = (age - BURST_FADE_FROM).max(0.0) / (f64::from(BURST_STEPS) - BURST_FADE_FROM);
    Some(Burst {
        head: fly(body.head, BURST_PIECES[0]),
        lines,
        alpha: 1.0 - fade,
    })
}

// ---------------------------------------------------------------- vers Godot

fn vector(p: Px) -> Vector2 {
    Vector2::new(p.x as f32, p.y as f32)
}

fn points(line: &[Px]) -> PackedVector2Array {
    line.iter().copied().map(vector).collect()
}

fn rect2(r: PxRect) -> Rect2 {
    Rect2::new(vector(r.pos), vector(r.size))
}

fn color([r, g, b]: [u8; 3]) -> Color {
    Color::from_rgba8(r, g, b, 255)
}

/// Le bord du disque, à lire une fois par partie.
pub fn disc_points(game: &Hop) -> PackedVector2Array {
    points(&disc(game.arena()))
}

/// La scène de la partie, pour `hop_draw.gd`.
pub fn scene_dict(game: &Hop, headings: &Headings, alpha: f64) -> VarDictionary {
    let beams: Vec<(Beam, BeamView)> = [Beam::Low, Beam::High]
        .into_iter()
        .filter_map(|b| game.beam_view(b).map(|v| (b, v)))
        .collect();
    scene_to_dict(&scene(
        game.arena(),
        &beams,
        headings,
        &game.round_view(),
        game.step(),
        alpha,
    ))
}

/// `floor`, `post`, `danger`, `danger_far` (moitié arrière) et `halves` : une entrée par
/// moitié de barre, avec `front`, `bars`, `shadow`, `plumb`, `trail` et `fill` (opacité).
pub fn scene_to_dict(s: &Scene) -> VarDictionary {
    let mut halves = Array::<VarDictionary>::new();
    for beam in &s.beams {
        for half in &beam.halves {
            let bars: VarArray = half.bars.iter().map(|b| points(b).to_variant()).collect();
            let mut d = VarDictionary::new();
            d.set("front", half.front);
            d.set("bars", &bars.to_variant());
            d.set("shadow", &points(&half.shadow).to_variant());
            d.set("plumb", &points(&half.plumb).to_variant());
            d.set("trail", &points(&half.trail).to_variant());
            d.set("fill", beam.fill.opacity());
            halves.push(&d);
        }
    }
    let mut d = VarDictionary::new();
    d.set("floor", rect2(s.floor));
    d.set("post", rect2(s.post));
    d.set("danger", color(ANNOUNCE_COLOR));
    // Même code que les membres éloignés du stickman : plus sombre, opaque.
    d.set("danger_far", color(skeleton::far_tint(ANNOUNCE_COLOR)));
    d.set("halves", &halves.to_variant());
    d
}

/// Les textes de la partie, pour `hop_hud.gd` :
/// `clock`, `survivors` (-1 : rien à dire), `sudden_death`, `ranking` (`slot`, `place`, `time`),
/// `over`, `winner` (-1 : aucun ou plusieurs), `draw`, `time` (temps tenu en solo) et `you` (-1
/// sans joueur local).
pub fn hud_to_dict(h: &Hud, local: Option<usize>) -> VarDictionary {
    let slot_or_none = |slot: Option<usize>| slot.map_or(-1, |s| s as i64);
    let (winner, time) = match &h.banner {
        Banner::Winner(slot) => (Some(*slot), ""),
        Banner::Time(time) => (None, time.as_str()),
        Banner::None | Banner::Draw => (None, ""),
    };
    let mut ranking = Array::<VarDictionary>::new();
    for row in &h.ranking {
        let mut line = VarDictionary::new();
        line.set("slot", row.slot as i64);
        line.set("place", i64::from(row.place));
        line.set("time", &GString::from(&row.time).to_variant());
        ranking.push(&line);
    }
    let mut d = VarDictionary::new();
    d.set("clock", &GString::from(&h.clock).to_variant());
    d.set("survivors", h.survivors.map_or(-1, i64::from));
    d.set("sudden_death", h.sudden_death);
    d.set("ranking", &ranking.to_variant());
    d.set("over", h.over);
    d.set("winner", slot_or_none(winner));
    d.set("draw", h.banner == Banner::Draw);
    d.set("time", &GString::from(time).to_variant());
    d.set("you", slot_or_none(local));
    d
}

#[cfg(test)]
mod tests;
