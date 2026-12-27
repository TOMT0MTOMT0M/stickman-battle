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
    /// Dash (Maj, gâchette droite).
    Defense,
    /// Parade (clic droit, B) : bouton propre, ADR 0013.
    Parry,
}

const CONTROLS: usize = 8;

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

/// Une liaison est un bit de 0 à 15 : la touche ou le clic de la table, le bouton ou la gâchette
/// de la manette, le stick, la croix. Une commande reste enfoncée tant qu'une de ses liaisons l'est.
pub type Binding = u16;

pub mod binding {
    use super::Binding;

    /// Touche ou bouton de souris choisi pour la commande.
    pub const KEY: Binding = 1 << 0;
    pub const STICK: Binding = 1 << 8;
    /// Bouton ou gâchette de manette choisi pour la commande.
    pub const PAD: Binding = 1 << 9;
    pub const PAD_DPAD: Binding = 1 << 10;

    /// Toutes les liaisons de la manette.
    pub const GAMEPAD: Binding = 0xFF00;

    // Bits distincts que les tests utilisent pour alimenter l'accumulateur à la main.
    #[cfg(test)]
    pub const DIRECTION_KEYS: Binding = KEY;
    #[cfg(test)]
    pub const SPACE: Binding = 1 << 1;
    #[cfg(test)]
    pub const MOUSE_LEFT: Binding = 1 << 2;
    #[cfg(test)]
    pub const MOUSE_RIGHT: Binding = 1 << 3;
    #[cfg(test)]
    pub const SHIFT: Binding = 1 << 4;
    #[cfg(test)]
    pub const PAD_A: Binding = PAD;
    #[cfg(test)]
    pub const PAD_B: Binding = 1 << 11;
}

/// Zone morte circulaire du stick par défaut, en pour cent de la course (ADR 0020, point 8).
pub const DEAD_ZONE_DEFAULT: u8 = 25;
pub const DEAD_ZONE_MIN: u8 = 10;
pub const DEAD_ZONE_MAX: u8 = 60;
/// Au-delà de cette valeur, la gâchette compte comme un bouton enfoncé.
pub const TRIGGER_THRESHOLD: f32 = 0.5;
/// tan(22,5 degrés) : limite entre un secteur d'axe et un secteur diagonal.
const TAN_HALF_SECTOR: f32 = 0.414_213_57;

/// `stick_to_direction_in` avec la zone morte par défaut.
#[cfg(test)]
pub fn stick_to_direction(x: f32, y: f32) -> Direction {
    stick_to_direction_in(x, y, DeadZone::default())
}

