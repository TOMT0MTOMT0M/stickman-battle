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

use crate::input::{Control, InputAccumulator, TRIGGER_THRESHOLD, binding};

/// Lit clavier, souris et manette ; `take_step` rend les entrées du prochain pas.
#[derive(GodotClass)]
#[class(init, base = Node)]
pub struct InputReader {
    acc: InputAccumulator,
    stick_x: f32,
    stick_y: f32,
    base: Base<Node>,
}

#[godot_api]
impl INode for InputReader {
    fn ready(&mut self) {
        let input = Input::singleton();
        input.signals().joy_connection_changed().connect_other(
            &self.to_gd(),
            |this, _device, connected| {
                if !connected {
                    this.on_gamepad_lost();
                }
            },
        );
    }

    fn input(&mut self, event: Gd<InputEvent>) {
        self.handle_event(event);
    }

    fn on_notification(&mut self, what: NodeNotification) {
        // Perte du focus de l'application ou de la fenêtre : tout est relâché.
        if matches!(
            what,
            NodeNotification::APPLICATION_FOCUS_OUT | NodeNotification::WM_WINDOW_FOCUS_OUT
        ) {
            self.acc.release_all();
            self.stick_x = 0.0;
            self.stick_y = 0.0;
        }
    }
}

impl InputReader {
    fn on_gamepad_lost(&mut self) {
        self.acc.release_bindings(binding::GAMEPAD);
        self.stick_x = 0.0;
        self.stick_y = 0.0;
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

    /// ZQSD par position physique (WASD en QWERTY), Espace, Maj.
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
            MouseButton::RIGHT => self.acc.set(Control::Defense, binding::MOUSE_RIGHT, down),
            _ => {}
        }
    }

    /// A saute, X agit, B défend (positions Xbox ; Godot les nomme pareil sur les autres manettes).
    fn handle_pad_button(&mut self, button: &Gd<InputEventJoypadButton>) {
        let down = button.is_pressed();
        match button.get_button_index() {
            JoyButton::A => self.acc.set(Control::Jump, binding::PAD_A, down),
            JoyButton::X => self.acc.set(Control::Action, binding::PAD_X, down),
            JoyButton::B => self.acc.set(Control::Defense, binding::PAD_B, down),
            _ => {}
        }
    }

    /// Stick gauche (deux axes) et gâchette droite (axe, vue comme un bouton).
    fn handle_pad_axis(&mut self, motion: &Gd<InputEventJoypadMotion>) {
        let value = motion.get_axis_value();
        match motion.get_axis() {
            JoyAxis::LEFT_X => {
                self.stick_x = value;
                self.acc.set_stick(self.stick_x, self.stick_y);
            }
            JoyAxis::LEFT_Y => {
                self.stick_y = value;
                self.acc.set_stick(self.stick_x, self.stick_y);
            }
            JoyAxis::TRIGGER_RIGHT => {
                self.acc.set(
                    Control::Defense,
                    binding::PAD_TRIGGER,
                    value > TRIGGER_THRESHOLD,
                );
            }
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
        ] {
            out.set(format!("{name}_pressed"), button.pressed);
            out.set(format!("{name}_held"), button.held);
        }
        out
    }
}
