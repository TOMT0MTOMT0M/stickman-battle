//! Somme de contrôle de l'état : FNV-1a 64 bits, octet par octet, entiers en
//! petit-boutiste (ADR 0002, ADR 0006 section 5).

const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// FNV-1a accumulator. Each state type writes its fields in declaration order.
pub(crate) struct Checksum(u64);

impl Checksum {
    pub(crate) fn new() -> Self {
        Self(OFFSET_BASIS)
    }

    pub(crate) fn write_u8(&mut self, v: u8) {
        self.0 ^= u64::from(v);
        self.0 = self.0.wrapping_mul(PRIME);
    }

    pub(crate) fn write_bool(&mut self, v: bool) {
        self.write_u8(u8::from(v));
    }

    pub(crate) fn write_u16(&mut self, v: u16) {
        self.write_bytes(&v.to_le_bytes());
    }

    pub(crate) fn write_u32(&mut self, v: u32) {
        self.write_bytes(&v.to_le_bytes());
    }

    pub(crate) fn write_i32(&mut self, v: i32) {
        self.write_bytes(&v.to_le_bytes());
    }

    pub(crate) fn write_u64(&mut self, v: u64) {
        self.write_bytes(&v.to_le_bytes());
    }

    pub(crate) fn finish(self) -> u64 {
        self.0
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u8(b);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Checksum;

    fn of_bytes(bytes: &[u8]) -> u64 {
        let mut sum = Checksum::new();
        for &b in bytes {
            sum.write_u8(b);
        }
        sum.finish()
    }

    // ADR 0006, test 4 : vecteurs de référence de FNV-1a 64 bits.
    #[test]
    fn fnv1a_reference_vectors() {
        assert_eq!(Checksum::new().finish(), 0xcbf2_9ce4_8422_2325);
        assert_eq!(of_bytes(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(of_bytes(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn integers_are_little_endian() {
        let mut sum = Checksum::new();
        sum.write_u32(0x6463_6261);
        assert_eq!(sum.finish(), of_bytes(b"abcd"));

        let mut sum = Checksum::new();
        sum.write_u16(0x6261);
        assert_eq!(sum.finish(), of_bytes(b"ab"));

        let mut sum = Checksum::new();
        sum.write_i32(-2);
        assert_eq!(sum.finish(), of_bytes(&[0xfe, 0xff, 0xff, 0xff]));

        let mut sum = Checksum::new();
        sum.write_u64(0x6261_6f6f_6600_0000);
        assert_eq!(
            sum.finish(),
            of_bytes(&[0, 0, 0, b'f', b'o', b'o', b'a', b'b'])
        );

        let mut sum = Checksum::new();
        sum.write_bool(true);
        sum.write_bool(false);
        assert_eq!(sum.finish(), of_bytes(&[1, 0]));
    }
}
