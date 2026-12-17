//! Accumulateur d'entrées (ADR 0006 section 2, tâche 10). Logique pure : aucun type Godot ici,
//! tout est testable par `cargo test`. Godot ne fait que dire quelle liaison (touche, bouton,
//! stick) passe à enfoncée ou relâchée ; cet accumulateur en tire un `StepInput` par pas.

use sb_sim::{Button, Direction, Horizontal, StepInput, Vertical};

/// Commande logique. Chaque commande peut être alimentée par plusieurs liaisons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Left,
    Right,
    Up,
    Down,
    Jump,
    Action,
    Defense,
}

const CONTROLS: usize = 7;

impl Control {
    fn index(self) -> usize {
        self as usize
    }

    /// Axe d'une direction : 0 horizontal, 1 vertical.
    fn axis(self) -> Option<usize> {
        match self {
            Control::Left | Control::Right => Some(0),
            Control::Up | Control::Down => Some(1),
            _ => None,
        }
    }
}

/// Une liaison est un bit de 0 à 15 : une touche, un bouton de souris ou de manette, le stick.
/// Une commande reste enfoncée tant qu'au moins une de ses liaisons l'est.
pub type Binding = u16;

pub mod binding {
    use super::Binding;

    pub const DIRECTION_KEYS: Binding = 1 << 0;
    pub const SPACE: Binding = 1 << 1;
    pub const MOUSE_LEFT: Binding = 1 << 2;
    pub const MOUSE_RIGHT: Binding = 1 << 3;
    pub const SHIFT: Binding = 1 << 4;

    pub const STICK: Binding = 1 << 8;
    pub const PAD_A: Binding = 1 << 9;
    pub const PAD_X: Binding = 1 << 10;
    pub const PAD_B: Binding = 1 << 11;
    pub const PAD_TRIGGER: Binding = 1 << 12;

    /// Toutes les liaisons de la manette, pour la débrancher d'un coup.
    pub const GAMEPAD: Binding = STICK | PAD_A | PAD_X | PAD_B | PAD_TRIGGER;
}

/// Zone morte circulaire du stick : sous 25 % de la course, rien ne passe.
pub const STICK_DEAD_ZONE: f32 = 0.25;
/// Au-delà de cette valeur, la gâchette compte comme un bouton enfoncé.
pub const TRIGGER_THRESHOLD: f32 = 0.5;
/// tan(22,5 degrés) : limite entre un secteur d'axe et un secteur diagonal.
const TAN_HALF_SECTOR: f32 = 0.414_213_57;

/// Convertit le stick en 8 directions. `y` positif = vers le bas (convention de Godot).
/// Zone morte : `x² + y² < 0,25²` donne rien, la valeur exacte 0,25 est déjà active.
/// Un secteur fait 45 degrés, centré sur chaque axe et chaque diagonale ; sur la limite exacte
/// entre un secteur d'axe et un secteur diagonal, c'est l'axe qui l'emporte.
pub fn stick_to_direction(x: f32, y: f32) -> Direction {
    if x * x + y * y < STICK_DEAD_ZONE * STICK_DEAD_ZONE {
        return Direction::default();
    }
    let (ax, ay) = (x.abs(), y.abs());
    // Une composante compte si elle dépasse tan(22,5 degrés) fois l'autre.
    let h_active = ay * TAN_HALF_SECTOR < ax;
    let v_active = ax * TAN_HALF_SECTOR < ay;
    Direction {
        horizontal: match (h_active, x < 0.0) {
            (false, _) => Horizontal::None,
            (true, true) => Horizontal::Left,
            (true, false) => Horizontal::Right,
        },
        vertical: match (v_active, y < 0.0) {
            (false, _) => Vertical::None,
            (true, true) => Vertical::Up,
            (true, false) => Vertical::Down,
        },
    }
}

#[derive(Clone, Debug, Default)]
pub struct InputAccumulator {
    /// Liaisons actuellement enfoncées, par commande.
    down: [Binding; CONTROLS],
    /// Liaisons qui ont fait passer la commande de relâchée à enfoncée depuis le dernier pas.
    pending: [Binding; CONTROLS],
    /// Dernière direction pressée sur chaque axe, d'un pas à l'autre : elle tranche gauche + droite.
    last_pressed: [Option<Control>; 2],
}

