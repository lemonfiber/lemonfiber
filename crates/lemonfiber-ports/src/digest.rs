//! A value's SHA-256, as a contract answers it in place of a credential it was applied,
//! and the comparison of a secret somebody offers with the one held.

use std::fmt::Write as _;

use subtle::ConstantTimeEq as _;

/// The SHA-256 of `value`, in lower-case hexadecimal.
#[must_use]
pub fn sha256(value: &str) -> String {
    sha256_of(value.as_bytes())
}

/// The SHA-256 of `bytes`, in lower-case hexadecimal.
#[must_use]
pub fn sha256_of(bytes: &[u8]) -> String {
    hex(ring::digest::digest(&ring::digest::SHA256, bytes).as_ref())
}

/// Whether `offered` is `held`, in a time that depends on neither where the two differ
/// nor whether their lengths match.
///
/// Each side is reduced to its SHA-256 first, so what is compared is always 32 bytes, and
/// those are compared without stopping at the first difference.
#[must_use]
pub fn same(held: &str, offered: &str) -> bool {
    let digest = |value: &str| ring::digest::digest(&ring::digest::SHA256, value.as_bytes());
    bool::from(digest(held).as_ref().ct_eq(digest(offered).as_ref()))
}

/// `bytes` in lower-case hexadecimal, two digits to a byte.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(
        String::with_capacity(bytes.len() * 2),
        |mut written, byte| {
            let _ = write!(written, "{byte:02x}");
            written
        },
    )
}

#[cfg(test)]
mod tests;
