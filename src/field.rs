use zeroize::{Zeroize, ZeroizeOnDrop};

const LIMBS: usize = 5;
const LIMB_BITS: u32 = 51;
const LIMB_MASK: u64 = (1u64 << LIMB_BITS) - 1;
const LIMB_MASK_U128: u128 = LIMB_MASK as u128;

// 256 bit field element, for all (x,y) in F_P
// 5 limbs of 51 bits each, in little-endian order: x = sum(limb[i] * 2^(51*i))
#[derive(Debug, Clone, Default, Zeroize, ZeroizeOnDrop)]
pub struct FieldElement(pub(crate) [u64; LIMBS]);

impl FieldElement {
    pub const ONE: FieldElement = FieldElement([0x01, 0x00, 0x00, 0x00, 0x00]);
    pub const TWO: FieldElement = FieldElement([0x02, 0x00, 0x00, 0x00, 0x00]);
    pub const THREE: FieldElement = FieldElement([0x03, 0x00, 0x00, 0x00, 0x00]);
    pub const FIVE: FieldElement = FieldElement([0x05, 0x00, 0x00, 0x00, 0x00]);
    pub const NINE: FieldElement = FieldElement([0x09, 0x00, 0x00, 0x00, 0x00]);
    pub const ELEVEN: FieldElement = FieldElement([0x0b, 0x00, 0x00, 0x00, 0x00]);

    // 2 * p = 2^256 - 38
    const TWO_P: [u64; LIMBS] = [
        4503599627370458,
        4503599627370494,
        4503599627370494,
        4503599627370494,
        4503599627370494,
    ];

    // Normalize limbs into [0, 2^51), folding carries above limb 4 using
    // 2^255 === 19 (mod p). Inputs are bounded for add/sub (< 3 * 2^51).
    fn reduce_u64(mut limbs: [u64; LIMBS]) -> Self {
        for _ in 0..2 {
            let c0 = limbs[0] >> LIMB_BITS;
            limbs[0] &= LIMB_MASK;
            limbs[1] += c0;

            let c1 = limbs[1] >> LIMB_BITS;
            limbs[1] &= LIMB_MASK;
            limbs[2] += c1;

            let c2 = limbs[2] >> LIMB_BITS;
            limbs[2] &= LIMB_MASK;
            limbs[3] += c2;

            let c3 = limbs[3] >> LIMB_BITS;
            limbs[3] &= LIMB_MASK;
            limbs[4] += c3;

            let c4 = limbs[4] >> LIMB_BITS;
            limbs[4] &= LIMB_MASK;
            limbs[0] += c4 * 19;
        }

        debug_assert!(limbs.iter().all(|&limb| limb <= LIMB_MASK));
        Self(limbs)
    }

    // Normalize limbs produced by multiplication/squaring, where each limb is bounded by ~2^110 (u128).
    fn reduce_u128(mut limbs: [u128; LIMBS]) -> Self {
        for _ in 0..3 {
            let mut carry = 0u128;
            for limb in &mut limbs {
                let v = *limb + carry;
                *limb = v & LIMB_MASK_U128;
                carry = v >> LIMB_BITS;
            }
            limbs[0] += carry * 19;
        }

        debug_assert!(limbs.iter().all(|&limb| limb <= LIMB_MASK_U128));
        Self([
            limbs[0] as u64,
            limbs[1] as u64,
            limbs[2] as u64,
            limbs[3] as u64,
            limbs[4] as u64,
        ])
    }

    pub fn add(&self, b: &FieldElement) -> Self {
        let mut limbs = [0u64; LIMBS];
        for i in 0..LIMBS {
            limbs[i] = self.0[i] + b.0[i];
        }
        Self::reduce_u64(limbs)
    }

    pub fn sub(&self, b: &FieldElement) -> Self {
        let mut limbs = [0u64; LIMBS];
        for i in 0..LIMBS {
            // Add 2p so every limb stays non-negative before carry reduction.
            limbs[i] = self.0[i] + Self::TWO_P[i] - b.0[i];
        }
        Self::reduce_u64(limbs)
    }

