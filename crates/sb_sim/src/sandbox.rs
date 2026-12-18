//! Bac à sable du jalon 1, de 1 à 8 joueurs (ADR 0006).
//!
//! Le pas suit l'ordre du critère 24 : entrées, dash, vitesse, collisions horizontales puis
//! verticales, détection des surfaces pour le pas suivant. Il reste en partie factice
//! (ADR 0006 section 6) : aucune gravité, aucun saut. C'est un échafaudage pour l'affichage :
//! la tâche 5 retire les points 2, 3 et 6 de l'ADR, la tâche 6 retire le point 4.

use alloc::vec::Vec;

use crate::arena::{Arena, ArenaId};
use crate::checksum::Checksum;
use crate::collision::{Obstacles, detect_surfaces, move_and_collide};
use crate::geom::{Rect, Vec2};
use crate::input::{Direction, Horizontal, StepInput, Vertical};
use crate::player::{BODY_HEIGHT, DASH_COOLDOWN_STEPS, Facing, PlayerState, PlayerView, Pose};
use crate::rng::Rng;
use crate::{MAX_PLAYERS, MiniGame};

/// Speed of the dummy movement, in units per second: 2 304 units per step.
const DUMMY_SPEED: i32 = 138_240;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sandbox {
    step: u32,
    rng: Rng,
    players: Vec<PlayerState>,
    arena: ArenaId,
}

impl Sandbox {
    /// Panics unless `players` is between 1 and `MAX_PLAYERS`.
    pub fn new(players: usize, seed: u64, arena: ArenaId) -> Self {
        assert!(
            (1..=MAX_PLAYERS).contains(&players),
            "the sandbox takes 1 to {MAX_PLAYERS} players, got {players}"
        );
        let mut list = Vec::with_capacity(players);
        list.resize(players, spawn_player(arena.data(), 0));
        Self {
            step: 0,
            rng: Rng::from_seed(seed),
            players: list,
            arena,
        }
    }

    pub fn player_count(&self) -> usize {
        self.players.len()
    }

    pub fn arena(&self) -> &'static Arena {
        self.arena.data()
    }

    /// Panics if `slot` is not below the player count.
    pub fn view(&self, slot: usize) -> PlayerView {
        self.players[slot].view()
    }

    pub(crate) fn write_to(&self, sum: &mut Checksum) {
        let Sandbox {
            step,
            rng,
            players,
            arena,
        } = self;
        sum.write_u32(*step);
        rng.write_to(sum);
        let len = u32::try_from(players.len()).expect("at most MAX_PLAYERS players");
        sum.write_u32(len);
        for player in players {
            player.write_to(sum);
        }
        arena.write_to(sum);
    }
}

impl MiniGame for Sandbox {
    fn advance(&mut self, inputs: &[StepInput]) {
        assert_eq!(
            inputs.len(),
            self.players.len(),
            "one input per player is required"
        );
        self.step += 1;
        let step = self.step;
        let arena = self.arena.data();
        for (player, input) in self.players.iter_mut().zip(inputs) {
            dummy_step(player, input, step, arena);
        }
    }

    fn step(&self) -> u32 {
        self.step
    }

    fn checksum(&self) -> u64 {
        let mut sum = Checksum::new();
        self.write_to(&mut sum);
        sum.finish()
    }

    fn ranking(&self) -> Vec<u8> {
        Vec::new()
    }
}

/// The solids of an arena, nothing else.
fn solids_of(arena: &Arena) -> Obstacles<'_> {
    Obstacles {
        solids: arena.solids,
        enclosure: None,
    }
}

/// Player at the start, standing still, as at the first step, contacts detected: at
/// creation (`step` = 0) or when it comes back after leaving the bounds.
fn spawn_player(arena: &Arena, step: u32) -> PlayerState {
    let mut player = PlayerState::spawned(arena.spawn, step);
    detect_surfaces(&mut player, &solids_of(arena));
    player
}

/// End of a step after the speeds are known (criterion 24): collisions, horizontal then
/// vertical, surfaces for the next step, then back to the start if the box has left the
/// bounds. `enclosure` keeps the box inside a frame (dummy step only).
fn move_player(
    player: &mut PlayerState,
    arena: &Arena,
    enclosure: Option<Rect>,
    v0: Vec2,
    v1: Vec2,
    step: u32,
) {
    let obstacles = Obstacles {
        solids: arena.solids,
        enclosure,
    };
    move_and_collide(player, &obstacles, v0, v1);
    if !player.body_box().overlaps(&arena.bounds) {
        *player = spawn_player(arena, step);
    }
}

