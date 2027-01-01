//! An interim password, encrypted so that only an invitation's own secret opens it.
//!
//! The core seals the password an invited account starts with and hands it to the service
//! that answers invitations. Neither keeps the secret: it is in the personal link and nowhere
//! else, so whoever reads both of their files has no password. A sealed password is bound to
//! its account and to the moment its invitation was issued, and opens for no other.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::hkdf::{HKDF_SHA256, Salt};

/// What the key derivation is salted with, so a key made from the same secret for anything
/// else is another key.
const SALT: &[u8] = b"lemonfiber interim password 1";

/// What a sealed password belongs to: the media server's id for the account, and when the
/// invitation was issued, in seconds since the Unix epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bound<'a> {
    /// The media server's id for the account.
    pub account: &'a str,
    /// When the invitation was issued.
    pub issued: u64,
}

impl Bound<'_> {
    /// What is authenticated beside the password and derived into its key.
    fn written(self) -> Vec<u8> {
        let mut written = self.issued.to_be_bytes().to_vec();
        written.extend_from_slice(self.account.as_bytes());
        written
    }
}

/// `password` sealed under `secret` for what it is `bound` to, `nonce` being random and used
/// once: the nonce and what it seals, as base64. Nothing where it cannot be sealed.
#[must_use]
pub fn seal(
    secret: &str,
    bound: Bound<'_>,
    nonce: [u8; NONCE_LEN],
    password: &str,
) -> Option<String> {
    let mut sealed = password.as_bytes().to_vec();
    key(secret, bound)?
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(bound.written()),
            &mut sealed,
        )
        .ok()?;
    let whole = [nonce.as_slice(), &sealed].concat();
    Some(STANDARD.encode(whole))
}

/// The password `sealed` holds, opened with `secret` for what it is `bound` to, or nothing
/// where another secret, account or moment sealed it, or it was changed since.
#[must_use]
pub fn open(secret: &str, bound: Bound<'_>, sealed: &str) -> Option<String> {
    let whole = STANDARD.decode(sealed).ok()?;
    let (nonce, held) = whole.split_first_chunk::<NONCE_LEN>()?;
    let mut held = held.to_vec();
    let opened = key(secret, bound)?
        .open_in_place(
            Nonce::assume_unique_for_key(*nonce),
            Aad::from(bound.written()),
            &mut held,
        )
        .ok()?;
    String::from_utf8(opened.to_vec()).ok()
}

/// The key `secret` seals and opens with for what it is `bound` to.
fn key(secret: &str, bound: Bound<'_>) -> Option<LessSafeKey> {
    let written = bound.written();
    let made = Salt::new(HKDF_SHA256, SALT).extract(secret.as_bytes());
    let made = made
        .expand(&[&written], &CHACHA20_POLY1305)
        .ok()
        .map(UnboundKey::from);
    made.map(LessSafeKey::new)
}

#[cfg(test)]
mod tests;
