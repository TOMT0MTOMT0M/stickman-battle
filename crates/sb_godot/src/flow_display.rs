//! Pont de Flow : la classe `FlowDisplay`, lue par `godot/flow.gd`. Godot ne décide rien : la
//! boucle est dans `parkour_host.rs`, les textes et les formes dans `parkour_display.rs`.
//!
//! Elle répond aussi aux appels que le menu fait à une partie (`online_status`, `can_pause`,
//! `set_menu_open`, `failure_message`, `write_report_on_exit`).

use std::path::Path;

use godot::prelude::*;
use sb_sim::{
    Button, Course, CourseId, Direction, Facing, Horizontal, MiniGame, ParkourSolo, PlayerView,
    Pose, SLIDE_HEIGHT, SoloPhase, StepInput, Vertical,
};

use crate::anim_kit::{self, Animator, Kit};
use crate::display::burst_to_dict;
use crate::input_reader::InputReader;
use crate::parkour_display;
use crate::parkour_ghost::{GHOST_OPACITY, GhostPose, RecordGhost};
use crate::parkour_host::FlowHost;
use crate::parkour_splits;
use crate::sabre_display;
use crate::skeleton::{self, Skeleton};
use crate::view::{self, Px, PxRect};

/// Repères des sons de mouvement de l'essai affiché (ADR 0006).
#[derive(Clone, Copy, Default)]
struct Marks {
    refusal: u32,
    signals: [u32; SIGNALS],
}

const SIGNALS: usize = 7;

/// Les parcours proposés à l'écran Solo, dans cet ordre ; le premier est choisi au départ (P). Le
/// parcours de test n'y est pas : `--flow` et F9 l'ouvrent.
const PLAYABLE: [CourseId; 3] = [CourseId::One, CourseId::Two, CourseId::Three];

