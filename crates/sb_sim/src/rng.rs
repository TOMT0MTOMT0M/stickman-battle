//! Tirage à graine de la partie : SplitMix64, écrit dans la crate (ADR 0002).
//! Le hasard décoratif appartient à Godot et n'utilise jamais ce tirage.

use crate::checksum::Checksum;

const GOLDEN_GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn from_seed(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Next SplitMix64 draw.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "first random rule arrives with a mini-game that needs one"
        )
    )]
    pub(crate) fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(GOLDEN_GAMMA);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Integer in `[0, n[`, from the high 32 bits of exactly one draw. Panics if `n` is 0.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "first random rule arrives with a mini-game that needs one"
        )
    )]
    pub(crate) fn below(&mut self, n: u32) -> u32 {
        assert!(n > 0, "an empty range has no integer");
        let high = self.next_u64() >> 32;
        u32::try_from((high * u64::from(n)) >> 32).expect("below n, so below 2^32")
    }

    pub(crate) fn write_to(&self, sum: &mut Checksum) {
        let Rng { state } = self;
        sum.write_u64(*state);
    }
}

#[cfg(test)]
mod tests {
    use super::Rng;

    // ADR 0002 : valeurs de référence de SplitMix64.
    #[test]
    fn splitmix64_reference_values() {
        let mut rng = Rng::from_seed(0);
        assert_eq!(rng.next_u64(), 0xe220_a839_7b1d_cdaf);
        assert_eq!(rng.next_u64(), 0x6e78_9e6a_a1b9_65f4);
        assert_eq!(rng.next_u64(), 0x06c4_5d18_8009_454f);

        let mut rng = Rng::from_seed(1_234_567);
        assert_eq!(rng.next_u64(), 6_457_827_717_110_365_317);
        assert_eq!(rng.next_u64(), 3_203_168_211_198_807_973);
        assert_eq!(rng.next_u64(), 9_817_491_932_198_370_423);
    }

    #[test]
    fn state_wraps_around() {
        let mut rng = Rng::from_seed(u64::MAX);
        let mut same = Rng::from_seed(u64::MAX);
        assert_eq!(rng.next_u64(), same.next_u64());
        assert_eq!(rng.state, 0x9e37_79b9_7f4a_7c14);
    }

    #[test]
    fn below_uses_the_high_bits_of_one_draw() {
        // First draw of 1 234 567: (x >> 32) × n >> 32.
        for (n, expected) in [(1, 0), (6, 2), (1000, 350), (u32::MAX, 1_503_580_182)] {
            let mut rng = Rng::from_seed(1_234_567);
            assert_eq!(rng.below(n), expected, "n = {n}");
            // Exactly one draw consumed.
            assert_eq!(rng.next_u64(), 3_203_168_211_198_807_973);
        }
    }

    #[test]
    fn below_stays_in_range() {
        let mut rng = Rng::from_seed(42);
        let mut counts = [0_u32; 6];
        for _ in 0..6000 {
            let k = rng.below(6);
            counts[usize::try_from(k).unwrap()] += 1;
        }
        for (face, &count) in counts.iter().enumerate() {
            assert!((850..=1150).contains(&count), "face {face}: {count}");
        }
        for n in [1, 2, 3, 7, 1 << 31, u32::MAX] {
            for _ in 0..200 {
                assert!(rng.below(n) < n);
            }
        }
    }

    #[test]
    #[should_panic(expected = "empty range")]
    fn below_zero_panics() {
        Rng::from_seed(0).below(0);
    }

    #[test]
    fn same_seed_same_sequence_and_clone_resumes() {
        let mut a = Rng::from_seed(99);
        let mut b = Rng::from_seed(99);
        for _ in 0..500 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        let mut saved = a.clone();
        let tail: alloc::vec::Vec<u32> = (0..100).map(|_| a.below(1000)).collect();
        let again: alloc::vec::Vec<u32> = (0..100).map(|_| saved.below(1000)).collect();
        assert_eq!(tail, again);
        assert_ne!(Rng::from_seed(99), Rng::from_seed(100));
    }
}
