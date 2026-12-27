//! Tests des arènes (spec 016) : le vrai pas de mouvement du kit sur des solides fixes.

use alloc::vec::Vec;

use crate::UNITS_PER_PIXEL;
use crate::collision::{Obstacles, detect_surfaces};
use crate::geom::{Rect, Vec2};
use crate::input::{Button, Direction, Horizontal, StepInput, Vertical};
use crate::movement::{KitTuning, SHEET_TUNING};
use crate::player::PlayerState;
use crate::rng::Rng;
use crate::sandbox::move_player;

pub(super) const PX: i32 = UNITS_PER_PIXEL;

/// Copy of the private `SABRE_TUNING` of `games::sabre`: dash cooldown of 60 steps, hang.
pub(super) const SABRE_KIT: KitTuning = KitTuning {
    dash_cooldown: 60,
    ..SHEET_TUNING
};

/// Copy of the private `LAST_STAND_TUNING` of `games::last_stand`: no bunnyhop, no hang. The
/// game also removes Defense from the inputs: no dash.
pub(super) const LAST_STAND_KIT: KitTuning = KitTuning {
    bunnyhop: false,
    ceiling_hang: false,
    ..SHEET_TUNING
};

/// A stickman standing with its feet at (`x`, `feet`), in units.
pub(super) fn standing(solids: &[Rect], x: i32, feet: i32) -> PlayerState {
    let mut p = PlayerState::spawned(Vec2 { x, y: feet }, 0);
    detect_surfaces(&mut p, &Obstacles { solids });
    p
}

pub(super) fn advance(
    p: &mut PlayerState,
    input: &StepInput,
    step: u32,
    solids: &[Rect],
    kit: KitTuning,
) {
    move_player(p, input, step, &Obstacles { solids }, kit);
}

pub(super) fn free(solids: &[Rect], body: &Rect) -> bool {
    solids.iter().all(|s| !s.overlaps(body))
}

/// Standing on `floor`: on the ground, feet at its top, box over it.
pub(super) fn stands_on(p: &PlayerState, floor: &Rect) -> bool {
    let body = p.body_box();
    p.on_ground && p.pos.y == floor.min.y && body.min.x < floor.max.x && floor.min.x < body.max.x
}

/// Hanging under `solid`.
pub(super) fn hangs_under(p: &PlayerState, solid: &Rect) -> bool {
    let body = p.body_box();
    p.hanging && body.min.y == solid.max.y && body.min.x < solid.max.x && solid.min.x < body.max.x
}

/// Looks for a script without any dash, from a stickman standing on `from`, that makes `goal`
/// true: one direction held during a while, a jump pressed and held, at once or after a run-up,
/// and at most one more press (the double jump). `goal` is read after each step; `at_end` asks for it
/// after the last one only (a landing that lasts).
pub(super) fn some_jump_reaches(
    solids: &[Rect],
    kit: KitTuning,
    from: &Rect,
    second_press: bool,
    at_end: bool,
    goal: impl Fn(&PlayerState) -> bool,
) -> bool {
    let seconds: &[u32] = if second_press {
        &[u32::MAX, 16, 22, 28, 34]
    } else {
        &[u32::MAX]
    };
    let mut x = from.min.x;
    while x <= from.max.x {
        let start = standing(solids, x, from.min.y);
        x += 16 * PX;
        if !start.on_ground || !free(solids, &start.body_box()) {
            continue;
        }
        for side in [Horizontal::None, Horizontal::Left, Horizontal::Right] {
            for jump_at in [0u32, 8, 16, 24] {
                for delay in [0, 6, 12, 18, 24] {
                    for length in [8, 16, 30, 90] {
                        for &second in seconds {
                            let mut p = start.clone();
                            let mut reached = false;
                            for step in 1..=130 {
                                let t = step - 1;
                                let horizontal = if (delay..delay + length).contains(&t) {
                                    side
                                } else {
                                    Horizontal::None
                                };
                                let input = StepInput {
                                    direction: Direction {
                                        horizontal,
                                        vertical: Vertical::None,
                                    },
                                    jump: Button {
                                        pressed: t == jump_at
                                            || t == jump_at.saturating_add(second),
                                        held: t >= jump_at,
                                    },
                                    ..StepInput::default()
                                };
                                advance(&mut p, &input, step, solids, kit);
                                reached = goal(&p);
                                if reached && !at_end {
                                    return true;
                                }
                            }
                            if reached {
                                return true;
                            }
                        }
                    }
                }
            }
        }
    }
    false
}

/// How `some_way_reaches` goes to a floor above, or behind the edge of the one it starts from.
#[derive(Clone, Copy, Debug)]
pub(super) enum Way {
    /// A jump out on one side, then the double jump back in.
    OutAndBack,
    /// A jump to the wall, a wall jump off it, then the double jump.
    WallJump,
}