/// Les sons de mouvement, sous les noms de `main.gd` et `game_sounds.gd`.
fn signals(v: &PlayerView, step: u32) -> [(&'static str, u32); SIGNALS] {
    [
        ("saut", view::jump_signal(v)),
        ("atterrissage", view::landing_signal(v)),
        ("dash", view::dash_signal(v)),
        ("double_saut", view::double_jump_signal(v)),
        ("saut_mural", view::wall_jump_signal(v)),
        ("glissade", view::slide_signal(v)),
        ("pas", view::footstep_signal(v, step)),
    ]
}

#[derive(GodotClass)]
#[class(init, base = RefCounted)]
struct FlowDisplay {
    /// Sans partie tant que `start` n'a pas réussi.
    host: Option<FlowHost>,
    test_input: Option<StepInput>,
    animator: Animator,
    anim_clock: f64,
    ghost_pose: GhostPose,
    marks: Marks,
    /// Essai vu au dernier `update` : un essai neuf remet poses et repères à zéro.
    seen_attempt: u32,
    base: Base<RefCounted>,
}

#[godot_api]
impl FlowDisplay {
    /// Numéro du parcours des tests, celui de `--flow` et de F9.
    #[func]
    fn test_course() -> i64 {
        CourseId::Test as i64
    }

    /// Numéros des parcours proposés à l'écran Solo, au moins un.
    #[func]
    fn playable_courses() -> PackedInt32Array {
        let numbers: Vec<i32> = PLAYABLE.iter().map(|&course| course as i32).collect();
        PackedInt32Array::from(numbers.as_slice())
    }

    /// Nouvelle session sur le parcours `course`, compte à rebours compris. Faux : parcours
    /// inconnu, rien ne change. `record_dir` : le dossier du record local ; vide, ni lu ni écrit.
    #[func]
    fn start(&mut self, course: i64, record_dir: GString) -> bool {
        let Some(id) = u8::try_from(course).ok().and_then(CourseId::from_number) else {
            return false;
        };
        // La session d'avant écrit d'abord : la nouvelle lit alors le fichier à jour.
        self.close_host();
        let dir = record_dir.to_string();
        let host = if dir.is_empty() {
            FlowHost::new(id)
        } else {
            FlowHost::with_records(id, Path::new(&dir))
        };
        if let Some(detail) = host.record_detail() {
            godot_print!("sb_godot: {detail}");
        }
        if let Some(why) = ghost_problem(&host) {
            godot_print!("sb_godot: {why}");
        }
        self.host = Some(host);
        self.animator = Animator::default();
        self.ghost_pose.reset();
        self.marks = Marks::default();
        self.seen_attempt = 0;
        true
    }

    /// Une image de `delta` secondes. Faux quand il n'y a plus de partie (panique).
    #[func]
    fn update(&mut self, delta: f64, reader: Option<Gd<InputReader>>) -> bool {
        let mut reader = reader;
        let Some(host) = self.host.as_mut() else {
            return false;
        };
        let test_input = &mut self.test_input;
        let was_new_record = host.new_record();
        let detail = host.record_detail().map(str::to_owned);
        let ghost_was = ghost_problem(host);
        let result = host.run_frame(delta, || match test_input {
            Some(input) => {
                let out = *input;
                input.jump.pressed = false;
                input.defense.pressed = false;
                out
            }
            None => reader
                .as_mut()
                .map_or(StepInput::default(), |r| r.bind_mut().take_step_input()),
        });
        // Le détail d'un record refusé ou non écrit, une fois, à l'arrivée.
        if (host.record_detail() != detail.as_deref() || host.new_record() != was_new_record)
            && let Some(detail) = host.record_detail()
        {
            godot_print!("sb_godot: {detail}");
        }
        // Pourquoi il n'y a pas de fantôme, une fois : rien à l'écran (P).
        let ghost_now = ghost_problem(host);
        if ghost_now != ghost_was
            && let Some(why) = ghost_now
        {
            godot_print!("sb_godot: {why}");
        }
        let paused = host.is_paused();
        let attempt = host.attempts();
        match result {
            Ok(_) => {
                if attempt != self.seen_attempt {
                    self.seen_attempt = attempt;
                    self.animator = Animator::default();
                    self.ghost_pose.reset();
                    self.marks = Marks::default();
                }
                if !paused {
                    self.advance_animator(delta);
                }
                true
            }
            Err(error) => {
                godot_error!("sb_godot: the simulation panicked, the game is stopped: {error:?}");
                false
            }
        }
    }

    #[func]
    fn request_restart(&mut self) {
        if let Some(host) = self.host.as_mut() {
            host.request_restart();
        }
    }

    #[func]
    fn set_menu_open(&mut self, open: bool) {
        if let Some(host) = self.host.as_mut() {
            host.set_menu_open(open);
        }
    }

    #[func]
    fn can_pause(&self) -> bool {
        true
    }

    #[func]
    fn is_paused(&self) -> bool {
        self.host.as_ref().is_some_and(FlowHost::is_paused)
    }

    #[func]
    fn online_status(&self) -> GString {
        GString::from("offline")
    }

    #[func]
    fn failure_message(&self) -> GString {
        GString::from(self.host.as_ref().and_then(FlowHost::failure).unwrap_or(""))
    }

    /// Aucun relevé en solo.
    #[func]
    fn write_report_on_exit(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        d.set("ok", false);
        d.set("message", &GString::new().to_variant());
        d
    }

    /// « countdown », « running », « finished », « restarting » ou « ready », vide sans partie.
    #[func]
    fn phase_name(&self) -> GString {
        GString::from(match self.solo().map(ParkourSolo::phase) {
            Some(SoloPhase::Countdown { .. }) => "countdown",
            Some(SoloPhase::Running) => "running",
            Some(SoloPhase::Finished) => "finished",
            Some(SoloPhase::Restarting { .. }) => "restarting",
            Some(SoloPhase::Ready) => "ready",
            None => "",
        })
    }

    /// Pas chronométrés de l'essai.
    #[func]
    fn step_count(&self) -> i64 {
        self.solo().map_or(0, |s| i64::from(s.game().step()))
    }

    #[func]
    fn attempt_count(&self) -> i64 {
        self.host.as_ref().map_or(0, |h| i64::from(h.attempts()))
    }

    /// Temps de passage de l'essai, les points franchis seulement.
    #[func]
    fn splits_ms(&self) -> PackedInt32Array {
        self.solo().map_or(PackedInt32Array::new(), |s| {
            PackedInt32Array::from(parkour_display::passed_splits(&s.game().run_view()))
        })
    }

    /// Valeurs du HUD : `clock`, `countdown`, `final_time` (textes), `finished`, et à l'arrivée
    /// `new_record`, `beaten_time` (le temps que ce nouveau record bat, vide pour un premier) et
    /// `record_time` (vide pour un nouveau record : le temps n'est écrit qu'une fois). `notice` : clé de catalogue d'un message sur le record. Vide sans partie.
    #[func]
    fn hud(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let (Some(host), Some(solo)) = (self.host.as_ref(), self.solo()) else {
            return d;
        };
        let hud = parkour_display::hud(solo.phase(), &solo.game().run_view());
        let new_record = hud.finished && host.new_record();
        let record_time = match host.record() {
            Some(record) if hud.finished && !new_record => {
                parkour_display::time_text(record.time_ms)
            }
            _ => String::new(),
        };
        let beaten_time = host
            .beaten_ms()
            .map_or_else(String::new, parkour_display::time_text);
        for (key, text) in [
            ("clock", hud.clock.as_str()),
            ("countdown", &hud.countdown),
            ("final_time", &hud.final_time),
            ("record_time", &record_time),
            ("beaten_time", &beaten_time),
            ("notice", host.record_notice_key().unwrap_or("")),
        ] {
            d.set(key, &GString::from(text).to_variant());
        }
        d.set("finished", hud.finished);
        d.set("new_record", new_record);
        d
    }

    /// Écart et médailles, pour `parkour_splits_hud.gd` : `gap` (texte, vide : rien),
    /// `gap_behind`, `medals` (liste de `key`, `time`, `reached`). Vide sans partie.
    #[func]
    fn splits_hud(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(host) = self.host.as_ref() else {
            return d;
        };
        let gap = host.gap();
        let text = gap.as_ref().map_or("", |gap| gap.text.as_str());
        d.set("gap", &GString::from(text).to_variant());
        d.set("gap_behind", gap.as_ref().is_some_and(|gap| gap.behind));
        // Aucun parcours n'a encore de temps du créateur : la liste est vide.
        let record_ms = host.record().map(|record| record.time_ms);
        let medals: VarArray = parkour_splits::medal_rows(None, record_ms)
            .iter()
            .map(|row| medal_to_dict(row).to_variant())
            .collect();
        d.set("medals", &medals.to_variant());
        d
    }

    /// Mort dans les piques, affichée jusqu'au retour au départ : le stickman n'est plus dessiné.
    #[func]
    fn player_spiked(&self) -> bool {
        self.host
            .as_ref()
            .is_some_and(|host| host.spike_death_age().is_some())
    }

    /// Éclatement en traits d'une mort dans les piques, même dictionnaire que
    /// `SimDisplay.player_burst`. Vide hors de ce cas.
    #[func]
    fn player_burst(&self) -> VarDictionary {
        let (Some(age), Some(v)) = (
            self.host.as_ref().and_then(FlowHost::spike_death_age),
            self.view(),
        ) else {
            return VarDictionary::new();
        };
        parkour_display::death_burst(age, self.shown_feet(&v), v.facing == Facing::Right)
            .map_or_else(VarDictionary::new, |b| burst_to_dict(&b))
    }

    #[func]
    fn frame_px(&self) -> Rect2 {
        self.course()
            .map_or(Rect2::default(), |c| rect2(view::rect_to_px(c.arena.frame)))
    }

    #[func]
    fn solids_px(&self) -> Array<Rect2> {
        let mut out = Array::new();
        if let Some(course) = self.course() {
            for solid in course.arena.solids {
                out.push(rect2(view::rect_to_px(*solid)));
            }
        }
        out
    }

    /// Un triangle par pointe de piques.
    #[func]
    fn spike_teeth_px(&self) -> Array<PackedVector2Array> {
        let mut out = Array::new();
        if let Some(course) = self.course() {
            for spikes in course.spikes {
                for tooth in
                    parkour_display::spike_teeth(view::rect_to_px(spikes.zone), spikes.side)
                {
                    out.push(&polyline(&tooth, Px { x: 0.0, y: 0.0 }));
                }
            }
        }
        out
    }

    /// Haut et bas de la ligne d'arrivée.
    #[func]
    fn finish_line_px(&self) -> PackedVector2Array {
        self.course().map_or(PackedVector2Array::new(), |c| {
            let at = |y| {
                Vector2::new(
                    view::units_to_px(c.finish.x) as f32,
                    view::units_to_px(y) as f32,
                )
            };
            PackedVector2Array::from([at(c.finish.top), at(c.finish.bottom)].as_slice())
        })
    }

    #[func]
    fn spike_color() -> Color {
        rgb(parkour_display::SPIKE_COLOR)
    }

    #[func]
    fn finish_color() -> Color {
        rgb(parkour_display::FINISH_COLOR)
    }

    /// Centre de la caméra pour une zone visible de `visible` px de simulation.
    #[func]
    fn camera_center_px(&self, visible: Vector2) -> Vector2 {
        let (Some(course), Some(v)) = (self.course(), self.view()) else {
            return Vector2::ZERO;
        };
        vector(parkour_display::follow_camera(
            self.shown_feet(&v),
            view::units_to_px(v.body_size.y),
            view::rect_to_px(course.arena.frame),
            Px {
                x: f64::from(visible.x),
                y: f64::from(visible.y),
            },
        ))
    }

    /// Milieu des pieds affiché (interpolé), en px de simulation.
    #[func]
    fn player_feet_px(&self) -> Vector2 {
        self.view()
            .map_or(Vector2::ZERO, |v| vector(self.shown_feet(&v)))
    }

    /// Le stickman à la position affichée, même dictionnaire que `SimDisplay.player_skeleton`.
    #[func]
    fn player_skeleton(&self) -> VarDictionary {
        let (Some(v), Some(solo)) = (self.view(), self.solo()) else {
            return VarDictionary::new();
        };
        let step = solo.game().step();
        let feet = self.shown_feet(&v);
        let (sk, _) = anim_kit::compose_in(
            Kit::default(),
            self.animator.shown().copied(),
            None,
            &skeleton::anim_of(&v, step),
            None,
            sabre_display::airborne(v.pose),
            step,
            true,
        );
        skeleton_to_dict(&sk, feet)
    }

    /// Le fantôme du record, même dictionnaire que `player_skeleton` ; vide : rien à dessiner.
    #[func]
    fn ghost_skeleton(&self) -> VarDictionary {
        let Some(host) = self.host.as_ref() else {
            return VarDictionary::new();
        };
        let Some((ghost, v)) = host.ghost().and_then(|ghost| Some((ghost, ghost.view()?))) else {
            return VarDictionary::new();
        };
        skeleton_to_dict(
            &self.ghost_pose.skeleton(&v, ghost.step()),
            view::interpolated_pos(&v, host.alpha()),
        )
    }

    #[func]
    fn ghost_opacity() -> f64 {
        GHOST_OPACITY
    }

    /// Poussière de la glissade murale (x, y, rayon), comme au bac à sable.
    #[func]
    fn player_wall_dust(&self) -> PackedVector3Array {
        let (Some(v), Some(solo)) = (self.view(), self.solo()) else {
            return PackedVector3Array::new();
        };
        let feet = self.shown_feet(&v);
        let anim = skeleton::anim_of(&v, solo.game().step());
        let alpha = self.host.as_ref().map_or(0.0, FlowHost::alpha);
        let puffs: Vec<Vector3> = skeleton::wall_dust(&anim, alpha)
            .iter()
            .map(|(q, r)| Vector3::new((q.x + feet.x) as f32, (q.y + feet.y) as f32, *r as f32))
            .collect();
        PackedVector3Array::from(puffs.as_slice())
    }

    #[func]
    fn player_recharge_bar_px(&self) -> PackedVector2Array {
        self.view().map_or(PackedVector2Array::new(), |v| {
            let [a, b] = skeleton::recharge_bar(self.shown_feet(&v));
            PackedVector2Array::from([vector(a), vector(b)].as_slice())
        })
    }

    #[func]
    fn player_recharge_fill(&self) -> f64 {
        self.view()
            .map_or(1.0, |v| skeleton::recharge_fill(v.dash_cooldown))
    }

    #[func]
    fn player_dash_flash_gray(&self) -> bool {
        let (Some(v), Some(solo)) = (self.view(), self.solo()) else {
            return false;
        };
        view::dash_flash_gray(solo.game().step(), v.dash_refused_at, v.dash_early_at)
    }

    /// Les sons à jouer à cette image, chacun une seule fois par événement.
    #[func]
    fn take_sounds(&mut self) -> PackedStringArray {
        let mut out = PackedStringArray::new();
        let Some(solo) = self.host.as_ref().and_then(FlowHost::solo) else {
            return out;
        };
        let v = solo.player_view();
        if view::refusal_sound_due(&mut self.marks.refusal, v.dash_refused_at) {
            out.push("refus");
        }
        let found = signals(&v, solo.game().step());
        for ((name, number), mark) in found.into_iter().zip(&mut self.marks.signals) {
            if view::refusal_sound_due(mark, number) {
                out.push(name);
            }
        }
        out
    }

    /// RÉSERVÉ AUX TESTS : entrée imposée à la place du lecteur, comme
    /// `SimDisplay.test_set_input` (0 relâché, 1 tenu, 2 tenu avec un appui).
    #[func]
    fn test_set_input(&mut self, h: i64, v: i64, jump: i64, defense: i64) {
        let button = |mode: i64| Button {
            pressed: mode == 2,
            held: mode >= 1,
        };
        self.test_input = Some(StepInput {
            direction: Direction {
                horizontal: match h.signum() {
                    -1 => Horizontal::Left,
                    1 => Horizontal::Right,
                    _ => Horizontal::None,
                },
                vertical: match v.signum() {
                    -1 => Vertical::Up,
                    1 => Vertical::Down,
                    _ => Vertical::None,
                },
            },
            jump: button(jump),
            action: Button::default(),
            defense: button(defense),
            parry: Button::default(),
        });
    }

    /// RÉSERVÉ AUX TESTS : ce que lit le pilote des routes (`godot/tests/flow_route.gd`), au pas
    /// près, avec les mêmes règles que `crates/sb_sim/tests/parkour/route.rs`. Les pieds sont en
    /// unités de la simulation. Vide sans partie.
    #[func]
    fn test_player_state(&self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(v) = self.view() else {
            return d;
        };
        let ground = match v.pose {
            Pose::Idle | Pose::Run | Pose::Land => true,
            Pose::Slide => v.body_size.y == SLIDE_HEIGHT,
            _ => false,
        };
        d.set("x", i64::from(v.pos.x));
        d.set("y", i64::from(v.pos.y));
        d.set("ground", ground);
        d.set("falling", v.vel.y > 0);
        d.set("wall", v.pose == Pose::WallSlide);
        d.set("ceiling", v.pose == Pose::Ceiling);
        d.set("ready", v.dash_cooldown == 0);
        d
    }

    #[func]
    fn debug_provoke_panic(&mut self) {
        if let Some(host) = self.host.as_mut() {
            host.provoke_panic();
        }
    }
}

/// Retour au menu ou fermeture du jeu : ce qui n'a pas pu être écrit se dit dans la console.
impl Drop for FlowDisplay {
    fn drop(&mut self) {
        self.close_host();
    }
}

impl FlowDisplay {
    fn close_host(&mut self) {
        if let Some(why) = self.host.as_mut().and_then(FlowHost::close) {
            godot_print!("sb_godot: {why}");
        }
    }

    fn solo(&self) -> Option<&ParkourSolo> {
        self.host.as_ref()?.solo()
    }

    fn course(&self) -> Option<&'static Course> {
        Some(self.solo()?.game().course())
    }

    fn view(&self) -> Option<PlayerView> {
        Some(self.solo()?.player_view())
    }

    fn shown_feet(&self, v: &PlayerView) -> Px {
        view::interpolated_pos(v, self.host.as_ref().map_or(0.0, FlowHost::alpha))
    }

    fn advance_animator(&mut self, delta: f64) {
        let Some(solo) = self.host.as_ref().and_then(FlowHost::solo) else {
            return;
        };
        let v = solo.player_view();
        let step = solo.game().step();
        self.anim_clock += anim_kit::clock_advance(delta);
        self.animator.set_wide(true);
        self.animator.advance(
            self.anim_clock,
            Kit::default(),
            &skeleton::anim_of(&v, step),
            step,
            view::interpolated_pos(&v, 1.0),
        );
        if let Some(ghost) = self.host.as_ref().and_then(FlowHost::ghost)
            && let Some(v) = ghost.view()
        {
            self.ghost_pose.advance(&v, ghost.step(), delta);
        }
    }
}

