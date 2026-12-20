//! Bac à sable du jalon 1, de 1 à 8 joueurs (ADR 0006).
//!
//! Le pas suit l'ordre du critère 24 : entrées, dash, glissade, sauts, accroche, gravité et
//! vitesse, collisions horizontales puis verticales, détection des surfaces pour le pas suivant.
//! Depuis la tâche 7b, tout le kit de mouvement est le vrai (`movement.rs`) : plus rien n'est
//! factice (ADR 0006 section 6).

use alloc::vec::Vec;

use crate::arena::{Arena, ArenaId};
use crate::checksum::Checksum;
use crate::collision::{Obstacles, detect_surfaces};
#[cfg(test)]
use crate::geom::Vec2;
use crate::input::StepInput;
use crate::movement::{self, KitTuning, SHEET_TUNING};
use crate::player::{PlayerState, PlayerView};
use crate::rng::Rng;
use crate::{MAX_PLAYERS, MiniGame};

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

#[cfg(test)]
impl Sandbox {
    pub(crate) fn player(&self, slot: usize) -> &PlayerState {
        &self.players[slot]
    }

    pub(crate) fn player_mut(&mut self, slot: usize) -> &mut PlayerState {
        &mut self.players[slot]
    }

    /// Puts player `slot` at `pos`, still, remainders at 0, its contacts detected: standing on
    /// a floor, or at rest in the air as at the apex of a jump.
    pub(crate) fn place(&mut self, slot: usize, pos: Vec2) {
        let obstacles = solids_of(self.arena.data());
        let p = &mut self.players[slot];
        (p.pos, p.prev_pos, p.vel) = (pos, pos, Vec2::default());
        (p.rem_x, p.rem_y) = (0, 0);
        detect_surfaces(p, &obstacles);
    }

    /// The state of a player as at the first step, `pose_since` = `step`.
    pub(crate) fn spawned_state(&self, step: u32) -> PlayerState {
        spawn_player(self.arena.data(), step)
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
            player_step(player, input, step, arena);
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

/// The solids of an arena.
fn solids_of(arena: &Arena) -> Obstacles<'_> {
    Obstacles {
        solids: arena.solids,
    }
}

/// Player at the start, standing still, as at the first step, contacts detected: at
/// creation (`step` = 0) or when it comes back after leaving the bounds.
fn spawn_player(arena: &Arena, step: u32) -> PlayerState {
    let mut player = PlayerState::spawned(arena.spawn, step);
    detect_surfaces(&mut player, &solids_of(arena));
    player
}

/// The box has left the death limits of the arena (`arena::TOP_EXIT_RESPAWNS` for the top).
fn out_of_bounds(player: &PlayerState, arena: &Arena) -> bool {
    arena.is_out(&player.body_box())
}

/// One step of one player, in the order of criterion 24.
fn player_step(player: &mut PlayerState, input: &StepInput, step: u32, arena: &Arena) {
    // The sandbox plays the kit of the sheets (ADR 0009 point 3).
    move_player(player, input, step, &solids_of(arena), SHEET_TUNING);

    // Last of all: out of the bounds, back to the start, exactly as at the first step, whatever
    // the inputs of this step.
    if out_of_bounds(player, arena) {
        *player = spawn_player(arena, step);
    }
}

/// One step of one player among `obstacles`, with the kit values of `tuning`, without the
/// bounds: everything but the respawn. Tests also use it with solids made to measure.
pub(crate) fn move_player(
    player: &mut PlayerState,
    input: &StepInput,
    step: u32,
    obstacles: &Obstacles,
    tuning: KitTuning,
) {
    // Interpolation start.
    player.prev_pos = player.pos;

    // Inputs: facing follows the last horizontal direction, except during the 8 images of a
    // wall jump, when it stays turned away from the wall (spec, edge cases).
    if player.wall_jump_left == 0 {
        movement::face(player, input);
    }

    // Dash, slide, jumps, hang, gravity and speed, collisions, surfaces, pose.
    movement::step(player, input, obstacles, step, tuning);

    // Dash cooldown, this step included (ADR 0006 section 3): set to 90 at a dash at step 300,
    // 1 at the end of step 388, 0 at the end of step 389 (with 60: 0 at the end of step 359,
    // dash accepted at step 360). The slide cooldown counts the same
    // way: set to 24 at the end of a slide at step 400, 0 at the end of step 423.
    player.dash_cooldown = player.dash_cooldown.saturating_sub(1);
    player.slide_cooldown = player.slide_cooldown.saturating_sub(1);
    // The 8 images of a wall jump count the same way: 8 at a wall jump at step 500, 0 at the
    // end of step 507, directions back at step 508.
    player.wall_jump_left = player.wall_jump_left.saturating_sub(1);
}

#[cfg(test)]
mod tests {
    extern crate std;

