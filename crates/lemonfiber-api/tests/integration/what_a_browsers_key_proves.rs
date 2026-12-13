//! What a browser's device key proves: the operator, for one mint, by an assertion made
//! at the console over the digest of what a phone would sign; and the routes a browser's
//! registration and the authenticator metadata it is read against arrive by.

use base64::Engine as _;
use lemonfiber_core::device_keys::assertion::challenge as handed;
use lemonfiber_core::device_keys::proof::Mint;
use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, KeyPair as _, ECDSA_P256_SHA256_ASN1_SIGNING};

use crate::door::*;
use crate::what_a_key_admits::{code, sent, HERE, NEXT_DOOR};

/// The console as a browser on this machine names it.
const CONSOLE: &str = "http://localhost:8471";

/// The authenticator model the key comes from.
const MODEL: &str = "ee882879-721c-4913-9775-3dfcce97072a";

/// What a P-256 `SubjectPublicKeyInfo` holds ahead of its point.
const SPKI_PREFIX: [u8; 26] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a,
    0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
];

/// `bytes` in base64url, unpadded.
fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// A security key's key pair.
fn a_security_key() -> EcdsaKeyPair {
    let random = SystemRandom::new();
    let made = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &random)
        .ok()
        .and_then(|pkcs8| {
            EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &random).ok()
        });
    made.unwrap_or_else(|| unreachable!("this machine makes a key pair"))
}

/// A machine with a password kept, trusting the model, `held` registered from a browser
/// as `yubikey`, its authenticator having last counted 3, and a phone's key as `pixel`.
fn a_machine(named: &str, held: &EcdsaKeyPair) -> (axum::Router, String, PathBuf) {
    let admission = keeping(&format!("browser-{named}"));
    let mut ctx = world(Some(admission.to_path_buf()), not_the_token());
    ctx.seams.clock = Stopped::at(NOW);
    let env = a_directory(&format!("browser-env-{named}")).within(".env");
    if let Some(dir) = env.parent() {
        let _ = fs::create_dir_all(dir);
    }
    ctx.settings.env_file = Some(env.to_path_buf());
    ctx.settings.stack_dir = env.parent().map(|dir| dir.join("stack"));
    let under = credential::Credential::at(&admission)
        .map(|kept| kept.fingerprint())
        .unwrap_or_default();
    let app = format!("android:app.lemonfiber.companion@{}", "5a".repeat(32));
    let settings = serde_json::json!({
        "schema": 1,
        "written_by": "0.0.0",
        "values": {
            lemonfiber_core::device_keys::authenticator::SETTING: MODEL,
            lemonfiber_core::device_keys::identity::SETTING: app,
        },
    });
    let _ = fs::write(env.with_file_name("settings.json"), settings.to_string());
    let record = serde_json::json!({
        "schema": 1,
        "written_by": "0.0.0",
        "keys": [{
            "name": "yubikey",
            "public_key": b64(&[SPKI_PREFIX.as_slice(), held.public_key().as_ref()].concat()),
            "fingerprint": "f".repeat(64),
            "backing": "security-key",
            "app": format!("authenticator:{MODEL}"),
            "registered": "2025-01-08T00:00:00Z",
            "under": under,
            "browser": { "credential": b64(b"a-credential"), "count": 3 },
        }, {
            "name": "pixel",
            "public_key": b64(&[SPKI_PREFIX.as_slice(), a_security_key().public_key().as_ref()].concat()),
            "fingerprint": "e".repeat(64),
            "backing": "strongbox",
            "app": app,
            "registered": "2025-01-08T00:00:00Z",
            "under": under,
        }],
    });
    let _ = fs::write(
        env.with_file_name(lemonfiber_core::device_keys::FILE),
        record.to_string(),
    );
    let (env_at, admitting) = (env.to_path_buf(), unhoused());
    let (router, token) = surface(ctx.holding(env).holding(admission), &admitting);
    (router, token.as_str().to_owned(), env_at)
}

/// One request carrying `token` and `body` from this machine, from a page at `origin`
/// where one is given.
async fn asked(
    router: &axum::Router,
    path: &str,
    token: &str,
    origin: Option<&str>,
    body: &str,
) -> Answer {
    let mut building = Request::builder()
        .method("POST")
        .uri(path)
        .header(header::CONTENT_TYPE, "application/json")
        .header(TOKEN_HEADER, token);
    for (name, value) in from_here() {
        building = building.header(name, value);
    }
    if let Some(origin) = origin {
        building = building.header(header::ORIGIN, origin);
    }
    let Ok(mut request) = building.body(Body::from(body.to_owned())) else {
        unreachable!("the request a test writes is one that can be built")
    };
    request
        .extensions_mut()
        .insert(lemonfiber_api::guard::Arrived {
            from: HERE,
            encrypted: false,
        });
    let Ok(response) = tower::ServiceExt::oneshot(router.clone(), request).await;
    let status = response.status();
    let Ok(read) = to_bytes(response.into_body(), 64 * 1024).await else {
        unreachable!("an answer this surface produces is one that can be read")
    };
    Answer {
        status,
        body: String::from_utf8_lossy(&read).into_owned(),
        left: None,
    }
}

