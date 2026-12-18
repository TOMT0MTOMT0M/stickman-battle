//! Collisions contre les solides, correction de coin et détection des surfaces
//! (spec 001, critères 9 et 24 ; ADR 0002, règle de collision).
//!
//! Chaque axe est balayé sur tout son déplacement du pas : le stickman s'arrête contre le
//! premier solide rencontré, quelles que soient sa vitesse et l'épaisseur du solide. Rien ne
//! peut donc être traversé. Un solide qui chevauche déjà la boîte est ignoré, pour qu'elle
//! puisse en sortir. C'est pourquoi la boîte basse de la glissade ne redevient debout qu'après
//! une vérification exacte de la place (`fits`).

use crate::UNITS_PER_PIXEL;
use crate::geom::{Rect, Vec2};
use crate::math::integrate_axis;
use crate::player::PlayerState;

/// Widest head overlap fixed by the corner correction: 4 px, i.e. 1 to 1 024 units
/// (criterion 9). 1 025 units bump.
pub(crate) const CORNER_TOLERANCE: i32 = 4 * UNITS_PER_PIXEL;

/// What a body collides with: the solids of an arena.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Obstacles<'a> {
    pub(crate) solids: &'a [Rect],
}

impl Obstacles<'_> {
    fn rects(&self) -> impl Iterator<Item = Rect> + '_ {
        self.solids.iter().copied()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    X,
    Y,
}

impl Axis {
    fn other(self) -> Axis {
        match self {
            Axis::X => Axis::Y,
            Axis::Y => Axis::X,
        }
    }

    /// Start (included) and end (excluded) of `r` on this axis.
    fn span(self, r: &Rect) -> (i32, i32) {
        match self {
            Axis::X => (r.min.x, r.max.x),
            Axis::Y => (r.min.y, r.max.y),
        }
    }
}

/// The two rectangles share at least one unit on `axis`. Touching ends do not overlap.
fn overlap_on(axis: Axis, a: &Rect, b: &Rect) -> bool {
    let (a0, a1) = axis.span(a);
    let (b0, b1) = axis.span(b);
    a0 < b1 && b0 < a1
}

/// Gap (>= 0) between `body` and the nearest solid it would hit moving by `d` (not 0) on
/// `axis`, or `None` if the whole move is free. A move that ends exactly in contact is free.
fn sweep(obstacles: &Obstacles, body: &Rect, axis: Axis, d: i32) -> Option<i32> {
    let (lo, hi) = axis.span(body);
    let mut nearest: Option<i32> = None;
    for r in obstacles.rects() {
        if !overlap_on(axis.other(), &r, body) {
            continue;
        }
        let (r_lo, r_hi) = axis.span(&r);
        let gap = if d > 0 {
            if r_lo < hi {
                continue; // behind, or already overlapping
            }
            r_lo - hi
        } else {
            if r_hi > lo {
                continue;
            }
            lo - r_hi
        };
        if gap < d.abs() && nearest.is_none_or(|n| gap < n) {
            nearest = Some(gap);
        }
    }
    nearest
}

/// Moves the player for one step, horizontal axis then vertical axis, then detects the
/// surfaces for the next step (criterion 24). `v0`: speed after dash and jumps, `v1`: speed
/// after gravity and accelerations. `vel` ends at `v1`, or at 0 on a blocked axis, whose
/// position goes to the contact and whose remainder goes to 0 (ADR 0002). Returns true when
/// the horizontal move was blocked, even if the vertical move then leaves the contact.
pub(crate) fn move_and_collide(
    player: &mut PlayerState,
    obstacles: &Obstacles,
    v0: Vec2,
    v1: Vec2,
) -> bool {
    player.vel = v1;
    let x_blocked = move_axis(player, obstacles, Axis::X, v0.x, v1.x);
    move_axis(player, obstacles, Axis::Y, v0.y, v1.y);
    detect_surfaces(player, obstacles);
    x_blocked
}

