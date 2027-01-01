//! A wake as the request its push service takes, encrypted to the phone as RFC 8291 has it
//! and signed by the stack as RFC 8292 has it.

use std::time::Duration;

use lunarlight_crypto::vapid::Subject;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_secret::Secret;
use lunarlight_webpush::{Error, Kind, Message, Sender, Subscription, Urgency};

use super::Record;
use super::run::HELD_FOR;
use super::vapid;
use crate::app::Ctx;
use crate::app::lent::Machine;
use crate::ports::http::{Method, Request};

/// Who every wake names as its sender: the same on every stack, naming no household.
pub(super) const SUBJECT: &str = "https://lemonfiber.app";

/// What is said of a wake to keys that cannot be encrypted to.
const UNREADABLE: &str = "its keys cannot be encrypted to";

/// What is said of a wake to an address no push is sent to.
const UNADDRESSED: &str = "its address carries a login or is too long, so the phone registers \
                           again";

/// What is said of a wake that could not be encrypted though its keys read.
const UNSEALED: &str = "it could not be encrypted, since its key is none a phone can hold or this \
                        machine gave no random bytes";

/// What is said of a wake the stack cannot sign.
const UNSIGNED: &str = "this stack's waking key cannot be read or made";

/// The subscription of a phone at `endpoint` with the keys it gave. The address is read as
/// the transport sends it, which is without a fragment.
///
/// # Errors
///
/// An [`Error`] where the address is not one a push is sent to, or the keys are not a P-256
/// point and a 16-byte secret.
pub(super) fn subscribed(endpoint: &str, p256dh: &str, auth: &str) -> Result<Subscription, Error> {
    let address = url::Url::parse(endpoint).map_or_else(
        |_| endpoint.to_owned(),
        |mut address| {
            address.set_fragment(None);
            address.into()
        },
    );
    Subscription::from_base64url(&address, p256dh, &Secret::named("auth", auth))
}

/// Whether a message can be encrypted to `to`, whose key may be no point on the curve.
pub(super) fn sealable(ctx: &Ctx, to: &Subscription) -> bool {
    RustCrypto::new(Machine::of(ctx))
        .sealed_push(to.keys(), &[], 0)
        .is_ok()
}

/// The request that wakes `record` carrying `id`, and its encrypted body.
///
/// # Errors
///
/// What the account of the endpoint's deliveries says, where its address or its keys cannot
/// be used or the stack's waking key cannot.
pub(super) async fn written(
    ctx: &Ctx,
    record: &Record,
    id: &str,
) -> Result<(Request, Vec<u8>), &'static str> {
    let to = subscribed(&record.endpoint, &record.p256dh, &record.auth)
        .map_err(|why| unwritten(&why))?;
    let pair = vapid::pair(ctx).map_err(|_| UNSIGNED)?;
    let subject = Subject::new(SUBJECT).map_err(|_| UNSIGNED)?;
    let crypto = || RustCrypto::new(Machine::of(ctx));
    let sender = Sender::new(crypto(), crypto(), Machine::of(ctx), pair, subject);
    let carried = carried(record, id);
    let message =
        Message::new(carried.as_bytes(), Duration::from_secs(HELD_FOR)).with_urgency(Urgency::High);
    let asking = sender.request(&to, &message).await.map_err(|_| UNSEALED)?;
    let request = Request {
        method: Method::Post,
        url: asking.url.expose().to_string(),
        headers: asking
            .headers
            .iter()
            .map(|(name, value)| (name.clone(), value.expose().to_string()))
            .collect(),
        body: None,
        pinned: None,
        deadline: None,
    };
    Ok((request, asking.body))
}

/// What is said of a wake to a subscription that cannot be read.
fn unwritten(why: &Error) -> &'static str {
    if why.reason() == Kind::Endpoint {
        UNADDRESSED
    } else {
        UNREADABLE
    }
}

/// What the message that wakes `record` carrying `id` holds, before it is encrypted: only
/// that the stack has something to say, the id the phone confirms it by, and the name the
/// endpoint was registered under, which the phone confirms it beside.
pub(super) fn carried(record: &Record, id: &str) -> String {
    serde_json::json!({ "wake": true, "id": id, "name": record.name }).to_string()
}

#[cfg(test)]
mod tests;
