//! The sessions the core opens on a member's own account, each under a device id it
//! derives and never one a caller named.

use crate::app::targets::Media;
use crate::error::codes::play::SIGNS_NO_DEVICE_IN;
use crate::error::Problem;
use crate::ports::service::Member;

use super::{failed, refused};

/// A new session on `member`'s own account under the device id `signed_in_as`, and its
/// token.
pub(super) async fn signed_in(
    server: &Media,
    member: &Member,
    signed_in_as: &str,
) -> Result<String, Box<Problem>> {
    server
        .serve
        .signed_in(&member.id, signed_in_as)
        .await
        .map_err(|failure| failed(&failure))?
        .ok_or_else(|| {
            refused(
                SIGNS_NO_DEVICE_IN,
                "The media server signs no device in by code",
            )
        })
}

/// How many bytes of the digest a device id the core signs a session in under is
/// written from.
const SIGNED_IN_AS_BYTES: usize = 16;

/// The device id the core signs a session in under for what `bound` names, the member
/// first: 32 lower-case hex digits of SHA-256 over each, with its length in front.
pub(super) fn signed_in_as(bound: &[&str]) -> String {
    let mut written = Vec::new();
    for field in bound {
        written.extend_from_slice(&(field.len() as u64).to_be_bytes());
        written.extend_from_slice(field.as_bytes());
    }
    let digest = ring::digest::digest(&ring::digest::SHA256, &written);
    crate::secret::render(
        digest
            .as_ref()
            .get(..SIGNED_IN_AS_BYTES)
            .unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests;