/// One step of one player: the order of criterion 24, with the dummy rules of ADR 0006
/// section 6 (numbered as there) in place of the real kit.
fn dummy_step(player: &mut PlayerState, input: &StepInput, step: u32, arena: &Arena) {
    // 1. Interpolation start.
    player.prev_pos = player.pos;

    // Inputs. Point 2: facing follows the last horizontal direction.
    let dir = input.direction;
    match dir.horizontal {
        Horizontal::None => {}
        Horizontal::Left => player.facing = Facing::Left,
        Horizontal::Right => player.facing = Facing::Right,
    }

    // Dash. Point 4: refused with Down, otherwise started or pressed too early.
    if input.defense.pressed {
        if dir.vertical == Vertical::Down {
            player.dash_refused_at = step;
        } else if player.dash_cooldown == 0 {
            player.dash_cooldown = DASH_COOLDOWN_STEPS;
            player.dash_dir = if dir == Direction::default() {
                Direction {
                    horizontal: player.facing.horizontal(),
                    vertical: Vertical::None,
                }
            } else {
                dir
            };
        } else {
            player.dash_early_at = step;
        }
    }

    // Speed. Point 2: free movement on each held axis, no gravity, set at once (v0 = v1).
    let vel = Vec2 {
        x: match dir.horizontal {
            Horizontal::None => 0,
            Horizontal::Left => -DUMMY_SPEED,
            Horizontal::Right => DUMMY_SPEED,
        },
        y: match dir.vertical {
            Vertical::None => 0,
            Vertical::Up => -DUMMY_SPEED,
            Vertical::Down => DUMMY_SPEED,
        },
    };

    // Collisions and surfaces. Point 2: the frame edges act as walls, so the box stays in
    // the frame and cannot reach the bounds while the dummy movement lasts. The top wall
    // leaves room for the standing height, which a later pose change may bring back.
    let mut enclosure = arena.frame;
    enclosure.min.y += BODY_HEIGHT - player.body_size().y;
    move_player(player, arena, Some(enclosure), vel, vel, step);

    // Pose, chosen at the end of the step. Point 3: action pressed, next pose.
    if input.action.pressed {
        player.pose = player.pose.next();
        player.pose_since = step;
        if player.pose == Pose::Land {
            player.landed_at = step;
        }
    }

    // Point 5: cooldown, this step included.
    player.dash_cooldown = player.dash_cooldown.saturating_sub(1);

    // Point 6: jump pressed, back to the start, with nothing to interpolate.
    if input.jump.pressed {
        *player = spawn_player(arena, step);
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use alloc::vec;
    use alloc::vec::Vec;
    use core::mem::size_of;

    use super::*;
    use crate::player::BODY_WIDTH;

    /// Field name and the edit that changes only this field.
    type Change<T> = (&'static str, fn(&mut T));

    fn checksum(game: &Sandbox) -> u64 {
        game.checksum()
    }

    fn fnv1a(bytes: &[u8]) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for &b in bytes {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        h
    }

    // ADR 0006, test 3 : budget de 4 096 octets à 8 joueurs, contenu du Vec compris.
    #[test]
    fn state_size_with_eight_players_fits_budget() {
        let game = Sandbox::new(MAX_PLAYERS, 1, ArenaId::TestArena);
        let total = size_of::<Sandbox>() + game.players.capacity() * size_of::<PlayerState>();
        std::println!(
            "Sandbox {} bytes + {} x PlayerState {} bytes = {total} bytes",
            size_of::<Sandbox>(),
            game.players.capacity(),
            size_of::<PlayerState>()
        );
        assert_eq!(game.players.capacity(), MAX_PLAYERS);
        assert!(total <= 4096, "state is {total} bytes");
    }

    // ADR 0006, test 5 : somme d'un petit état = FNV-1a de ses octets écrits à la main,
    // dans l'ordre de l'ADR 0002 (pas, tirage, longueur, joueurs, reste du jeu).
    #[test]
    fn checksum_matches_hand_written_bytes() {
        let mut game = Sandbox::new(1, 0x0102_0304_0506_0708, ArenaId::TestTrack);
        game.step = 0x1122_3344;
        let p = &mut game.players[0];
        p.prev_pos = Vec2 { x: 1, y: -1 };
        p.pos = Vec2 {
            x: 51_200,
            y: 193_792,
        };
        p.vel = Vec2 { x: -138_240, y: 0 };
        p.pose_since = 7;
        p.landed_at = 0x0a0b_0c0d;
        p.dash_refused_at = 0;
        p.dash_early_at = u32::MAX;
        p.facing = Facing::Left;
        p.pose = Pose::Slide;
        p.dash_dir = Direction {
            horizontal: Horizontal::Right,
            vertical: Vertical::Up,
        };
        p.dash_cooldown = 90;
        p.rem_x = 119;
        p.rem_y = 3;
        p.on_ground = true;
        p.wall_left = false;
        p.wall_right = true;
        p.on_ceiling = false;

        #[rustfmt::skip]
        let bytes: [u8; 68] = [
            0x44, 0x33, 0x22, 0x11,                         // step
            0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01, // rng
            0x01, 0x00, 0x00, 0x00,                         // players.len()
            0x01, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, // prev_pos
            0x00, 0xc8, 0x00, 0x00, 0x00, 0xf5, 0x02, 0x00, // pos
            0x00, 0xe4, 0xfd, 0xff, 0x00, 0x00, 0x00, 0x00, // vel
            0x07, 0x00, 0x00, 0x00,                         // pose_since
            0x0d, 0x0c, 0x0b, 0x0a,                         // landed_at
            0x00, 0x00, 0x00, 0x00,                         // dash_refused_at
            0xff, 0xff, 0xff, 0xff,                         // dash_early_at
            0x00,                                           // facing
            0x07,                                           // pose
            0x02, 0x01,                                     // dash_dir
            0x5a,                                           // dash_cooldown
            0x77,                                           // rem_x
            0x03,                                           // rem_y
            0x01, 0x00, 0x01, 0x00,                         // contacts
            0x01,                                           // arena
        ];
        assert_eq!(checksum(&game), fnv1a(&bytes));
    }

    // ADR 0006, test 6 : changer un seul champ de Sandbox ou de PlayerState change la somme.
    #[test]
    fn every_field_changes_the_checksum() {
        let mut base = Sandbox::new(2, 42, ArenaId::TestArena);
        base.advance(&[StepInput::default(); 2]);
        let base_sum = checksum(&base);

        // Un champ ajouté ne compile plus ici tant qu'il n'a pas sa ligne plus bas.
        let Sandbox {
            step: _,
            rng: _,
            players: _,
            arena: _,
        } = &base;
        let PlayerState {
            prev_pos: _,
            pos: _,
            vel: _,
            pose_since: _,
            landed_at: _,
            dash_refused_at: _,
            dash_early_at: _,
            facing: _,
            pose: _,
            dash_dir: _,
            dash_cooldown: _,
            rem_x: _,
            rem_y: _,
            on_ground: _,
            wall_left: _,
            wall_right: _,
            on_ceiling: _,
        } = &base.players[0];

        let game_changes: Vec<Change<Sandbox>> = vec![
            ("step", |g| g.step += 1),
            ("rng", |g| g.rng = Rng::from_seed(43)),
            ("players", |g| {
                let extra = g.players[0].clone();
                g.players.push(extra);
            }),
            ("arena", |g| g.arena = ArenaId::TestTrack),
        ];
        let player_changes: Vec<Change<PlayerState>> = vec![
            ("prev_pos.x", |p| p.prev_pos.x += 1),
            ("prev_pos.y", |p| p.prev_pos.y += 1),
            ("pos.x", |p| p.pos.x += 1),
            ("pos.y", |p| p.pos.y += 1),
            ("vel.x", |p| p.vel.x += 1),
            ("vel.y", |p| p.vel.y += 1),
            ("pose_since", |p| p.pose_since += 1),
            ("landed_at", |p| p.landed_at += 1),
            ("dash_refused_at", |p| p.dash_refused_at += 1),
            ("dash_early_at", |p| p.dash_early_at += 1),
            ("facing", |p| p.facing = Facing::Left),
            ("pose", |p| p.pose = Pose::Run),
            ("dash_dir.horizontal", |p| {
                p.dash_dir.horizontal = Horizontal::Left;
            }),
            ("dash_dir.vertical", |p| p.dash_dir.vertical = Vertical::Up),
            ("dash_cooldown", |p| p.dash_cooldown += 1),
            ("rem_x", |p| p.rem_x += 1),
            ("rem_y", |p| p.rem_y += 1),
            ("on_ground", |p| p.on_ground = !p.on_ground),
            ("wall_left", |p| p.wall_left = !p.wall_left),
            ("wall_right", |p| p.wall_right = !p.wall_right),
            ("on_ceiling", |p| p.on_ceiling = !p.on_ceiling),
        ];

        for (name, change) in game_changes {
            let mut game = base.clone();
            change(&mut game);
            assert_ne!(checksum(&game), base_sum, "Sandbox::{name}");
        }
        for slot in 0..base.players.len() {
            for (name, change) in &player_changes {
                let mut game = base.clone();
                change(&mut game.players[slot]);
                assert_ne!(checksum(&game), base_sum, "players[{slot}].{name}");
            }
        }
    }

    fn held(horizontal: Horizontal, vertical: Vertical) -> StepInput {
        StepInput {
            direction: Direction {
                horizontal,
                vertical,
            },
            ..StepInput::default()
        }
    }

    // Tâche 3 et 4 : le bord du cadre arrête le pas factice comme un mur. Sur l'axe
    // bloqué, position au contact, vitesse et reste à 0 ; l'autre axe garde son reste.
    #[test]
    fn frame_edge_resets_only_the_blocked_axis() {
        // Left edge of the track, which has no wall there.
        let mut game = Sandbox::new(1, 0, ArenaId::TestTrack);
        let frame = game.arena.data().frame;
        game.players[0].place_x(frame.min.x + BODY_WIDTH / 2 + 100);
        game.players[0].rem_x = 50;
        game.players[0].rem_y = 70;
        game.advance(&[held(Horizontal::Left, Vertical::None)]);
        let p = &game.players[0];
        assert_eq!(p.pos.x, frame.min.x + BODY_WIDTH / 2);
        assert_eq!((p.vel.x, p.rem_x), (0, 0));
        assert!(p.wall_left && p.on_ground);
        // y did not move: 0 + 0 + 70 keeps its remainder.
        assert_eq!(p.rem_y, 70);

        // Not blocked: the remainder is carried, 2 × 138 240 + 50 = 2 304 × 120 + 50.
        let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
        game.players[0].rem_x = 50;
        let x = game.players[0].pos.x;
        game.advance(&[held(Horizontal::Right, Vertical::None)]);
        assert_eq!(game.players[0].pos.x, x + 2304);
        assert_eq!(game.players[0].rem_x, 50);

        // Bottom of the frame, in the void of the arena, on y only.
        let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
        game.players[0].place_x(1300 * 256);
        game.players[0].place_y(frame.max.y);
        game.players[0].rem_x = 9;
        game.players[0].rem_y = 9;
        game.advance(&[held(Horizontal::None, Vertical::Down)]);
        let p = &game.players[0];
        assert_eq!(p.pos.y, frame.max.y);
        assert_eq!((p.vel.y, p.rem_y), (0, 0));
        assert_eq!(p.rem_x, 9);
        assert!(
            p.on_ground,
            "the frame edge counts as ground in the dummy step"
        );
    }

    #[test]
    fn respawn_resets_both_remainders() {
        let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
        game.players[0].rem_x = 11;
        game.players[0].rem_y = 22;
        game.advance(&[StepInput {
            jump: crate::input::Button {
                pressed: true,
                held: true,
            },
            ..StepInput::default()
        }]);
        assert_eq!(game.players[0].rem_x, 0);
        assert_eq!(game.players[0].rem_y, 0);
        assert_eq!(game.players[0].pos, game.arena.data().spawn);
    }

    #[test]
    fn dummy_step_moves_2304_units_with_any_remainder() {
        for rem in [0, 1, 60, 119] {
            for (h, dx) in [(Horizontal::Left, -2304), (Horizontal::Right, 2304)] {
                let mut game = Sandbox::new(1, 0, ArenaId::TestTrack);
                game.players[0].rem_x = rem;
                // 20 steps stay clear of the frame edges (start at x = 200 px).
                for _ in 0..20 {
                    let x = game.players[0].pos.x;
                    game.advance(&[held(h, Vertical::None)]);
                    assert_eq!(game.players[0].pos.x - x, dx);
                    assert_eq!(game.players[0].rem_x, rem);
                }
            }
        }
    }

    const PX: i32 = crate::UNITS_PER_PIXEL;
    /// Gravity of the sheets per step (ADR 0002), imposed by these tests only: the real
    /// gravity arrives at task 5.
    const GRAVITY: i32 = 13_653;

    /// Player of `arena` with every field away from its start value.
    fn dirty(arena: &Arena, pos: Vec2) -> PlayerState {
        let mut p = spawn_player(arena, 0);
        p.prev_pos = Vec2 { x: 1, y: 2 };
        p.pos = pos;
        p.vel = Vec2 { x: 3, y: 4 };
        p.pose_since = 5;
        p.landed_at = 6;
        p.dash_refused_at = 7;
        p.dash_early_at = 8;
        p.facing = Facing::Left;
        p.pose = Pose::Fall;
        p.dash_dir = Direction {
            horizontal: Horizontal::Left,
            vertical: Vertical::Down,
        };
        p.dash_cooldown = 40;
        p.rem_x = 10;
        p.rem_y = 20;
        p.on_ground = false;
        p.wall_left = true;
        p.wall_right = true;
        p.on_ceiling = true;
        p
    }

    /// Moves by exactly `d` units this step, without the dummy enclosure.
    fn shove(p: &mut PlayerState, arena: &Arena, d: Vec2, step: u32) {
        let v = Vec2 {
            x: d.x * 60,
            y: d.y * 60,
        };
        p.rem_x = 0;
        p.rem_y = 0;
        move_player(p, arena, None, v, v, step);
    }

    // Cas limite « sortie des limites » : dès que la boîte ne chevauche plus les limites,
    // retour au départ à l'arrêt, comme au premier pas, prev_pos compris ; une unité de
    // chevauchement suffit pour rester. À gauche, à droite, en bas et en haut.
    #[test]
    fn leaving_the_bounds_respawns_at_once() {
        for id in [ArenaId::TestArena, ArenaId::TestTrack] {
            let arena = id.data();
            let b = arena.bounds;
            let half = BODY_WIDTH / 2;
            // Feet position that leaves 1 unit of overlap, and the move that removes it.
            let cases = [
                (
                    Vec2 {
                        x: b.min.x - half + 1,
                        y: b.max.y,
                    },
                    Vec2 { x: -1, y: 0 },
                ),
                (
                    Vec2 {
                        x: b.max.x + half - 1,
                        y: b.max.y,
                    },
                    Vec2 { x: 1, y: 0 },
                ),
                (
                    Vec2 {
                        x: px_mid(b),
                        y: b.max.y + BODY_HEIGHT - 1,
                    },
                    Vec2 { x: 0, y: 1 },
                ),
                (
                    Vec2 {
                        x: px_mid(b),
                        y: b.min.y + 1,
                    },
                    Vec2 { x: 0, y: -1 },
                ),
            ];
            for (pos, d) in cases {
                let mut p = dirty(arena, pos);
                // Still overlapping by one unit after a step that does not move.
                shove(&mut p, arena, Vec2::default(), 300);
                assert_eq!(p.pos, pos, "{id:?} {d:?}");
                // One more unit out: back to the start at once.
                shove(&mut p, arena, d, 301);
                assert_eq!(p, spawn_player(arena, 301), "{id:?} {d:?}");
                assert_eq!(p.prev_pos, arena.spawn);
                assert_eq!((p.pose_since, p.dash_cooldown), (301, 0));
                assert!(p.on_ground);
            }
        }
    }

    fn px_mid(r: Rect) -> i32 {
        (r.min.x + r.max.x) / 2
    }

    /// Falls under imposed gravity from `pos`, returns the step of the respawn.
    fn fall_from(arena: &Arena, pos: Vec2, vx: i32) -> u32 {
        let mut p = spawn_player(arena, 0);
        p.place_x(pos.x);
        p.place_y(pos.y);
        let mut vy = 0;
        for step in 1..=200 {
            let v0 = Vec2 { x: vx, y: vy };
            let v1 = Vec2 {
                x: vx,
                y: (vy + GRAVITY).min(1500 * PX),
            };
            move_player(&mut p, arena, None, v0, v1, step);
            if p.pos == arena.spawn && p.prev_pos == arena.spawn && p.vel == Vec2::default() {
                return step;
            }
            vy = p.vel.y;
        }
        panic!("never left the bounds");
    }

    // Critère 31 : on tombe dans le vide de l'arène jusqu'à la limite de mort ; on sort au
    // bout de la piste. Les deux renvoient au départ.
    #[test]
    fn falling_into_the_void_or_off_the_track_respawns() {
        let arena = ArenaId::TestArena.data();
        let step = fall_from(
            arena,
            Vec2 {
                x: 1300 * PX,
                y: 781 * PX,
            },
            0,
        );
        assert!(step > 5 && step < 60, "{step}");
        let track = ArenaId::TestTrack.data();
        let step = fall_from(
            track,
            Vec2 {
                x: 3990 * PX,
                y: 781 * PX,
            },
            540 * PX,
        );
        assert!(step > 1 && step < 60, "{step}");
        // On the floor, the same fall does nothing.
        let mut p = spawn_player(arena, 0);
        let v1 = Vec2 { x: 0, y: GRAVITY };
        move_player(&mut p, arena, None, Vec2::default(), v1, 1);
        assert_eq!(p.pos, arena.spawn);
        assert!(p.on_ground && p.vel.y == 0);
    }

    /// One step of every player with speeds drawn from `rng`, imposed gravity included,
    /// without the dummy enclosure. Returns the checksum of the game.
    fn physics_step(game: &mut Sandbox, rng: &mut Rng) -> u64 {
        game.step += 1;
        let step = game.step;
        let arena = game.arena.data();
        for p in &mut game.players {
            p.prev_pos = p.pos;
            let pick = rng.below(64);
            let vx = match pick {
                0..=3 => -540 * PX,
                4..=7 => 540 * PX,
                8 => 0,
                _ => p.vel.x,
            };
            let vy = match pick {
                9..=20 if p.on_ground => -1131 * PX,
                63 => -1600 * PX,
                _ => p.vel.y,
            };
            let v0 = Vec2 { x: vx, y: vy };
            let v1 = Vec2 {
                x: vx,
                y: (vy + GRAVITY).min(1500 * PX),
            };
            move_player(p, arena, None, v0, v1, step);
        }
        game.checksum()
    }

    // Déterminisme de la tâche 4 : 8 joueurs, mêmes graine et vitesses, mêmes sommes à
    // chaque pas sur deux exécutions, puis clone, suite et reprise. Les collisions, les
    // contacts et les réapparitions y sont tous exercés.
    #[test]
    fn collisions_are_deterministic_in_both_arenas() {
        for id in [ArenaId::TestArena, ArenaId::TestTrack] {
            let run = |game: &mut Sandbox, rng: &mut Rng, steps: u32| -> Vec<u64> {
                (0..steps).map(|_| physics_step(game, rng)).collect()
            };
            let (mut a, mut rng_a) = (Sandbox::new(MAX_PLAYERS, 9, id), Rng::from_seed(9));
            let (mut b, mut rng_b) = (Sandbox::new(MAX_PLAYERS, 9, id), Rng::from_seed(9));
            let mut contacts = [0u32; 5];
            let mut sums_a = Vec::new();
            for _ in 0..1800 {
                sums_a.push(physics_step(&mut a, &mut rng_a));
                for p in &a.players {
                    for (n, hit) in [p.on_ground, p.wall_left, p.wall_right, p.on_ceiling]
                        .into_iter()
                        .enumerate()
                    {
                        contacts[n] += u32::from(hit);
                    }
                    contacts[4] += u32::from(p.pose_since == a.step);
                }
            }
            assert_eq!(sums_a, run(&mut b, &mut rng_b, 1800), "{id:?}");
            assert_eq!(a, b);
            std::println!("{id:?}: ground, left, right, ceiling, respawns = {contacts:?}");
            assert!(contacts[0] > 0 && contacts[4] > 0, "{id:?} {contacts:?}");
            if id == ArenaId::TestArena {
                assert!(contacts.iter().all(|&n| n > 0), "{contacts:?}");
            }

            let (mut saved, mut saved_rng) = (a.clone(), rng_a.clone());
            let tail = run(&mut a, &mut rng_a, 1800);
            assert_eq!(tail, run(&mut saved, &mut saved_rng, 1800), "{id:?}");
            assert_eq!(saved, a);
        }
    }
}
