//! What a browser's device key signs to prove the operator for one mint: a `WebAuthn`
//! assertion over the console's own site, answering the mint's challenge.
//!
//! The challenge the browser is handed is the SHA-256 of the text a phone signs for the
//! same mint, so an assertion made for one mint proves no other.

use super::attestation::webauthn::{at, client, Console};
use super::proof::Mint;
use super::{decoded, encoded, PublicKey};

/// The client data type an assertion is made under.
const GOT: &str = "webauthn.get";

/// A browser's assertion, as a mint carries it.
#[derive(Clone, PartialEq, Eq, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "DeviceKeyAssertion")]
pub struct Assertion {
    /// The authenticator data, in base64url.
    pub authenticator_data: String,
    /// The client data, as the browser wrote it, in base64url.
    pub client_data: String,
    /// ECDSA P-256 over SHA-256, in DER, in base64url, of the authenticator data followed
    /// by the SHA-256 of the client data.
    pub signature: String,
}

/// What is said of an assertion: that there is one, and nothing it carries.
impl std::fmt::Debug for Assertion {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("Assertion")
    }
}

/// Why an assertion proves nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unasserted {
    /// It does not verify against the key, or answers another challenge.
    Wrong,
    /// It was made at an origin or for a relying party other than the console's, or in a
    /// frame of another site's page.
    NotTheConsole,
    /// The authenticator did not verify the user.
    UserNotVerified,
}

/// The challenge the browser is handed for `mint` under `challenge`, in base64url: the
/// SHA-256 of the text a phone signs for it, or nothing where a part holds a line end.
#[must_use]
pub fn challenge(mint: &Mint<'_>, challenge: &str) -> Option<String> {
    mint.one_line(challenge).then(|| {
        let text = mint.signed(challenge);
        encoded(ring::digest::digest(&ring::digest::SHA256, text.as_bytes()).as_ref())
    })
}

/// The sign count `assertion` carries, where it is `key`'s over `mint` under `challenge`
/// at `console`; whether it rose is asked where the count is kept, under its lock.
///
/// # Errors
///
/// [`Unasserted`] naming why it proves nothing.
pub fn asserted(
    assertion: &Assertion,
    mint: &Mint<'_>,
    challenge: &str,
    console: &Console,
    key: &PublicKey,
) -> Result<u32, Unasserted> {
    let expected = self::challenge(mint, challenge).ok_or(Unasserted::Wrong)?;
    let data = decoded(&assertion.authenticator_data).ok_or(Unasserted::Wrong)?;
    let said_bytes = decoded(&assertion.client_data).ok_or(Unasserted::Wrong)?;
    let signature = decoded(&assertion.signature).ok_or(Unasserted::Wrong)?;
    let said = client(&said_bytes).ok_or(Unasserted::Wrong)?;
    if said.kind != GOT || said.challenge != expected {
        return Err(Unasserted::Wrong);
    }
    let host = ring::digest::digest(&ring::digest::SHA256, console.host.as_bytes());
    if said.origin != console.origin
        || said.cross_origin
        || data.get(at::RP_ID_HASH..at::FLAGS) != Some(host.as_ref())
    {
        return Err(Unasserted::NotTheConsole);
    }
    let flags = *data.get(at::FLAGS).ok_or(Unasserted::Wrong)?;
    if flags & at::PRESENT == 0 {
        return Err(Unasserted::Wrong);
    }
    if flags & at::VERIFIED == 0 {
        return Err(Unasserted::UserNotVerified);
    }
    let counted: [u8; 4] = data
        .get(at::COUNTER..at::AAGUID)
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or(Unasserted::Wrong)?;
    let message = [
        data.as_slice(),
        ring::digest::digest(&ring::digest::SHA256, &said_bytes).as_ref(),
    ]
    .concat();
    if !key.signed(&message, &signature) {
        return Err(Unasserted::Wrong);
    }
    Ok(u32::from_be_bytes(counted))
}

/// Whether the sign count `counted` rose past the one kept, `kept`, or both are zero: an
/// authenticator that keeps no count says zero every time.
#[must_use]
pub fn rose(kept: u32, counted: u32) -> bool {
    counted > kept || (counted == 0 && kept == 0)
}

#[cfg(test)]
mod tests;