/// Looks for a script without any dash, from a stickman standing on `from`, that lands it on
/// `to` by `way`: towards one side, a jump, then `turn` steps later (`OutAndBack`) or `turn` steps
/// after the contact with the wall (`WallJump`, with a wall jump there) towards the other side, and
/// a double jump `second` steps after that.
pub(super) fn some_way_reaches(
    solids: &[Rect],
    kit: KitTuning,
    from: &Rect,
    to: &Rect,
    way: Way,
) -> bool {
    let mut x = from.min.x;
    while x <= from.max.x {
        let start = standing(solids, x, from.min.y);
        x += 16 * PX;
        if !start.on_ground || !free(solids, &start.body_box()) {
            continue;
        }
        for (side, back) in [
            (Horizontal::Left, Horizontal::Right),
            (Horizontal::Right, Horizontal::Left),
        ] {
            for turn in [0u32, 4, 8, 12, 16, 20, 24, 30] {
                for second in [8u32, 14, 20, 26, 32, 38] {
                    let mut p = start.clone();
                    // Step from which `turn` counts, then step of the turn.
                    let mut from_step = match way {
                        Way::OutAndBack => Some(0),
                        Way::WallJump => None,
                    };
                    let mut turned: Option<u32> = None;
                    for t in 0..180u32 {
                        if from_step.is_none() && !p.on_ground && (p.wall_left || p.wall_right) {
                            from_step = Some(t);
                        }
                        let turns = turned.is_none() && from_step.is_some_and(|f| t == f + turn);
                        if turns {
                            turned = Some(t);
                        }
                        let pressed = t == 0
                            || (turns && matches!(way, Way::WallJump))
                            || turned.is_some_and(|at| t == at + second);
                        let input = StepInput {
                            direction: Direction {
                                horizontal: if turned.is_some() { back } else { side },
                                vertical: Vertical::None,
                            },
                            jump: Button {
                                pressed,
                                held: true,
                            },
                            ..StepInput::default()
                        };
                        advance(&mut p, &input, t + 1, solids, kit);
                        if stands_on(&p, to) {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

/// Drawn inputs: each draw is held from 1 to 30 steps; a button is pressed at its first step.
pub(super) struct Drawn {
    rng: Rng,
    left: u32,
    input: StepInput,
    dash: bool,
}

impl Drawn {
    /// `dash` false: Defense is never touched.
    pub(super) fn new(seed: u64, dash: bool) -> Self {
        Self {
            rng: Rng::from_seed(seed),
            left: 0,
            input: StepInput::default(),
            dash,
        }
    }

    pub(super) fn next(&mut self) -> StepInput {
        if self.left == 0 {
            self.left = 1 + self.rng.below(30);
            let horizontal =
                [Horizontal::None, Horizontal::Left, Horizontal::Right][self.rng.below(3) as usize];
            let vertical =
                [Vertical::None, Vertical::Up, Vertical::Down][self.rng.below(3) as usize];
            let jump = self.rng.below(3) != 0;
            let defense = self.rng.below(5) == 0 && self.dash;
            let button = |held: bool, before: Button| Button {
                pressed: held && !before.held,
                held,
            };
            self.input = StepInput {
                direction: Direction {
                    horizontal,
                    vertical,
                },
                jump: button(jump, self.input.jump),
                defense: button(defense, self.input.defense),
                ..StepInput::default()
            };
        } else {
            self.input.jump.pressed = false;
            self.input.defense.pressed = false;
        }
        self.left -= 1;
        self.input
    }
}

/// Passage rule (spec 016, common rule 4): two solids that face each other touch or leave
/// 140 px at least, vertically and horizontally.
pub(super) fn check_passages(solids: &[Rect]) {
    for a in solids {
        for b in solids {
            let over_x = a.min.x < b.max.x && b.min.x < a.max.x;
            let over_y = a.min.y < b.max.y && b.min.y < a.max.y;
            if over_x && b.min.y >= a.max.y {
                let gap = b.min.y - a.max.y;
                assert!(gap == 0 || gap >= 140 * PX, "{a:?} {b:?}");
            }
            if over_y && b.min.x >= a.max.x {
                let gap = b.min.x - a.max.x;
                assert!(gap == 0 || gap >= 140 * PX, "{a:?} {b:?}");
            }
        }
    }
}

/// Stage rule (common rule 3): from one top to the next one up, 190 px at most.
pub(super) fn check_stage_heights(tops: impl Iterator<Item = i32>) {
    let mut tops: Vec<i32> = tops.collect();
    tops.sort_unstable();
    tops.dedup();
    for pair in tops.windows(2) {
        assert!(pair[1] - pair[0] <= 190 * PX, "{tops:?}");
    }
}

/// Mirror of `r` about the middle of a frame `width` units wide.
pub(super) fn mirrored(r: &Rect, width: i32) -> Rect {
    Rect {
        min: Vec2 {
            x: width - r.max.x,
            y: r.min.y,
        },
        max: Vec2 {
            x: width - r.min.x,
            y: r.max.y,
        },
    }
}
