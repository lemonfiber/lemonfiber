//! That the far end holds its key, proved for one connection, and the short number both ends
//! make, which the operator types.

use std::io;

use lemonfiber_pin::sha256;
use ring::signature::{Ed25519KeyPair, KeyPair as _, UnparsedPublicKey, ED25519};
use rustls::ConnectionCommon;

use crate::{bytes_of, hexadecimal};

/// How many random bytes a key is made from.
pub(crate) const SEED: usize = 32;

/// What names the bytes taken from a connection's encryption for a proof.
const LABEL: &[u8] = b"EXPORTER-lemonfiber-far";

/// What a proof begins with.
const PROVING: &[u8] = b"lemonfiber far end, the holder of this key calls\n";

/// What the number is made from begins with.
const COMPARING: &str = "lemonfiber far end, compare\n";

/// How many of the hexadecimal digits of a SHA-256 the number is made from.
const TAKEN: usize = 16;

/// How many numbers there are.
const NUMBERS: u64 = 1_000_000;

/// How many of its digits stand together.
const TOGETHER: u64 = 1_000;

/// What only the two ends of one connection know.
pub(crate) type Bound = [u8; 32];

/// What only the two ends of `connection` know.
///
/// # Errors
///
/// Where its encryption is not agreed.
pub(crate) fn bound<Side>(connection: &ConnectionCommon<Side>) -> io::Result<Bound> {
    connection
        .export_keying_material([0_u8; 32], LABEL, None)
        .map_err(io::Error::other)
}

/// The key of a far end.
pub(crate) struct Key(Ed25519KeyPair);

impl Key {
    /// The key made from `seed`, in hexadecimal, where that is one.
    pub(crate) fn of(seed: &str) -> Option<Self> {
        let seed = bytes_of(seed)?;
        Ed25519KeyPair::from_seed_unchecked(&seed).ok().map(Self)
    }

    /// Its public half.
    pub(crate) fn public(&self) -> String {
        hexadecimal(self.0.public_key().as_ref())
    }

    /// The proof that whoever speaks on the connection `bound` is of holds it.
    pub(crate) fn proof(&self, bound: &Bound) -> String {
        hexadecimal(self.0.sign(&proving(bound)).as_ref())
    }
}

/// Whether `proof` shows that whoever speaks on the connection `bound` is of holds the key
/// whose public half is `public`.
pub(crate) fn proved(public: &str, proof: &str, bound: &Bound) -> bool {
    bytes_of(public)
        .zip(bytes_of(proof))
        .is_some_and(|(public, proof)| {
            UnparsedPublicKey::new(&ED25519, public)
                .verify(&proving(bound), &proof)
                .is_ok()
        })
}

/// What a proof for the connection `bound` is of signs.
fn proving(bound: &Bound) -> Vec<u8> {
    [PROVING, bound.as_slice()].concat()
}

/// The number the operator types: made from the public half of the far end's key, the
/// SHA-256 of the stack's certificate, that of the secret the key was introduced with, and
/// the `nonce` the stack drew once it had taken that key.
pub(crate) fn number(public: &str, certificate: &str, secret: &str, nonce: &str) -> String {
    let made = sha256(format!("{COMPARING}{public}\n{certificate}\n{secret}\n{nonce}").as_bytes());
    let taken = made.get(..TAKEN).unwrap_or_default();
    let number = u64::from_str_radix(taken, 16).unwrap_or_default() % NUMBERS;
    format!("{:03} {:03}", number / TOGETHER, number % TOGETHER)
}

#[cfg(test)]
mod tests;
