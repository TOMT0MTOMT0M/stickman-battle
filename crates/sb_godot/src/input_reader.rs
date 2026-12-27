//! Lecteur d'entrées côté Godot (tâche 10) : traduit les événements d'entrée en appels à
//! `InputAccumulator`, sans décider de rien. Toute la logique est dans `input.rs`.
//! Le branchement dans la scène principale et la boucle à 60 pas viennent à la tâche 11.
//!
//! # Table des touches (ADR 0020)
//!
//! `set_bindings(keyboard: Dictionary, gamepad: Dictionary) -> bool` et
//! `set_dead_zone(percent: int)`. Clés et valeurs sont des `String` (ou `StringName`).
//!
//! Table par défaut, celle d'un lecteur sans aucun appel :
//!
//! | Action | `keyboard` | | `gamepad` | |
//! |---|---|---|---|---|
//! | `left` | `"key:65"` | A (Q en AZERTY) | par `move` | |
//! | `right` | `"key:68"` | D | par `move` | |
//! | `up` | `"key:87"` | W (Z en AZERTY) | par `move` | |
//! | `down` | `"key:83"` | S | par `move` | |
//! | `jump` | `"key:32"` | Espace | `"button:0"` | A |
//! | `action` | `"mouse:1"` | clic gauche | `"button:2"` | X |
//! | `defense` | `"key:4194325"` | les deux Maj | `"axis:5"` | gâchette droite |
//! | `parry` | `"mouse:2"` | clic droit | `"button:1"` | B |
//! | `move` | | | `"left_stick"` | ou `"dpad"` |
//!
//! Valeurs acceptées :
//! - clavier : `"key:N"`, code physique de Godot, `0 < N < KEY_UNKNOWN` ; `"mouse:N"`, N parmi
//!   1, 2, 3, 8, 9 (pas la molette) ;
//! - manette : `"button:N"`, `0 <= N <= 20` sauf la croix (11 à 14) ; `"axis:4"` ou `"axis:5"`,
//!   les gâchettes ; `move` vaut `"left_stick"` ou `"dpad"`.
//!
//! Il faut les huit actions dans `keyboard`, et `jump`, `action`, `defense`, `parry` et `move`
//! dans `gamepad`. `pause` et `restart` peuvent y être : Godot les lit, le pont les passe sans les
//! contrôler. Toute autre clé, une valeur hors format ou une liaison en double sur un même
//! périphérique refuse les deux tables en bloc (`false`), et rien ne change. Les touches réservées
//! (F1 à F12, Échap, Start...) sont l'affaire de Godot.
//!
//! Une table acceptée relâche tout, même identique à la précédente : ne la pousser qu'au
//! démarrage et quand elle change. `set_dead_zone` ramène la valeur entre 10 et 60 (25 par
//! défaut) et ne relâche que si elle change.

use godot::classes::notify::NodeNotification;
use godot::classes::{
    Input, InputEvent, InputEventJoypadButton, InputEventJoypadMotion, InputEventKey,
    InputEventMouseButton, Node,
};
use godot::global::JoyAxis;
use godot::obj::EngineEnum;
use godot::prelude::*;
use sb_sim::{Horizontal, StepInput, Vertical};

use crate::input::{Bindings, InputAccumulator, PadAxis, PadButton, TRIGGER_THRESHOLD};

/// Manettes examinées à la reprise (Godot les numérote de 0 à 7).
const PAD_COUNT: i32 = 8;

/// Lit clavier, souris et manette ; `take_step` rend les entrées du prochain pas.
#[derive(GodotClass)]
#[class(base = Node)]
pub struct InputReader {
    acc: InputAccumulator,
    /// Faux entre la perte du focus et son retour : tous les événements sont alors ignorés
    /// (Godot continue de lire les manettes en arrière-plan).
    focused: bool,
    /// Vrai tant qu'un écran de menu est ouvert (ADR 0018, point 4) : même effet que la perte du
    /// focus, mais distinct de `focused` (un retour du focus de la fenêtre ne le lève pas). Jamais
    /// vrai si `set_suspended` n'est pas appelé.
    suspended: bool,
    /// Vrai du retour du focus à la fin de l'image : un clic qui arrive là est celui qui a ramené
    /// le joueur dans la fenêtre (Windows active la fenêtre, puis lui donne le clic). Il ne compte
    /// pas en jeu ; les menus, eux, le reçoivent comme les autres.
    just_focused: bool,
    base: Base<Node>,
}