    use alloc::vec;
    use alloc::vec::Vec;
    use core::mem::size_of;

    use crate::arena::VOID_PX;
    use crate::geom::Vec2;
    use crate::input::{Direction, Horizontal, Vertical};

    use super::*;
    use crate::player::{BODY_HEIGHT, BODY_WIDTH, Facing, Pose};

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
        p.coyote_left = 3;
        p.buffer_left = 6;
        p.apex_left = 5;
        p.double_jump_ready = false;
        p.dash_left = 9;
        p.sliding = true;
        p.low_box = false;
        p.slide_left = 30;
        p.real_slide = true;
        p.down_since_landing = true;
        p.slide_cooldown = 24;
        p.wall_jump_left = 8;
        p.hanging = true;
        p.hang_left = 59;

        #[rustfmt::skip]
        let bytes: [u8; 82] = [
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
            0x03,                                           // coyote_left
            0x06,                                           // buffer_left
            0x05,                                           // apex_left
            0x00,                                           // double_jump_ready
            0x09,                                           // dash_left
            0x01,                                           // sliding
            0x00,                                           // low_box
            0x1e,                                           // slide_left
            0x01,                                           // real_slide
            0x01,                                           // down_since_landing
            0x18,                                           // slide_cooldown
            0x08,                                           // wall_jump_left
            0x01,                                           // hanging
            0x3b,                                           // hang_left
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
            coyote_left: _,
            buffer_left: _,
            apex_left: _,
            double_jump_ready: _,
            dash_left: _,
            sliding: _,
            low_box: _,
            slide_left: _,
            real_slide: _,
            down_since_landing: _,
            slide_cooldown: _,
            wall_jump_left: _,
            hanging: _,
            hang_left: _,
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
            ("coyote_left", |p| p.coyote_left += 1),
            ("buffer_left", |p| p.buffer_left += 1),
            ("apex_left", |p| p.apex_left += 1),
            ("double_jump_ready", |p| {
                p.double_jump_ready = !p.double_jump_ready;
            }),
            ("dash_left", |p| p.dash_left += 1),
            ("sliding", |p| p.sliding = !p.sliding),
            ("low_box", |p| p.low_box = !p.low_box),
            ("slide_left", |p| p.slide_left += 1),
            ("real_slide", |p| p.real_slide = !p.real_slide),
            ("down_since_landing", |p| {
                p.down_since_landing = !p.down_since_landing;
            }),
            ("slide_cooldown", |p| p.slide_cooldown += 1),
            ("wall_jump_left", |p| p.wall_jump_left += 1),
            ("hanging", |p| p.hanging = !p.hanging),
            ("hang_left", |p| p.hang_left -= 1),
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

    const PX: i32 = crate::UNITS_PER_PIXEL;

    fn walk(horizontal: Horizontal) -> StepInput {
        StepInput {
            direction: Direction {
                horizontal,
                vertical: Vertical::None,
            },
            ..StepInput::default()
        }
    }

    /// Every button pressed, with `vertical`: whatever this step asks for, a respawn must
    /// erase it.
    fn everything(horizontal: Horizontal, vertical: Vertical) -> StepInput {
        let press = crate::input::Button {
            pressed: true,
            held: true,
        };
        StepInput {
            direction: Direction {
                horizontal,
                vertical,
            },
            jump: press,
            action: press,
            defense: press,
            parry: press,
        }
    }

    /// Player standing on the floor of `id` at `x_px`, after a real dash refused for lack of
    /// room. The track has no low obstacle: the refusal happens under the low slab of the test
    /// arena (slide from the spawn, dash pressed under the slab, slide over), then the game is
    /// carried to `id` and the player put at `x_px`.
    fn refused_then_placed(id: ArenaId, x_px: i32) -> Sandbox {
        let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
        let slide = StepInput {
            direction: Direction {
                horizontal: Horizontal::Right,
                vertical: Vertical::Down,
            },
            ..StepInput::default()
        };
        while game.players[0].dash_refused_at == 0 {
            let p = &game.players[0];
            let mut input = slide;
            input.defense.pressed =
                !crate::collision::fits(&solids_of(game.arena()), &p.standing_box());
            game.advance(&[input]);
            assert!(game.step < 100, "never under the slab");
        }
        assert_eq!(game.players[0].dash_cooldown, 0);
        while game.players[0].low_box {
            game.advance(&[walk(Horizontal::Right)]);
        }
        game.arena = id;
        game.place(
            0,
            Vec2 {
                x: x_px * PX,
                y: id.data().spawn.y,
            },
        );
        game
    }

    /// Player standing on the floor of `id` at `x_px`, a dash already refused for lack of room.
    /// It first jumps straight up and lands, then dashes straight down, which the floor blocks
    /// (9 steps without moving, not a refusal: "dash contre une surface"), presses the dash
    /// twice more during the cooldown, and walks towards `h`, off the floor. At the ends
    /// of the track, the floor ends with the bounds: the box leaves them sideways. In the air
    /// it lets go of the direction, so as not to touch the side of the floor (a wall contact
    /// recharges the double jump), and spends its double jump once the coyote time is over: no
    /// jump can save it any more. Returns the step at which it came back to the start, and the
    /// game just before that step.
    fn walk_off(id: ArenaId, x_px: i32, h: Horizontal) -> (u32, Sandbox) {
        let mut game = refused_then_placed(id, x_px);
        let first = game.step() + 1;
        let (mut walking, mut falling) = (0, 0);
        loop {
            let before = game.clone();
            let p = &game.players[0];
            let mut input = StepInput::default();
            if game.step() + 1 == first {
                input.jump.pressed = true;
            } else if p.landed_at != 0 && falling == 0 {
                walking += 1;
                input = walk(h);
                input.defense.pressed = walking <= 3;
                if walking == 1 {
                    input.direction = Direction {
                        horizontal: Horizontal::None,
                        vertical: Vertical::Down,
                    };
                }
            } else if falling == 8 {
                input.jump.pressed = true;
            }
            game.advance(&[input]);
            let p = &game.players[0];
            if walking > 0 && (falling > 0 || !p.on_ground) {
                falling += 1;
            }
            if p.pos == id.data().spawn && p.prev_pos == p.pos && walking > 0 {
                return (game.step, before);
            }
            assert!(game.step < 400, "never left the bounds");
        }
    }

    // Cas limite « sortie des limites », par de vrais déplacements : chute dans le vide de
    // l'arène, des deux côtés, et sortie au bout de la piste, des deux côtés, où le sol
    // s'arrête avec les limites. Le retour au départ a lieu au pas même où la boîte quitte les
    // limites, et l'état est exactement celui du premier pas, quelles que soient les entrées
    // de ce pas (Saut, Action et Défense pressés compris).
    #[test]
    fn leaving_the_bounds_respawns_at_once_as_at_the_first_step() {
        let cases = [
            (ArenaId::TestArena, 1240, Horizontal::Right),
            (ArenaId::TestArena, 1360, Horizontal::Left),
            (ArenaId::TestTrack, 3900, Horizontal::Right),
            (ArenaId::TestTrack, 100, Horizontal::Left),
        ];
        for (id, x, h) in cases {
            let arena = id.data();
            let (respawn, before) = walk_off(id, x, h);
            // The state just before is still inside the bounds, its signals filled.
            let p = &before.players[0];
            assert!(!out_of_bounds(p, arena));
            assert!(p.landed_at != 0 && p.dash_refused_at != 0 && p.dash_early_at != 0);
            assert!(p.dash_cooldown != 0);
            if id == ArenaId::TestArena {
                // Fell below the floor, with no jump left to save it.
                assert!(p.pos.y > arena.spawn.y && !p.on_ground);
                assert!(!p.double_jump_ready && p.coyote_left == 0);
            } else {
                // Still on the end of the floor, one step from leaving the bounds sideways.
                assert!(p.on_ground && p.vel.x.abs() == movement::RUN_SPEED);
            }
            assert_eq!(before.step + 1, respawn);
            for vertical in [Vertical::None, Vertical::Down, Vertical::Up] {
                for input in [walk(h), everything(h, vertical)] {
                    let mut game = before.clone();
                    game.advance(&[input]);
                    assert_eq!(
                        game.players[0],
                        spawn_player(arena, respawn),
                        "{id:?} {input:?}"
                    );
                    let v = game.view(0);
                    assert_eq!((v.prev_pos, v.pos), (arena.spawn, arena.spawn));
                    assert_eq!((v.pose, v.pose_since), (Pose::Idle, respawn));
                }
            }
        }
    }

    // Les limites à 1 unité près, des quatre côtés, avec des boîtes dans l'air libre (aucune
    // n'est dans un solide) : une unité de chevauchement suffit pour rester.
    #[test]
    fn bounds_hold_to_one_unit_on_every_side() {
        let half = BODY_WIDTH / 2;
        let air = 400 * PX;
        let b = ArenaId::TestTrack.data().bounds;
        // Arena, position still inside, the same one unit further out. The sides of the track
        // and the top have nothing around them; below the frame, the void of the arena.
        let void_x = (VOID_PX.0 + VOID_PX.1) / 2 * PX;
        let cases = [
            (
                ArenaId::TestTrack,
                Vec2 {
                    x: b.min.x - half + 1,
                    y: air,
                },
                Vec2 {
                    x: b.min.x - half,
                    y: air,
                },
            ),
            (
                ArenaId::TestTrack,
                Vec2 {
                    x: b.max.x + half - 1,
                    y: air,
                },
                Vec2 {
                    x: b.max.x + half,
                    y: air,
                },
            ),
            (
                ArenaId::TestTrack,
                Vec2 {
                    x: 2000 * PX,
                    y: b.min.y + 1,
                },
                Vec2 {
                    x: 2000 * PX,
                    y: b.min.y,
                },
            ),
            (
                ArenaId::TestArena,
                Vec2 {
                    x: void_x,
                    y: b.max.y + BODY_HEIGHT - 1,
                },
                Vec2 {
                    x: void_x,
                    y: b.max.y + BODY_HEIGHT,
                },
            ),
        ];
        for (id, inside, outside) in cases {
            let arena = id.data();
            assert_eq!(arena.bounds.max.y, b.max.y);
            let mut game = Sandbox::new(1, 0, id);
            // Above the top, out only with the setting of `arena.rs` (true for now).
            let out = outside.y > b.min.y || crate::arena::TOP_EXIT_RESPAWNS;
            for (pos, out) in [(inside, false), (outside, out)] {
                game.place(0, pos);
                let p = &game.players[0];
                assert!(arena.solids.iter().all(|s| !p.body_box().overlaps(s)));
                assert_eq!(out_of_bounds(p, arena), out, "{id:?} {pos:?}");
            }
        }
    }
}
