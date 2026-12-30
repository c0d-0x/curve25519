use getrandom;
use std::fmt;

#[derive(Debug)]
#[non_exhaustive]
pub enum Curve25519Error {
    FetchRandomBytes(getrandom::Error),
    LowOrderPoint,
}

impl fmt::Display for Curve25519Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FetchRandomBytes(err) => write!(f, "Error: Failed to fetch rendom byte: {}", err),
            Self::LowOrderPoint => write!(
                f,
                "Error: X25519 shared secret is all zero (low-order public key)"
            ),
        }
    }
}

impl std::error::Error for Curve25519Error {}
pub type Curve25519Result<T> = core::result::Result<T, Curve25519Error>;
