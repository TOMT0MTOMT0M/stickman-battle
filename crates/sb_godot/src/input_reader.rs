//! Lecteur d'entrées côté Godot (tâche 10) : traduit les événements d'entrée en appels à
//! `InputAccumulator`, sans décider de rien. Toute la logique est dans `input.rs`.
//! Le branchement dans la scène principale et la boucle à 60 pas viennent à la tâche 11.

use godot::classes::notify::NodeNotification;
use godot::classes::{
    Input, InputEvent, InputEventJoypadButton, InputEventJoypadMotion, InputEventKey,
    InputEventMouseButton, Node,
};
use godot::global::{JoyAxis, JoyButton, Key, MouseButton};
use godot::prelude::*;
use sb_sim::{Horizontal, StepInput, Vertical};

use crate::input::{Control, InputAccumulator, PadAxis, PadButton, binding};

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
    base: Base<Node>,
}

#[godot_api]
impl INode for InputReader {
    fn init(base: Base<Node>) -> Self {
        Self {
            acc: InputAccumulator::default(),
            focused: true,
            suspended: false,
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
                self.focused = true;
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

    /// ZQSD par position physique (WASD en QWERTY), Espace, Maj.
    /// Les deux Maj comptent pour une seule touche : quand elles sont tenues ensemble, Windows
    /// peut ne signaler que le second relâchement, et une liaison par côté resterait enfoncée.
    fn handle_key(&mut self, key: &Gd<InputEventKey>) {
        if key.is_echo() {
            return;
        }
        let down = key.is_pressed();
        match key.get_physical_keycode() {
            Key::A => self.acc.set(Control::Left, binding::DIRECTION_KEYS, down),
            Key::D => self.acc.set(Control::Right, binding::DIRECTION_KEYS, down),
            Key::W => self.acc.set(Control::Up, binding::DIRECTION_KEYS, down),
            Key::S => self.acc.set(Control::Down, binding::DIRECTION_KEYS, down),
            Key::SPACE => self.acc.set(Control::Jump, binding::SPACE, down),
            Key::SHIFT => self.acc.set(Control::Defense, binding::SHIFT, down),
            _ => {}
        }
    }

    fn handle_mouse(&mut self, mouse: &Gd<InputEventMouseButton>) {
        let down = mouse.is_pressed();
        match mouse.get_button_index() {
            MouseButton::LEFT => self.acc.set(Control::Action, binding::MOUSE_LEFT, down),
            MouseButton::RIGHT => self.acc.set(Control::Parry, binding::MOUSE_RIGHT, down),
            _ => {}
        }
    }

    /// A saute, X agit, B pare (positions Xbox ; Godot les nomme pareil sur les autres manettes).
    fn handle_pad_button(&mut self, button: &Gd<InputEventJoypadButton>) {
        let device = button.get_device();
        let down = button.is_pressed();
        match button.get_button_index() {
            JoyButton::A => self.acc.pad_button(device, PadButton::A, down),
            JoyButton::X => self.acc.pad_button(device, PadButton::X, down),
            JoyButton::B => self.acc.pad_button(device, PadButton::B, down),
            _ => {}
        }
    }

    /// Stick gauche (deux axes) et gâchette droite (axe, vue comme un bouton de dash).
    fn handle_pad_axis(&mut self, motion: &Gd<InputEventJoypadMotion>) {
        let device = motion.get_device();
        let value = motion.get_axis_value();
        match motion.get_axis() {
            JoyAxis::LEFT_X => self.acc.pad_axis(device, PadAxis::StickX, value),
            JoyAxis::LEFT_Y => self.acc.pad_axis(device, PadAxis::StickY, value),
            JoyAxis::TRIGGER_RIGHT => self.acc.pad_axis(device, PadAxis::Trigger, value),
            _ => {}
        }
    }

    /// Entrées du prochain pas. Utilisée par la boucle de la tâche 11.
    pub fn take_step_input(&mut self) -> StepInput {
        self.acc.take_step()
    }
}

#[godot_api]
impl InputReader {
    /// Suspend (vrai) ou reprend (faux) la lecture des entrées : appelé par le menu seulement,
    /// tant qu'un écran est ouvert (ADR 0018, point 4).
    #[func]
    fn set_suspended(&mut self, suspended: bool) {
        set_suspension(&mut self.acc, &mut self.suspended, suspended);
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
    use crate::input::binding;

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
