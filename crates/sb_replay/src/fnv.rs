//! FNV-1a 64 bits, le même calcul que la somme de contrôle de `sb_sim` (ADR 0002) : il donne
//! l'empreinte des pas et l'empreinte du fichier (ADR 0008).

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// FNV-1a 64-bit hasher, byte by byte (offset `0xcbf29ce484222325`, prime `0x100000001b3`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fnv1a64(u64);

impl Fnv1a64 {
    pub const fn new() -> Self {
        Fnv1a64(OFFSET)
    }

    pub fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(PRIME);
        }
    }

    /// Writes `value` as 8 little-endian bytes, as the step digest does with each checksum.
    pub fn write_u64(&mut self, value: u64) {
        self.write(&value.to_le_bytes());
    }

    pub const fn finish(self) -> u64 {
        self.0
    }

    /// FNV-1a 64 of `bytes`.
    pub fn hash(bytes: &[u8]) -> u64 {
        let mut hasher = Self::new();
        hasher.write(bytes);
        hasher.finish()
    }
}

impl Default for Fnv1a64 {
    fn default() -> Self {
        Self::new()
    }
}