fn ghost_problem(host: &FlowHost) -> Option<String> {
    let why = host.ghost().and_then(RecordGhost::problem)?;
    Some(format!("pas de fantôme : {why}"))
}

fn medal_to_dict(row: &parkour_splits::MedalRow) -> VarDictionary {
    let mut d = VarDictionary::new();
    d.set("key", &GString::from(row.key).to_variant());
    d.set("time", &GString::from(row.time.as_str()).to_variant());
    d.set("reached", row.reached);
    d
}

/// Un corps aux pieds `feet`, tel que `stickman_draw.gd` le lit.
fn skeleton_to_dict(sk: &Skeleton, feet: Px) -> VarDictionary {
    let list = |lines: [&[Px]; 2]| -> VarArray {
        lines
            .iter()
            .map(|l| polyline(l, feet).to_variant())
            .collect()
    };
    let mut d = VarDictionary::new();
    d.set(
        "head",
        vector(Px {
            x: sk.head.x + feet.x,
            y: sk.head.y + feet.y,
        }),
    );
    d.set("head_radius", skeleton::HEAD_RADIUS);
    d.set("stroke", skeleton::STROKE);
    d.set("far", &list([&sk.arms[0], &sk.legs[0]]).to_variant());
    d.set("body", &list([&sk.neck, &sk.torso]).to_variant());
    d.set("near", &list([&sk.legs[1], &sk.arms[1]]).to_variant());
    d
}

fn vector(p: Px) -> Vector2 {
    Vector2::new(p.x as f32, p.y as f32)
}

fn rect2(r: PxRect) -> Rect2 {
    Rect2::new(vector(r.pos), vector(r.size))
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
