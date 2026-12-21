//! Manches entières de Last Stand pour les tests (spec 006, tâches 21 et 23) : un pilote qui tire
//! les entrées en lisant la partie, et la lecture des événements d'une manche dans les vues.
//!
//! Un seul fichier pour trois crates : `sb_sim` (partie longue figée, `tests/last_stand.rs`),
//! `sb_replay` (replay figé `last_stand.sbr`) et `sb_net` (match entier sous rollback, mesures).
//! Les deux autres l'incluent par `#[path]`. Il ne passe que par l'interface publique de
//! `sb_sim`. Il ne contient aucune règle : il lit les vues et choisit des touches.
//!
//! **Pilote** (`Pilot`). Des entrées tirées sans regarder la partie font tomber tout le monde
//! avant 20 s. Celui-ci joue pour que la manche aille jusqu'à la mort subite (70 s) et traverse
//! toutes les règles : chaque joueur poursuit le plus proche, frappe à portée (coup normal, vers
//! le haut, vers le bas, chargé), pare une préparation en face, revient vers la plateforme quand
//! il en sort, remonte quand il est accroché. L'envie de frapper fort suit le temps : elle baisse
//! quand il reste moins de joueurs que prévu à ce moment de la manche (`expected_in_play`), et
//! elle est entière en mort subite. Un éliminé continue d'appuyer au hasard : ses entrées
//! circulent, la simulation doit les ignorer.
//!
//! Les valeurs figées (`FROZEN_LAST_STAND_RUN`, `last_stand.sbr`) dépendent de ce fichier : le
//! changer oblige à les réenregistrer, sans monter `SIM_VERSION`.

// Each test crate uses its own part of this file.
#![allow(dead_code)]

use sb_sim::{
    BODY_HEIGHT, Button, ContenderAction, Facing, Horizontal, LastStand, LedgeSide, MiniGame,
    PlayerView, StepInput, Strike, UNITS_PER_PIXEL, Vertical,
};

const PX: i32 = UNITS_PER_PIXEL;

/// Steps at which the platform shrinks (spec 006 criterion 5), repeated here to see them pass.
pub const SHRINK_STEPS: [u32; 5] = [600, 1200, 1800, 2400, 3000];

/// First step of the sudden death (criterion 7).
pub const SUDDEN_DEATH_STEP: u32 = 4200;

/// Test-only draw, fixed seed: SplitMix64, as in the other tests of the workspace.
pub struct Draw(pub u64);

impl Draw {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Integer in `[0, n[`, from the high 32 bits of one draw (ADR 0002).
    pub fn below(&mut self, n: u32) -> u32 {
        u32::try_from(((self.next_u64() >> 32) * u64::from(n)) >> 32).unwrap()
    }

    /// True one time in `n`.
    fn one_in(&mut self, n: u32) -> bool {
        self.below(n) == 0
    }
}

// ---------------------------------------------------------------------------------------------
// The pilot.

/// Gap between two bodies under which the pilot strikes, from middle to middle: within the 90 px
/// of the zone of a strike plus half a body.
const REACH: i32 = 85 * PX;

/// Room to the edge under which a player on the platform turns back to the middle.
const EDGE: i32 = 70 * PX;

/// Room to the edge above which a sparring strike is thrown (it does not throw its target off).
const SPAR_ROOM: i32 = 260 * PX;

/// What one player has in hand between two steps.
#[derive(Clone, Copy, Default)]
struct Hand {
    last: StepInput,
    /// Steps during which Action, Jump and Parry are still held.
    action_left: u32,
    jump_left: u32,
    parry_left: u32,
}

/// Draws the inputs of a round while reading it (module doc).
pub struct Pilot {
    draw: Draw,
    hands: Vec<Hand>,
}

/// The number of players the pilot wants in play at `step`: from N − 1 at the start to 2 at the
/// sudden death. Above it, it fights to throw off; at or under it, it spars.
fn expected_in_play(players: usize, step: u32) -> u32 {
    let start = u32::try_from(players - 1).unwrap();
    let fall = start.saturating_sub(2) * step / SUDDEN_DEATH_STEP;
    (start - fall).max(2)
}