    pub fn mul(&self, b: &FieldElement) -> Self {
        let mut folded = [0u128; LIMBS];

        for (i, &a_limb) in self.0.iter().enumerate() {
            for (j, &b_limb) in b.0.iter().enumerate() {
                let product = a_limb as u128 * b_limb as u128;
                let k = i + j;
                // 2^255 === 19 (mod p), so terms of degree >= 5 fold back.
                if k < LIMBS {
                    folded[k] += product;
                } else {
                    folded[k - LIMBS] += product * 19;
                }
            }
        }

        Self::reduce_u128(folded)
    }

    pub fn sqr(&self) -> Self {
        let a = &self.0;

        let d0 = a[0] as u128 * a[0] as u128;
        let d1 = 2 * a[0] as u128 * a[1] as u128;
        let d2 = 2 * a[0] as u128 * a[2] as u128 + a[1] as u128 * a[1] as u128;
        let d3 = 2 * (a[0] as u128 * a[3] as u128 + a[1] as u128 * a[2] as u128);

        let d4 = 2 * (a[0] as u128 * a[4] as u128 + a[1] as u128 * a[3] as u128)
            + a[2] as u128 * a[2] as u128;

        let d5 = 2 * (a[1] as u128 * a[4] as u128 + a[2] as u128 * a[3] as u128);
        let d6 = 2 * a[2] as u128 * a[4] as u128 + a[3] as u128 * a[3] as u128;
        let d7 = 2 * a[3] as u128 * a[4] as u128;
        let d8 = a[4] as u128 * a[4] as u128;

        Self::reduce_u128([d0 + 19 * d5, d1 + 19 * d6, d2 + 19 * d7, d3 + 19 * d8, d4])
    }

    pub fn pow(&self, mut n: u32) -> Self {
        let mut result = Self::ONE;
        let mut base = self.clone();

        while n > 0 {
            if n & 0x01 == 1 {
                result = result.mul(&base);
            }
            base = base.sqr();
            n >>= 1;
        }

        result
    }

    pub fn inv(&self) -> Self {
        let mut inverse = self.clone();

        for i in (0..=253).rev() {
            inverse = inverse.sqr();
            if i != 2 && i != 4 {
                inverse = inverse.mul(self);
            }
        }

        inverse
    }

    pub fn cswap(&mut self, elem: &mut FieldElement, bit: i16) {
        let mut tmp: u64;
        let cbit: u64 = !((bit - 1) as u64);

        for i in 0..LIMBS {
            tmp = cbit & (self.0[i] ^ elem.0[i]);
            self.0[i] ^= tmp;
            elem.0[i] ^= tmp;
        }
    }

    pub fn from_bytes(bytes: &[u8; 32]) -> Self {
        let mut input = *bytes;
        // Clear bit 255
        input[31] &= 0x7f;

        let mut limbs = [0u64; LIMBS];
        let mut acc = 0u128;
        let mut bits = 0u32;
        let mut idx = 0usize;

        for limb in &mut limbs {
            while bits < LIMB_BITS {
                acc |= (input[idx] as u128) << bits;
                idx += 1;
                bits += 8;
            }

            *limb = (acc & LIMB_MASK_U128) as u64;
            acc >>= LIMB_BITS;
            bits -= LIMB_BITS;
        }
        Self(limbs)
    }

