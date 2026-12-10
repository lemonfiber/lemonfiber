//! Signing every wake this stack sends, as RFC 8292 has it: one P-256 key pair per stack,
//! made on first use and kept in the secret store, whose public half a browser subscribes
//! with and whose private half nothing answers with.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, KeyPair as _, ECDSA_P256_SHA256_FIXED_SIGNING};

use crate::app::Ctx;
use crate::config::store::Failure;

/// Who every wake names as its sender: the same on every stack, naming no household.
pub(crate) const SUBJECT: &str = "https://lemonfiber.app";

/// How long one signature is good for, in seconds: twelve hours.
pub(crate) const LASTS: u64 = 12 * 60 * 60;

/// What every signature is declared as.
const HEADER: &str = r#"{"typ":"JWT","alg":"ES256"}"#;

/// The stack's waking key pair, made and kept first where none is.
///
/// # Errors
///
/// A [`Failure`] where there is nowhere to keep one, or it cannot be read or made.
fn pair(ctx: &Ctx) -> Result<EcdsaKeyPair, Failure> {
    let path = crate::settings::secrets_at(ctx).ok_or(Failure::Nowhere)?;
    let made = || {
        EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new())
            .ok()
            .map(|pkcs8| URL_SAFE_NO_PAD.encode(pkcs8.as_ref()))
    };
    let kept = crate::settings::waking_key(&path, &made)?.ok_or_else(|| Failure::NotWritten {
        path: path.clone(),
        reason: "no key pair to sign wakes with could be made".to_owned(),
    })?;
    URL_SAFE_NO_PAD
        .decode(kept)
        .ok()
        .and_then(|pkcs8| {
            EcdsaKeyPair::from_pkcs8(
                &ECDSA_P256_SHA256_FIXED_SIGNING,
                &pkcs8,
                &SystemRandom::new(),
            )
            .ok()
        })
        .ok_or_else(|| Failure::Unreadable {
            path,
            reason: "what it keeps to sign wakes with is not a P-256 key pair".to_owned(),
        })
}

/// The public half of the stack's waking key pair, uncompressed, in base64url.
///
/// # Errors
///
/// A [`Failure`] where there is nowhere to keep the pair, or it cannot be read or made.
pub(super) fn public(ctx: &Ctx) -> Result<String, Failure> {
    pair(ctx).map(|pair| URL_SAFE_NO_PAD.encode(pair.public_key().as_ref()))
}

/// The `Authorization` a wake sent to `endpoint` at `now` carries: signed for the
/// endpoint's origin, good for twelve hours.
pub(super) fn authorisation(ctx: &Ctx, endpoint: &str, now: u64) -> Option<String> {
    let pair = pair(ctx).ok()?;
    let audience = url::Url::parse(endpoint)
        .ok()?
        .origin()
        .ascii_serialization();
    let claims = serde_json::json!({
        "aud": audience,
        "exp": now.saturating_add(LASTS),
        "sub": SUBJECT,
    });
    let signing = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(HEADER),
        URL_SAFE_NO_PAD.encode(claims.to_string())
    );
    let signature = pair.sign(&SystemRandom::new(), signing.as_bytes()).ok()?;
    Some(format!(
        "vapid t={signing}.{}, k={}",
        URL_SAFE_NO_PAD.encode(signature.as_ref()),
        URL_SAFE_NO_PAD.encode(pair.public_key().as_ref())
    ))
}

#[cfg(test)]
mod tests;