#[godot_api]
impl INode for InputReader {
    fn init(base: Base<Node>) -> Self {
        Self {
            acc: InputAccumulator::default(),
            focused: true,
            suspended: false,
            just_focused: false,
            base,
        }
    }

    fn ready(&mut self) {
        // Lancé en arrière-plan, le jeu ne reçoit pas de perte de focus : on lit l'état réel.
        self.focused = self
            .base()
            .get_window()
            .is_none_or(|window| window.has_focus());
        let input = Input::singleton();
        input.signals().joy_connection_changed().connect_other(
            &self.to_gd(),
            |this, device, connected| {
                if !connected {
                    this.acc
                        .pad_disconnected(i32::try_from(device).unwrap_or(i32::MAX));
                }
            },
        );
    }

    fn input(&mut self, event: Gd<InputEvent>) {
        if reads(self.focused, self.suspended) {
            self.handle_event(event);
        }
    }

    /// Le stick est appliqué une fois par image, après tous ses événements.
    fn process(&mut self, _delta: f64) {
        self.just_focused = false;
        self.acc.apply_stick();
    }

    fn on_notification(&mut self, what: NodeNotification) {
        match what {
            // Perte du focus de l'application ou de la fenêtre : tout est relâché, et plus rien
            // n'est lu avant son retour.
            NodeNotification::APPLICATION_FOCUS_OUT | NodeNotification::WM_WINDOW_FOCUS_OUT => {
                self.focused = false;
                self.acc.release_all();
            }
            NodeNotification::APPLICATION_FOCUS_IN | NodeNotification::WM_WINDOW_FOCUS_IN => {
                self.just_focused |= !self.focused;
                let resuming = !self.focused && !self.suspended;
                self.focused = true;
                if resuming {
                    self.latch_held_triggers();
                }
            }
            _ => {}
        }
    }
}

/// Les événements ne sont lus que fenêtre au premier plan et lecteur non suspendu.
fn reads(focused: bool, suspended: bool) -> bool {
    focused && !suspended
}

/// Suspend ou reprend la lecture. Suspendre relâche tout, appuis en attente compris (la règle de
/// la perte du focus) : une touche tenue pendant la suspension demande un nouvel appui après.
fn set_suspension(acc: &mut InputAccumulator, flag: &mut bool, suspended: bool) {
    *flag = suspended;
    if suspended {
        acc.release_all();
    }
}

impl InputReader {
    /// À la reprise (menu fermé, fenêtre revenue), les gâchettes encore tirées sont retenues : leur
    /// prochain frémissement n'est pas un appui. Lu dans `Input`, que ni la suspension ni la perte
    /// du focus n'arrêtent. Les boutons et les touches n'en ont pas besoin : tenus, ils n'envoient
    /// rien, ou des répétitions que `handle_key` ignore.
    fn latch_held_triggers(&mut self) {
        // Rien n'a été lu pendant la pause : ce qui était retenu avant a pu être relâché.
        self.acc.release_all();
        let input = Input::singleton();
        for device in 0..PAD_COUNT {
            for (joy_axis, axis) in [
                (JoyAxis::TRIGGER_LEFT, PadAxis::LeftTrigger),
                (JoyAxis::TRIGGER_RIGHT, PadAxis::Trigger),
            ] {
                if input.get_joy_axis(device, joy_axis) > TRIGGER_THRESHOLD {
                    self.acc.latch_trigger(device, axis);
                }
            }
        }
    }