    pub fn to_bytes(&self) -> [u8; 32] {
        let mut tmp = FieldElement(self.0);
        let mut m = Self::default();

        // Subtract p in constant time; cswap keeps tmp if p > tmp.
        for _ in 0..2 {
            m.0[0] = (tmp.0[0] as i64 - (LIMB_MASK - 18) as i64) as u64;
            for i in 1..LIMBS {
                let borrow = (m.0[i - 1] as i64 >> LIMB_BITS) & 1;
                m.0[i] = (tmp.0[i] as i64 - LIMB_MASK as i64 - borrow) as u64;
                m.0[i - 1] &= LIMB_MASK;
            }

            let carry = ((m.0[LIMBS - 1] as i64 >> LIMB_BITS) & 1) as i16;
            tmp.cswap(&mut m, 1 - carry);
        }

        // Load the 5 limbs into the little-endian byte array.
        let mut bytes = [0u8; 32];
        for (i, byte) in bytes.iter_mut().enumerate() {
            let bit = i * 8;
            let limb = bit / LIMB_BITS as usize;
            let shift = bit % LIMB_BITS as usize;
            *byte = (tmp.0[limb] >> shift) as u8;
            if shift > 43 && limb + 1 < LIMBS {
                *byte |= (tmp.0[limb + 1] << (LIMB_BITS as usize - shift)) as u8;
            }
        }

        bytes
    }