/// Convertit le stick en 8 directions. `y` positif = vers le bas (convention de Godot).
/// Zone morte de rayon `r` : `x² + y² < r²` donne rien, la valeur exacte `r` est déjà active.
/// Un secteur fait 45 degrés, centré sur chaque axe et chaque diagonale ; sur la limite exacte
/// entre un secteur d'axe et un secteur diagonal, c'est l'axe qui l'emporte.
pub fn stick_to_direction_in(x: f32, y: f32, dead_zone: DeadZone) -> Direction {
    if !dead_zone.is_outside(x, y) {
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

/// Zone morte du stick, toujours entre `DEAD_ZONE_MIN` et `DEAD_ZONE_MAX` pour cent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeadZone(u8);

impl Default for DeadZone {
    fn default() -> Self {
        Self(DEAD_ZONE_DEFAULT)
    }
}

impl DeadZone {
    /// Une valeur hors bornes est ramenée à la borne la plus proche.
    pub fn from_percent(percent: i64) -> Self {
        let clamped = percent.clamp(i64::from(DEAD_ZONE_MIN), i64::from(DEAD_ZONE_MAX));
        Self(u8::try_from(clamped).unwrap_or(DEAD_ZONE_DEFAULT))
    }

    fn is_outside(self, x: f32, y: f32) -> bool {
        let radius = f32::from(self.0) / 100.0;
        x * x + y * y >= radius * radius
    }
}

// ---- Table des touches (ADR 0020). Les nombres sont ceux de Godot. ----

/// Codes physiques de Godot des touches par défaut.
pub mod key {
    pub const A: i32 = 65;
    pub const D: i32 = 68;
    pub const W: i32 = 87;
    pub const S: i32 = 83;
    pub const SPACE: i32 = 32;
    /// Les deux Maj ont ce même code : elles comptent pour une seule touche.
    pub const SHIFT: i32 = (1 << 22) | 0x15;
    /// `KEY_UNKNOWN` : tout code de touche valide est entre 1 et cette valeur, exclue.
    pub const UNKNOWN: i32 = (1 << 23) - 1;
}

/// Boutons de souris acceptés : gauche, droit, milieu, latéraux. La molette (4 à 7) est refusée.
const MOUSE_BUTTONS: [i32; 5] = [1, 2, 3, 8, 9];
const MOUSE_LEFT_BUTTON: i32 = 1;
const MOUSE_RIGHT_BUTTON: i32 = 2;
/// Dernier bouton de manette nommé par Godot.
const LAST_PAD_BUTTON: i32 = 20;

/// Touche (code physique) ou bouton de souris.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeySource {
    Key(i32),
    Mouse(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadSource {
    Button(PadButton),
    /// Une gâchette : `PadAxis::Trigger` (droite) ou `PadAxis::LeftTrigger`.
    Axis(PadAxis),
}

/// Ce qui déplace à la manette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Movement {
    LeftStick,
    Dpad,
}

const KEYBOARD_NAMES: [(&str, Control); CONTROLS] = [
    ("left", Control::Left),
    ("right", Control::Right),
    ("up", Control::Up),
    ("down", Control::Down),
    ("jump", Control::Jump),
    ("action", Control::Action),
    ("defense", Control::Defense),
    ("parry", Control::Parry),
];
const PAD_NAMES: [(&str, Control); PAD_CONTROLS] = [
    ("jump", Control::Jump),
    ("action", Control::Action),
    ("defense", Control::Defense),
    ("parry", Control::Parry),
];
const PAD_CONTROLS: usize = 4;
/// Actions de la table que Godot lit lui-même (ADR 0020, point 3) : le pont les passe.
const READ_BY_GODOT: [&str; 2] = ["pause", "restart"];

/// Table complète : une touche par commande, et pour chaque périphérique.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bindings {
    /// Dans l'ordre de `KEYBOARD_NAMES`.
    keyboard: [KeySource; CONTROLS],
    /// Dans l'ordre de `PAD_NAMES`.
    gamepad: [PadSource; PAD_CONTROLS],
    movement: Movement,
}

impl Default for Bindings {
    fn default() -> Self {
        Self {
            keyboard: [
                KeySource::Key(key::A),
                KeySource::Key(key::D),
                KeySource::Key(key::W),
                KeySource::Key(key::S),
                KeySource::Key(key::SPACE),
                KeySource::Mouse(MOUSE_LEFT_BUTTON),
                KeySource::Key(key::SHIFT),
                KeySource::Mouse(MOUSE_RIGHT_BUTTON),
            ],
            gamepad: [
                PadSource::Button(PadButton::A),
                PadSource::Button(PadButton::X),
                PadSource::Axis(PadAxis::Trigger),
                PadSource::Button(PadButton::B),
            ],
            movement: Movement::LeftStick,
        }
    }
}

/// `"préfixe:nombre"`, le nombre en chiffres seuls.
fn number(value: &str, prefix: &str) -> Option<i32> {
    let digits = value.strip_prefix(prefix)?.strip_prefix(':')?;
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

fn key_source(value: &str) -> Option<KeySource> {
    if let Some(code) = number(value, "key") {
        return (code > 0 && code < key::UNKNOWN).then_some(KeySource::Key(code));
    }
    let button = number(value, "mouse")?;
    MOUSE_BUTTONS
        .contains(&button)
        .then_some(KeySource::Mouse(button))
}

fn pad_source(value: &str) -> Option<PadSource> {
    if let Some(index) = number(value, "button") {
        let button = PadButton(index);
        return (index <= LAST_PAD_BUTTON && button.dpad_direction().is_none())
            .then_some(PadSource::Button(button));
    }
    match number(value, "axis")? {
        4 => Some(PadSource::Axis(PadAxis::LeftTrigger)),
        5 => Some(PadSource::Axis(PadAxis::Trigger)),
        _ => None,
    }
}

/// Remplit une case par commande de `names` à partir des paires `(action, valeur)`. `None` si une
/// commande manque, si une action est inconnue, une valeur illisible, ou une touche en double.
fn fill<T: Copy + PartialEq, const N: usize>(
    names: &[(&str, Control); N],
    entries: &[(&str, &str)],
    parse: fn(&str) -> Option<T>,
) -> Option<[T; N]> {
    let mut found: [Option<T>; N] = [None; N];
    for &(action, value) in entries {
        if READ_BY_GODOT.contains(&action) {
            continue;
        }
        let slot = names.iter().position(|n| n.0 == action)?;
        let source = parse(value)?;
        if found[slot].is_some() || found.contains(&Some(source)) {
            return None;
        }
        found[slot] = Some(source);
    }
    if found.iter().any(Option::is_none) {
        return None;
    }
    // Toutes les cases sont pleines : `flatten` en rend exactement `N`.
    let values: Vec<T> = found.into_iter().flatten().collect();
    values.try_into().ok()
}

impl Bindings {
    /// La table décrite en tête de `input_reader.rs`. `None` : table refusée en bloc.
    pub fn parse(keyboard: &[(&str, &str)], gamepad: &[(&str, &str)]) -> Option<Self> {
        let mut movement = None;
        let mut buttons = Vec::with_capacity(gamepad.len());
        for &(action, value) in gamepad {
            if action != "move" {
                buttons.push((action, value));
                continue;
            }
            if movement.is_some() {
                return None;
            }
            movement = Some(match value {
                "left_stick" => Movement::LeftStick,
                "dpad" => Movement::Dpad,
                _ => return None,
            });
        }
        Some(Self {
            keyboard: fill(&KEYBOARD_NAMES, keyboard, key_source)?,
            gamepad: fill(&PAD_NAMES, &buttons, pad_source)?,
            movement: movement?,
        })
    }

    fn keyboard_control(&self, source: KeySource) -> Option<Control> {
        let slot = self.keyboard.iter().position(|&s| s == source)?;
        Some(KEYBOARD_NAMES[slot].1)
    }

    fn pad_control(&self, source: PadSource) -> Option<Control> {
        let slot = self.gamepad.iter().position(|&s| s == source)?;
        Some(PAD_NAMES[slot].1)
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
    /// Manette suivie : les événements des autres sont ignorés (voir `claim_pad`).
    active_pad: Option<DeviceId>,
    /// Dernière position brute du stick gauche de chaque manette vue.
    sticks: Vec<(DeviceId, f32, f32)>,
    /// Le stick brut de la manette active a changé depuis la dernière application.
    stick_dirty: bool,
    bindings: Bindings,
    dead_zone: DeadZone,
    /// Gâchettes tenues pendant un changement de réglage, un menu ou l'absence de la fenêtre :
    /// muettes jusqu'à leur retour sous le seuil, sinon leur prochain frémissement compterait comme
    /// un nouvel appui.
    latched: Vec<(DeviceId, PadAxis)>,
}

pub type DeviceId = i32;

/// Bouton de manette, par son numéro Godot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadButton(pub i32);

impl PadButton {
    pub const A: Self = Self(0);
    pub const B: Self = Self(1);
    pub const X: Self = Self(2);

    /// La commande de direction d'un bouton de la croix (11 haut, 12 bas, 13 gauche, 14 droite).
    fn dpad_direction(self) -> Option<Control> {
        match self.0 {
            11 => Some(Control::Up),
            12 => Some(Control::Down),
            13 => Some(Control::Left),
            14 => Some(Control::Right),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadAxis {
    StickX,
    StickY,
    /// Gâchette droite.
    Trigger,
    LeftTrigger,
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
        let d = stick_to_direction_in(x, y, self.dead_zone);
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

    /// Perte du focus, manette active débranchée : tout repasse à faux, appui en attente compris,
    /// clavier compris (ADR 0006). Une touche restée enfoncée demande un nouvel appui.
    pub fn release_all(&mut self) {
        self.down = [0; CONTROLS];
        self.pending = [0; CONTROLS];
        self.last_pressed = [None; 2];
        self.active_pad = None;
        self.sticks.clear();
        self.stick_dirty = false;
        self.latched.clear();
    }

    // ---- Réglages ----

    /// Change la table des touches, et relâche tout.
    pub fn set_bindings(&mut self, bindings: Bindings) {
        self.release_for_new_settings();
        self.bindings = bindings;
    }

    /// Change la zone morte ; relâche tout si la valeur est nouvelle.
    pub fn set_dead_zone(&mut self, percent: i64) {
        let dead_zone = DeadZone::from_percent(percent);
        if dead_zone != self.dead_zone {
            self.release_for_new_settings();
            self.dead_zone = dead_zone;
        }
    }

    /// `release_all`, en retenant les gâchettes tenues (voir `latched`).
    fn release_for_new_settings(&mut self) {
        let mut latched = std::mem::take(&mut self.latched);
        if let Some(device) = self.active_pad {
            for (slot, source) in self.bindings.gamepad.iter().enumerate() {
                let control = PAD_NAMES[slot].1;
                if let PadSource::Axis(axis) = *source
                    && self.down[control.index()] & binding::PAD != 0
                {
                    latched.push((device, axis));
                }
            }
        }
        self.release_all();
        self.latched = latched;
    }

    /// Une gâchette tenue à la reprise de la lecture (menu fermé, fenêtre revenue) : elle ne compte
    /// pas comme un nouvel appui avant d'être repassée sous le seuil.
    pub fn latch_trigger(&mut self, device: DeviceId, axis: PadAxis) {
        if !self.latched.contains(&(device, axis)) {
            self.latched.push((device, axis));
        }
    }

    // ---- Clavier et souris ----

    /// Une touche, par son code physique. Sans effet si la table ne l'emploie pas.
    pub fn key(&mut self, code: i32, down: bool) {
        self.keyboard_event(KeySource::Key(code), down);
    }

    /// Un bouton de souris.
    pub fn mouse(&mut self, button: i32, down: bool) {
        self.keyboard_event(KeySource::Mouse(button), down);
    }

    fn keyboard_event(&mut self, source: KeySource, down: bool) {
        if let Some(control) = self.bindings.keyboard_control(source) {
            self.set(control, binding::KEY, down);
        }
    }

    // ---- Manettes : une seule est suivie ----

    fn raw_stick(&self, device: DeviceId) -> (f32, f32) {
        self.sticks
            .iter()
            .find(|s| s.0 == device)
            .map_or((0.0, 0.0), |s| (s.1, s.2))
    }

    /// Aucun bouton ni gâchette tenus, stick dans la zone morte.
    fn active_pad_at_rest(&self) -> bool {
        let Some(device) = self.active_pad else {
            return true;
        };
        let (x, y) = self.raw_stick(device);
        let buttons = binding::GAMEPAD & !binding::STICK;
        !self.dead_zone.is_outside(x, y) && self.down.iter().all(|m| m & buttons == 0)
    }

    /// Dit si l'événement de `device` doit être pris en compte. `acts` : l'événement est un appui,
    /// ou sort le stick de la zone morte, ou enfonce la gâchette. Une autre manette ne prend la
    /// place de l'active que si celle-ci est au repos et qu'elle agit.
    fn claim_pad(&mut self, device: DeviceId, acts: bool) -> bool {
        match self.active_pad {
            Some(active) if active == device => true,
            Some(_) if !(acts && self.active_pad_at_rest()) => false,
            _ if !acts => false,
            _ => {
                self.active_pad = Some(device);
                self.stick_dirty = true;
                true
            }
        }
    }

    /// Un bouton que la table n'emploie pas ne fait rien, et ne change pas la manette suivie.
    pub fn pad_button(&mut self, device: DeviceId, button: PadButton, down: bool) {
        let dpad = button
            .dpad_direction()
            .filter(|_| self.bindings.movement == Movement::Dpad);
        let target = match dpad {
            Some(control) => Some((control, binding::PAD_DPAD)),
            None => self
                .bindings
                .pad_control(PadSource::Button(button))
                .map(|control| (control, binding::PAD)),
        };
        if let Some((control, bind)) = target
            && self.claim_pad(device, down)
        {
            self.set(control, bind, down);
        }
    }

    pub fn pad_axis(&mut self, device: DeviceId, axis: PadAxis, value: f32) {
        if matches!(axis, PadAxis::Trigger | PadAxis::LeftTrigger) {
            self.trigger(device, axis, value > TRIGGER_THRESHOLD);
            return;
        }
        // Déplacement à la croix : le stick ne compte plus du tout, usé ou non.
        if self.bindings.movement != Movement::LeftStick {
            return;
        }
        if !self.sticks.iter().any(|s| s.0 == device) {
            self.sticks.push((device, 0.0, 0.0));
        }
        if let Some(entry) = self.sticks.iter_mut().find(|s| s.0 == device) {
            match axis {
                PadAxis::StickX => entry.1 = value,
                _ => entry.2 = value,
            }
        }
        let (x, y) = self.raw_stick(device);
        if self.active_pad == Some(device) {
            self.stick_dirty = true;
        } else {
            self.claim_pad(device, self.dead_zone.is_outside(x, y));
        }
    }

    fn trigger(&mut self, device: DeviceId, axis: PadAxis, down: bool) {
        if let Some(i) = self.latched.iter().position(|&l| l == (device, axis)) {
            if !down {
                self.latched.remove(i);
            }
            return;
        }
        if let Some(control) = self.bindings.pad_control(PadSource::Axis(axis))
            && self.claim_pad(device, down)
        {
            self.set(control, binding::PAD, down);
        }
    }

    /// Manette débranchée. Seule celle qu'on suit relâche tout ; une autre ne change rien. Ses
    /// gâchettes retenues ne le sont plus : leur relâchement n'arrivera jamais.
    pub fn pad_disconnected(&mut self, device: DeviceId) {
        let mut latched = std::mem::take(&mut self.latched);
        latched.retain(|l| l.0 != device);
        if self.active_pad == Some(device) {
            self.release_all();
        } else {
            self.sticks.retain(|s| s.0 != device);
        }
        self.latched = latched;
    }

    /// Applique le stick de la manette active, une fois, après tous les événements de l'image
    /// (ses deux axes arrivent séparément : un état à moitié mis à jour créerait une direction
    /// parasite). Appelée à chaque image, et avant la lecture d'un pas.
    pub fn apply_stick(&mut self) {
        if self.stick_dirty {
            self.stick_dirty = false;
            let (x, y) = self.active_pad.map_or((0.0, 0.0), |d| self.raw_stick(d));
            self.set_stick(x, y);
        }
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
        self.apply_stick();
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
            parry: self.button(Control::Parry),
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

    // ---- Parade et dash : deux boutons distincts (spec 005, critère 12) ----

    #[test]
    fn parry_is_on_right_click_and_pad_b_and_not_on_the_dash() {
        for (control, bind) in [(Control::Parry, MOUSE_RIGHT), (Control::Parry, PAD_B)] {
            let mut acc = InputAccumulator::default();
            acc.set(control, bind, true);
            let s = acc.take_step();
            assert_eq!((s.parry, s.defense), (PRESSED_HELD, NONE));
        }
        let mut acc = InputAccumulator::default();
        acc.pad_button(0, PadButton::B, true);
        let s = acc.take_step();
        assert_eq!((s.parry, s.defense), (PRESSED_HELD, NONE));
        assert_eq!(acc.take_step().parry, HELD);
        acc.pad_button(0, PadButton::B, false);
        assert_eq!(acc.take_step().parry, NONE);
    }

    #[test]
    fn dash_is_on_shift_and_right_trigger_and_not_on_the_parry() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Defense, SHIFT, true);
        let s = acc.take_step();
        assert_eq!((s.defense, s.parry), (PRESSED_HELD, NONE));
        acc.set(Control::Defense, SHIFT, false);
        acc.take_step();
        // Gâchette : l'appui est le franchissement du seuil, tenir ne le répète pas.
        acc.pad_axis(0, PadAxis::Trigger, TRIGGER_THRESHOLD);
        assert_eq!(acc.take_step().defense, NONE);
        acc.pad_axis(0, PadAxis::Trigger, 0.9);
        let s = acc.take_step();
        assert_eq!((s.defense, s.parry), (PRESSED_HELD, NONE));
        acc.pad_axis(0, PadAxis::Trigger, 1.0);
        assert_eq!(acc.take_step().defense, HELD);
        acc.pad_axis(0, PadAxis::Trigger, 0.2);
        assert_eq!(acc.take_step().defense, NONE);
    }

    #[test]
    fn parry_pressed_goes_to_a_single_step_when_several_are_caught_up() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Parry, MOUSE_RIGHT, true);
        assert_eq!(acc.take_step().parry, PRESSED_HELD);
        assert_eq!(acc.take_step().parry, HELD);
        assert_eq!(acc.take_step().parry, HELD);
    }

    #[test]
    fn short_parry_tap_between_two_steps_is_kept_once() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Parry, MOUSE_RIGHT, true);
        acc.set(Control::Parry, MOUSE_RIGHT, false);
        assert_eq!(acc.take_step().parry, PRESSED_ONLY);
        assert_eq!(acc.take_step().parry, NONE);
    }

    #[test]
    fn release_all_clears_parry_and_dash() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Parry, MOUSE_RIGHT, true);
        acc.set(Control::Defense, SHIFT, true);
        acc.release_all();
        let s = acc.take_step();
        assert_eq!((s.parry, s.defense), (NONE, NONE));
        // Une touche restée enfoncée demande un nouvel appui.
        acc.set(Control::Parry, MOUSE_RIGHT, true);
        assert_eq!(acc.take_step().parry, PRESSED_HELD);
    }

    #[test]
    fn disconnecting_the_active_pad_releases_parry_and_trigger() {
        let mut acc = InputAccumulator::default();
        acc.pad_button(0, PadButton::B, true);
        acc.pad_axis(0, PadAxis::Trigger, 1.0);
        acc.pad_disconnected(0);
        let s = acc.take_step();
        assert_eq!((s.parry, s.defense), (NONE, NONE));
    }

    // ---- Deux liaisons pour un bouton ----

    #[test]
    fn button_with_two_bindings_stays_down_until_both_are_released() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Parry, MOUSE_RIGHT, true);
        acc.set(Control::Parry, PAD_B, true);
        assert_eq!(acc.take_step().parry, PRESSED_HELD);
        acc.set(Control::Parry, MOUSE_RIGHT, false);
        assert_eq!(acc.take_step().parry, HELD);
        acc.set(Control::Parry, PAD_B, false);
        assert_eq!(acc.take_step().parry, NONE);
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
    fn active_gamepad_disconnect_releases_everything_keyboard_included() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Jump, SPACE, true);
        acc.set(Control::Right, DIRECTION_KEYS, true);
        acc.pad_button(0, PadButton::A, true);
        acc.pad_axis(0, PadAxis::Trigger, 1.0);
        acc.pad_axis(0, PadAxis::StickX, 1.0);
        acc.take_step();
        // En attente : appui bref sur X, et un coup de stick vers le haut.
        acc.pad_button(0, PadButton::X, true);
        acc.pad_button(0, PadButton::X, false);
        acc.pad_axis(0, PadAxis::StickY, -1.0);
        acc.apply_stick();
        acc.pad_axis(0, PadAxis::StickY, 0.0);
        acc.pad_disconnected(0);
        assert_eq!(acc.take_step(), StepInput::default());
        assert_eq!(acc.take_step(), StepInput::default());
        // La touche restée enfoncée demande un nouvel appui.
        acc.set(Control::Jump, SPACE, false);
        acc.set(Control::Jump, SPACE, true);
        assert_eq!(acc.take_step().jump, PRESSED_HELD);
    }

    #[test]
    fn inactive_gamepad_disconnect_changes_nothing() {
        let mut acc = InputAccumulator::default();
        acc.set(Control::Jump, SPACE, true);
        acc.pad_button(0, PadButton::X, true);
        acc.pad_axis(1, PadAxis::StickX, 0.1);
        acc.take_step();
        acc.pad_disconnected(1);
        let s = acc.take_step();
        assert_eq!((s.jump, s.action), (HELD, HELD));
    }

    // ---- Plusieurs manettes ----

    #[test]
    fn resting_stick_of_another_pad_does_not_overwrite_the_active_one() {
        let mut acc = InputAccumulator::default();
        acc.pad_axis(0, PadAxis::StickX, 1.0);
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::Right);
        acc.pad_axis(1, PadAxis::StickX, 0.0);
        acc.pad_axis(1, PadAxis::StickY, 0.0);
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::Right);
        // Même chose pour une manette vue deux fois : l'autre copie reste au repos.
        acc.pad_axis(1, PadAxis::Trigger, 0.0);
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::Right);
    }

    #[test]
    fn other_pad_is_ignored_while_active_is_in_use() {
        let mut acc = InputAccumulator::default();
        acc.pad_button(0, PadButton::A, true);
        acc.take_step();
        // A tenu : l'autre manette agit sans être suivie.
        acc.pad_button(1, PadButton::X, true);
        acc.pad_axis(1, PadAxis::StickX, 1.0);
        acc.pad_axis(1, PadAxis::Trigger, 1.0);
        let s = acc.take_step();
        assert_eq!(s.jump, HELD);
        assert_eq!(s.action, NONE);
        assert_eq!(s.defense, NONE);
        assert_eq!(s.direction, Direction::default());
        // Active avec le stick hors de la zone morte : même chose.
        let mut acc = InputAccumulator::default();
        acc.pad_axis(0, PadAxis::StickY, 1.0);
        acc.pad_button(1, PadButton::B, true);
        assert_eq!(acc.take_step().parry, NONE);
    }

    #[test]
    fn other_pad_takes_over_once_the_active_is_at_rest() {
        let mut acc = InputAccumulator::default();
        acc.pad_button(0, PadButton::A, true);
        acc.pad_button(0, PadButton::A, false);
        acc.take_step();
        // Bouton de l'autre : pris en compte.
        acc.pad_button(1, PadButton::X, true);
        assert_eq!(acc.take_step().action, PRESSED_HELD);
        // La 0 agit maintenant sans être suivie (la 1 tient X).
        acc.pad_button(0, PadButton::A, true);
        assert_eq!(acc.take_step().jump, NONE);
        acc.pad_button(1, PadButton::X, false);
        acc.take_step();
        // La 1 est au repos : la 0 reprend la main avec un nouvel appui.
        acc.pad_button(0, PadButton::A, true);
        assert_eq!(acc.take_step().jump, PRESSED_HELD);
    }

    #[test]
    fn other_pad_takes_over_by_leaving_the_dead_zone() {
        let mut acc = InputAccumulator::default();
        acc.pad_axis(0, PadAxis::StickX, 0.1);
        acc.pad_axis(0, PadAxis::StickX, 0.0);
        acc.pad_axis(1, PadAxis::StickX, 0.2);
        assert_eq!(acc.take_step().direction, Direction::default());
        acc.pad_axis(1, PadAxis::StickX, -0.6);
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::Left);
        // Et la 1 est suivie : une gâchette de la 0 ne passe pas pendant que le stick est dévié.
        acc.pad_axis(0, PadAxis::Trigger, 1.0);
        assert_eq!(acc.take_step().defense, NONE);
    }

    #[test]
    fn active_stick_in_dead_zone_but_trigger_held_is_not_at_rest() {
        let mut acc = InputAccumulator::default();
        acc.pad_axis(0, PadAxis::Trigger, 1.0);
        acc.take_step();
        acc.pad_button(1, PadButton::A, true);
        assert_eq!(acc.take_step().jump, NONE);
    }

    // ---- Stick : une application par image ----

    #[test]
    fn half_updated_stick_makes_no_stray_direction() {
        let mut acc = InputAccumulator::default();
        acc.pad_axis(0, PadAxis::StickY, -0.3);
        assert_eq!(acc.take_step().direction.vertical, Vertical::Up);
        // (0 ; -0,3) -> (0,4 ; 1) : X arrive avant Y.
        acc.pad_axis(0, PadAxis::StickX, 0.4);
        acc.pad_axis(0, PadAxis::StickY, 1.0);
        let s = acc.take_step();
        assert_eq!(s.direction, dir(Horizontal::None, Vertical::Down));
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::None);
    }

    #[test]
    fn stick_flick_spread_over_frames_between_steps_is_kept() {
        let mut acc = InputAccumulator::default();
        acc.pad_axis(0, PadAxis::StickX, 1.0);
        acc.apply_stick(); // fin de l'image 1
        acc.apply_stick(); // image 2 sans événement
        acc.pad_axis(0, PadAxis::StickX, 0.0);
        acc.apply_stick(); // fin de l'image 3
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::Right);
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::None);
    }

    #[test]
    fn stick_flick_inside_one_frame_is_not_seen() {
        let mut acc = InputAccumulator::default();
        acc.pad_axis(0, PadAxis::StickX, 1.0);
        acc.pad_axis(0, PadAxis::StickX, 0.0);
        assert_eq!(acc.take_step().direction, Direction::default());
    }

    // ---- Table des touches (ADR 0020) ----

    const KEYBOARD: [(&str, &str); 8] = [
        ("left", "key:65"),
        ("right", "key:68"),
        ("up", "key:87"),
        ("down", "key:83"),
        ("jump", "key:32"),
        ("action", "mouse:1"),
        ("defense", "key:4194325"),
        ("parry", "mouse:2"),
    ];
    const GAMEPAD: [(&str, &str); 5] = [
        ("jump", "button:0"),
        ("action", "button:2"),
        ("defense", "axis:5"),
        ("parry", "button:1"),
        ("move", "left_stick"),
    ];
    /// Aucune liaison commune avec la table par défaut.
    const OTHER_KEYBOARD: [(&str, &str); 8] = [
        ("left", "key:74"),
        ("right", "key:76"),
        ("up", "key:73"),
        ("down", "key:75"),
        ("jump", "mouse:2"),
        ("action", "key:69"),
        ("defense", "mouse:8"),
        ("parry", "key:70"),
    ];
    const OTHER_GAMEPAD: [(&str, &str); 5] = [
        ("jump", "axis:4"),
        ("action", "button:10"),
        ("defense", "button:9"),
        ("parry", "button:3"),
        ("move", "dpad"),
    ];

    fn other() -> Bindings {
        Bindings::parse(&OTHER_KEYBOARD, &OTHER_GAMEPAD).expect("valid table")
    }

    fn remapped() -> InputAccumulator {
        let mut acc = InputAccumulator::default();
        acc.set_bindings(other());
        acc
    }

    /// `table` avec la valeur de `action` remplacée.
    fn with<'a, const N: usize>(
        mut table: [(&'a str, &'a str); N],
        action: &str,
        value: &'a str,
    ) -> [(&'a str, &'a str); N] {
        let entry = table.iter_mut().find(|e| e.0 == action).expect("action");
        entry.1 = value;
        table
    }

    #[test]
    fn the_documented_default_table_is_the_default() {
        assert_eq!(
            Bindings::parse(&KEYBOARD, &GAMEPAD),
            Some(Bindings::default())
        );
    }

    #[test]
    fn pause_and_restart_are_left_to_godot() {
        let mut keyboard = KEYBOARD.to_vec();
        keyboard.push(("pause", "key:4194305"));
        keyboard.push(("restart", "key:82"));
        let mut gamepad = GAMEPAD.to_vec();
        gamepad.push(("pause", "button:6"));
        gamepad.push(("restart", "button:3"));
        assert_eq!(
            Bindings::parse(&keyboard, &gamepad),
            Some(Bindings::default())
        );
    }

    #[test]
    fn a_bad_keyboard_table_is_refused() {
        for value in [
            "",
            "key",
            "key:",
            "key:0",
            "key:-1",
            "key:+32",
            "key: 32",
            "key:8388607",
            "key:99999999999",
            "mouse:0",
            "mouse:4",
            "mouse:5",
            "mouse:6",
            "mouse:7",
            "mouse:10",
            "button:0",
            "axis:5",
            "left_stick",
            // Déjà pris par le saut.
            "key:32",
        ] {
            let keyboard = with(KEYBOARD, "action", value);
            assert_eq!(Bindings::parse(&keyboard, &GAMEPAD), None, "{value}");
        }
        // Une action absente, inconnue, ou répétée.
        assert_eq!(Bindings::parse(&KEYBOARD[..7], &GAMEPAD), None);
        assert_eq!(Bindings::parse(&[], &GAMEPAD), None);
        for extra in [("jmup", "key:70"), ("move", "dpad"), ("jump", "key:70")] {
            let mut keyboard = KEYBOARD.to_vec();
            keyboard.push(extra);
            assert_eq!(Bindings::parse(&keyboard, &GAMEPAD), None, "{extra:?}");
        }
    }

    #[test]
    fn a_bad_gamepad_table_is_refused() {
        for value in [
            "",
            "button:",
            "button:-1",
            "button:21",
            // La croix sert au déplacement.
            "button:11",
            "button:12",
            "button:13",
            "button:14",
            // Seules les gâchettes sont des axes de bouton.
            "axis:0",
            "axis:1",
            "axis:2",
            "axis:3",
            "axis:6",
            "key:32",
            "mouse:1",
            // Déjà pris par le saut.
            "button:0",
        ] {
            let gamepad = with(GAMEPAD, "action", value);
            assert_eq!(Bindings::parse(&KEYBOARD, &gamepad), None, "{value}");
        }
        for value in ["right_stick", "button:11", ""] {
            let gamepad = with(GAMEPAD, "move", value);
            assert_eq!(Bindings::parse(&KEYBOARD, &gamepad), None, "{value}");
        }
        // Sans déplacement, sans la parade, avec une action inconnue ou répétée.
        assert_eq!(Bindings::parse(&KEYBOARD, &GAMEPAD[..4]), None);
        assert_eq!(Bindings::parse(&KEYBOARD, &GAMEPAD[1..]), None);
        for extra in [("left", "button:9"), ("move", "dpad"), ("jump", "button:9")] {
            let mut gamepad = GAMEPAD.to_vec();
            gamepad.push(extra);
            assert_eq!(Bindings::parse(&KEYBOARD, &gamepad), None, "{extra:?}");
        }
    }

    #[test]
    fn a_new_table_releases_everything_and_replaces_the_old_keys() {
        let mut acc = InputAccumulator::default();
        acc.key(key::SPACE, true);
        acc.key(key::A, true);
        acc.pad_button(0, PadButton::A, true);
        acc.pad_axis(0, PadAxis::StickX, 1.0);
        acc.take_step();
        acc.mouse(MOUSE_LEFT_BUTTON, true);
        acc.mouse(MOUSE_LEFT_BUTTON, false);
        acc.set_bindings(other());
        assert_eq!(acc.take_step(), StepInput::default());
        // Les anciennes touches ne font plus rien.
        acc.key(key::SPACE, false);
        acc.key(key::SPACE, true);
        acc.key(key::A, false);
        acc.key(key::A, true);
        acc.pad_button(0, PadButton::A, true);
        acc.pad_axis(0, PadAxis::StickX, 1.0);
        assert_eq!(acc.take_step(), StepInput::default());
        acc.mouse(MOUSE_RIGHT_BUTTON, true);
        assert_eq!(acc.take_step().jump, PRESSED_HELD);
    }

    /// Les mêmes gestes, avec les touches d'une table donnée.
    fn gestures(
        mut acc: InputAccumulator,
        keys: [KeySource; 8],
        pad: Option<(Movement, [PadSource; 4])>,
    ) -> Vec<StepInput> {
        let mut out = Vec::new();
        // Commandes dans l'ordre de `KEYBOARD_NAMES`.
        let script: [(usize, bool); 12] = [
            (1, true),
            (4, true),
            (4, false),
            (2, true),
            (6, true),
            (1, false),
            (0, true),
            (5, true),
            (7, true),
            (2, false),
            (3, true),
            (0, false),
        ];
        for (slot, down) in script {
            match pad {
                None => match keys[slot] {
                    KeySource::Key(code) => acc.key(code, down),
                    KeySource::Mouse(button) => acc.mouse(button, down),
                },
                Some((_, buttons)) if slot >= 4 => match buttons[slot - 4] {
                    PadSource::Button(button) => acc.pad_button(0, button, down),
                    PadSource::Axis(axis) => {
                        acc.pad_axis(0, axis, if down { 1.0 } else { 0.0 });
                    }
                },
                Some((Movement::Dpad, _)) => {
                    acc.pad_button(0, PadButton([13, 14, 11, 12][slot]), down);
                }
                Some((Movement::LeftStick, _)) => {
                    let axis = if slot < 2 {
                        PadAxis::StickX
                    } else {
                        PadAxis::StickY
                    };
                    let sign = if slot % 2 == 0 { -1.0 } else { 1.0 };
                    acc.pad_axis(0, axis, if down { sign } else { 0.0 });
                    acc.apply_stick();
                }
            }
            out.push(acc.take_step());
        }
        out
    }

    #[test]
    fn same_gestures_with_other_keys_give_the_same_step_inputs() {
        let default = Bindings::default();
        let table = other();
        let expected = gestures(InputAccumulator::default(), default.keyboard, None);
        assert!(expected.iter().any(|s| s.jump.pressed));
        assert!(
            expected
                .iter()
                .any(|s| s.direction.vertical == Vertical::Down)
        );
        assert_eq!(gestures(remapped(), table.keyboard, None), expected);
        for (acc, bindings) in [(InputAccumulator::default(), default), (remapped(), table)] {
            let pad = Some((bindings.movement, bindings.gamepad));
            assert_eq!(gestures(acc, bindings.keyboard, pad), expected);
        }
    }

    #[test]
    fn a_latched_trigger_needs_a_new_pull() {
        let mut acc = InputAccumulator::default();
        acc.latch_trigger(0, PadAxis::Trigger);
        acc.pad_axis(0, PadAxis::Trigger, 0.9);
        assert_eq!(acc.take_step().defense, NONE);
        acc.pad_axis(0, PadAxis::Trigger, 0.0);
        acc.pad_axis(0, PadAxis::Trigger, 0.9);
        assert_eq!(acc.take_step().defense, PRESSED_HELD);
    }

    #[test]
    fn unplugging_a_pad_forgets_its_latched_triggers_only() {
        for active in [false, true] {
            let mut acc = InputAccumulator::default();
            acc.latch_trigger(0, PadAxis::Trigger);
            acc.latch_trigger(1, PadAxis::Trigger);
            if active {
                acc.pad_button(0, PadButton::A, true);
                acc.take_step();
            }
            acc.pad_disconnected(0);
            acc.pad_axis(1, PadAxis::Trigger, 0.9);
            assert_eq!(acc.take_step().defense, NONE);
            // Rebranchée, une gâchette sans course passe d'un coup de 0 à 1.
            acc.pad_axis(0, PadAxis::Trigger, 1.0);
            assert_eq!(acc.take_step().defense, PRESSED_HELD);
        }
    }

    #[test]
    fn triggers_press_once_above_the_threshold() {
        let mut acc = remapped();
        acc.pad_axis(0, PadAxis::LeftTrigger, TRIGGER_THRESHOLD);
        assert_eq!(acc.take_step().jump, NONE);
        acc.pad_axis(0, PadAxis::LeftTrigger, 0.51);
        assert_eq!(acc.take_step().jump, PRESSED_HELD);
        acc.pad_axis(0, PadAxis::LeftTrigger, 1.0);
        assert_eq!(acc.take_step().jump, HELD);
        acc.pad_axis(0, PadAxis::LeftTrigger, TRIGGER_THRESHOLD);
        assert_eq!(acc.take_step().jump, NONE);
        // La droite n'est plus dans la table : ni appui, ni prise de main.
        let mut acc = remapped();
        acc.pad_axis(1, PadAxis::Trigger, 1.0);
        acc.pad_button(0, PadButton(10), true);
        assert_eq!(acc.take_step().action, PRESSED_HELD);
    }

    #[test]
    fn a_trigger_held_through_a_change_must_go_back_to_rest() {
        let mut acc = InputAccumulator::default();
        acc.pad_axis(0, PadAxis::Trigger, 1.0);
        acc.take_step();
        acc.set_bindings(Bindings::default());
        // Un second réglage juste après ne fait pas oublier la gâchette.
        acc.set_dead_zone(40);
        acc.pad_axis(0, PadAxis::Trigger, 0.9);
        assert_eq!(acc.take_step().defense, NONE);
        acc.pad_axis(0, PadAxis::Trigger, 0.0);
        acc.pad_axis(0, PadAxis::Trigger, 0.9);
        assert_eq!(acc.take_step().defense, PRESSED_HELD);
    }

    #[test]
    fn dpad_moves_only_when_chosen() {
        let mut acc = InputAccumulator::default();
        acc.pad_button(0, PadButton(14), true);
        assert_eq!(acc.take_step().direction, Direction::default());
        let mut acc = remapped();
        acc.pad_axis(0, PadAxis::StickX, 1.0);
        assert_eq!(acc.take_step().direction, Direction::default());
        acc.pad_button(0, PadButton(14), true);
        acc.pad_button(0, PadButton(11), true);
        assert_eq!(
            acc.take_step().direction,
            dir(Horizontal::Right, Vertical::Up)
        );
        acc.pad_button(0, PadButton(13), true);
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::Left);
        acc.pad_button(0, PadButton(13), false);
        assert_eq!(acc.take_step().direction.horizontal, Horizontal::Right);
    }

    #[test]
    fn a_held_dpad_keeps_its_pad_and_a_drifting_stick_does_not() {
        let mut acc = remapped();
        acc.pad_button(0, PadButton(14), true);
        acc.pad_button(1, PadButton(10), true);
        assert_eq!(acc.take_step().action, NONE);
        acc.pad_button(0, PadButton(14), false);
        acc.pad_axis(0, PadAxis::StickX, 1.0);
        acc.pad_button(1, PadButton(10), true);
        assert_eq!(acc.take_step().action, PRESSED_HELD);
        acc.pad_disconnected(1);
        assert_eq!(acc.take_step(), StepInput::default());
    }

    #[test]
    fn settings_survive_a_gamepad_change() {
        let mut acc = remapped();
        acc.set_dead_zone(60);
        acc.pad_button(0, PadButton(10), true);
        acc.pad_disconnected(0);
        acc.pad_button(1, PadButton(10), true);
        assert_eq!(acc.take_step().action, PRESSED_HELD);
        assert_eq!(acc.bindings, other());
        assert_eq!(acc.dead_zone, DeadZone(60));
    }

    #[test]
    fn dead_zone_is_clamped_to_its_bounds() {
        for (percent, kept) in [
            (i64::MIN, 10),
            (0, 10),
            (9, 10),
            (10, 10),
            (25, 25),
            (60, 60),
            (61, 60),
            (i64::MAX, 60),
        ] {
            assert_eq!(DeadZone::from_percent(percent), DeadZone(kept), "{percent}");
        }
    }

    #[test]
    fn dead_zone_edges_at_10_and_60_percent() {
        for (percent, below, edge) in [(10, 0.099, 0.1), (60, 0.599, 0.6)] {
            let mut acc = InputAccumulator::default();
            acc.set_dead_zone(percent);
            acc.pad_axis(0, PadAxis::StickX, below);
            assert_eq!(acc.take_step().direction, Direction::default());
            acc.pad_axis(0, PadAxis::StickX, edge);
            assert_eq!(acc.take_step().direction.horizontal, Horizontal::Right);
        }
    }

    #[test]
    fn a_new_dead_zone_releases_everything_the_same_one_does_not() {
        let mut acc = InputAccumulator::default();
        acc.key(key::SPACE, true);
        acc.take_step();
        acc.set_dead_zone(25);
        assert_eq!(acc.take_step().jump, HELD);
        acc.set_dead_zone(30);
        assert_eq!(acc.take_step(), StepInput::default());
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
    // Les touches et les positions du stick sont écrites à la main pour chaque mouvement : rien
    // n'est calculé avec `stick_to_direction` côté clavier. Les deux suites sont comparées à
    // des `StepInput` fixes.

    #[derive(Clone, Copy)]
    enum Move {
        Neutral,
        Right,
        Left,
        Up,
        Down,
        UpRight,
        UpLeft,
        DownRight,
        DownLeft,
    }

    /// Touches [gauche, droite, haut, bas] enfoncées pour chaque mouvement.
    fn keys(m: Move) -> [bool; 4] {
        match m {
            Move::Neutral => [false, false, false, false],
            Move::Right => [false, true, false, false],
            Move::Left => [true, false, false, false],
            Move::Up => [false, false, true, false],
            Move::Down => [false, false, false, true],
            Move::UpRight => [false, true, true, false],
            Move::UpLeft => [true, false, true, false],
            Move::DownRight => [false, true, false, true],
            Move::DownLeft => [true, false, false, true],
        }
    }

    /// Position du stick pour chaque mouvement (y positif vers le bas).
    fn stick(m: Move) -> (f32, f32) {
        match m {
            Move::Neutral => (0.0, 0.0),
            Move::Right => (1.0, 0.0),
            Move::Left => (-1.0, 0.0),
            Move::Up => (0.0, -1.0),
            Move::Down => (0.0, 1.0),
            Move::UpRight => (0.8, -0.8),
            Move::UpLeft => (-0.8, -0.8),
            Move::DownRight => (0.8, 0.8),
            Move::DownLeft => (-0.7, 0.7),
        }
    }

    #[derive(Clone, Copy)]
    enum Command {
        Move(Move),
        Jump(bool),
        Action(bool),
        Defense(bool),
        Parry(bool),
        Step,
    }

    fn run_keyboard(script: &[Command]) -> Vec<StepInput> {
        let mut acc = InputAccumulator::default();
        let mut out = Vec::new();
        let mut down = [false; 4];
        let controls = [Control::Left, Control::Right, Control::Up, Control::Down];
        for &c in script {
            match c {
                Command::Move(m) => {
                    let want = keys(m);
                    for i in 0..4 {
                        if want[i] != down[i] {
                            down[i] = want[i];
                            acc.set(controls[i], DIRECTION_KEYS, want[i]);
                        }
                    }
                }
                Command::Jump(d) => acc.set(Control::Jump, SPACE, d),
                Command::Action(d) => acc.set(Control::Action, MOUSE_LEFT, d),
                Command::Defense(d) => acc.set(Control::Defense, SHIFT, d),
                Command::Parry(d) => acc.set(Control::Parry, MOUSE_RIGHT, d),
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
                // Un mouvement = une image : le stick est appliqué à la fin.
                Command::Move(m) => {
                    let (x, y) = stick(m);
                    acc.pad_axis(0, PadAxis::StickX, x);
                    acc.pad_axis(0, PadAxis::StickY, y);
                    acc.apply_stick();
                }
                Command::Jump(d) => acc.pad_button(0, PadButton::A, d),
                Command::Action(d) => acc.pad_button(0, PadButton::X, d),
                Command::Defense(d) => {
                    acc.pad_axis(0, PadAxis::Trigger, if d { 1.0 } else { 0.0 });
                }
                Command::Parry(d) => acc.pad_button(0, PadButton::B, d),
                Command::Step => out.push(acc.take_step()),
            }
        }
        out
    }

    fn step_input(
        h: Horizontal,
        v: Vertical,
        jump: Button,
        action: Button,
        defense: Button,
    ) -> StepInput {
        StepInput {
            direction: dir(h, v),
            jump,
            action,
            defense,
            parry: Button::default(),
        }
    }

    #[test]
    fn same_commands_give_the_same_fixed_step_inputs_on_keyboard_and_gamepad() {
        use Command::*;
        use Horizontal as H;
        use Vertical as V;
        let script = [
            Step,
            Move(self::Move::Right),
            Step,
            Jump(true),
            Step,
            Step,
            Jump(false),
            Move(self::Move::UpRight),
            Defense(true),
            Defense(false),
            Step,
            Move(self::Move::Left),
            Move(self::Move::Neutral),
            Action(true),
            Step,
            Step,
            Move(self::Move::DownLeft),
            Action(false),
            Step,
        ];
        let expected = [
            StepInput::default(),
            step_input(H::Right, V::None, NONE, NONE, NONE),
            step_input(H::Right, V::None, PRESSED_HELD, NONE, NONE),
            step_input(H::Right, V::None, HELD, NONE, NONE),
            step_input(H::Right, V::Up, NONE, NONE, PRESSED_ONLY),
            step_input(H::Left, V::None, NONE, PRESSED_HELD, NONE),
            step_input(H::None, V::None, NONE, HELD, NONE),
            step_input(H::Left, V::Down, NONE, NONE, NONE),
        ];
        assert_eq!(run_keyboard(&script), expected);
        assert_eq!(run_gamepad(&script), expected);
    }

    #[test]
    fn every_move_gives_the_same_direction_on_both_devices() {
        use Move::*;
        let expected = [
            (Neutral, dir(Horizontal::None, Vertical::None)),
            (Right, dir(Horizontal::Right, Vertical::None)),
            (Left, dir(Horizontal::Left, Vertical::None)),
            (Up, dir(Horizontal::None, Vertical::Up)),
            (Down, dir(Horizontal::None, Vertical::Down)),
            (UpRight, dir(Horizontal::Right, Vertical::Up)),
            (UpLeft, dir(Horizontal::Left, Vertical::Up)),
            (DownRight, dir(Horizontal::Right, Vertical::Down)),
            (DownLeft, dir(Horizontal::Left, Vertical::Down)),
        ];
        for (m, want) in expected {
            let script = [Command::Move(m), Command::Step];
            assert_eq!(run_keyboard(&script)[0].direction, want);
            assert_eq!(run_gamepad(&script)[0].direction, want);
        }
    }

    #[test]
    fn random_script_agrees_on_both_devices() {
        // Générateur congruentiel local : aucun hasard système, suite fixée.
        let mut state: u32 = 0x1234_5678;
        let mut next = move || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            state >> 16
        };
        let moves = [
            Move::Neutral,
            Move::Right,
            Move::Left,
            Move::Up,
            Move::Down,
            Move::UpRight,
            Move::UpLeft,
            Move::DownRight,
            Move::DownLeft,
        ];
        let mut script = Vec::new();
        for _ in 0..2000 {
            script.push(match next() % 8 {
                0..=2 => Command::Move(moves[(next() % 9) as usize]),
                3 => Command::Jump(next() % 2 == 0),
                4 => Command::Action(next() % 2 == 0),
                5 => Command::Defense(next() % 2 == 0),
                6 => Command::Parry(next() % 2 == 0),
                _ => Command::Step,
            });
        }
        let keyboard = run_keyboard(&script);
        assert!(keyboard.len() > 100);
        assert_eq!(keyboard, run_gamepad(&script));
    }

    // Spec 006, critère 36 : les commandes de Last Stand. Coup normal, vers le haut, vers le bas
    // (en l'air ; au sol, Bas donne un coup normal : critère 11), charge tenue puis relâchée, parade : les mêmes entrées au clavier-souris et à la manette, et
    // le jeu fait ce qui est demandé, à l'identique.
    #[test]
    fn the_last_stand_commands_read_the_same_on_both_devices() {
        use sb_sim::{ContenderAction, LastStand, MiniGame, Strike};

        let hold = |script: &mut Vec<Command>, steps: usize| {
            script.extend(std::iter::repeat_n(Command::Step, steps));
        };
        // (saut d'abord, direction, pas tenus) de chaque coup, puis de quoi revenir au repos.
        let strikes = [
            (false, Move::Neutral, 1),
            (false, Move::Up, 1),
            (false, Move::Down, 1),
            (true, Move::Down, 1),
            (false, Move::Neutral, 40),
            (false, Move::Up, 20),
        ];
        let mut script = Vec::new();
        for (jump, direction, steps) in strikes {
            if jump {
                script.push(Command::Jump(true));
                hold(&mut script, 8);
                script.push(Command::Jump(false));
            }
            script.push(Command::Move(direction));
            script.push(Command::Action(true));
            hold(&mut script, steps);
            script.push(Command::Action(false));
            hold(&mut script, 10);
            script.push(Command::Move(Move::Neutral));
            hold(&mut script, 30);
        }
        script.push(Command::Parry(true));
        hold(&mut script, 2);
        script.push(Command::Parry(false));
        hold(&mut script, 40);
        // Appui et relâchement entre deux pas : le coup part quand même.
        script.extend([Command::Action(true), Command::Action(false)]);
        hold(&mut script, 30);

        let keyboard = run_keyboard(&script);
        assert_eq!(keyboard, run_gamepad(&script));

        let mut game = LastStand::new(2, 1);
        let (mut struck, mut parries, mut before) = (Vec::new(), 0, ContenderAction::Neutral);
        for input in keyboard {
            game.advance(&[input, StepInput::default()]);
            let c = game.contender_view(0);
            if c.action != before {
                match c.action {
                    ContenderAction::Active => struck.push((c.strike, c.held_steps)),
                    ContenderAction::Parry => parries += 1,
                    _ => {}
                }
            }
            before = c.action;
        }
        assert_eq!(
            struck,
            [
                (Strike::Normal, 1),
                (Strike::Up, 1),
                (Strike::Normal, 1),
                (Strike::Down, 1),
                (Strike::Normal, 40),
                (Strike::Up, 20),
                (Strike::Normal, 0),
            ]
        );
        assert_eq!(parries, 1);
    }
}
