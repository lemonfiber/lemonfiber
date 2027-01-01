//! The key pair a household keeps: the one on disk today goes on signing for the phones
//! that subscribed with its public half.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use lemonfiber_fixtures::phones::{a_phone_key, a_phone_secret, a_waking_key};
use lemonfiber_fixtures::ports::{Chance, Stopped};
use ring::rand::SystemRandom;
use ring::signature::{
    ECDSA_P256_SHA256_FIXED, ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair as _,
    UnparsedPublicKey,
};
use std::sync::Arc;

use super::pair;
use crate::app::Ctx;
use crate::config::Settings;
use crate::config::store::Failure;
use crate::push::Record;
use crate::push::request::{SUBJECT, written};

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

/// The public half the stack answers with.
fn public(ctx: &Ctx) -> Option<String> {
    pair(ctx)
        .ok()
        .map(|pair| pair.application_server_key().to_owned())
}

/// The `Authorization` a wake to `endpoint` carries.
async fn authorisation(ctx: &Ctx, endpoint: &str) -> Option<String> {
    let record = Record {
        name: "pixel".to_owned(),
        endpoint: endpoint.to_owned(),
        p256dh: a_phone_key(),
        auth: a_phone_secret(),
        registered: crate::instant::Instant::EPOCH,
        owing: Vec::new(),
        owner: None,
        wakes: Vec::new(),
        last: None,
        failures: Vec::new(),
        proven: None,
        said: Vec::new(),
    };
    let (request, _) = written(ctx, &record, "w1").await.ok()?;
    request
        .headers
        .into_iter()
        .find(|(name, _)| name == "Authorization")
        .map(|(_, value)| value)
}

/// The token and the key an `Authorization` names, where the key signed the token.
fn held(signed: &str) -> Option<(&str, &str)> {
    let (token, key) = signed.strip_prefix("vapid t=")?.split_once(", k=")?;
    let (signing, signature) = token.rsplit_once('.')?;
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, decoded(key))
        .verify(signing.as_bytes(), &decoded(signature))
        .ok()?;
    Some((signing, key))
}

/// A pair made by the library every release up to this one made it with, as they kept it.
fn made_before() -> Option<String> {
    EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new())
        .ok()
        .map(|pkcs8| URL_SAFE_NO_PAD.encode(pkcs8.as_ref()))
}

/// The public half of a kept pair as the library those releases read it with reads it.
fn read_before(kept: &str) -> Option<String> {
    EcdsaKeyPair::from_pkcs8(
        &ECDSA_P256_SHA256_FIXED_SIGNING,
        &decoded(kept),
        &SystemRandom::new(),
    )
    .ok()
    .map(|pair| URL_SAFE_NO_PAD.encode(pair.public_key().as_ref()))
}

/// A store written before by an earlier release keeps its pair: the same public half is
/// answered with and signs each wake, and not one byte of the file changes.
#[tokio::test]
async fn a_pair_an_earlier_release_kept_signs_under_the_same_public_half_and_is_never_rewritten() {
    for (name, kept) in [
        ("vapid-kept-before", Some(a_waking_key())),
        ("vapid-made-before", made_before()),
    ] {
        let ctx = machine(name);
        let path = crate::settings::secrets_at(&ctx).unwrap_or_default();
        let before = crate::settings::waking_key(&path, &|| kept.clone());
        assert_eq!(before.ok().flatten(), kept, "{name}");
        let file = std::fs::read(&path).unwrap_or_default();
        let subscribed = kept.as_deref().and_then(read_before);
        assert!(subscribed.is_some() && !file.is_empty(), "{name}");

        assert_eq!(public(&ctx), subscribed, "{name}");
        let signed = authorisation(&ctx, "https://push.example/a")
            .await
            .unwrap_or_default();
        assert_eq!(
            held(&signed).map(|(_, key)| key.to_owned()),
            subscribed,
            "{name}"
        );
        assert_eq!(std::fs::read(&path).unwrap_or_default(), file, "{name}");
    }
}

/// A pair made now is kept as an earlier release reads one, so going back a release wakes
/// the same phones.
#[test]
fn a_pair_made_now_is_read_by_the_releases_before() {
    let ctx = machine("vapid-made-now");
    let made = public(&ctx);
    let path = crate::settings::secrets_at(&ctx).unwrap_or_default();

    let kept = crate::settings::waking_key(&path, &|| None).ok().flatten();

    assert!(made.is_some());
    assert_eq!(kept.as_deref().and_then(read_before), made);
}

#[test]
fn the_pair_is_made_once_kept_and_never_a_named_secret() {
    let ctx = machine("vapid-kept");

    let first = public(&ctx);
    let again = public(&ctx);

    assert!(first.is_some());
    assert_eq!(first, again);
    let point = decoded(first.as_deref().unwrap_or_default());
    assert_eq!((point.len(), point.first()), (65, Some(&4)));
    let store =
        crate::settings::secrets_at(&ctx).and_then(|path| crate::settings::Secrets::at(&path).ok());
    assert_eq!(store.map(|store| store.names().count()), Some(0));
}

#[tokio::test]
async fn a_wake_is_signed_for_its_endpoints_origin_for_twelve_hours_from_one_stack() {
    let mut ctx = machine("vapid-signed");
    ctx.seams.clock = Stopped::at(1_000);
    let signed = authorisation(&ctx, "https://fcm.googleapis.com/fcm/send/abc:def")
        .await
        .unwrap_or_default();

    let (signing, key) = held(&signed).unwrap_or_default();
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
            "exp": 1_000 + 12 * 60 * 60,
            "sub": SUBJECT,
        })
    );
    assert_eq!(public(&ctx).as_deref(), Some(key));
}

#[tokio::test]
async fn nowhere_to_keep_a_pair_signs_nothing() {
    let ctx = crate::test_support::a_context().build();

    assert!(matches!(pair(&ctx), Err(Failure::Nowhere)));
    assert_eq!(authorisation(&ctx, "https://push.example/a").await, None);
}

#[test]
fn a_machine_that_draws_nothing_keeps_no_pair() {
    let ctx = machine("vapid-undrawn").with_random(Arc::new(Chance::exactly(None)));

    assert!(matches!(pair(&ctx), Err(Failure::Unreadable { .. })));
}

/// A kept pair that is no key, or whose public half is another pair's, signs nothing and is
/// left as it is: another made in its place would wake no phone that subscribed.
#[tokio::test]
async fn a_kept_pair_that_is_not_a_p256_pair_signs_nothing() {
    let mut differing = decoded(&a_waking_key());
    let point = differing.len().saturating_sub(65);
    differing.truncate(point);
    differing.extend(decoded(&a_phone_key()));
    let differing = URL_SAFE_NO_PAD.encode(differing);
    assert_eq!(read_before(&differing), None);

    for kept in ["bm90IGEga2V5", &differing] {
        let ctx = machine("vapid-unreadable");
        let path = crate::settings::secrets_at(&ctx).unwrap_or_default();
        let file = serde_json::json!({ "schema": 1, "written_by": "0.0.0", "waking": kept });
        assert!(std::fs::write(&path, file.to_string()).is_ok());

        assert!(matches!(pair(&ctx), Err(Failure::Unreadable { .. })));
        assert_eq!(authorisation(&ctx, "https://push.example/a").await, None);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap_or_default(),
            file.to_string()
        );
    }
}
