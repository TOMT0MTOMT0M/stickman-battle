//! Arènes : données constantes hors de l'état, qui n'en garde que le numéro (ADR 0006 section 4).
//!
//! Géométrie de la tâche 4 (spec 001, critères 30 à 32), en px de simulation, coin haut gauche
//! du cadre en (0, 0), y vers le bas. Les documents de Hugo ne donnent ni l'épaisseur des
//! solides ni la place de chaque élément : toutes les positions ci-dessous sont des choix
//! provisoires de Claude (H), à valider par Tom et Hugo à la séance de ressenti (tâche 13).

/// The numbered arenas of a game (ADR 0025): one line per arena, its number and its data. The
/// enum, `ALL` and `data` come from the same lines, so no arena can be missing from `ALL`, which is
/// what the menus and the draw read.
macro_rules! numbered_arenas {
    (
        $(#[$meta:meta])*
        pub enum $id:ident -> $data:ty {
            $($(#[$doc:meta])* $arena:ident = $number:literal => $value:path,)+
        }
    ) => {
        $(#[$meta])*
        #[repr(u8)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $id {
            $($(#[$doc])* $arena = $number,)+
        }

        impl $id {
            /// Every arena, by number.
            pub const ALL: [Self; [$($number),+].len()] = [$(Self::$arena),+];

            /// `None` for an unknown number.
            pub fn from_u8(number: u8) -> Option<Self> {
                Self::ALL.into_iter().find(|&id| id as u8 == number)
            }

            pub fn data(self) -> &'static $data {
                match self {
                    $(Self::$arena => &$value,)+
                }
            }
        }
    };
}

mod last_stand_arenas;
mod sabre_arenas;
#[cfg(test)]
mod test_support;

pub use last_stand_arenas::{LAST_STAND_STAGES, LastStandArena, LastStandArenaId};
pub use sabre_arenas::{SabreArena, SabreArenaId};

use crate::UNITS_PER_PIXEL;
use crate::checksum::Checksum;
use crate::geom::{Rect, Vec2};

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArenaId {
    TestArena = 0,
    TestTrack = 1,
    /// Arena of the sabre duel (spec 003, criterion 2).
    Sabre = 2,
    /// Frame of Last Stand (spec 006 criterion 4, ADR 0015 point 6): no solid, the platform
    /// is part of the state of the game.
    LastStand = 3,
}

#[derive(Debug)]
pub struct Arena {
    /// Zone the camera may show.
    pub frame: Rect,
    /// Solid on every side.
    pub solids: &'static [Rect],
    /// Middle of the feet, shared by all players.
    pub spawn: Vec2,
    /// Death limits: a player whose box no longer overlaps them goes back to `spawn`.
    pub bounds: Rect,
}

/// (H) Leaving the bounds through the top sends back to the start, like the other sides
/// (decision of Tom before task 6: keep the behaviour, make it a setting). With `false`, the
/// bounds have no top: one only dies through the sides and the bottom. One constant for both
/// arenas.
pub(crate) const TOP_EXIT_RESPAWNS: bool = true;

impl Arena {
    /// The box `body` has left the death limits of the arena (spec, edge cases).
    pub(crate) fn is_out(&self, body: &Rect) -> bool {
        out_of_bounds(&self.bounds, body, TOP_EXIT_RESPAWNS)
    }
}

/// `body` no longer overlaps `bounds`. With `top_exit_respawns` at false, `bounds` reaches up
/// without end: above the top is still inside.
pub(crate) fn out_of_bounds(bounds: &Rect, body: &Rect, top_exit_respawns: bool) -> bool {
    let limits = if top_exit_respawns {
        *bounds
    } else {
        Rect {
            min: Vec2 {
                x: bounds.min.x,
                y: i32::MIN,
            },
            max: bounds.max,
        }
    };
    !body.overlaps(&limits)
}

impl ArenaId {
    pub fn data(self) -> &'static Arena {
        match self {
            ArenaId::TestArena => &TEST_ARENA,
            ArenaId::TestTrack => &TEST_TRACK,
            ArenaId::Sabre => &SABRE_ARENA,
            ArenaId::LastStand => &LAST_STAND_ARENA,
        }
    }

    pub(crate) fn write_to(&self, sum: &mut Checksum) {
        sum.write_u8(*self as u8);
    }
}

const fn px(v: i32) -> i32 {
    v * UNITS_PER_PIXEL
}

const fn px_rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
    Rect {
        min: Vec2 {
            x: px(x0),
            y: px(y0),
        },
        max: Vec2 {
            x: px(x1),
            y: px(y1),
        },
    }
}

/// Frame height of both arenas, the most a fixed camera shows (ADR 0003).
const HEIGHT_PX: i32 = 797;
/// Thickness of the floors, platforms and walls (H): "fins" in the style guide, no value.
const THICKNESS_PX: i32 = 16;
/// Top of the floor, which lies along the bottom of the frame: under the void there is
/// nothing left to draw.
pub(crate) const FLOOR_TOP_PX: i32 = HEIGHT_PX - THICKNESS_PX;

// Test arena, 1 417 × 797 px (criterion 30). Each element of criterion 31 has its own name.
const ARENA_WIDTH_PX: i32 = 1417;
/// Void: a gap in the floor, 80 px wide, nothing below it.
pub(crate) const VOID_PX: (i32, i32) = (1260, 1340);
/// Long floor, from the left edge to the void, and its short end on the other side.
const FLOOR: Rect = px_rect(0, FLOOR_TOP_PX, VOID_PX.0, HEIGHT_PX);
const FLOOR_END: Rect = px_rect(VOID_PX.1, FLOOR_TOP_PX, ARENA_WIDTH_PX, HEIGHT_PX);
/// Two close walls, 160 px apart: the left edge of the arena and a wall hanging 120 px
/// above the floor, so that one walks into the gap from below.
const CLOSE_WALL_OUTER: Rect = px_rect(0, 0, THICKNESS_PX, FLOOR_TOP_PX);
const CLOSE_WALL_INNER: Rect = px_rect(176, 221, 192, FLOOR_TOP_PX - 120);
/// Low passage: a slab 72 px above the floor (less than 96, more than the 48 of a slide).
pub(crate) const LOW_SLAB: Rect = px_rect(420, FLOOR_TOP_PX - 88, 580, FLOOR_TOP_PX - 72);
/// Ceiling to hang from: underside 276 px above the floor, so 180 px above a standing head,
/// within reach of a 200 px jump.
const CEILING: Rect = px_rect(660, FLOOR_TOP_PX - 292, 1000, FLOOR_TOP_PX - 276);
/// Small platform whose two lower corners catch the head, 100 px above a standing head.
const CORNER: Rect = px_rect(1060, FLOOR_TOP_PX - 212, 1120, FLOOR_TOP_PX - 196);
/// Isolated wall standing on the floor, 320 px high: more than a jump, less than a double jump.
const LONE_WALL: Rect = px_rect(1180, FLOOR_TOP_PX - 320, 1196, FLOOR_TOP_PX);
/// Right edge of the arena.
const RIGHT_WALL: Rect = px_rect(
    ARENA_WIDTH_PX - THICKNESS_PX,
    0,
    ARENA_WIDTH_PX,
    FLOOR_TOP_PX,
);

static TEST_ARENA_SOLIDS: [Rect; 9] = [
    FLOOR,
    FLOOR_END,
    CLOSE_WALL_OUTER,
    CLOSE_WALL_INNER,
    LOW_SLAB,
    CEILING,
    CORNER,
    LONE_WALL,
    RIGHT_WALL,
];

static TEST_ARENA: Arena = Arena {
    frame: px_rect(0, 0, ARENA_WIDTH_PX, HEIGHT_PX),
    solids: &TEST_ARENA_SOLIDS,
    // Between the close walls and the low passage.
    spawn: Vec2 {
        x: px(300),
        y: px(FLOOR_TOP_PX),
    },
    // (H) The frame itself: a player dies once the whole box is off the screen, as in the
    // sheets ("tomber hors de l'écran tue"), on every side, the top included.
    bounds: px_rect(0, 0, ARENA_WIDTH_PX, HEIGHT_PX),
};

// Test track, 4 000 × 797 px, flat floor over the whole length (criterion 32). No wall at
// the ends: past them, the player falls off the screen and goes back to the start.
const TRACK_WIDTH_PX: i32 = 4000;

static TEST_TRACK_SOLIDS: [Rect; 1] = [px_rect(0, FLOOR_TOP_PX, TRACK_WIDTH_PX, HEIGHT_PX)];

static TEST_TRACK: Arena = Arena {
    frame: px_rect(0, 0, TRACK_WIDTH_PX, HEIGHT_PX),
    solids: &TEST_TRACK_SOLIDS,
    // 3 800 px of floor ahead, for the ~3 400 px of the bunnyhop run.
    spawn: Vec2 {
        x: px(200),
        y: px(FLOOR_TOP_PX),
    },
    bounds: px_rect(0, 0, TRACK_WIDTH_PX, HEIGHT_PX),
};

// Arena of the sabre duel (spec 003, criterion 2, ADR 0009 point 7): a closed box, 1 312 ×
// 632 px, solids 16 px thick along each side, an inside of 1 280 × 600 px. Each solid covers
// the whole length of its side, so the walls and the ceiling overlap in the corners. The two
// starting places of the duel are constants of its module; `spawn` is the middle of the floor.
const SABRE_WIDTH_PX: i32 = 1312;
const SABRE_HEIGHT_PX: i32 = 632;
/// Top of the floor of the sabre arena, 600 px under the underside of the ceiling.
pub(crate) const SABRE_FLOOR_TOP_PX: i32 = SABRE_HEIGHT_PX - THICKNESS_PX;
/// x of the inner faces of the walls of the sabre arena at the start, 1 280 px apart. For the tests:
/// the duel reads the faces from the sides of its arena, whose width is not always this one.
#[cfg(test)]
pub(crate) const SABRE_INNER_LEFT_PX: i32 = THICKNESS_PX;
#[cfg(test)]
pub(crate) const SABRE_INNER_RIGHT_PX: i32 = SABRE_WIDTH_PX - THICKNESS_PX;
const SABRE_LEFT_WALL: Rect = px_rect(0, 0, THICKNESS_PX, SABRE_HEIGHT_PX);
const SABRE_RIGHT_WALL: Rect = px_rect(
    SABRE_WIDTH_PX - THICKNESS_PX,
    0,
    SABRE_WIDTH_PX,
    SABRE_HEIGHT_PX,
);
const SABRE_CEILING: Rect = px_rect(0, 0, SABRE_WIDTH_PX, THICKNESS_PX);
const SABRE_FLOOR: Rect = px_rect(0, SABRE_FLOOR_TOP_PX, SABRE_WIDTH_PX, SABRE_HEIGHT_PX);

static SABRE_SOLIDS: [Rect; 4] = [
    SABRE_LEFT_WALL,
    SABRE_RIGHT_WALL,
    SABRE_CEILING,
    SABRE_FLOOR,
];

static SABRE_ARENA: Arena = Arena {
    frame: px_rect(0, 0, SABRE_WIDTH_PX, SABRE_HEIGHT_PX),
    solids: &SABRE_SOLIDS,
    spawn: Vec2 {
        x: px(SABRE_WIDTH_PX / 2),
        y: px(SABRE_FLOOR_TOP_PX),
    },
    bounds: px_rect(0, 0, SABRE_WIDTH_PX, SABRE_HEIGHT_PX),
};

// Frame of Last Stand (spec 006 criterion 4, T7 decided by Tom on 21/12, ADR 0003): 1 676 ×
// 943 px, for stickmen of 110 px on screen and a visible margin around the platform. The
// platform shrinks during the round: the game builds it at each step from the step number
// (`games::last_stand::platform_at`), never from the arena, so the arena has no solid (ADR 0015
// point 6). The bottom of the frame is the line under which a
// player is eliminated; nothing limits the sides nor the top.
pub(crate) const LAST_STAND_WIDTH_PX: i32 = 1676;
pub(crate) const LAST_STAND_HEIGHT_PX: i32 = 943;
/// Top of the platform, 560 px under the top of the frame (Hugo, 20/12, answer 18).
pub(crate) const LAST_STAND_PLATFORM_TOP_PX: i32 = 560;

static LAST_STAND_ARENA: Arena = Arena {
    frame: px_rect(0, 0, LAST_STAND_WIDTH_PX, LAST_STAND_HEIGHT_PX),
    solids: &[],
    // Middle of the top of the starting platform; the game places its players itself.
    spawn: Vec2 {
        x: px(LAST_STAND_WIDTH_PX / 2),
        y: px(LAST_STAND_PLATFORM_TOP_PX),
    },
    // (H) The frame. The game does not read it: it only eliminates under the bottom of the
    // frame (spec 006 criterion 8).
    bounds: px_rect(0, 0, LAST_STAND_WIDTH_PX, LAST_STAND_HEIGHT_PX),
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collision::{CORNER_TOLERANCE, Obstacles, detect_surfaces, move_and_collide};
    use crate::player::{BODY_HEIGHT, BODY_WIDTH, PlayerState, SLIDE_HEIGHT};

    const HALF: i32 = BODY_WIDTH / 2;
    /// Jump speed, 1 131 px/s, in units per second.
    const JUMP: i32 = 1131 * UNITS_PER_PIXEL;

    fn obstacles(arena: &Arena) -> Obstacles<'_> {
        Obstacles {
            solids: arena.solids,
        }
    }

    fn free(arena: &Arena, body: &Rect) -> bool {
        arena.solids.iter().all(|s| !s.overlaps(body))
    }

    fn standing(x: i32) -> PlayerState {
        let mut p = PlayerState::spawned(
            Vec2 {
                x,
                y: px(FLOOR_TOP_PX),
            },
            0,
        );
        detect_surfaces(&mut p, &obstacles(&TEST_ARENA));
        p
    }

    /// Highest point reached by a jump from the floor at `x`, with plain gravity, through
    /// the collisions of the arena only (the full step is tested in `movement`).
    fn jump_from(x: i32) -> PlayerState {
        let gravity = 13_653;
        let mut p = standing(x);
        let mut v = -JUMP;
        let mut top = p.clone();
        for _ in 0..40 {
            let v0 = Vec2 { x: 0, y: v };
            let v1 = Vec2 {
                x: 0,
                y: v + gravity,
            };
            move_and_collide(&mut p, &obstacles(&TEST_ARENA), v0, v1);
            v = p.vel.y;
            if p.pos.y < top.pos.y || p.on_ceiling {
                top = p.clone();
            }
            if p.on_ceiling {
                break;
            }
        }
        top
    }

    // Critère 30 : 1 417 × 797 px de simulation au plus, coin en (0, 0).
    // Critère 32 : environ 4 000 px de long, 797 de haut au plus.
    #[test]
    fn frames_have_the_required_dimensions() {
        assert_eq!(TEST_ARENA.frame, px_rect(0, 0, 1417, 797));
        assert_eq!(TEST_TRACK.frame, px_rect(0, 0, 4000, 797));
        for arena in [&TEST_ARENA, &TEST_TRACK] {
            for solid in arena.solids {
                assert!(solid.min.x < solid.max.x && solid.min.y < solid.max.y);
                assert!(solid.min.x >= arena.frame.min.x && solid.max.x <= arena.frame.max.x);
                assert!(solid.min.y >= arena.frame.min.y && solid.max.y <= arena.frame.max.y);
            }
            // Thin solids (criterion 30): 16 px in one direction.
            for solid in arena.solids {
                let thin = (solid.max.x - solid.min.x).min(solid.max.y - solid.min.y);
                assert_eq!(thin, px(THICKNESS_PX), "{solid:?}");
            }
        }
    }

    // Départ : debout sur le sol, boîte libre et dans le cadre, contact du sol détecté.
    #[test]
    fn spawns_stand_on_the_floor() {
        for arena in [&TEST_ARENA, &TEST_TRACK, &SABRE_ARENA] {
            let mut p = PlayerState::spawned(arena.spawn, 0);
            let body = p.body_box();
            assert!(free(arena, &body));
            assert!(body.min.x >= arena.frame.min.x && body.max.x <= arena.frame.max.x);
            assert!(body.min.y >= arena.frame.min.y && body.max.y <= arena.frame.max.y);
            assert!(body.overlaps(&arena.bounds));
            detect_surfaces(&mut p, &obstacles(arena));
            assert!(p.on_ground && !p.wall_left && !p.wall_right && !p.on_ceiling);
        }
    }

    // Spec 003, critère 2 : arène du Sabre, numéro 2, valeur par valeur. Solides de 16 px :
    // murs de x = 0 à 16 et de 1 296 à 1 312, plafond de y = 0 à 16, sol de 616 à 632, chacun
    // sur toute la longueur de son côté ; intérieur de 1 280 × 600 px ; `frame` et `bounds`
    // de (0, 0) à (1 312, 632) ; `spawn` au milieu du sol, (656, 616).
    #[test]
    fn sabre_arena_has_the_geometry_of_criterion_2() {
        assert_eq!(ArenaId::Sabre as u8, 2);
        let arena = ArenaId::Sabre.data();
        assert!(core::ptr::eq(arena, &SABRE_ARENA));
        assert_eq!(arena.solids.len(), 4);
        let (left, right, ceiling, floor) = (
            arena.solids[0],
            arena.solids[1],
            arena.solids[2],
            arena.solids[3],
        );
        let rect = |x0: i32, y0: i32, x1: i32, y1: i32| Rect {
            min: Vec2 {
                x: x0 * UNITS_PER_PIXEL,
                y: y0 * UNITS_PER_PIXEL,
            },
            max: Vec2 {
                x: x1 * UNITS_PER_PIXEL,
                y: y1 * UNITS_PER_PIXEL,
            },
        };
        assert_eq!(left, rect(0, 0, 16, 632));
        assert_eq!(right, rect(1296, 0, 1312, 632));
        assert_eq!(ceiling, rect(0, 0, 1312, 16));
        assert_eq!(floor, rect(0, 616, 1312, 632));
        assert_eq!(arena.frame, rect(0, 0, 1312, 632));
        assert_eq!(arena.bounds, rect(0, 0, 1312, 632));
        assert_eq!(
            arena.spawn,
            Vec2 {
                x: 656 * UNITS_PER_PIXEL,
                y: 616 * UNITS_PER_PIXEL
            }
        );
        assert_eq!(SABRE_FLOOR_TOP_PX, 616);
        // Inside: 1 280 × 600 px between the faces.
        assert_eq!(right.min.x - left.max.x, px(1280));
        assert_eq!(floor.min.y - ceiling.max.y, px(600));
        // Closed: a box as wide as the inside, one unit too wide or too tall, touches a solid.
        let inside = Rect {
            min: Vec2 {
                x: left.max.x,
                y: ceiling.max.y,
            },
            max: Vec2 {
                x: right.min.x,
                y: floor.min.y,
            },
        };
        assert!(free(arena, &inside));
        for grown in [
            Rect {
                min: Vec2 {
                    x: inside.min.x - 1,
                    ..inside.min
                },
                ..inside
            },
            Rect {
                max: Vec2 {
                    x: inside.max.x + 1,
                    ..inside.max
                },
                ..inside
            },
            Rect {
                min: Vec2 {
                    y: inside.min.y - 1,
                    ..inside.min
                },
                ..inside
            },
            Rect {
                max: Vec2 {
                    y: inside.max.y + 1,
                    ..inside.max
                },
                ..inside
            },
        ] {
            assert!(!free(arena, &grown), "{grown:?}");
        }
        // Standing on the floor at either wall: wall and floor contacts, inside the bounds.
        for (x, wall_left) in [(left.max.x + HALF, true), (right.min.x - HALF, false)] {
            let mut p = PlayerState::spawned(
                Vec2 {
                    x,
                    y: arena.spawn.y,
                },
                0,
            );
            detect_surfaces(&mut p, &obstacles(arena));
            assert!(p.on_ground && !p.on_ceiling);
            assert_eq!((p.wall_left, p.wall_right), (wall_left, !wall_left));
            assert!(!arena.is_out(&p.body_box()));
        }
    }

    // Critère 32 : sol plat sur toute la longueur, 3 400 px de course au moins devant le
    // départ, rien d'autre sur la piste.
    #[test]
    fn track_is_a_flat_floor() {
        assert_eq!(TEST_TRACK.solids.len(), 1);
        let floor = TEST_TRACK.solids[0];
        assert_eq!((floor.min.x, floor.max.x), (0, TEST_TRACK.frame.max.x));
        assert_eq!(floor.min.y, TEST_TRACK.spawn.y);
        assert!(floor.max.x - HALF - TEST_TRACK.spawn.x >= px(3400));
        // Walking the whole floor at constant speed never hits anything.
        let mut p = PlayerState::spawned(TEST_TRACK.spawn, 0);
        let v = Vec2 { x: 864 * 256, y: 0 };
        while p.pos.x + HALF + px(15) < floor.max.x {
            move_and_collide(&mut p, &obstacles(&TEST_TRACK), v, v);
            assert_eq!(p.vel, v);
            assert!(p.on_ground);
        }
    }

    // Critère 31 : sol long.
    #[test]
    fn arena_has_a_long_floor() {
        assert!(FLOOR.max.x - FLOOR.min.x >= px(1200));
        assert_eq!(FLOOR.min.y, TEST_ARENA.spawn.y);
        assert!(FLOOR.min.x <= TEST_ARENA.spawn.x && TEST_ARENA.spawn.x < FLOOR.max.x);
    }

    // Critère 31 : deux murs proches, face à face, avec la place d'un stickman entre eux,
    // touchés tous les deux depuis l'intérieur.
    #[test]
    fn arena_has_two_close_walls() {
        let gap = CLOSE_WALL_INNER.min.x - CLOSE_WALL_OUTER.max.x;
        assert!(gap > BODY_WIDTH && gap <= px(200), "{gap}");
        // Walking in under the inner wall, then touching each wall in turn.
        let mut p = standing(TEST_ARENA.spawn.x);
        let obs = obstacles(&TEST_ARENA);
        let left = Vec2 {
            x: -540 * 256,
            y: 0,
        };
        for _ in 0..60 {
            move_and_collide(&mut p, &obs, left, left);
        }
        assert_eq!(p.pos.x, CLOSE_WALL_OUTER.max.x + HALF);
        assert!(p.wall_left && p.on_ground);
        // Up along the gap (imposed speed): the inner wall faces the box.
        let mut q = p.clone();
        q.place_y(CLOSE_WALL_INNER.max.y - px(10));
        q.place_x(CLOSE_WALL_INNER.min.x - HALF - 100);
        let right = Vec2 { x: 540 * 256, y: 0 };
        move_and_collide(&mut q, &obs, right, right);
        assert_eq!(q.pos.x, CLOSE_WALL_INNER.min.x - HALF);
        assert!(q.wall_right);
    }

    // Critère 31 : un mur isolé, que rien ne touche, plus haut qu'un saut et moins haut
    // qu'un saut plus un double saut (200 + 160 px).
    #[test]
    fn arena_has_an_isolated_wall() {
        for other in TEST_ARENA_SOLIDS
            .iter()
            .filter(|s| **s != LONE_WALL && **s != FLOOR)
        {
            let grown = Rect {
                min: Vec2 {
                    x: other.min.x - BODY_WIDTH,
                    y: other.min.y,
                },
                max: Vec2 {
                    x: other.max.x + BODY_WIDTH,
                    y: other.max.y,
                },
            };
            assert!(!grown.overlaps(&LONE_WALL), "{other:?} too close");
        }
        let height = LONE_WALL.max.y - LONE_WALL.min.y;
        assert!(height > px(200) && height < px(360), "{height}");
        // Both faces are walls.
        for (x, left) in [
            (LONE_WALL.max.x + HALF, true),
            (LONE_WALL.min.x - HALF, false),
        ] {
            let p = standing(x);
            assert_eq!((p.wall_left, p.wall_right), (left, !left));
        }
    }

    // Critère 31 : un plafond accrochable, atteint par un saut simple depuis le sol.
    #[test]
    fn arena_has_a_ceiling_within_jump_reach() {
        let x = (CEILING.min.x + CEILING.max.x) / 2;
        let top = jump_from(x);
        assert!(top.on_ceiling);
        assert_eq!(top.pos.y, CEILING.max.y + BODY_HEIGHT);
        assert!(
            CEILING.max.x - CEILING.min.x >= px(200),
            "room to run under it"
        );
    }

    // Critère 31 : un passage de moins de 96 px de haut, où passe une boîte de glissade.
    #[test]
    fn arena_has_a_passage_lower_than_a_standing_body() {
        let clearance = FLOOR_TOP_PX * UNITS_PER_PIXEL - LOW_SLAB.max.y;
        assert!(
            (SLIDE_HEIGHT..BODY_HEIGHT).contains(&clearance),
            "{clearance}"
        );
        let x = (LOW_SLAB.min.x + LOW_SLAB.max.x) / 2;
        let feet = px(FLOOR_TOP_PX);
        let standing_box = Rect::body(
            Vec2 { x, y: feet },
            Vec2 {
                x: BODY_WIDTH,
                y: BODY_HEIGHT,
            },
        );
        let sliding_box = Rect::body(
            Vec2 { x, y: feet },
            Vec2 {
                x: BODY_WIDTH,
                y: SLIDE_HEIGHT,
            },
        );
        assert!(!free(&TEST_ARENA, &standing_box));
        assert!(free(&TEST_ARENA, &sliding_box));
        // Walking into it: the standing body bumps into the slab.
        let mut p = standing(TEST_ARENA.spawn.x);
        let right = Vec2 { x: 540 * 256, y: 0 };
        for _ in 0..60 {
            move_and_collide(&mut p, &obstacles(&TEST_ARENA), right, right);
        }
        assert_eq!(p.pos.x, LOW_SLAB.min.x - HALF);
        assert!(p.wall_right);
    }

    // Critère 31 et 9 : un coin à corriger. Un saut le long du bloc, la tête dessous de
    // 1 024 unités, passe à côté ; de 1 025 unités, bute.
    #[test]
    fn arena_has_a_corner_to_correct() {
        for (x, side) in [
            (CORNER.max.x + HALF - CORNER_TOLERANCE, 1),
            (CORNER.min.x - HALF + CORNER_TOLERANCE, -1),
        ] {
            let top = jump_from(x);
            assert_eq!(top.pos.x, x + side * CORNER_TOLERANCE);
            assert!(
                top.pos.y - BODY_HEIGHT < CORNER.min.y,
                "head rose past the block"
            );
            let bumped = jump_from(x - side);
            assert!(bumped.on_ceiling);
            assert_eq!(
                bumped.pos,
                Vec2 {
                    x: x - side,
                    y: CORNER.max.y + BODY_HEIGHT
                }
            );
        }
    }

    // Réglage de la sortie par le haut (`TOP_EXIT_RESPAWNS`), les deux valeurs, à 1 unité
    // près : au-dessus du haut, dehors avec vrai, dedans avec faux ; les côtés et le bas
    // restent des limites de mort dans les deux cas. Les arènes utilisent la constante.
    #[test]
    fn top_exit_setting_both_values() {
        let bounds = TEST_ARENA.bounds;
        let body = |x: i32, feet: i32| {
            Rect::body(
                Vec2 { x, y: feet },
                Vec2 {
                    x: BODY_WIDTH,
                    y: BODY_HEIGHT,
                },
            )
        };
        let mid = px(700);
        let air = px(400);
        for top_respawns in [true, false] {
            // Top: feet on the top edge (box entirely above), then one unit lower.
            assert_eq!(
                out_of_bounds(&bounds, &body(mid, bounds.min.y), top_respawns),
                top_respawns
            );
            assert!(!out_of_bounds(
                &bounds,
                &body(mid, bounds.min.y + 1),
                top_respawns
            ));
            // Far above, still beside or between the sides.
            assert_eq!(
                out_of_bounds(&bounds, &body(mid, -px(5000)), top_respawns),
                top_respawns
            );
            // Sides and bottom, out and one unit in.
            let half = BODY_WIDTH / 2;
            for (x, feet, out) in [
                (bounds.min.x - half, air, true),
                (bounds.min.x - half + 1, air, false),
                (bounds.max.x + half, air, true),
                (bounds.max.x + half - 1, air, false),
                (mid, bounds.max.y + BODY_HEIGHT, true),
                (mid, bounds.max.y + BODY_HEIGHT - 1, false),
                (bounds.min.x - half, -px(5000), true),
            ] {
                assert_eq!(
                    out_of_bounds(&bounds, &body(x, feet), top_respawns),
                    out,
                    "{top_respawns} {x} {feet}"
                );
            }
        }
        for arena in [&TEST_ARENA, &TEST_TRACK] {
            let above = body(mid, arena.bounds.min.y);
            assert_eq!(arena.is_out(&above), TOP_EXIT_RESPAWNS);
        }
    }

    // Critère 31 : un vide, trou dans le sol plus large qu'un stickman, sans rien dessous
    // jusqu'à la limite de mort.
    #[test]
    fn arena_has_a_void() {
        let (start, end) = (px(VOID_PX.0), px(VOID_PX.1));
        assert!(end - start > BODY_WIDTH);
        assert_eq!(FLOOR.max.x, start);
        assert_eq!(FLOOR_END.min.x, end);
        let column = Rect {
            min: Vec2 {
                x: start,
                y: px(FLOOR_TOP_PX),
            },
            max: Vec2 {
                x: end,
                y: TEST_ARENA.bounds.max.y,
            },
        };
        assert!(free(&TEST_ARENA, &column));
    }

    // Spec 006 critère 4, ADR 0015 point 6 : cadre du Last Stand, numéro 3, 1 676 × 943 px,
    // aucun solide, `spawn` au milieu du dessus de la plateforme de départ.
    #[test]
    fn last_stand_arena_is_an_empty_frame_of_1676_by_943() {
        assert_eq!(ArenaId::LastStand as u8, 3);
        let arena = ArenaId::LastStand.data();
        assert!(core::ptr::eq(arena, &LAST_STAND_ARENA));
        assert!(arena.solids.is_empty());
        assert_eq!(arena.frame, px_rect(0, 0, 1676, 943));
        assert_eq!(arena.bounds, arena.frame);
        assert_eq!(
            arena.spawn,
            Vec2 {
                x: px(838),
                y: px(560)
            }
        );
    }
}