fn towards(from: i32, to: i32) -> Horizontal {
    match to.cmp(&from) {
        std::cmp::Ordering::Greater => Horizontal::Right,
        std::cmp::Ordering::Less => Horizontal::Left,
        std::cmp::Ordering::Equal => Horizontal::None,
    }
}

impl Pilot {
    pub fn new(seed: u64, players: usize) -> Self {
        Pilot {
            draw: Draw(seed),
            hands: vec![Hand::default(); players],
        }
    }

    /// The inputs of the next step of `game`, slot by slot.
    pub fn inputs(&mut self, game: &LastStand) -> Vec<StepInput> {
        (0..self.hands.len())
            .map(|slot| self.input(game, slot))
            .collect()
    }

    fn input(&mut self, game: &LastStand, slot: usize) -> StepInput {
        let draw = &mut self.draw;
        let mut hand = self.hands[slot];
        let mut input = hand.last;
        let release = |button: &mut Button, left: &mut u32| {
            *left = left.saturating_sub(1);
            *button = Button {
                pressed: false,
                held: *left > 0,
            };
        };
        release(&mut input.action, &mut hand.action_left);
        release(&mut input.jump, &mut hand.jump_left);
        release(&mut input.parry, &mut hand.parry_left);
        input.defense = if draw.one_in(60) { PRESSED } else { OFF };
        // A direction kept for a while, whatever happens.
        if draw.one_in(20) {
            input.direction.horizontal =
                [Horizontal::None, Horizontal::Left, Horizontal::Right][draw.below(3) as usize];
        }
        if draw.one_in(40) {
            input.direction.vertical =
                [Vertical::None, Vertical::Up, Vertical::Down][draw.below(3) as usize];
        }
        if draw.one_in(50) {
            press(&mut input.jump, &mut hand.jump_left, 1 + draw.below(20));
        }

        let me = game.player_view(slot);
        let contender = game.contender_view(slot);
        if contender.eliminated_at != 0 {
            // Out: random presses, which the game ignores.
            if draw.one_in(30) {
                press(&mut input.action, &mut hand.action_left, 1 + draw.below(40));
            }
            if draw.one_in(40) {
                press(&mut input.parry, &mut hand.parry_left, 1 + draw.below(5));
            }
        } else {
            play(draw, &mut hand, &mut input, game, slot, &me);
        }
        hand.last = input;
        self.hands[slot] = hand;
        input
    }
}