/// Moves one axis; returns true when a solid blocked it. A move that ends exactly in contact is
/// not blocked.
fn move_axis(
    player: &mut PlayerState,
    obstacles: &Obstacles,
    axis: Axis,
    v0: i32,
    v1: i32,
) -> bool {
    let (pos, rem) = match axis {
        Axis::X => (player.pos.x, player.rem_x),
        Axis::Y => (player.pos.y, player.rem_y),
    };
    let (target, target_rem) = integrate_axis(pos, rem, v0, v1);
    let d = target - pos;
    if d == 0 {
        set_axis(player, axis, target, target_rem);
        return false;
    }
    let body = player.body_box();
    let Some(gap) = sweep(obstacles, &body, axis, d) else {
        set_axis(player, axis, target, target_rem);
        return false;
    };
    // Rising: the corner correction comes first (criterion 9).
    if axis == Axis::Y
        && d < 0
        && let Some(shift) = corner_shift(obstacles, &body, d, gap)
    {
        // Imposed position on x: its remainder goes to 0, speeds are kept (ADR 0002).
        player.place_x(player.pos.x + shift);
        return match sweep(obstacles, &player.body_box(), axis, d) {
            None => {
                set_axis(player, axis, target, target_rem);
                false
            }
            Some(gap) => {
                block(player, axis, pos - gap);
                true
            }
        };
    }
    block(player, axis, pos + gap * d.signum());
    true
}

/// Imposed horizontal move of `d` units in one go (a recoil, ADR 0009 point 5): the body sweeps
/// the solids and stops against the first one it meets, with the collision rule of ADR 0002
/// (position at the contact, speed at 0); the rest of the move is lost. Either way the x
/// remainder goes back to 0, and the contacts are read again for the next step. Returns true
/// when a solid stopped the move.
pub(crate) fn push_x(player: &mut PlayerState, obstacles: &Obstacles, d: i32) -> bool {
    let gap = if d == 0 {
        None
    } else {
        sweep(obstacles, &player.body_box(), Axis::X, d)
    };
    let blocked = match gap {
        None => {
            player.place_x(player.pos.x + d);
            false
        }
        Some(gap) => {
            block(player, Axis::X, player.pos.x + gap * d.signum());
            true
        }
    };
    detect_surfaces(player, obstacles);
    blocked
}

fn set_axis(player: &mut PlayerState, axis: Axis, pos: i32, rem: u8) {
    match axis {
        Axis::X => (player.pos.x, player.rem_x) = (pos, rem),
        Axis::Y => (player.pos.y, player.rem_y) = (pos, rem),
    }
}

/// Collision on `axis`: position at the contact, speed and remainder at 0.
fn block(player: &mut PlayerState, axis: Axis, contact: i32) {
    match axis {
        Axis::X => {
            player.place_x(contact);
            player.vel.x = 0;
        }
        Axis::Y => {
            player.place_y(contact);
            player.vel.y = 0;
        }
    }
}

/// Corner correction (criterion 9). The head, rising by `d` (< 0), hits solids `gap` units
/// above. If they overlap the box by 1 024 units at most on one side, returns the horizontal
/// shift that clears them. `None` when the stickman bumps: overlap too wide, the shift itself
/// blocked, or the shifted head blocked no higher than the corner (occupied space).
fn corner_shift(obstacles: &Obstacles, body: &Rect, d: i32, gap: i32) -> Option<i32> {
    let level = body.min.y - gap;
    let (mut right, mut left) = (0, 0);
    for r in obstacles.rects() {
        if r.max.y == level && overlap_on(Axis::X, &r, body) {
            right = right.max(r.max.x - body.min.x);
            left = left.max(body.max.x - r.min.x);
        }
    }
    // With a 28 px body, at most one side is within the tolerance; the smaller goes first.
    let candidates = if right < left {
        [right, -left]
    } else {
        [-left, right]
    };
    candidates.into_iter().find(|&shift| {
        if shift.abs() > CORNER_TOLERANCE || sweep(obstacles, body, Axis::X, shift).is_some() {
            return false;
        }
        let shifted = Rect {
            min: Vec2 {
                x: body.min.x + shift,
                y: body.min.y,
            },
            max: Vec2 {
                x: body.max.x + shift,
                y: body.max.y,
            },
        };
        sweep(obstacles, &shifted, Axis::Y, d).is_none_or(|g| g > gap)
    })
}

