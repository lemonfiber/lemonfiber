//! The keys and the addresses no push is sent to, each refused where it is registered.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use lemonfiber_fixtures::phones::{a_phone_key, a_phone_secret};

use super::{machine, names, refused, registering};
use crate::error::codes::push::{PUSH_KEYS_UNREADABLE, PUSH_NOT_HTTPS};
use crate::push::run::Asked;

#[test]
fn keys_that_cannot_be_encrypted_to_are_refused_at_registration() {
    let (ctx, _distributor) = machine("push-refuses-keys", 201);
    let keys = |p256dh: &str, auth: &str| Asked::Register {
        name: "pixel".to_owned(),
        endpoint: "https://push.example/a".to_owned(),
        p256dh: p256dh.to_owned(),
        auth: auth.to_owned(),
        owner: None,
    };
    let (point, auth) = (a_phone_key(), a_phone_secret());
    let off_the_curve = URL_SAFE_NO_PAD.encode([4_u8; 65]);
    let short_point = URL_SAFE_NO_PAD.encode([4_u8; 12]);
    let short_auth = URL_SAFE_NO_PAD.encode([1_u8; 4]);

    for (p256dh, auth) in [
        (off_the_curve.as_str(), auth.as_str()),
        ("not base64url!", auth.as_str()),
        (short_point.as_str(), auth.as_str()),
        (point.as_str(), "not base64url!"),
        (point.as_str(), short_auth.as_str()),
    ] {
        assert_eq!(
            refused(&ctx, keys(p256dh, auth)),
            Some(PUSH_KEYS_UNREADABLE),
            "{p256dh} {auth}"
        );
    }
    assert!(names(&ctx).is_empty());
    assert_eq!(refused(&ctx, keys(&point, &auth)), None);
}

#[test]
fn an_address_with_a_login_or_past_2048_bytes_is_refused_at_registration() {
    let (ctx, _distributor) = machine("push-refuses-address", 201);
    let long = format!("https://push.example/{}", "a".repeat(2048));

    for address in [
        "https://ada@push.example/a",
        "https://:pw@push.example/a",
        &long,
    ] {
        assert_eq!(
            refused(&ctx, registering("pixel", address)),
            Some(PUSH_NOT_HTTPS),
            "{address}"
        );
    }
    assert!(names(&ctx).is_empty());
}