/// The value at `pointer` in an answer's body.
fn read(body: &str, pointer: &str) -> String {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|reply| reply.pointer(pointer).map(ToString::to_string))
        .map(|value| value.trim_matches('"').to_owned())
        .unwrap_or_default()
}

/// A challenge issued for `yubikey`, asked with `token`.
async fn challenge(router: &axum::Router, token: &str) -> String {
    challenge_for(router, token, "yubikey").await
}

/// A challenge issued for the device key `name`, asked with `token`.
async fn challenge_for(router: &axum::Router, token: &str, name: &str) -> String {
    let answer = asked(
        router,
        &format!("/api/device-keys/{name}/challenge"),
        token,
        None,
        "{}",
    )
    .await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    read(&answer.body, "/data/challenge")
}

/// What the security key asserts for a `read` key named `ha` under `challenge`, at
/// `origin`, counting `count`, with the user verified where `verified`.
fn assertion(
    held: &EcdsaKeyPair,
    challenge: &str,
    origin: &str,
    count: u32,
    verified: bool,
) -> serde_json::Value {
    let mint = Mint {
        name: "ha",
        scope: "read",
        purpose: "home-assistant",
        claim: false,
    };
    let client = serde_json::json!({
        "type": "webauthn.get",
        "challenge": handed(&mint, challenge).unwrap_or_default(),
        "origin": origin,
    })
    .to_string();
    let flags = if verified { 0x05 } else { 0x01 };
    let data = [
        ring::digest::digest(&ring::digest::SHA256, b"localhost").as_ref(),
        &[flags],
        &count.to_be_bytes(),
    ]
    .concat();
    let message = [
        data.as_slice(),
        ring::digest::digest(&ring::digest::SHA256, client.as_bytes()).as_ref(),
    ]
    .concat();
    let signature = held
        .sign(&SystemRandom::new(), &message)
        .map(|signed| b64(signed.as_ref()))
        .unwrap_or_default();
    serde_json::json!({
        "authenticator_data": b64(&data),
        "client_data": b64(client.as_bytes()),
        "signature": signature,
    })
}

/// The mint of a `read` key named `ha` proved by `yubikey`'s `assertion` over `challenge`.
fn mint(challenge: &str, assertion: &serde_json::Value) -> String {
    mint_by("yubikey", challenge, assertion)
}

/// The mint of a `read` key named `ha` proved by the device key `device`'s `assertion`
/// over `challenge`.
fn mint_by(device: &str, challenge: &str, assertion: &serde_json::Value) -> String {
    serde_json::json!({
        "name": "ha",
        "scope": "read",
        "purpose": "home-assistant",
        "device": device,
        "challenge": challenge,
        "assertion": assertion,
    })
    .to_string()
}

#[tokio::test]
async fn an_assertion_made_at_the_console_mints_and_keeps_the_count_it_reached() {
    let held = a_security_key();
    let (router, token, env) = a_machine("mints", &held);
    let issued = challenge(&router, &token).await;
    let body = mint(&issued, &assertion(&held, &issued, CONSOLE, 4, true));
    let minted = asked(&router, "/api/keys", &token, Some(CONSOLE), &body).await;
    assert_eq!(minted.status, StatusCode::OK, "{}", minted.body);
    let kept = fs::read_to_string(env.with_file_name(lemonfiber_core::device_keys::FILE))
        .unwrap_or_default();
    assert!(kept.contains("\"count\": 4"), "{kept}");
}

#[tokio::test]
async fn an_assertion_whose_count_did_not_rise_is_refused_and_its_key_said_to_be_copied() {
    let held = a_security_key();
    let (router, token, _) = a_machine("copied", &held);
    let issued = challenge(&router, &token).await;
    let body = mint(&issued, &assertion(&held, &issued, CONSOLE, 3, true));
    let refused = asked(&router, "/api/keys", &token, Some(CONSOLE), &body).await;
    assert_eq!(code(&refused), "DEVICE-29", "{}", refused.body);
}

