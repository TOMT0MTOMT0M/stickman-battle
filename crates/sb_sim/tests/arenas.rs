//! Spec 016, critère 1, étendu aux arènes déjà jouables : ajouter une arène ne change pas les
//! sommes des autres. Pour chaque arène, une partie aux entrées tirées (générateur écrit ici,
//! graine fixe) et une partie sans entrée, pliées en un seul nombre.
//!
//! Une valeur ne change que si une règle, une valeur ou une géométrie change : `SIM_VERSION` monte
//! alors, et le message d'échec affiche la nouvelle valeur à recopier.

use sb_sim::{
    Horizontal, LastStand, LastStandArenaId, MiniGame, Sabre, SabreArenaId, StepInput,
    UNITS_PER_PIXEL,
};

const GAME_SEED: u64 = 0x5eed_0160;
/// Past the end of the closing walls (2 400) and past the last shrink (3 000).
const STEPS: u32 = 3_100;
/// Steps during which a drawn input is held.
const HELD: u32 = 8;

struct Draw(u64);

impl Draw {
    fn input(&mut self) -> StepInput {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        let bits = u16::try_from(self.0 >> 52).expect("12 bits");
        StepInput::from_bits(bits).unwrap_or_default()
    }
}

/// FNV-1a over the checksum of each step.
fn fold(game: &mut impl MiniGame, mut inputs: impl FnMut(u32) -> Vec<StepInput>) -> u64 {
    let mut sum = 0xcbf2_9ce4_8422_2325u64;
    for step in 0..STEPS {
        game.advance(&inputs(step));
        for byte in game.checksum().to_le_bytes() {
            sum = (sum ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    sum
}

fn sabre_sums(arena: SabreArenaId) -> [u64; 2] {
    let new_game = || Sabre::in_arena(Sabre::PLAYERS, GAME_SEED, arena);
    let mut draw = Draw(16);
    let mut held = vec![StepInput::default(); Sabre::PLAYERS];
    let drawn = fold(&mut new_game(), |step| {
        if step % HELD == 0 {
            held.fill_with(|| draw.input());
        }
        held.clone()
    });
    let still = fold(&mut new_game(), |_| {
        vec![StepInput::default(); Sabre::PLAYERS]
    });
    [drawn, still]
}

/// Drawn inputs, steered back to the middle within 60 px of an end of the floors: the round lasts.
fn last_stand_sums(arena: LastStandArenaId) -> [u64; 2] {
    const PLAYERS: usize = 8;
    let new_game = || LastStand::in_arena(PLAYERS, GAME_SEED, arena);
    let mut draw = Draw(16);
    let mut held = [StepInput::default(); PLAYERS];
    let mut shadow = new_game();
    let drawn = fold(&mut new_game(), |step| {
        if step % HELD == 0 {
            held.fill_with(|| draw.input());
        }
        // Ends of the floors at each stage, in px.
        let left = [138, 243, 348, 453, 558, 688][usize::try_from(step / 600).unwrap()];
        let margin = 60 * UNITS_PER_PIXEL;
        let (left, right) = (left * UNITS_PER_PIXEL, (1676 - left) * UNITS_PER_PIXEL);
        let inputs: Vec<StepInput> = held
            .iter()
            .enumerate()
            .map(|(slot, input)| {
                let mut input = *input;
                let x = shadow.player_view(slot).pos.x;
                if x < left + margin {
                    input.direction.horizontal = Horizontal::Right;
                } else if x > right - margin {
                    input.direction.horizontal = Horizontal::Left;
                }
                input
            })
            .collect();
        shadow.advance(&inputs);
        inputs
    });
    let still = fold(&mut new_game(), |_| vec![StepInput::default(); PLAYERS]);
    [drawn, still]
}

/// `[drawn, still]`. Flat and Ledges: the values of version 12.
const SABRE: [(SabreArenaId, [u64; 2]); 4] = [
    (
        SabreArenaId::Flat,
        [0x912f_96a9_cb1b_41d6, 0xb05b_7094_6f10_50d6],
    ),
    (
        SabreArenaId::Ledges,
        [0xe898_7978_4e59_9027, 0x93a4_4625_e651_985f],
    ),
    (
        SabreArenaId::Dojo,
        [0x69e0_306e_b9dc_a272, 0x0662_8126_20c0_d0b1],
    ),
    (
        SabreArenaId::Well,
        [0x2057_c44c_f5d9_550d, 0xdb4a_1a83_b19d_3ff4],
    ),
];

/// `[drawn, still]`. Flat and HangingRoof: the values of version 12.
const LAST_STAND: [(LastStandArenaId, [u64; 2]); 4] = [
    (
        LastStandArenaId::Flat,
        [0xaee8_c301_4df3_5f78, 0x19d6_5e54_0224_61b0],
    ),
    (
        LastStandArenaId::HangingRoof,
        [0xc7ca_7c28_32f6_e546, 0xb5fb_0b25_b4fa_3344],
    ),
    (
        LastStandArenaId::Bleachers,
        [0xbfd3_37d4_bb8e_5959, 0x9d2e_648e_04e1_17c1],
    ),
    (
        LastStandArenaId::Stairs,
        [0x8f3d_b104_386d_ddfa, 0x771e_2db9_5caa_a256],
    ),
];

#[test]
fn the_sums_of_each_sabre_arena_are_frozen() {
    let found = SabreArenaId::ALL.map(|arena| (arena, sabre_sums(arena)));
    assert_eq!(found, SABRE, "{found:#x?}");
}

#[test]
fn the_sums_of_each_last_stand_arena_are_frozen() {
    let found = LastStandArenaId::ALL.map(|arena| (arena, last_stand_sums(arena)));
    assert_eq!(found, LAST_STAND, "{found:#x?}");
}
