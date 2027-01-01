//! The key pair every wake this stack sends is signed with: one P-256 pair per stack, made
//! on first use and kept in the secret store, whose public half a browser subscribes with
//! and whose private half nothing answers with.

use lunarlight_crypto::vapid::VapidKey;
use lunarlight_crypto::{Curve, KeyKind, PrivateKey, decode_base64url, encode_base64url};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_secret::Secret;

use crate::app::Ctx;
use crate::app::lent::Machine;
use crate::config::store::Failure;

/// The stack's waking key pair, made and kept first where none is. A pair kept with a public
/// half that is not its own is refused.
///
/// # Errors
///
/// A [`Failure`] where there is nowhere to keep one, or it cannot be read or made.
pub(super) fn pair(ctx: &Ctx) -> Result<VapidKey, Failure> {
    let path = crate::settings::secrets_at(ctx).ok_or(Failure::Nowhere)?;
    let crypto = RustCrypto::new(Machine::of(ctx));
    let made = || {
        crypto
            .drawn(KeyKind::Ec(Curve::P256))
            .ok()
            .map(|pair| encode_base64url(pair.pkcs8_der().expose()))
    };
    crate::settings::waking_key(&path, &made)?
        .and_then(|kept| decode_base64url(&kept))
        .and_then(|pkcs8| PrivateKey::from_pkcs8(Secret::named("waking", pkcs8)).ok())
        .filter(|pair| crypto.public_half(pair).is_ok())
        .and_then(|pair| VapidKey::new(pair).ok())
        .ok_or_else(|| Failure::Unreadable {
            path,
            reason: "it keeps no P-256 key pair to sign wakes with".to_owned(),
        })
}

#[cfg(test)]
mod tests;