    fn handle_event(&mut self, event: Gd<InputEvent>) {
        let event = match event.try_cast::<InputEventKey>() {
            Ok(key) => return self.handle_key(&key),
            Err(event) => event,
        };
        let event = match event.try_cast::<InputEventMouseButton>() {
            Ok(mouse) => return self.handle_mouse(&mouse),
            Err(event) => event,
        };
        let event = match event.try_cast::<InputEventJoypadButton>() {
            Ok(button) => return self.handle_pad_button(&button),
            Err(event) => event,
        };
        if let Ok(motion) = event.try_cast::<InputEventJoypadMotion>() {
            self.handle_pad_axis(&motion);
        }
    }

    /// Par position physique : la lettre gravée ne compte pas.
    /// Les deux Maj comptent pour une seule touche : quand elles sont tenues ensemble, Windows
    /// peut ne signaler que le second relâchement, et une liaison par côté resterait enfoncée.
    fn handle_key(&mut self, key: &Gd<InputEventKey>) {
        if key.is_echo() {
            return;
        }
        self.acc
            .key(key.get_physical_keycode().ord(), key.is_pressed());
    }

    fn handle_mouse(&mut self, mouse: &Gd<InputEventMouseButton>) {
        if self.just_focused && mouse.is_pressed() {
            return;
        }
        self.acc
            .mouse(mouse.get_button_index().ord(), mouse.is_pressed());
    }

    fn handle_pad_button(&mut self, button: &Gd<InputEventJoypadButton>) {
        self.acc.pad_button(
            button.get_device(),
            PadButton(button.get_button_index().ord()),
            button.is_pressed(),
        );
    }

    /// Stick gauche (deux axes) et gâchettes (un axe chacune, vue comme un bouton).
    fn handle_pad_axis(&mut self, motion: &Gd<InputEventJoypadMotion>) {
        let axis = match motion.get_axis() {
            JoyAxis::LEFT_X => PadAxis::StickX,
            JoyAxis::LEFT_Y => PadAxis::StickY,
            JoyAxis::TRIGGER_LEFT => PadAxis::LeftTrigger,
            JoyAxis::TRIGGER_RIGHT => PadAxis::Trigger,
            _ => return,
        };
        self.acc
            .pad_axis(motion.get_device(), axis, motion.get_axis_value());
    }

    /// Entrées du prochain pas. Utilisée par la boucle de la tâche 11.
    pub fn take_step_input(&mut self) -> StepInput {
        self.acc.take_step()
    }
}

/// Les paires d'un dictionnaire ; `None` si une clé ou une valeur n'est pas un texte.
fn text_entries(table: &VarDictionary) -> Option<Vec<(String, String)>> {
    let text = |v: Variant| {
        v.try_to::<GString>()
            .map(|s| s.to_string())
            .or_else(|_| v.try_to::<StringName>().map(|s| s.to_string()))
            .ok()
    };
    table
        .iter_shared()
        .map(|(k, v)| Some((text(k)?, text(v)?)))
        .collect()
}

fn borrowed(entries: &[(String, String)]) -> Vec<(&str, &str)> {
    entries
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect()
}

#[godot_api]
impl InputReader {
    /// Remplace la table des touches (format en tête de fichier) et relâche tout. Faux : table
    /// refusée en bloc, l'ancienne reste et rien n'est relâché.
    #[func]
    fn set_bindings(&mut self, keyboard: VarDictionary, gamepad: VarDictionary) -> bool {
        let parsed = text_entries(&keyboard)
            .zip(text_entries(&gamepad))
            .and_then(|(k, g)| Bindings::parse(&borrowed(&k), &borrowed(&g)));
        match parsed {
            Some(bindings) => {
                self.acc.set_bindings(bindings);
                true
            }
            None => false,
        }
    }

    /// Zone morte du stick en pour cent, ramenée entre 10 et 60.
    #[func]
    fn set_dead_zone(&mut self, percent: i64) {
        self.acc.set_dead_zone(percent);
    }

