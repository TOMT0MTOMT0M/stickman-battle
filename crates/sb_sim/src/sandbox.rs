//! Bac à sable du jalon 1, de 1 à 8 joueurs (ADR 0006).
//!
//! Le pas est encore factice (ADR 0006 section 6) : aucune gravité, aucune collision.
//! C'est un échafaudage pour l'affichage : la tâche 5 retire les points 2, 3 et 6,
//! la tâche 6 retire le point 4.

use alloc::vec::Vec;

use crate::arena::{Arena, ArenaId};
use crate::checksum::Checksum;
use crate::geom::Vec2;
use crate::input::{Direction, Horizontal, StepInput, Vertical};
use crate::player::{
    BODY_HEIGHT, BODY_WIDTH, DASH_COOLDOWN_STEPS, Facing, PlayerState, PlayerView, Pose,
};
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
        let spawn = arena.data().spawn;
        let mut list = Vec::with_capacity(players);
        list.resize(players, PlayerState::spawned(spawn, 0));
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

/// Dummy step of one player, in the order of ADR 0006 section 6.
fn dummy_step(player: &mut PlayerState, input: &StepInput, step: u32, arena: &Arena) {
    // 1. Interpolation start.
    player.prev_pos = player.pos;

    // 2. Free movement on each held axis, box kept inside the frame.
    let dir = input.direction;
    player.vel = Vec2 {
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
    match dir.horizontal {
        Horizontal::None => {}
        Horizontal::Left => player.facing = Facing::Left,
        Horizontal::Right => player.facing = Facing::Right,
    }
    // Speed set at once, so v0 = v1: 2 304 units per step and no remainder.
    let vel = player.vel;
    player.integrate(vel, vel);
    // The full standing height is used so that no later pose change can leave the frame.
    // A clamped axis is an imposed position: its remainder goes back to 0.
    let frame = arena.frame;
    let half_width = BODY_WIDTH / 2;
    let x = player
        .pos
        .x
        .clamp(frame.min.x + half_width, frame.max.x - half_width);
    if x != player.pos.x {
        player.place_x(x);
    }
    let y = player.pos.y.clamp(frame.min.y + BODY_HEIGHT, frame.max.y);
    if y != player.pos.y {
        player.place_y(y);
    }

    // 3. Action: next pose.
    if input.action.pressed {
        player.pose = player.pose.next();
        player.pose_since = step;
        if player.pose == Pose::Land {
            player.landed_at = step;
        }
    }

    // 4. Defense: refused with Down, otherwise dash started or pressed too early.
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

    // 5. Cooldown, this step included.
    player.dash_cooldown = player.dash_cooldown.saturating_sub(1);

    // 6. Jump: respawn, with nothing to interpolate.
    if input.jump.pressed {
        *player = PlayerState::spawned(arena.spawn, step);
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use alloc::vec;
    use alloc::vec::Vec;
    use core::mem::size_of;

    use super::*;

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

        #[rustfmt::skip]
        let bytes: [u8; 64] = [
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

    // Tâche 3 : une position imposée (bord du cadre) remet à 0 le reste de l'axe déplacé,
    // et seulement celui-là.
    #[test]
    fn clamping_resets_only_the_moved_axis_remainder() {
        let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
        let frame = game.arena.data().frame;
        // Against the left edge of the frame.
        game.players[0].place_x(frame.min.x + BODY_WIDTH / 2 + 100);
        game.players[0].rem_x = 50;
        game.players[0].rem_y = 70;
        game.advance(&[held(Horizontal::Left, Vertical::None)]);
        let p = &game.players[0];
        assert_eq!(p.pos.x, frame.min.x + BODY_WIDTH / 2);
        assert_eq!(p.rem_x, 0);
        // y did not move: 0 + 0 + 70 keeps its remainder.
        assert_eq!(p.rem_y, 70);

        // Not clamped: the remainder is carried, 2 × 138 240 + 50 = 2 304 × 120 + 50.
        let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
        game.players[0].rem_x = 50;
        let x = game.players[0].pos.x;
        game.advance(&[held(Horizontal::Right, Vertical::None)]);
        assert_eq!(game.players[0].pos.x, x + 2304);
        assert_eq!(game.players[0].rem_x, 50);

        // Against the floor of the frame, on y only.
        let mut game = Sandbox::new(1, 0, ArenaId::TestArena);
        game.players[0].place_y(frame.max.y);
        game.players[0].rem_x = 9;
        game.players[0].rem_y = 9;
        game.advance(&[held(Horizontal::None, Vertical::Down)]);
        assert_eq!(game.players[0].pos.y, frame.max.y);
        assert_eq!(game.players[0].rem_y, 0);
        assert_eq!(game.players[0].rem_x, 9);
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
}
