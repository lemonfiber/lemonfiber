use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use ring::signature::{UnparsedPublicKey, ECDSA_P256_SHA256_FIXED};

use super::{authorisation, public, LASTS, SUBJECT};
use crate::app::Ctx;
use crate::config::store::Failure;
use crate::config::Settings;

fn machine(name: &str) -> Ctx {
    let dir_scratch = lemonfiber_fixtures::scratch::Scratch::named(name);
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(dir.join("config"));
    crate::test_support::a_context()
        .holding(dir_scratch)
        .settings(Settings {
            env_file: Some(dir.join("config").join(".env")),
            ..Settings::default()
        })
        .build()
}

fn decoded(part: &str) -> Vec<u8> {
    URL_SAFE_NO_PAD.decode(part).unwrap_or_default()
}

#[test]
fn the_pair_is_made_once_kept_and_never_a_named_secret() {
    let ctx = machine("vapid-kept");

    let first = public(&ctx);
    let again = public(&ctx);

    let (first, again) = (first.ok(), again.ok());
    assert!(first.is_some());
    assert_eq!(first, again);
    let point = decoded(first.as_deref().unwrap_or_default());
    assert_eq!((point.len(), point.first()), (65, Some(&4)));
    let store =
        crate::settings::secrets_at(&ctx).and_then(|path| crate::settings::Secrets::at(&path).ok());
    assert_eq!(store.map(|store| store.names().count()), Some(0));
}

#[test]
fn a_wake_is_signed_for_its_endpoints_origin_for_twelve_hours_from_one_stack() {
    let ctx = machine("vapid-signed");
    let signed = authorisation(&ctx, "https://fcm.googleapis.com/fcm/send/abc:def", 1_000)
        .unwrap_or_default();

    let (token, key) = signed
        .strip_prefix("vapid t=")
        .and_then(|rest| rest.split_once(", k="))
        .unwrap_or_default();
    let (signing, signature) = token.rsplit_once('.').unwrap_or_default();
    let (header, claims) = signing.split_once('.').unwrap_or_default();
    let claims: serde_json::Value = serde_json::from_slice(&decoded(claims)).unwrap_or_default();

    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&decoded(header)).unwrap_or_default(),
        serde_json::json!({ "typ": "JWT", "alg": "ES256" })
    );
    assert_eq!(
        claims,
        serde_json::json!({
            "aud": "https://fcm.googleapis.com",
            "exp": 1_000 + LASTS,
            "sub": SUBJECT,
        })
    );
    assert_eq!(public(&ctx).ok().as_deref(), Some(key));
    let verified = UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, decoded(key))
        .verify(signing.as_bytes(), &decoded(signature));
    assert!(verified.is_ok());
}

#[test]
fn nowhere_to_keep_a_pair_signs_nothing() {
    let ctx = crate::test_support::a_context().build();

    assert!(matches!(public(&ctx), Err(Failure::Nowhere)));
    assert_eq!(authorisation(&ctx, "https://push.example/a", 0), None);
}

#[test]
fn a_kept_pair_that_is_not_a_p256_pair_signs_nothing() {
    let ctx = machine("vapid-unreadable");
    let path = crate::settings::secrets_at(&ctx).unwrap_or_default();
    let kept = serde_json::json!({ "schema": 1, "written_by": "0.0.0", "waking": "bm90IGEga2V5" });
    assert!(std::fs::write(&path, kept.to_string()).is_ok());

    assert!(matches!(public(&ctx), Err(Failure::Unreadable { .. })));
    assert_eq!(authorisation(&ctx, "https://push.example/a", 0), None);
}
