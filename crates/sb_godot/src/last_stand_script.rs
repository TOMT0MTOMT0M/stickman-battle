//! Manches de Last Stand jouées par des entrées écrites d'avance : la vraie simulation, pour les
//! tests des poses et la suite d'images de la mêlée (`godot/tools/capture_last_stand_poses.gd`).
//! Rien ici ne sert en partie.

use sb_sim::{
    Button, ContenderView, Direction, Horizontal, LastStand, MiniGame, PlatformView, PlayerView,
    StepInput, Vertical,
};

use crate::view::units_to_px;

/// L'état lu après un pas.
pub struct Snapshot {
    pub step: u32,
    pub players: Vec<(PlayerView, ContenderView)>,
    pub platform: PlatformView,
    pub over: bool,
}

pub struct Script {
    pub game: LastStand,
    pub frames: Vec<Snapshot>,
}

/// Une entrée : `h` et `v` valent -1, 0 ou 1 (gauche/haut, droite/bas).
pub fn input(h: i32, v: i32) -> StepInput {
    StepInput {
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
        ..StepInput::default()
    }
}

/// Bouton appuyé à ce pas.
pub const PRESS: Button = Button {
    pressed: true,
    held: true,
};
/// Bouton tenu depuis un pas précédent.
pub const HELD: Button = Button {
    pressed: false,
    held: true,
};

impl Script {
    pub fn new(players: usize, seed: u64) -> Self {
        Self {
            game: LastStand::new(players, seed),
            frames: Vec::new(),
        }
    }

    /// Un pas : les joueurs non nommés ne touchent à rien.
    pub fn step(&mut self, pressed: &[(usize, StepInput)]) {
        let count = self.game.player_count();
        let mut inputs = vec![StepInput::default(); count];
        for &(slot, i) in pressed {
            inputs[slot] = i;
        }
        self.game.advance(&inputs);
        self.frames.push(Snapshot {
            step: self.game.step(),
            players: (0..count)
                .map(|i| (self.game.player_view(i), self.game.contender_view(i)))
                .collect(),
            platform: self.game.platform_view(),
            over: self.game.round_view().over_at != 0,
        });
    }

    pub fn wait(&mut self, steps: u32) {
        for _ in 0..steps {
            self.step(&[]);
        }
    }

    pub fn x(&self, slot: usize) -> f64 {
        units_to_px(self.game.player_view(slot).pos.x)
    }

    /// Fait marcher `slot` jusqu'à dépasser `target` (px).
    pub fn walk_to(&mut self, slot: usize, target: f64) {
        let way = if target > self.x(slot) { 1 } else { -1 };
        for _ in 0..600 {
            if (target - self.x(slot)) * f64::from(way) <= 0.0 {
                break;
            }
            self.step(&[(slot, input(way, 0))]);
        }
    }

    /// Les slots, du plus à gauche au plus à droite.
    pub fn left_to_right(&self) -> Vec<usize> {
        let mut slots: Vec<usize> = (0..self.game.player_count()).collect();
        slots.sort_by(|&a, &b| self.x(a).total_cmp(&self.x(b)));
        slots
    }
}

/// Une courte mêlée à trois : un coup paré au contact, un coup normal reçu, puis un coup vers le
/// bas sur une cible posée.
pub fn melee() -> Script {
    let mut s = Script::new(3, 1);
    let order = s.left_to_right();
    let (a, b, c) = (order[0], order[1], order[2]);
    // `b` se tourne vers `a`, qui vient au contact.
    s.step(&[(b, input(-1, 0))]);
    s.walk_to(a, s.x(b) - 70.0);
    s.wait(20);
    // Coup de `a`, paré par `b` au premier pas actif.
    s.step(&[(
        a,
        StepInput {
            action: PRESS,
            ..input(0, 0)
        },
    )]);
    s.wait(5);
    s.step(&[(
        b,
        StepInput {
            parry: PRESS,
            ..input(0, 0)
        },
    )]);
    s.wait(45);
    // `b` rattrape `a` et frappe.
    s.walk_to(b, s.x(a) + 70.0);
    s.wait(15);
    s.step(&[(
        b,
        StepInput {
            action: PRESS,
            ..input(0, 0)
        },
    )]);
    s.wait(50);
    // `c` saute sur `b` et frappe vers le bas en retombant.
    s.walk_to(c, s.x(b) + 120.0);
    s.wait(30);
    for i in 0..45 {
        let near = s.x(c) - s.x(b) < 30.0;
        let mut mine = input(if near { 0 } else { -1 }, 0);
        mine.jump = if i == 0 { PRESS } else { HELD };
        if i == 30 {
            mine.direction = input(0, 1).direction;
            mine.action = PRESS;
        }
        s.step(&[(c, mine)]);
    }
    s.wait(30);
    s
}
