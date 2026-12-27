//! Pilote de route (spec 007, tâche 13) : joue sur un parcours une route écrite dans un fichier
//! texte de `parkour/routes/`. Il lit la vue du joueur et appuie sur des touches, sans aucune règle.
//!
//! Une route est une suite de repères, un par ligne : `conditions : touches`. Le pilote attend le
//! premier repère, appuie quand toutes ses conditions sont vraies, puis attend le suivant (un seul
//! repère par pas). Les lignes vides et celles qui commencent par `#` sont ignorées.
//!
//! - Conditions : `x>N`, `x<N`, `y>N`, `y<N` (milieu des pieds, en px de simulation, y vers le
//!   bas), `t>N` (pas depuis le repère d'avant), `ground` (au sol), `falling` (en descente), `wall`
//!   (contre un mur, en l'air), `ceiling` (accroché), `ready` (dash rechargé).
//! - Touches : `left`, `right`, `still`, `up`, `down`, `level` changent la direction, gardée
//!   ensuite (`level` lâche haut et bas) ; `jump` appuie sur Sauter pendant `TAP_STEPS` pas ;
//!   `hold` le tient jusqu'à `release` ; `dash` appuie sur Défense.

use sb_sim::{
    Button, Direction, Horizontal, MiniGame, Parkour, PlayerView, Pose, SLIDE_HEIGHT, StepInput,
    UNITS_PER_PIXEL, Vertical,
};

/// Steps during which `jump` holds the button: 0.2 s, the length of an ordinary press.
const TAP_STEPS: u32 = 12;

#[derive(Clone, Copy)]
enum When {
    RightOf(i32),
    LeftOf(i32),
    Below(i32),
    Above(i32),
    Waited(u32),
    Ground,
    Falling,
    Wall,
    Ceiling,
    DashReady,
}

#[derive(Clone, Copy)]
enum Press {
    Horizontal(Horizontal),
    Vertical(Vertical),
    Jump,
    Hold,
    Release,
    Dash,
}

struct Cue {
    when: Vec<When>,
    presses: Vec<Press>,
}

pub struct Route {
    cues: Vec<Cue>,
    next: usize,
    /// Step of the last cue.
    since: u32,
    direction: Direction,
    /// Steps during which Jump is still held.
    jump_left: u32,
}

impl Route {
    /// Panics on a wrong line: only the files of the repository are read.
    pub fn parse(text: &str) -> Self {
        let cues = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(|line| {
                let (when, presses) = line.split_once(':').expect("conditions : keys");
                Cue {
                    when: when.split_whitespace().map(parse_when).collect(),
                    presses: presses.split_whitespace().map(parse_press).collect(),
                }
            })
            .collect();
        Route {
            cues,
            next: 0,
            since: 0,
            direction: Direction::default(),
            jump_left: 0,
        }
    }

    /// Cues not played yet.
    pub fn cues_left(&self) -> usize {
        self.cues.len() - self.next
    }

    /// The input of the next step of `game`.
    pub fn input(&mut self, game: &Parkour) -> StepInput {
        let me = game.player_view();
        let waited = game.step() - self.since;
        self.jump_left = self.jump_left.saturating_sub(1);
        let (mut jump, mut dash) = (false, false);
        if let Some(cue) = self.cues.get(self.next)
            && cue.when.iter().all(|&when| holds(when, &me, waited))
        {
            self.next += 1;
            self.since = game.step();
            for &press in &cue.presses {
                match press {
                    Press::Horizontal(side) => self.direction.horizontal = side,
                    Press::Vertical(side) => self.direction.vertical = side,
                    Press::Jump => (jump, self.jump_left) = (true, TAP_STEPS),
                    Press::Hold => (jump, self.jump_left) = (true, u32::MAX),
                    Press::Release => self.jump_left = 0,
                    Press::Dash => dash = true,
                }
            }
        }
        StepInput {
            direction: self.direction,
            jump: Button {
                pressed: jump,
                held: self.jump_left > 0,
            },
            defense: Button {
                pressed: dash,
                held: dash,
            },
            ..StepInput::default()
        }
    }
}

fn parse_when(word: &str) -> When {
    let number = |digits: &str| -> i32 { digits.parse().expect(word) };
    match word {
        "ground" => When::Ground,
        "falling" => When::Falling,
        "wall" => When::Wall,
        "ceiling" => When::Ceiling,
        "ready" => When::DashReady,
        _ => match word.split_at(2) {
            ("x>", n) => When::RightOf(number(n)),
            ("x<", n) => When::LeftOf(number(n)),
            ("y>", n) => When::Below(number(n)),
            ("y<", n) => When::Above(number(n)),
            ("t>", n) => When::Waited(number(n).try_into().expect(word)),
            _ => panic!("unknown condition: {word}"),
        },
    }
}

fn parse_press(word: &str) -> Press {
    match word {
        "left" => Press::Horizontal(Horizontal::Left),
        "right" => Press::Horizontal(Horizontal::Right),
        "still" => Press::Horizontal(Horizontal::None),
        "up" => Press::Vertical(Vertical::Up),
        "down" => Press::Vertical(Vertical::Down),
        "level" => Press::Vertical(Vertical::None),
        "jump" => Press::Jump,
        "hold" => Press::Hold,
        "release" => Press::Release,
        "dash" => Press::Dash,
        _ => panic!("unknown key: {word}"),
    }
}

fn holds(when: When, me: &PlayerView, waited: u32) -> bool {
    match when {
        When::RightOf(x) => me.pos.x > x * UNITS_PER_PIXEL,
        When::LeftOf(x) => me.pos.x < x * UNITS_PER_PIXEL,
        When::Below(y) => me.pos.y > y * UNITS_PER_PIXEL,
        When::Above(y) => me.pos.y < y * UNITS_PER_PIXEL,
        When::Waited(steps) => waited > steps,
        // The slide pose stays in the air after a slide jump: only the low box is on the ground.
        When::Ground => match me.pose {
            Pose::Idle | Pose::Run | Pose::Land => true,
            Pose::Slide => me.body_size.y == SLIDE_HEIGHT,
            _ => false,
        },
        When::Falling => me.vel.y > 0,
        When::Wall => me.pose == Pose::WallSlide,
        When::Ceiling => me.pose == Pose::Ceiling,
        When::DashReady => me.dash_cooldown == 0,
    }
}