#[tokio::test]
async fn an_assertion_from_anywhere_but_the_console_or_without_the_user_proves_nothing() {
    let held = a_security_key();
    let (router, token, _) = a_machine("elsewhere", &held);
    let issued = challenge(&router, &token).await;
    let body = mint(&issued, &assertion(&held, &issued, CONSOLE, 4, true));
    let unnamed = asked(&router, "/api/keys", &token, None, &body).await;
    assert_eq!(code(&unnamed), "DEVICE-22", "{}", unnamed.body);
    let issued = challenge(&router, &token).await;
    let elsewhere = "http://localhost:9999";
    let body = mint(&issued, &assertion(&held, &issued, elsewhere, 4, true));
    let refused = asked(&router, "/api/keys", &token, Some(elsewhere), &body).await;
    assert_eq!(code(&refused), "ADMIT-5", "{}", refused.body);
    let issued = challenge(&router, &token).await;
    let body = mint(&issued, &assertion(&held, &issued, CONSOLE, 4, false));
    let unverified = asked(&router, "/api/keys", &token, Some(CONSOLE), &body).await;
    assert_eq!(code(&unverified), "DEVICE-21", "{}", unverified.body);
    let issued = challenge(&router, &token).await;
    let body = mint(&issued, &assertion(&held, &issued, elsewhere, 4, true));
    let made_elsewhere = asked(&router, "/api/keys", &token, Some(CONSOLE), &body).await;
    assert_eq!(
        code(&made_elsewhere),
        "DEVICE-22",
        "{}",
        made_elsewhere.body
    );
}

#[tokio::test]
async fn a_browsers_key_signing_as_a_phone_or_another_key_asserting_proves_nothing() {
    let held = a_security_key();
    let (router, token, _) = a_machine("misasserted", &held);
    let issued = challenge(&router, &token).await;
    let text = Mint {
        name: "ha",
        scope: "read",
        purpose: "home-assistant",
        claim: false,
    }
    .signed(&issued);
    let signature = held
        .sign(&SystemRandom::new(), text.as_bytes())
        .map(|signed| b64(signed.as_ref()))
        .unwrap_or_default();
    let as_a_phone = serde_json::json!({
        "name": "ha",
        "scope": "read",
        "purpose": "home-assistant",
        "device": "yubikey",
        "challenge": issued,
        "signature": signature,
    });
    let refused = asked(
        &router,
        "/api/keys",
        &token,
        Some(CONSOLE),
        &as_a_phone.to_string(),
    )
    .await;
    assert_eq!(code(&refused), "DEVICE-11", "{}", refused.body);
    let issued = challenge(&router, &token).await;
    let body = mint(
        &issued,
        &assertion(&a_security_key(), &issued, CONSOLE, 4, true),
    );
    let another = asked(&router, "/api/keys", &token, Some(CONSOLE), &body).await;
    assert_eq!(code(&another), "DEVICE-11", "{}", another.body);
    let issued = challenge_for(&router, &token, "pixel").await;
    let body = mint_by(
        "pixel",
        &issued,
        &assertion(&held, &issued, CONSOLE, 4, true),
    );
    let a_phones = asked(&router, "/api/keys", &token, Some(CONSOLE), &body).await;
    assert_eq!(code(&a_phones), "DEVICE-11", "{}", a_phones.body);
}

#[tokio::test]
async fn a_browser_is_issued_a_registration_challenge_and_its_registration_read_at_the_console() {
    let held = a_security_key();
    let (router, token, _) = a_machine("registering", &held);
    let issued = asked(&router, "/api/device-keys/challenge", &token, None, "{}").await;
    assert_eq!(issued.status, StatusCode::OK, "{}", issued.body);
    assert_eq!(read(&issued.body, "/kind"), "device-challenge");
    let registering = serde_json::json!({
        "name": "another",
        "attestation": {
            "platform": "webauthn",
            "attestation_object": b64(b"not an object"),
            "client_data": b64(b"{}"),
        },
        "password": chosen(),
    })
    .to_string();
    let elsewhere = asked(&router, "/api/device-keys", &token, None, &registering).await;
    assert_eq!(code(&elsewhere), "DEVICE-22", "{}", elsewhere.body);
    let unverified = asked(
        &router,
        "/api/device-keys",
        &token,
        Some(CONSOLE),
        &registering,
    )
    .await;
    assert_eq!(code(&unverified), "DEVICE-15", "{}", unverified.body);
}

#[tokio::test]
async fn metadata_is_imported_under_the_password_as_large_as_the_service_writes_it() {
    let held = a_security_key();
    let (router, token, _) = a_machine("metadata", &held);
    let importing = |password: String, size: usize| {
        serde_json::json!({ "metadata": "x".repeat(size), "password": password }).to_string()
    };
    let wrong = asked(
        &router,
        "/api/device-keys/metadata",
        &token,
        None,
        &importing(lemonfiber_fixtures::passwords::another_password(), 1),
    )
    .await;
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED, "{}", wrong.body);
    let unread = asked(&router, "/api/device-keys/metadata", &token, None, "{}").await;
    assert_eq!(code(&unread), "ASK-11", "{}", unread.body);
    let large = asked(
        &router,
        "/api/device-keys/metadata",
        &token,
        None,
        &importing(chosen(), 12 * 1024 * 1024),
    )
    .await;
    assert_eq!(code(&large), "DEVICE-25", "{}", large.body);
    let (clear, _) = sent(
        router,
        "POST",
        "/api/device-keys/metadata",
        &token,
        Some((NEXT_DOOR, false)),
        &importing(chosen(), 1),
    )
    .await;
    assert_eq!(code(&clear), "ADMIT-11", "{}", clear.body);
}