/// The choices of a player in play.
fn play(
    draw: &mut Draw,
    hand: &mut Hand,
    input: &mut StepInput,
    game: &LastStand,
    slot: usize,
    me: &PlayerView,
) {
    let platform = game.platform_view();
    let round = game.round_view();
    let contender = game.contender_view(slot);
    let middle = (platform.left + platform.right) / 2;
    let home = towards(me.pos.x, middle);

    // Hanging from the ledge: climb back after a while, or let go at the end.
    if contender.ledge_side != LedgeSide::None {
        input.direction.horizontal = home;
        if draw.one_in(20) {
            press(&mut input.jump, &mut hand.jump_left, 12);
        }
        return;
    }
    let room = (me.pos.x - platform.left).min(platform.right - me.pos.x);
    // Off the platform: back to it, the double jump late, sometimes no direction (to fall along
    // the flank and grab it).
    if room < 0 || me.pos.y > platform.top {
        input.direction.horizontal = home;
        let falling = me.vel.y > 0 && me.pos.y > platform.top - 30 * PX;
        if falling && draw.one_in(6) {
            press(&mut input.jump, &mut hand.jump_left, 15);
        }
        return;
    }

    let Some(target) = nearest(game, slot, me) else {
        return;
    };
    let other = game.player_view(target);
    let toward = towards(me.pos.x, other.pos.x);
    let dx = (other.pos.x - me.pos.x).abs();
    let dy = other.pos.y - me.pos.y;
    let level = dy.abs() < BODY_HEIGHT / 2;
    let fights = round.sudden_death
        || u32::from(round.in_play) > expected_in_play(game.player_count(), game.step());

    // Close to the edge: back, most of the time.
    if room < EDGE && !draw.one_in(6) {
        input.direction.horizontal = home;
    } else if dx > REACH && draw.one_in(8) {
        input.direction.horizontal = toward;
    }
    if hand.action_left > 0 {
        // Charging: turned towards the target now and then.
        if draw.one_in(5) {
            input.direction.horizontal = toward;
        }
        return;
    }

    // Against a strike in preparation or in charge, facing me: a parry, facing it.
    let threat = game.contender_view(target);
    let faces_me = match other.facing {
        Facing::Right => me.pos.x >= other.pos.x,
        Facing::Left => me.pos.x <= other.pos.x,
    };
    let threatens = matches!(
        threat.action,
        ContenderAction::Preparation | ContenderAction::Charging
    );
    if threatens && faces_me && level && dx < REACH && draw.one_in(9) {
        input.direction.horizontal = toward;
        press(&mut input.parry, &mut hand.parry_left, 1 + draw.below(4));
        return;
    }
    if draw.one_in(400) {
        press(&mut input.parry, &mut hand.parry_left, 1);
        return;
    }

    // A strike.
    let wanted = if fights {
        draw.one_in(7)
    } else {
        room > SPAR_ROOM && draw.one_in(20)
    };
    if !wanted || dx > REACH {
        return;
    }
    let beyond = BODY_HEIGHT / 2..BODY_HEIGHT + 60 * PX;
    let (above, under) = (beyond.contains(&-dy), beyond.contains(&dy));
    if !(level || above || under) {
        return;
    }
    input.direction.horizontal = toward;
    input.direction.vertical = if above {
        Vertical::Up
    } else if under {
        Vertical::Down
    } else {
        [
            Vertical::None,
            Vertical::None,
            Vertical::None,
            Vertical::Up,
            Vertical::Down,
        ][draw.below(5) as usize]
    };
    // A charge when it fights to throw off, a tap otherwise.
    let held = if fights && draw.one_in(2) {
        8 + draw.below(40)
    } else {
        1 + draw.below(4)
    };
    press(&mut input.action, &mut hand.action_left, held);
}

/// The nearest other player in play.
fn nearest(game: &LastStand, slot: usize, me: &PlayerView) -> Option<usize> {
    (0..game.player_count())
        .filter(|&other| other != slot && game.contender_view(other).eliminated_at == 0)
        .min_by_key(|&other| {
            let at = game.player_view(other).pos;
            ((at.x - me.pos.x).abs().max((at.y - me.pos.y).abs()), other)
        })
}

const OFF: Button = Button {
    pressed: false,
    held: false,
};
const PRESSED: Button = Button {
    pressed: true,
    held: true,
};

/// Presses `button` now and holds it for `steps` steps, this one included.
fn press(button: &mut Button, left: &mut u32, steps: u32) {
    *button = PRESSED;
    *left = steps;
}

/// The inputs of a round, drawn from `draw_seed` while reading a game of `players` players and
/// seed `game_seed` that receives them `delay` steps later (0, or the input delay of a session
/// under GGRS, the empty input before). `inputs[i][slot]` is the input number `i` of `slot`.
///
/// Drawn until `after_over` steps after the end of the round, `max_steps` at most. Also returns
/// the step at which the round ended, 0 if it did not.
pub fn round_inputs(
    players: usize,
    game_seed: u64,
    draw_seed: u64,
    delay: usize,
    after_over: u32,
    max_steps: usize,
) -> (Vec<Vec<StepInput>>, u32) {
    let mut pilot = Pilot::new(draw_seed, players);
    let mut game = LastStand::new(players, game_seed);
    let mut inputs: Vec<Vec<StepInput>> = Vec::new();
    while inputs.len() < max_steps {
        let over_at = game.round_view().over_at;
        if over_at != 0 && game.step() >= over_at + after_over {
            break;
        }
        inputs.push(pilot.inputs(&game));
        let received = (inputs.len() - 1).checked_sub(delay).map_or_else(
            || vec![StepInput::default(); players],
            |index| inputs[index].clone(),
        );
        game.advance(&received);
    }
    let over_at = game.round_view().over_at;
    (inputs, over_at)
}

// ---------------------------------------------------------------------------------------------
// The events of a round.

