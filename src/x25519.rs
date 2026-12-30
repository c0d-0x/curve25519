use crate::errors::{Curve25519Error, Curve25519Result};
use crate::montgomery::MontgomeryPoint;
use crate::scalar::Scalar;

pub fn gen_keypair() -> Curve25519Result<(Scalar, MontgomeryPoint)> {
    let sk = Scalar::from(Scalar::random_bytes::<32>()?);
    let pk = sk.public_key();

    Ok((sk, pk))
}

/// Computes the X25519 shared secret and rejects all-zero outputs, which indicate a low-order public key.
pub fn x25519(pk: &MontgomeryPoint, sk: &Scalar) -> Curve25519Result<MontgomeryPoint> {
    let shared = pk.scalar_mul(sk);
    let mut acc = 0u8;
    for byte in shared.as_bytes() {
        acc |= byte;
    }
    if acc == 0 {
        return Err(Curve25519Error::LowOrderPoint);
    }
    Ok(shared)
}

pub fn x25519_bytes(pk: &[u8; 32], sk: &[u8; 32]) -> Curve25519Result<[u8; 32]> {
    x25519(&MontgomeryPoint::from_bytes(*pk), &Scalar::from(*sk)).map(|p| p.to_bytes())
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_x25519() {
        let k = Scalar::from(Scalar::random_bytes::<32>().expect("Failed to fetch random bytes"));
        let (sk, pk) = gen_keypair().expect("keygen failed");

        let shared = x25519(&pk, &k).expect("shared secret"); // [k] * pk
        let c_prime = x25519(&MontgomeryPoint::X25519_BASEPOINT, &k).expect("[k] * 9");
        let expected = x25519(&c_prime, &sk).expect("shared secret");

        assert_eq!(
            shared.as_bytes(),
            expected.as_bytes(),
            "x25519 KEM test failed"
        );
    }

    #[test]
    fn test_x25519_alicenbob() {
        let (alice_sk, alice_pk) = gen_keypair().expect("keygen failed");
        let (bob_sk, bob_pk) = gen_keypair().expect("keygen failed");

        let alice_shared = x25519(&bob_pk, &alice_sk).expect("shared secret");
        let bob_shared = x25519(&alice_pk, &bob_sk).expect("shared secret");
        assert_eq!(alice_shared.0, bob_shared.0);

        let alice_raw =
            x25519_bytes(&bob_pk.to_bytes(), &alice_sk.to_bytes()).expect("raw shared secret");
        assert_eq!(alice_raw, bob_shared.to_bytes());
    }

    #[test]
    fn rejects_low_order_public_keys() {
        let (sk, _) = gen_keypair().expect("keygen failed");

        // u = 0
        assert!(matches!(
            x25519(&MontgomeryPoint::from_bytes([0u8; 32]), &sk),
            Err(Curve25519Error::LowOrderPoint)
        ));

        // u = 1 (order-4 point)
        let mut one = [0u8; 32];
        one[0] = 1;
        assert!(matches!(
            x25519(&MontgomeryPoint::from_bytes(one), &sk),
            Err(Curve25519Error::LowOrderPoint)
        ));
    }
}