/// The head of `body` touches (gap of 0) a ceiling that is only a corner which the correction
/// clears on the next rise (criterion 9): what `move_axis` would do for any rise from there.
/// With a gap of 0, the move length does not matter, so -1 stands for every rise.
pub(crate) fn corner_clears(obstacles: &Obstacles, body: &Rect) -> bool {
    corner_shift(obstacles, body, -1, 0).is_some_and(|shift| shift != 0)
}

/// Exact room check: `body` shares no unit of area with any solid. Touching is allowed. The
/// sweep ignores a solid that already overlaps the box, so a box that grows (48 to 96 px) must
/// pass this check first, or it would go through the solid.
pub(crate) fn fits(obstacles: &Obstacles, body: &Rect) -> bool {
    obstacles.rects().all(|r| !r.overlaps(body))
}

/// Contacts for the next step: a solid touching the feet, the head, the left or the right
/// side of the box, with a gap of 0 and at least one unit of common edge.
pub(crate) fn detect_surfaces(player: &mut PlayerState, obstacles: &Obstacles) {
    let body = player.body_box();
    let (mut ground, mut ceiling, mut left, mut right) = (false, false, false, false);
    for r in obstacles.rects() {
        if overlap_on(Axis::X, &r, &body) {
            ground |= r.min.y == body.max.y;
            ceiling |= r.max.y == body.min.y;
        }
        if overlap_on(Axis::Y, &r, &body) {
            left |= r.max.x == body.min.x;
            right |= r.min.x == body.max.x;
        }
    }
    player.on_ground = ground;
    player.on_ceiling = ceiling;
    player.wall_left = left;
    player.wall_right = right;
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::*;
    use crate::player::{BODY_HEIGHT, BODY_WIDTH};
    use crate::rng::Rng;

    const PX: i32 = UNITS_PER_PIXEL;
    const HALF: i32 = BODY_WIDTH / 2;
    /// Jump speed (1 131 px/s) and dash speed (1 600 px/s), in units per second.
    const JUMP: i32 = 1131 * PX;
    const DASH: i32 = 1600 * PX;

    fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
        Rect {
            min: Vec2 { x: x0, y: y0 },
            max: Vec2 { x: x1, y: y1 },
        }
    }

    fn px_rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
        rect(x0 * PX, y0 * PX, x1 * PX, y1 * PX)
    }

    fn world(solids: &[Rect]) -> Obstacles<'_> {
        Obstacles { solids }
    }

    fn at(x: i32, y: i32) -> PlayerState {
        PlayerState::spawned(Vec2 { x, y }, 0)
    }

    /// One step at constant speed `v` (v0 = v1).
    fn push(p: &mut PlayerState, solids: &[Rect], v: Vec2) {
        move_and_collide(p, &world(solids), v, v);
    }

    fn vx(x: i32) -> Vec2 {
        Vec2 { x, y: 0 }
    }

    fn vy(y: i32) -> Vec2 {
        Vec2 { x: 0, y }
    }

    /// Speed that moves exactly `units` per step with a remainder of 0.
    fn per_step(units: i32) -> i32 {
        units * 60
    }

    /// Thin wall, 16 px wide, from x = 100 px, tall enough for any test body.
    const WALL: Rect = Rect {
        min: Vec2 { x: 100 * PX, y: 0 },
        max: Vec2 {
            x: 116 * PX,
            y: 400 * PX,
        },
    };

    // ADR 0002 : sur l'axe bloqué, position au contact, vitesse et reste à 0 ; l'autre axe
    // garde sa vitesse et son reste. À droite puis à gauche, à 1 unité près.
    #[test]
    fn horizontal_collision_stops_at_contact_both_ways() {
        let feet = 200 * PX;
        for gap in [0, 1, 255, 5000] {
            // From the left of the wall, moving right by gap + 1: blocked.
            let mut p = at(WALL.min.x - HALF - gap, feet);
            p.rem_y = 33;
            push(
                &mut p,
                &[WALL],
                Vec2 {
                    x: per_step(gap + 1),
                    y: 7,
                },
            );
            assert_eq!(p.pos.x, WALL.min.x - HALF, "gap {gap}");
            assert_eq!((p.vel.x, p.rem_x), (0, 0));
            assert_eq!((p.vel.y, p.rem_y), (7, 47), "other axis untouched");
            assert!(p.wall_right && !p.wall_left);

            // Mirrored, from the right of the wall.
            let mut p = at(WALL.max.x + HALF + gap, feet);
            p.rem_y = 33;
            push(
                &mut p,
                &[WALL],
                Vec2 {
                    x: -per_step(gap + 1),
                    y: 7,
                },
            );
            assert_eq!(p.pos.x, WALL.max.x + HALF, "gap {gap}");
            assert_eq!((p.vel.x, p.rem_x), (0, 0));
            assert_eq!((p.vel.y, p.rem_y), (7, 47));
            assert!(p.wall_left && !p.wall_right);
        }
    }

    // Un déplacement qui finit pile au contact n'est pas une collision : la vitesse reste.
    #[test]
    fn ending_exactly_in_contact_is_not_a_collision() {
        let feet = 200 * PX;
        for gap in [1, 9, 2304] {
            let mut p = at(WALL.min.x - HALF - gap, feet);
            push(&mut p, &[WALL], vx(per_step(gap)));
            assert_eq!(p.pos.x, WALL.min.x - HALF);
            assert_eq!(p.vel.x, per_step(gap));
            assert!(p.wall_right);

            let mut p = at(WALL.max.x + HALF + gap, feet);
            push(&mut p, &[WALL], vx(-per_step(gap)));
            assert_eq!(p.pos.x, WALL.max.x + HALF);
            assert_eq!(p.vel.x, -per_step(gap));
            assert!(p.wall_left);
        }
    }

    // Cas limite « vitesse maximale contre un mur fin : aucune traversée », sur les deux
    // axes et dans les deux sens, pour des murs de 16 px et d'une seule unité.
    #[test]
    fn no_tunnelling_through_thin_solids_at_any_speed() {
        let speeds = [DASH, 1500 * PX, JUMP, (1 << 30) - 60];
        for thickness in [1, 16 * PX] {
            let wall = rect(100 * PX, 0, 100 * PX + thickness, 400 * PX);
            let floor = rect(0, 300 * PX, 400 * PX, 300 * PX + thickness);
            for v in speeds {
                // Distance covered in one step, then starting offsets within it.
                let d = 2 * v / 120;
                for offset in [0, 1, d / 2, d - 1] {
                    let mut p = at(wall.min.x - HALF - offset, 200 * PX);
                    push(&mut p, &[wall], vx(v));
                    assert_eq!(
                        p.pos.x,
                        wall.min.x - HALF,
                        "right, {thickness} {v} {offset}"
                    );

                    let mut p = at(wall.max.x + HALF + offset, 200 * PX);
                    push(&mut p, &[wall], vx(-v));
                    assert_eq!(p.pos.x, wall.max.x + HALF, "left, {thickness} {v} {offset}");

                    let mut p = at(200 * PX, floor.min.y - offset);
                    push(&mut p, &[floor], vy(v));
                    assert_eq!(p.pos.y, floor.min.y, "down, {thickness} {v} {offset}");
                    assert!(p.on_ground);

                    let mut p = at(200 * PX, floor.max.y + BODY_HEIGHT + offset);
                    push(&mut p, &[floor], vy(-v));
                    assert_eq!(
                        p.pos.y,
                        floor.max.y + BODY_HEIGHT,
                        "up, {thickness} {v} {offset}"
                    );
                    assert!(p.on_ceiling);
                }
            }
        }
    }

    #[test]
    fn landing_and_head_bump_reset_the_vertical_axis() {
        let floor = px_rect(0, 300, 400, 316);
        let mut p = at(200 * PX, 290 * PX);
        p.rem_x = 5;
        move_and_collide(
            &mut p,
            &world(&[floor]),
            Vec2 { x: 3, y: 1500 * PX },
            Vec2 { x: 3, y: 1500 * PX },
        );
        assert_eq!(p.pos.y, 300 * PX);
        assert_eq!((p.vel.y, p.rem_y), (0, 0));
        assert_eq!((p.vel.x, p.rem_x), (3, 11));
        assert!(p.on_ground && !p.on_ceiling && !p.wall_left && !p.wall_right);

        // Head against the underside, well inside: no corner, a plain bump.
        let mut p = at(200 * PX, 316 * PX + BODY_HEIGHT + 10);
        p.rem_y = 99;
        push(&mut p, &[floor], vy(-JUMP));
        assert_eq!(p.pos.y, 316 * PX + BODY_HEIGHT);
        assert_eq!((p.vel.y, p.rem_y), (0, 0));
        assert!(p.on_ceiling && !p.on_ground);
    }

    // Détection à la fin du pas, à 1 unité près : écart de 0 = contact, écart de 1 = rien ;
    // une arête commune d'une unité suffit, des coins qui se touchent ne comptent pas.
    #[test]
    fn surfaces_are_detected_with_a_gap_of_zero_only() {
        let block = px_rect(100, 100, 200, 200);
        let detect = |x: i32, y: i32| {
            let mut p = at(x, y);
            detect_surfaces(&mut p, &world(&[block]));
            (p.on_ground, p.on_ceiling, p.wall_left, p.wall_right)
        };
        let mid_x = 150 * PX;
        let mid_y = 180 * PX;
        // Ground: feet on the top face.
        assert_eq!(detect(mid_x, block.min.y), (true, false, false, false));
        assert_eq!(detect(mid_x, block.min.y - 1), (false, false, false, false));
        // Ground at the edges: one unit of common edge, then none.
        assert!(detect(block.min.x - HALF + 1, block.min.y).0);
        assert!(!detect(block.min.x - HALF, block.min.y).0);
        assert!(detect(block.max.x + HALF - 1, block.min.y).0);
        assert!(!detect(block.max.x + HALF, block.min.y).0);
        // Ceiling: head on the bottom face.
        let under = block.max.y + BODY_HEIGHT;
        assert_eq!(detect(mid_x, under), (false, true, false, false));
        assert_eq!(detect(mid_x, under + 1), (false, false, false, false));
        // Walls: the block on the left, then on the right.
        assert_eq!(
            detect(block.max.x + HALF, mid_y),
            (false, false, true, false)
        );
        assert_eq!(
            detect(block.max.x + HALF + 1, mid_y),
            (false, false, false, false)
        );
        assert_eq!(
            detect(block.min.x - HALF, mid_y),
            (false, false, false, true)
        );
        assert_eq!(
            detect(block.min.x - HALF - 1, mid_y),
            (false, false, false, false)
        );
        // Corner to corner: nothing.
        assert_eq!(
            detect(block.max.x + HALF, block.min.y),
            (false, false, false, false)
        );
    }

    // Critère 24 : collisions horizontales, puis verticales. En diagonale vers le coin
    // haut d'un bloc, x passe d'abord au-dessus, puis y atterrit dessus. Dans l'ordre
    // inverse, y passerait à côté et x buterait contre la face.
    #[test]
    fn horizontal_collisions_come_before_vertical_ones() {
        let block = px_rect(100, 100, 200, 200);
        // Right and down: box 1 px left of the block and feet 1 px above it.
        let mut p = at(block.min.x - HALF - PX, block.min.y - PX);
        let v = Vec2 {
            x: per_step(2 * PX),
            y: per_step(2 * PX),
        };
        push(&mut p, &[block], v);
        assert_eq!(
            p.pos,
            Vec2 {
                x: block.min.x - HALF + PX,
                y: block.min.y
            }
        );
        assert_eq!(p.vel, Vec2 { x: v.x, y: 0 });
        assert!(p.on_ground && !p.wall_right);

        // Mirrored, left and down onto the right end.
        let mut p = at(block.max.x + HALF + PX, block.min.y - PX);
        push(&mut p, &[block], Vec2 { x: -v.x, y: v.y });
        assert_eq!(
            p.pos,
            Vec2 {
                x: block.max.x + HALF - PX,
                y: block.min.y
            }
        );
        assert_eq!(p.vel, Vec2 { x: -v.x, y: 0 });
        assert!(p.on_ground && !p.wall_left);
    }

    // Critère 24 : le contact est celui de la fin du pas. Quitter le sol pendant le pas
    // l'efface aussitôt, l'atteindre le pose aussitôt.
    #[test]
    fn contacts_are_those_of_the_end_of_the_step() {
        let floor = px_rect(0, 300, 400, 316);
        let mut p = at(200 * PX, floor.min.y);
        detect_surfaces(&mut p, &world(&[floor]));
        assert!(p.on_ground);
        push(&mut p, &[floor], vy(-per_step(1)));
        assert!(!p.on_ground);
        push(&mut p, &[floor], vy(per_step(1)));
        assert!(p.on_ground);
        // Walking off the edge.
        let mut p = at(floor.max.x + HALF - 1, floor.min.y);
        push(&mut p, &[floor], vx(per_step(1)));
        assert!(!p.on_ground);
    }

    /// Platform whose underside is at y = 100 px, from x = 100 to 200 px.
    const PLATFORM: Rect = Rect {
        min: Vec2 {
            x: 100 * PX,
            y: 84 * PX,
        },
        max: Vec2 {
            x: 200 * PX,
            y: 100 * PX,
        },
    };

    /// Player whose head is `below` units under the platform and whose box overlaps its
    /// right end (`side` = 1) or its left end (`side` = -1) by `overlap` units.
    fn under_corner(overlap: i32, side: i32, below: i32) -> PlayerState {
        let x = if side > 0 {
            PLATFORM.max.x - overlap + HALF
        } else {
            PLATFORM.min.x + overlap - HALF
        };
        at(x, PLATFORM.max.y + BODY_HEIGHT + below)
    }

    // Critère 9 : en montée, coin accroché sur 1 à 1 024 unités, décalage et vitesse
    // verticale gardée ; à 1 025 unités, le stickman bute. Des deux côtés, au saut et au
    // dash vers le haut, contact au début du pas ou en cours de pas.
    #[test]
    fn corner_correction_up_to_1024_units_both_sides() {
        for side in [1, -1] {
            for speed in [JUMP, DASH] {
                for below in [0, 1, 2000] {
                    for overlap in [1, 512, 1023, CORNER_TOLERANCE] {
                        let mut p = under_corner(overlap, side, below);
                        let (x, y) = (p.pos.x, p.pos.y);
                        p.rem_x = 77;
                        p.rem_y = 40;
                        let v = Vec2 { x: 5, y: -speed };
                        push(&mut p, &[PLATFORM], v);
                        let (expected_y, expected_rem) = integrate_axis(y, 40, -speed, -speed);
                        assert_eq!(
                            p.pos.x,
                            x + side * overlap,
                            "{side} {speed} {below} {overlap}"
                        );
                        assert_eq!(p.rem_x, 0, "imposed position on x");
                        assert_eq!(p.pos.y, expected_y, "the full rise is kept");
                        assert_eq!(p.rem_y, expected_rem);
                        assert_eq!(p.vel, v, "both speeds kept");
                        assert!(!p.on_ceiling);
                    }
                    let mut p = under_corner(CORNER_TOLERANCE + 1, side, below);
                    let x = p.pos.x;
                    push(&mut p, &[PLATFORM], vy(-speed));
                    assert_eq!(p.pos.x, x, "bump at 1 025 units");
                    assert_eq!(p.pos.y, PLATFORM.max.y + BODY_HEIGHT);
                    assert_eq!((p.vel.y, p.rem_y), (0, 0));
                    assert!(p.on_ceiling);
                }
            }
        }
    }

    // La correction n'existe qu'en montée : en tombant sur un rebord d'une unité, on s'y
    // pose ; en allant de côté contre une arête, on bute.
    #[test]
    fn no_corner_correction_when_not_rising() {
        let ledge = px_rect(100, 300, 200, 316);
        for (x, side) in [(ledge.max.x + HALF - 1, 1), (ledge.min.x - HALF + 1, -1)] {
            let mut p = at(x, ledge.min.y - 10);
            push(&mut p, &[ledge], vy(DASH));
            assert_eq!(p.pos, Vec2 { x, y: ledge.min.y }, "side {side}");
            assert!(p.on_ground);
        }
        // Sideways into a block whose top is 1 unit above the feet: bump, no step up.
        let block = px_rect(100, 100, 200, 300);
        let mut p = at(block.min.x - HALF - 100, block.min.y + 1);
        push(&mut p, &[block], vx(DASH));
        assert_eq!(
            p.pos,
            Vec2 {
                x: block.min.x - HALF,
                y: block.min.y + 1
            }
        );
        assert_eq!(p.vel.x, 0);
    }

    // Cas limite « correction de coin vers un espace occupé » : pas de correction, le
    // stickman bute. Trois formes : un mur sur le chemin du décalage, un plafond continu
    // fait de deux rectangles, un autre plafond juste au-dessus de la place libre.
    #[test]
    fn no_corner_correction_into_occupied_space() {
        for side in [1, -1] {
            let overlap = 512;
            let p0 = under_corner(overlap, side, 0);
            let body = p0.body_box();
            // A wall 100 units beside the box, on the side of the shift.
            let wall = if side > 0 {
                rect(body.max.x + 100, 0, body.max.x + 100 + 16 * PX, 400 * PX)
            } else {
                rect(body.min.x - 100 - 16 * PX, 0, body.min.x - 100, 400 * PX)
            };
            // The ceiling goes on past the corner, in another rectangle.
            let next = if side > 0 {
                rect(
                    PLATFORM.max.x,
                    PLATFORM.min.y,
                    PLATFORM.max.x + 100 * PX,
                    PLATFORM.max.y,
                )
            } else {
                rect(
                    PLATFORM.min.x - 100 * PX,
                    PLATFORM.min.y,
                    PLATFORM.min.x,
                    PLATFORM.max.y,
                )
            };
            // Another ceiling over the free place, at the same height as the corner.
            // It starts where the box ends: it only blocks the shifted head.
            let lid = if side > 0 {
                rect(
                    body.max.x,
                    PLATFORM.min.y,
                    body.max.x + 2000,
                    PLATFORM.max.y,
                )
            } else {
                rect(
                    body.min.x - 2000,
                    PLATFORM.min.y,
                    body.min.x,
                    PLATFORM.max.y,
                )
            };
            for extra in [wall, next, lid] {
                let mut p = p0.clone();
                push(&mut p, &[PLATFORM, extra], vy(-JUMP));
                assert_eq!(p.pos.x, p0.pos.x, "side {side}, {extra:?}");
                assert_eq!(p.pos.y, PLATFORM.max.y + BODY_HEIGHT);
                assert_eq!(p.vel.y, 0);
            }
            // A higher ceiling over the free place: corrected, then a plain bump on it.
            let high = if side > 0 {
                rect(
                    PLATFORM.max.x,
                    0,
                    PLATFORM.max.x + 2000,
                    PLATFORM.max.y - 10,
                )
            } else {
                rect(
                    PLATFORM.min.x - 2000,
                    0,
                    PLATFORM.min.x,
                    PLATFORM.max.y - 10,
                )
            };
            let mut p = p0.clone();
            push(&mut p, &[PLATFORM, high], vy(-JUMP));
            assert_eq!(p.pos.x, p0.pos.x + side * overlap);
            assert_eq!(p.pos.y, PLATFORM.max.y - 10 + BODY_HEIGHT);
            assert_eq!(p.vel.y, 0);
        }
    }

    // Cas limite « coin et plafond touchés ensemble » : la correction passe d'abord, le
    // contact avec le plafond n'est donc pas détecté.
    #[test]
    fn corner_correction_comes_before_the_ceiling_contact() {
        let mut p = under_corner(CORNER_TOLERANCE, 1, 0);
        detect_surfaces(&mut p, &world(&[PLATFORM]));
        assert!(p.on_ceiling, "head already against the corner");
        push(&mut p, &[PLATFORM], vy(-JUMP));
        assert!(!p.on_ceiling);
        assert_eq!(p.vel.y, -JUMP);
    }

    /// Several thin solids, with corners, gaps and a low passage.
    fn maze() -> Vec<Rect> {
        alloc::vec![
            px_rect(0, 500, 1000, 516),
            px_rect(0, 0, 16, 500),
            px_rect(984, 0, 1000, 500),
            px_rect(200, 300, 216, 500),
            px_rect(300, 380, 500, 381),
            px_rect(600, 200, 700, 216),
            px_rect(700, 216, 701, 400),
            px_rect(400, 100, 900, 116),
        ]
    }

    // Aucune traversée et aucun chevauchement, quelles que soient les vitesses : le
    // déplacement horizontal se fait à l'ancienne hauteur, le vertical à la nouvelle
    // abscisse ; aucun des deux ne passe d'un côté d'un solide à l'autre.
    #[test]
    fn random_moves_never_cross_nor_enter_a_solid() {
        let solids = maze();
        let mut rng = Rng::from_seed(4);
        let mut players: Vec<PlayerState> =
            (0..8).map(|i| at((40 + 20 * i) * PX, 500 * PX)).collect();
        let range = u32::try_from(2 * DASH + 1).unwrap();
        let draw = |rng: &mut Rng| i32::try_from(rng.below(range)).unwrap() - DASH;
        let mut collisions = 0;
        for _ in 0..3000 {
            for p in &mut players {
                let before = p.body_box();
                let v = Vec2 {
                    x: draw(&mut rng),
                    y: draw(&mut rng),
                };
                push(p, &solids, v);
                let after = p.body_box();
                if p.vel != v {
                    collisions += 1;
                }
                for r in &solids {
                    assert!(!after.overlaps(r), "{after:?} inside {r:?}");
                    let crossed_x = (before.max.x <= r.min.x && after.min.x >= r.max.x)
                        || (before.min.x >= r.max.x && after.max.x <= r.min.x);
                    assert!(
                        !(crossed_x && overlap_on(Axis::Y, r, &before)),
                        "x through {r:?}"
                    );
                    let crossed_y = (before.max.y <= r.min.y && after.min.y >= r.max.y)
                        || (before.min.y >= r.max.y && after.max.y <= r.min.y);
                    assert!(
                        !(crossed_y && overlap_on(Axis::X, r, &after)),
                        "y through {r:?}"
                    );
                }
            }
        }
        assert!(collisions > 1000, "collisions exercised: {collisions}");
    }
}
