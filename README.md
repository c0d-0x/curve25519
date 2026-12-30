# curve25519

A Curve25519 and the X25519 Diffie-Hellman function implementation in Rust, with as few external dependencies as possible.

> [!WARNING]
>
> An EDUCATIONAL implementation, NOT AUDITED. Do not use in production.

## Features

- Field arithmetic in F_p, p = 2^255 - 19: addition, subtraction, multiplication (with `2^255 ≡ 19` folding), carry, inversion (Fermat's little theorem), constant-time conditional swap, canonical conversion to and from bytes
- Field element representation: 5 limbs of 51 bits held in `u64`, with `u128` intermediates for overflow-free multiplication
- Montgomery ladder, 255 iterations, no secret-dependent branches or indices
- Scalar clamping, with scalars zeroized after use
- Key-pair generation from the OS random source
- X25519 interface: fixed 32-byte keys and shared secrets

## Layout

```
src
├── errors.rs       library errors
├── field.rs        F_p implementation
├── lib.rs          library entry
├── montgomery.rs   Montgomery ladder and scalar multiplication
├── scalar.rs       scalar type
└── x25519.rs       X25519 interface
```

## Usage

```rust
use curve25519::{gen_keypair, x25519};

fn main() {
    let (alice_sk, alice_pk) = gen_keypair().expect("keygen failed");
    let (bob_sk, bob_pk) = gen_keypair().expect("keygen failed");

    let alice_shared = x25519(&bob_pk, &alice_sk).expect("shared secret");
    let bob_shared = x25519(&alice_pk, &bob_sk).expect("shared secret");

    assert_eq!(alice_shared.to_bytes(), bob_shared.to_bytes());
}
```

## API

| Function                                                                                | Description                                            |
| --------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| `gen_keypair() -> Result<(Scalar, MontgomeryPoint), Curve25519Error>`                   | Random secret scalar and its public key                |
| `x25519(pk: &MontgomeryPoint, sk: &Scalar) -> Result<MontgomeryPoint, Curve25519Error>` | Diffie-Hellman shared secret; rejects low-order points |
| `x25519_bytes(pk: &[u8; 32], sk: &[u8; 32]) -> Result<[u8; 32], Curve25519Error>`       | Raw 32-byte X25519 helper for wire formats             |
| `MontgomeryPoint::from_bytes(bytes: [u8; 32])` / `to_bytes()`                           | Convert to/from raw 32-byte public keys                |
| `Scalar::from_bytes(bytes: [u8; 32])` / `to_bytes()`                                    | Convert to/from raw 32-byte secret scalars             |
| `MontgomeryPoint::scalar_mul_base(scalar: &Scalar)`                                     | Scalar multiplication of the base point (u = 9)        |
| `MontgomeryPoint::scalar_mul(&self, scalar: &Scalar)`                                   | Clamps the scalar, then runs the ladder                |

## Design notes

- Curve: y^2 = x^3 + 486662x^2 + x over F_p. Only the u-coordinate is used, so every 32-byte string is a valid public key.
- Clamping: clear the 3 low bits (multiple of the cofactor 8), clear bit 255, set bit 254. This blocks small-subgroup confinement and fixes the ladder iteration count.
- Representation: radix 2^51 with 5 limbs (`x = Σ limb[i]·2^(51i)`), using `u128` only inside multiplication/squaring so no limb product can overflow. High product terms fold via `2^255 ≡ 19 (mod p)`; `to_bytes` performs the final conditional subtraction of `p`.
- Constant-time behaviour comes from construction (masked `cswap`, fixed loop bounds, Fermat inversion).

## Limitations

- Constant-time behaviour is not verified on the compiled output.
- No security audit.
- `Scalar`'s `Debug` implementation redacts its bytes, but the `bytes` field and `to_bytes()` remain publicly accessible for wire compatibility — avoid logging them.