/// What happened at a step, one bit per event and per slot: `Event::mask`.
pub type Events = u128;

/// An event of a round, read in the views right after a step. The first ones are per player, the
/// last three belong to the round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The active steps of a strike start (criteria 10 and 11), by kind.
    StrikeNormal,
    StrikeUp,
    StrikeDown,
    /// A charge starts (criterion 13).
    Charge,
    /// The active steps of a strike held more than its preparation start: a charged strike.
    ChargedStrike,
    /// A strike is sent back (criterion 16).
    Parry,
    /// A parry window closes on nothing (criterion 15).
    MissedParry,
    /// The player is knocked back (criterion 12), by a strike or by a parry.
    Knockback,
    /// The player grabs the ledge (criterion 18).
    Grab,
    /// The player is eliminated (criterion 8).
    Elimination,
    /// The platform shrinks (criterion 5).
    Shrink,
    /// The sudden death starts, the round still going on (criterion 7).
    SuddenDeath,
    /// The round ends (criterion 9).
    Over,
}

impl Event {
    pub const ALL: [Event; 13] = [
        Event::StrikeNormal,
        Event::StrikeUp,
        Event::StrikeDown,
        Event::Charge,
        Event::ChargedStrike,
        Event::Parry,
        Event::MissedParry,
        Event::Knockback,
        Event::Grab,
        Event::Elimination,
        Event::Shrink,
        Event::SuddenDeath,
        Event::Over,
    ];

    /// The bits of this event, one per slot (bit 0 alone for an event of the round).
    pub fn mask(self) -> Events {
        0xff << (8 * self as u32)
    }

    fn at(self, slot: usize) -> Events {
        1 << (8 * self as usize + slot)
    }

    /// Whether the inputs decide at which step it happens: the shrinking and the sudden death only
    /// follow the step.
    pub fn follows_the_inputs(self) -> bool {
        !matches!(self, Event::Shrink | Event::SuddenDeath)
    }
}

/// The events of the last step of `game`, read in its views alone: a rollback that replays this
/// step reads the same ones.
pub fn events(game: &LastStand) -> Events {
    let step = game.step();
    let mut events = 0;
    if step == 0 {
        return events;
    }
    for slot in 0..game.player_count() {
        let c = game.contender_view(slot);
        let mut set = |event: Event, happened: bool| {
            if happened {
                events |= event.at(slot);
            }
        };
        if c.eliminated_at == 0 || c.eliminated_at == step {
            let starts = |action| c.action == action && c.action_since == step;
            let active = starts(ContenderAction::Active);
            set(Event::StrikeNormal, active && c.strike == Strike::Normal);
            set(Event::StrikeUp, active && c.strike == Strike::Up);
            set(Event::StrikeDown, active && c.strike == Strike::Down);
            set(Event::Charge, starts(ContenderAction::Charging));
            set(Event::ChargedStrike, active && c.held_steps > 6);
            set(Event::MissedParry, starts(ContenderAction::ParryMissed));
        }
        set(Event::Parry, c.parried_at == step);
        set(Event::Knockback, c.hit_at == step);
        set(Event::Grab, c.ledge_since == step);
        set(Event::Elimination, c.eliminated_at == step);
    }
    let round = game.round_view();
    if round.over_at == 0 || round.over_at == step {
        if SHRINK_STEPS.contains(&step) {
            events |= Event::Shrink.at(0);
        }
        if step == SUDDEN_DEATH_STEP {
            events |= Event::SuddenDeath.at(0);
        }
    }
    if round.over_at == step {
        events |= Event::Over.at(0);
    }
    events
}

/// How many times each event of `Event::ALL` is in `events` (one element per step).
pub fn count(events: &[Events]) -> [u32; Event::ALL.len()] {
    Event::ALL.map(|event| {
        events
            .iter()
            .map(|step| (step & event.mask()).count_ones())
            .sum()
    })
}

/// `counts`, as `count` gives them, with the name of each event.
pub fn named(counts: &[u32; Event::ALL.len()]) -> String {
    Event::ALL
        .iter()
        .zip(counts)
        .map(|(event, count)| format!("{event:?} {count}"))
        .collect::<Vec<_>>()
        .join(", ")
}