    // use only for test purposes
    #[allow(dead_code)]
    pub(crate) fn from_hex32(s: &str) -> [u8; 32] {
        let mut out = [0u8; 32];
        for i in 0..32 {
            out[i] = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_inverse_of_9() {
        let inv = FieldElement::NINE.inv();

        let product = FieldElement::NINE.mul(&inv);
        let bytes = product.to_bytes();
        let mut expected = [0u8; 32];
        expected[0] = 1;

        // Verify: 9 * inv(9) == 1
        assert_eq!(bytes, expected, "9 * inverse(9) should equal 1");
    }

    #[test]
    fn test_inverse_of_2() {
        let inv = FieldElement::TWO.inv();
        let product = FieldElement::TWO.mul(&inv);
        let bytes = product.to_bytes();

        let mut expected = [0u8; 32];
        expected[0] = 1;
        assert_eq!(bytes, expected, "2 * inverse(2) should equal 1");
    }

    #[test]
    fn test_pow_basic() {
        let mut expected = [0u8; 32];
        expected[0] = 1;
        // 3^0 = 1
        assert_eq!(
            FieldElement::THREE.pow(0).to_bytes(),
            expected,
            "3^0 should equal 1"
        );

        expected[0] = 3;
        // 3^1 = 3
        assert_eq!(
            FieldElement::THREE.pow(1).to_bytes(),
            expected,
            "3^1 should equal 3"
        );

        expected[0] = 243;
        // 3^5 = 243
        assert_eq!(
            FieldElement::THREE.pow(5).to_bytes(),
            expected,
            "3^5 should equal 243"
        );

        let mut expected = [0u8; 32];
        expected[0] = 0; // 65536 = 0x10000
        expected[1] = 0;
        expected[2] = 1;
        // 2^16 = 65536
        assert_eq!(
            FieldElement::TWO.pow(16).to_bytes(),
            expected,
            "2^16 should equal 65536"
        );
    }

    #[test]
    fn test_add_and_sub() {
        let a = FieldElement::NINE;

        let b = FieldElement::ELEVEN;

        let mut expected = [0u8; 32];
        expected[0] = 2;
        let ret = b.sub(&a);
        let ret_bytes = ret.to_bytes();
        assert_eq!(ret_bytes, expected, "11 - 9 should be equal 2");

        let ret = a.add(&b);
        let ret = ret.pow(100).add(&a);
        // (a+b)^(100) + a = 19513394001496187003077916873180965119738524345383891134363041106384549505048 decimal
        let expected = FieldElement::from_hex32(
            "18e89e8e51d9a969625c6953db7d3aae48504139fb6e2b0000f1e8828a30242b",
        );

        let ret_bytes = ret.to_bytes();

        assert_eq!(
            ret_bytes, expected,
            "11 + 9 = 20, 20^(100) + 11 should be equal decimal"
        );
    }

    #[test]
    fn test_reduces_mod_p() {
        // p = 2^255 - 19 encoded little-endian.
        let mut p = [0xffu8; 32];
        p[0] = 0xed;
        p[31] = 0x7f;

        let zero = FieldElement::from_bytes(&p);
        assert_eq!(zero.to_bytes(), [0u8; 32]);

        // p - 1 + 2 = 1 (mod p)
        let mut p_minus_1 = p;
        p_minus_1[0] = 0xec;
        let one = FieldElement::from_bytes(&p_minus_1).add(&FieldElement::TWO);
        let mut expected_one = [0u8; 32];
        expected_one[0] = 1;
        assert_eq!(one.to_bytes(), expected_one);

        // max 255-bit value is 2^255 - 1 ≡ 18 (mod p).
        let max = [0xffu8; 32];
        let mut reduced = [0u8; 32];
        reduced[0] = 18;
        assert_eq!(FieldElement::from_bytes(&max).to_bytes(), reduced);
    }

    #[test]
    fn test_sub_is_non_negative_and_wraps() {
        let one = FieldElement::ONE;
        let two = FieldElement::TWO;
        let result = one.sub(&two);

        // 1 - 2 ≡ p - 1 (mod p)
        let mut expected = [0xffu8; 32];
        expected[0] = 0xec;
        expected[31] = 0x7f;
        assert_eq!(result.to_bytes(), expected);
    }

    #[test]
    fn test_sqr_matches_mul_on_large_limbs() {
        // 2^255 - 1 ≡ 18 (mod p), so its square is 324 = 0x144.
        let max = FieldElement::from_bytes(&[0xffu8; 32]);
        let mut expected = [0u8; 32];
        expected[0] = 0x44;
        expected[1] = 0x01;

        assert_eq!(max.mul(&max).to_bytes(), expected);
        assert_eq!(max.sqr().to_bytes(), expected);
        assert_eq!(max.mul(&FieldElement::ONE).to_bytes(), max.to_bytes());
    }

    #[test]
    fn test_add_sub_cancel() {
        let a = FieldElement::from_hex32(
            "8e9a4d2b76c1f038e5b7a9c4d6e2f0315a7c9d1e3f5b7d9c1a3e5f7091b3d5f7",
        );
        let a = FieldElement::from_bytes(&a);
        let b = FieldElement::from_hex32(
            "f1e2d3c4b5a69788796a5b4c3d2e1f00112233445566778899aabbccddeeff01",
        );
        let b = FieldElement::from_bytes(&b);

        assert_eq!(a.add(&b).sub(&b).to_bytes(), a.to_bytes());
        assert_eq!(a.sub(&b).add(&b).to_bytes(), a.to_bytes());
        assert_eq!(a.mul(&b).to_bytes(), b.mul(&a).to_bytes());
    }

    #[test]
    fn test_boundary_values_and_top_bit_mask() {
        // p = 2^255 - 19, encoded little-endian.
        let mut p_bytes = [0xffu8; 32];
        p_bytes[0] = 0xed;
        p_bytes[31] = 0x7f;

        let mut p_plus_1_bytes = p_bytes;
        p_plus_1_bytes[0] = 0xee;

        // p and p + 1 both reduce to 0 and 1 respectively.
        assert_eq!(FieldElement::from_bytes(&p_bytes).to_bytes(), [0u8; 32]);
        let mut one = [0u8; 32];
        one[0] = 1;
        assert_eq!(FieldElement::from_bytes(&p_plus_1_bytes).to_bytes(), one);

        // Bit 255 is ignored on decode.
        let mut high_bit = p_bytes;
        high_bit[31] = 0xff;
        assert_eq!(FieldElement::from_bytes(&high_bit).to_bytes(), [0u8; 32]);

        // p - 1 plus 1 is 0, and (p + 1) - 1 is 0.
        let mut p_minus_1 = p_bytes;
        p_minus_1[0] = 0xec;
        let p = FieldElement::from_bytes(&p_bytes);
        let p_plus_1 = FieldElement::from_bytes(&p_plus_1_bytes);
        assert_eq!(
            FieldElement::from_bytes(&p_minus_1)
                .add(&FieldElement::ONE)
                .to_bytes(),
            [0u8; 32]
        );
        assert_eq!(p_plus_1.sub(&FieldElement::ONE).to_bytes(), [0u8; 32]);
        assert_eq!(p.mul(&p_plus_1).to_bytes(), [0u8; 32]);
    }
}