impl InputAccumulator {
    /// Une liaison passe à enfoncée (`down`) ou relâchée. Répéter l'état connu ne fait rien.
    pub fn set(&mut self, control: Control, binding: Binding, down: bool) {
        let i = control.index();
        let before = self.down[i];
        if down {
            self.down[i] |= binding;
            if before == 0 && self.down[i] != 0 {
                self.pending[i] |= binding;
                if let Some(axis) = control.axis() {
                    self.last_pressed[axis] = Some(control);
                }
            }
        } else {
            self.down[i] &= !binding;
        }
    }

    /// Position du stick gauche : le convertit en 8 directions et met les quatre commandes à jour.
    pub fn set_stick(&mut self, x: f32, y: f32) {
        let d = stick_to_direction(x, y);
        self.set(
            Control::Left,
            binding::STICK,
            d.horizontal == Horizontal::Left,
        );
        self.set(
            Control::Right,
            binding::STICK,
            d.horizontal == Horizontal::Right,
        );
        self.set(Control::Up, binding::STICK, d.vertical == Vertical::Up);
        self.set(Control::Down, binding::STICK, d.vertical == Vertical::Down);
    }

    /// Relâche ces liaisons, appui en attente compris (manette débranchée).
    pub fn release_bindings(&mut self, bindings: Binding) {
        for mask in self.down.iter_mut().chain(self.pending.iter_mut()) {
            *mask &= !bindings;
        }
    }

    /// Perte du focus : tout repasse à faux, appui en attente compris.
    pub fn release_all(&mut self) {
        self.release_bindings(Binding::MAX);
    }

    fn is_active(&self, control: Control) -> bool {
        let i = control.index();
        self.down[i] != 0 || self.pending[i] != 0
    }

    fn axis(&self, axis: usize, low: Control, high: Control) -> Option<Control> {
        match (self.is_active(low), self.is_active(high)) {
            (false, false) => None,
            (true, false) => Some(low),
            (false, true) => Some(high),
            // Les deux : la dernière pressée gagne, et l'autre reprend si on la relâche.
            (true, true) => self.last_pressed[axis].or(Some(low)),
        }
    }

    fn button(&self, control: Control) -> Button {
        let i = control.index();
        Button {
            pressed: self.pending[i] != 0,
            held: self.down[i] != 0,
        }
    }

    /// Entrées du prochain pas. Remet `pressed` et les directions en attente à faux : un second
    /// appel sans événement entre-temps (pas rattrapé dans la même image) ne rend plus que `held`.
    pub fn take_step(&mut self) -> StepInput {
        let horizontal = match self.axis(0, Control::Left, Control::Right) {
            Some(Control::Left) => Horizontal::Left,
            Some(Control::Right) => Horizontal::Right,
            _ => Horizontal::None,
        };
        let vertical = match self.axis(1, Control::Up, Control::Down) {
            Some(Control::Up) => Vertical::Up,
            Some(Control::Down) => Vertical::Down,
            _ => Vertical::None,
        };
        let step = StepInput {
            direction: Direction {
                horizontal,
                vertical,
            },
            jump: self.button(Control::Jump),
            action: self.button(Control::Action),
            defense: self.button(Control::Defense),
        };
        self.pending = [0; CONTROLS];
        step
    }
}

#[cfg(test)]
mod tests {
    use super::binding::*;
    use super::*;

    fn dir(horizontal: Horizontal, vertical: Vertical) -> Direction {
        Direction {
            horizontal,
            vertical,
        }
    }

    const NONE: Button = Button {
        pressed: false,
        held: false,
    };
    const HELD: Button = Button {
        pressed: false,
        held: true,
    };
    const PRESSED_HELD: Button = Button {
        pressed: true,
        held: true,
    };
    const PRESSED_ONLY: Button = Button {
        pressed: true,
        held: false,
    };

    // ---- Tableau pressed/held de l'ADR 0006 ----

    #[test]
    fn nothing_touched_is_default() {
        assert_eq!(
            InputAccumulator::default().take_step(),
            StepInput::default()
        );
    }