    /// Suspend (vrai) ou reprend (faux) la lecture des entrées : appelé par le menu seulement,
    /// tant qu'un écran est ouvert (ADR 0018, point 4).
    #[func]
    fn set_suspended(&mut self, suspended: bool) {
        let resuming = self.suspended && !suspended && self.focused;
        set_suspension(&mut self.acc, &mut self.suspended, suspended);
        if resuming {
            self.latch_held_triggers();
        }
    }

    /// Vue lisible du prochain pas, pour les scripts de test. `h` : -1 gauche, 1 droite ;
    /// `v` : -1 haut, 1 bas ; `<bouton>_pressed` et `<bouton>_held` en booléens.
    #[func]
    fn take_step(&mut self) -> VarDictionary {
        let step = self.take_step_input();
        let h = match step.direction.horizontal {
            Horizontal::None => 0,
            Horizontal::Left => -1,
            Horizontal::Right => 1,
        };
        let v = match step.direction.vertical {
            Vertical::None => 0,
            Vertical::Up => -1,
            Vertical::Down => 1,
        };
        let mut out = VarDictionary::new();
        out.set("h", h);
        out.set("v", v);
        for (name, button) in [
            ("jump", step.jump),
            ("action", step.action),
            ("defense", step.defense),
            ("parry", step.parry),
        ] {
            out.set(format!("{name}_pressed"), button.pressed);
            out.set(format!("{name}_held"), button.held);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Control, binding, key};
    use godot::global::{JoyButton, Key, MouseButton};

    #[test]
    fn the_numbers_of_the_table_are_those_of_godot() {
        for (ours, godot) in [
            (key::A, Key::A),
            (key::D, Key::D),
            (key::W, Key::W),
            (key::S, Key::S),
            (key::SPACE, Key::SPACE),
            (key::SHIFT, Key::SHIFT),
            (key::UNKNOWN, Key::UNKNOWN),
        ] {
            assert_eq!(ours, godot.ord());
        }
        assert_eq!(MouseButton::LEFT.ord(), 1);
        assert_eq!(MouseButton::RIGHT.ord(), 2);
        assert_eq!(MouseButton::XBUTTON2.ord(), 9);
        assert_eq!(PadButton::A.0, JoyButton::A.ord());
        assert_eq!(PadButton::B.0, JoyButton::B.ord());
        assert_eq!(PadButton::X.0, JoyButton::X.ord());
        assert_eq!(JoyButton::DPAD_UP.ord(), 11);
        assert_eq!(JoyButton::DPAD_RIGHT.ord(), 14);
        assert_eq!(JoyAxis::TRIGGER_LEFT.ord(), 4);
        assert_eq!(JoyAxis::TRIGGER_RIGHT.ord(), 5);
    }

    #[test]
    fn reads_only_when_focused_and_not_suspended() {
        assert!(reads(true, false));
        assert!(!reads(false, false));
        assert!(!reads(true, true));
        assert!(!reads(false, true));
    }

    #[test]
    fn suspending_releases_everything_including_pending_presses() {
        let mut acc = InputAccumulator::default();
        let mut flag = false;
        acc.set(Control::Jump, binding::SPACE, true);
        acc.set(Control::Left, binding::DIRECTION_KEYS, true);
        set_suspension(&mut acc, &mut flag, true);
        assert!(flag);
        assert_eq!(acc.take_step(), StepInput::default());
        // Une touche restée enfoncée pendant la suspension demande un nouvel appui.
        set_suspension(&mut acc, &mut flag, false);
        assert!(!flag);
        assert_eq!(acc.take_step(), StepInput::default());
        acc.set(Control::Jump, binding::SPACE, true);
        assert!(acc.take_step().jump.pressed);
    }

    #[test]
    fn resuming_releases_nothing() {
        let mut acc = InputAccumulator::default();
        let mut flag = false;
        acc.set(Control::Jump, binding::SPACE, true);
        set_suspension(&mut acc, &mut flag, false);
        assert!(acc.take_step().jump.held);
    }
}