    #[test]
    fn table_row_1_nothing_or_released() {
        let mut acc = InputAccumulator::default();
        assert_eq!(acc.take_step().jump, NONE);
        acc.set(Control::Jump, SPACE, true);
        acc.take_step();
        acc.set(Control::Jump, SPACE, false);
        // Touche relâchée avant le pas : le pas suivant ne voit ni appui ni maintien.
        assert_eq!(acc.take_step().jump, NONE);
    }

    #[test]
    fn table_row_2_kept_down() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Jump, SPACE, true);
        acc.take_step();
        assert_eq!(acc.take_step().jump, HELD);
        assert_eq!(acc.take_step().jump, HELD);
    }

    #[test]
    fn table_row_3_new_press_still_down() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Jump, SPACE, true);
        assert_eq!(acc.take_step().jump, PRESSED_HELD);
    }

    #[test]
    fn table_row_4_press_then_release_between_steps() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Action, MOUSE_LEFT, true);
        acc.set(Control::Action, MOUSE_LEFT, false);
        assert_eq!(acc.take_step().action, PRESSED_ONLY);
        assert_eq!(acc.take_step().action, NONE);
    }

    #[test]
    fn table_row_5_release_then_new_press() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Defense, SHIFT, true);
        acc.take_step();
        acc.set(Control::Defense, SHIFT, false);
        acc.set(Control::Defense, SHIFT, true);
        assert_eq!(acc.take_step().defense, PRESSED_HELD);
        assert_eq!(acc.take_step().defense, HELD);
    }

    #[test]
    fn pressed_is_reset_after_the_step() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Jump, SPACE, true);
        assert!(acc.take_step().jump.pressed);
        assert!(!acc.take_step().jump.pressed);
    }

    #[test]
    fn repeated_down_event_is_not_a_new_press() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Jump, SPACE, true);
        acc.take_step();
        acc.set(Control::Jump, SPACE, true);
        assert_eq!(acc.take_step().jump, HELD);
    }

    #[test]
    fn buttons_are_independent() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Action, MOUSE_LEFT, true);
        let s = acc.take_step();
        assert_eq!((s.jump, s.action, s.defense), (NONE, PRESSED_HELD, NONE));
    }

    // ---- Plusieurs pas rattrapés dans une image ----

    #[test]
    fn caught_up_steps_only_first_gets_pressed() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Jump, SPACE, true);
        let steps: Vec<_> = (0..3).map(|_| acc.take_step()).collect();
        assert_eq!(steps[0].jump, PRESSED_HELD);
        assert_eq!(steps[1].jump, HELD);
        assert_eq!(steps[2].jump, HELD);
    }

    #[test]
    fn caught_up_press_released_in_frame_gives_pressed_then_nothing() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Jump, SPACE, true);
        acc.set(Control::Jump, SPACE, false);
        let steps: Vec<_> = (0..3).map(|_| acc.take_step()).collect();
        assert_eq!(steps[0].jump, PRESSED_ONLY);
        assert_eq!(steps[1].jump, NONE);
        assert_eq!(steps[2].jump, NONE);
    }

    #[test]
    fn caught_up_pending_direction_only_for_first_step() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Right, DIRECTION_KEYS, true);
        acc.set(Control::Right, DIRECTION_KEYS, false);
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::Right);
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::None);
    }

    // ---- Directions ----

    #[test]
    fn direction_pressed_and_released_between_steps_is_kept_once() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Left, DIRECTION_KEYS, true);
        acc.set(Control::Left, DIRECTION_KEYS, false);
        acc.set(Control::Up, DIRECTION_KEYS, true);
        acc.set(Control::Up, DIRECTION_KEYS, false);
        assert_eq!(
            acc.take_step().direction,
            dir(Horizontal::Left, Vertical::Up)
        );
        assert_eq!(acc.take_step().direction, Direction::default());
    }

    #[test]
    fn last_direction_pressed_wins_on_each_axis() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Left, DIRECTION_KEYS, true);
        acc.set(Control::Right, DIRECTION_KEYS, true);
        acc.set(Control::Up, DIRECTION_KEYS, true);
        acc.set(Control::Down, DIRECTION_KEYS, true);
        assert_eq!(
            acc.take_step().direction,
            dir(Horizontal::Right, Vertical::Down)
        );
        // Les touches restent enfoncées au pas suivant : le gagnant ne change pas.
        assert_eq!(
            acc.take_step().direction,
            dir(Horizontal::Right, Vertical::Down)
        );
    }

    #[test]
    fn last_pressed_wins_whichever_order() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Right, DIRECTION_KEYS, true);
        acc.set(Control::Left, DIRECTION_KEYS, true);
        acc.set(Control::Down, DIRECTION_KEYS, true);
        acc.set(Control::Up, DIRECTION_KEYS, true);
        assert_eq!(
            acc.take_step().direction,
            dir(Horizontal::Left, Vertical::Up)
        );
    }

    #[test]
    fn releasing_the_winner_lets_the_other_resume() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Left, DIRECTION_KEYS, true);
        acc.set(Control::Right, DIRECTION_KEYS, true);
        acc.take_step();
        acc.set(Control::Right, DIRECTION_KEYS, false);
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::Left);
        acc.set(Control::Up, DIRECTION_KEYS, true);
        acc.set(Control::Down, DIRECTION_KEYS, true);
        acc.take_step();
        acc.set(Control::Down, DIRECTION_KEYS, false);
        assert_eq!(acc.take_step().direction.vertical, Vertical::Up);
    }

    #[test]
    fn releasing_the_loser_keeps_the_winner() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Left, DIRECTION_KEYS, true);
        acc.set(Control::Right, DIRECTION_KEYS, true);
        acc.take_step();
        acc.set(Control::Left, DIRECTION_KEYS, false);
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::Right);
    }

    #[test]
    fn re_pressing_the_loser_makes_it_win_again() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Left, DIRECTION_KEYS, true);
        acc.set(Control::Right, DIRECTION_KEYS, true);
        acc.take_step();
        acc.set(Control::Left, DIRECTION_KEYS, false);
        acc.set(Control::Left, DIRECTION_KEYS, true);
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::Left);
    }

    #[test]
    fn opposite_tap_between_steps_wins_for_one_step_then_other_resumes() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Left, DIRECTION_KEYS, true);
        acc.take_step();
        acc.set(Control::Right, DIRECTION_KEYS, true);
        acc.set(Control::Right, DIRECTION_KEYS, false);
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::Right);
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::Left);
    }

    #[test]
    fn opposite_tap_before_the_held_one_does_not_beat_it() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Right, DIRECTION_KEYS, true);
        acc.set(Control::Right, DIRECTION_KEYS, false);
        acc.set(Control::Left, DIRECTION_KEYS, true);
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::Left);
    }

    // ---- Deux liaisons pour un bouton ----

    #[test]
    fn button_with_two_bindings_stays_down_until_both_are_released() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Defense, MOUSE_RIGHT, true);
        acc.set(Control::Defense, SHIFT, true);
        assert_eq!(acc.take_step().defense, PRESSED_HELD);
        acc.set(Control::Defense, MOUSE_RIGHT, false);
        assert_eq!(acc.take_step().defense, HELD);
        acc.set(Control::Defense, SHIFT, false);
        assert_eq!(acc.take_step().defense, NONE);
    }

    #[test]
    fn second_binding_pressed_while_held_is_not_a_new_press() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Jump, SPACE, true);
        acc.take_step();
        acc.set(Control::Jump, PAD_A, true);
        assert_eq!(acc.take_step().jump, HELD);
    }

    #[test]
    fn button_released_by_one_binding_and_pressed_by_the_other_is_a_new_press() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Jump, SPACE, true);
        acc.take_step();
        acc.set(Control::Jump, SPACE, false);
        acc.set(Control::Jump, PAD_A, true);
        assert_eq!(acc.take_step().jump, PRESSED_HELD);
    }

    // ---- Focus perdu, manette débranchée ----

    #[test]
    fn focus_loss_releases_everything_including_pending_presses() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Left, DIRECTION_KEYS, true);
        acc.set(Control::Jump, SPACE, true);
        acc.take_step();
        // Appuis en attente au moment de la perte du focus.
        acc.set(Control::Action, MOUSE_LEFT, true);
        acc.set(Control::Action, MOUSE_LEFT, false);
        acc.set(Control::Up, DIRECTION_KEYS, true);
        acc.set(Control::Up, DIRECTION_KEYS, false);
        acc.release_all();
        assert_eq!(acc.take_step(), StepInput::default());
        assert_eq!(acc.take_step(), StepInput::default());
    }

    #[test]
    fn after_focus_loss_a_new_press_works_normally() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Jump, SPACE, true);
        acc.release_all();
        acc.set(Control::Jump, SPACE, true);
        assert_eq!(acc.take_step().jump, PRESSED_HELD);
    }

    #[test]
    fn gamepad_disconnect_releases_gamepad_including_pending_presses() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Jump, PAD_A, true);
        acc.set(Control::Defense, PAD_TRIGGER, true);
        acc.set_stick(1.0, 0.0);
        acc.take_step();
        // En attente : appui bref sur X, et un coup de stick vers le haut.
        acc.set(Control::Action, PAD_X, true);
        acc.set(Control::Action, PAD_X, false);
        acc.set_stick(0.0, -1.0);
        acc.set_stick(0.0, 0.0);
        acc.release_bindings(GAMEPAD);
        assert_eq!(acc.take_step(), StepInput::default());
    }

    #[test]
    fn gamepad_disconnect_keeps_keyboard_state() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Jump, SPACE, true);
        acc.set(Control::Jump, PAD_A, true);
        acc.set(Control::Right, DIRECTION_KEYS, true);
        acc.set_stick(-1.0, 0.0);
        acc.take_step();
        acc.release_bindings(GAMEPAD);
        let s = acc.take_step();
        assert_eq!(s.jump, HELD);
        assert_eq!(s.direction.horizontal, Horizontal::Right);
    }

    // ---- Stick : zone morte ----

    #[test]
    fn dead_zone_is_circular() {
        let none = Direction::default();
        assert_eq!(stick_to_direction(0.0, 0.0), none);
        assert_eq!(stick_to_direction(0.249, 0.0), none);
        assert_eq!(stick_to_direction(0.0, -0.249), none);
        // Le long de la diagonale, 0,17 par axe fait une norme de 0,24 : encore mort.
        assert_eq!(stick_to_direction(0.17, 0.17), none);
        assert_eq!(stick_to_direction(-0.17, 0.17), none);
        // Un carré aurait déclaré 0,2 / 0,2 mort ; le cercle non (norme 0,283).
        assert_eq!(
            stick_to_direction(0.2, 0.2),
            dir(Horizontal::Right, Vertical::Down)
        );
    }

    #[test]
    fn dead_zone_edge_is_active_at_exactly_25_percent() {
        assert_eq!(
            stick_to_direction(0.25, 0.0),
            dir(Horizontal::Right, Vertical::None)
        );
        assert_eq!(
            stick_to_direction(-0.25, 0.0),
            dir(Horizontal::Left, Vertical::None)
        );
        assert_eq!(
            stick_to_direction(0.0, 0.25),
            dir(Horizontal::None, Vertical::Down)
        );
        assert_eq!(
            stick_to_direction(0.0, -0.25),
            dir(Horizontal::None, Vertical::Up)
        );
        assert_eq!(
            stick_to_direction(0.2501, 0.0),
            dir(Horizontal::Right, Vertical::None)
        );
    }

    // ---- Stick : secteurs ----

    #[test]
    fn eight_directions_at_full_tilt() {
        use Horizontal::{Left, Right};
        use Vertical::{Down, Up};
        let n = Horizontal::None;
        let cases = [
            ((1.0, 0.0), dir(Right, Vertical::None)),
            ((1.0, 1.0), dir(Right, Down)),
            ((0.0, 1.0), dir(n, Down)),
            ((-1.0, 1.0), dir(Left, Down)),
            ((-1.0, 0.0), dir(Left, Vertical::None)),
            ((-1.0, -1.0), dir(Left, Up)),
            ((0.0, -1.0), dir(n, Up)),
            ((1.0, -1.0), dir(Right, Up)),
        ];
        for ((x, y), expected) in cases {
            assert_eq!(stick_to_direction(x, y), expected, "stick ({x}, {y})");
        }
    }

    #[test]
    fn sector_edges_at_22_5_and_67_5_degrees() {
        let angle = |deg: f32| {
            let r = deg.to_radians();
            stick_to_direction(r.cos(), r.sin())
        };
        // y vers le bas : un angle positif tourne vers le bas.
        assert_eq!(angle(22.0), dir(Horizontal::Right, Vertical::None));
        assert_eq!(angle(23.0), dir(Horizontal::Right, Vertical::Down));
        assert_eq!(angle(-22.0), dir(Horizontal::Right, Vertical::None));
        assert_eq!(angle(-23.0), dir(Horizontal::Right, Vertical::Up));
        assert_eq!(angle(67.0), dir(Horizontal::Right, Vertical::Down));
        assert_eq!(angle(68.0), dir(Horizontal::None, Vertical::Down));
        assert_eq!(angle(112.0), dir(Horizontal::None, Vertical::Down));
        assert_eq!(angle(113.0), dir(Horizontal::Left, Vertical::Down));
        assert_eq!(angle(157.0), dir(Horizontal::Left, Vertical::Down));
        assert_eq!(angle(158.0), dir(Horizontal::Left, Vertical::None));
        assert_eq!(angle(202.0), dir(Horizontal::Left, Vertical::None));
        assert_eq!(angle(203.0), dir(Horizontal::Left, Vertical::Up));
        assert_eq!(angle(247.0), dir(Horizontal::Left, Vertical::Up));
        assert_eq!(angle(248.0), dir(Horizontal::None, Vertical::Up));
        assert_eq!(angle(292.0), dir(Horizontal::None, Vertical::Up));
        assert_eq!(angle(293.0), dir(Horizontal::Right, Vertical::Up));
    }

    #[test]
    fn exact_sector_boundary_goes_to_the_axis_sector() {
        let t = TAN_HALF_SECTOR;
        assert_eq!(
            stick_to_direction(1.0, t),
            dir(Horizontal::Right, Vertical::None)
        );
        assert_eq!(
            stick_to_direction(t, 1.0),
            dir(Horizontal::None, Vertical::Down)
        );
    }

    #[test]
    fn no_analog_speed_only_direction_matters() {
        let strong = stick_to_direction(1.0, -0.2);
        assert_eq!(stick_to_direction(0.3, -0.06), strong);
        assert_eq!(stick_to_direction(0.6, -0.12), strong);
        assert_eq!(strong, dir(Horizontal::Right, Vertical::None));
        // Aucune amplitude ne traverse jusqu'au StepInput.
        let mut acc = InputAccumulator::default();
        acc.set_stick(0.3, 0.0);
        let weak = acc.take_step();
        acc.set_stick(1.0, 0.0);
        assert_eq!(acc.take_step().direction, weak.direction);
    }

    #[test]
    fn stick_moves_update_directions_like_key_events() {
        let mut acc = InputAccumulator::default();
        acc.set_stick(1.0, 0.0);
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::Right);
        acc.set_stick(1.0, -1.0);
        assert_eq!(
            acc.take_step().direction,
            dir(Horizontal::Right, Vertical::Up)
        );
        acc.set_stick(0.0, 0.0);
        assert_eq!(acc.take_step().direction, Direction::default());
        // Un coup de stick entre deux pas compte comme une direction pressée puis relâchée.
        acc.set_stick(-1.0, 0.0);
        acc.set_stick(0.0, 0.0);
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::Left);
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::None);
    }

    #[test]
    fn stick_and_keys_share_the_same_direction_logic() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Left, DIRECTION_KEYS, true);
        acc.set_stick(1.0, 0.0);
        // Le stick a été poussé après : il gagne, puis la touche reprend s'il revient au centre.
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::Right);
        acc.set_stick(0.0, 0.0);
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::Left);
    }

    // ---- Critère 41 : mêmes commandes, mêmes StepInput ----

    #[derive(Clone, Copy)]
    enum Command {
        Dir(f32, f32),
        Jump(bool),
        Action(bool),
        Defense(bool),
        Step,
    }

    fn run_keyboard(script: &[Command]) -> Vec<StepInput> {
        let mut acc = InputAccumulator::default();
        let mut out = Vec::new();
        let mut keys = [false; 4];
        for &c in script {
            match c {
                Command::Dir(x, y) => {
                    let d = stick_to_direction(x, y);
                    let want = [
                        d.horizontal == Horizontal::Left,
                        d.horizontal == Horizontal::Right,
                        d.vertical == Vertical::Up,
                        d.vertical == Vertical::Down,
                    ];
                    let controls = [Control::Left, Control::Right, Control::Up, Control::Down];
                    for i in 0..4 {
                        if want[i] != keys[i] {
                            keys[i] = want[i];
                            acc.set(controls[i], DIRECTION_KEYS, want[i]);
                        }
                    }
                }
                Command::Jump(d) => acc.set(Control::Jump, SPACE, d),
                Command::Action(d) => acc.set(Control::Action, MOUSE_LEFT, d),
                Command::Defense(d) => acc.set(Control::Defense, SHIFT, d),
                Command::Step => out.push(acc.take_step()),
            }
        }
        out
    }

    fn run_gamepad(script: &[Command]) -> Vec<StepInput> {
        let mut acc = InputAccumulator::default();
        let mut out = Vec::new();
        for &c in script {
            match c {
                Command::Dir(x, y) => acc.set_stick(x, y),
                Command::Jump(d) => acc.set(Control::Jump, PAD_A, d),
                Command::Action(d) => acc.set(Control::Action, PAD_X, d),
                Command::Defense(d) => acc.set(Control::Defense, PAD_B, d),
                Command::Step => out.push(acc.take_step()),
            }
        }
        out
    }

    #[test]
    fn same_commands_give_same_step_inputs_on_keyboard_and_gamepad() {
        use Command::*;
        let script = [
            Step,
            Dir(1.0, 0.0),
            Step,
            Jump(true),
            Step,
            Step,
            Jump(false),
            Dir(1.0, -0.9),
            Defense(true),
            Defense(false),
            Step,
            Dir(-1.0, 0.0),
            Dir(0.0, 0.0),
            Action(true),
            Step,
            Step,
            Dir(-0.6, 0.7),
            Action(false),
            Step,
            Dir(0.0, 1.0),
            Jump(true),
            Jump(false),
            Jump(true),
            Step,
            Dir(0.1, 0.1),
            Step,
        ];
        let keyboard = run_keyboard(&script);
        let gamepad = run_gamepad(&script);
        assert_eq!(keyboard.len(), 10);
        assert_eq!(keyboard, gamepad);
        // La suite n'est pas triviale.
        assert!(keyboard.iter().any(|s| s.jump.pressed));
        assert!(
            keyboard
                .iter()
                .any(|s| s.defense.pressed && !s.defense.held)
        );
        assert!(
            keyboard
                .iter()
                .any(|s| s.direction.vertical == Vertical::Up)
        );
    }

    #[test]
    fn same_commands_with_random_script_agree_on_both_devices() {
        // Générateur congruentiel local : aucun hasard système, suite fixée.
        let mut state: u32 = 0x1234_5678;
        let mut next = move || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            state >> 16
        };
        let stick = [
            (0.0, 0.0),
            (1.0, 0.0),
            (-1.0, 0.0),
            (0.0, 1.0),
            (0.0, -1.0),
            (0.8, 0.8),
            (-0.7, 0.7),
            (0.9, -0.9),
            (-0.8, -0.8),
        ];
        let mut script = Vec::new();
        for _ in 0..2000 {
            script.push(match next() % 8 {
                0 => Command::Dir(
                    stick[(next() % 9) as usize].0,
                    stick[(next() % 9) as usize].1,
                ),
                1 | 2 => Command::Dir(stick[(next() % 9) as usize].0, 0.0),
                3 => Command::Jump(next() % 2 == 0),
                4 => Command::Action(next() % 2 == 0),
                5 => Command::Defense(next() % 2 == 0),
                _ => Command::Step,
            });
        }
        assert_eq!(run_keyboard(&script), run_gamepad(&script));
    }
}
