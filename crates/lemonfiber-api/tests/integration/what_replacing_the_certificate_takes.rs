//! What replacing the certificate paired phones pin takes: a reading first, then its
//! offer and the operator password in the one request.

use lemonfiber_core::companion::identifier;
use lemonfiber_core::companion::served::{self, Served};
use lemonfiber_fixtures::support::FixedRandom;

use crate::door::*;
use crate::what_a_key_admits::{code, sent, HERE, NEXT_DOOR};

/// Where replacing the certificate is asked for.
const REPLACING: &str = "/api/actions/companion-certificate";

/// A machine with a password kept, served encrypted on the network from where it keeps
/// the certificate phones pin and its own identifier, served by its own token; and where
/// it keeps that certificate.
///
/// The router holds the machine's directories, so a test keeps it until it has read
/// what they hold.
fn served_machine(named: &str) -> (axum::Router, String, PathBuf) {
    let admission = keeping(&format!("repin-{named}"));
    let mut ctx = world(Some(admission.to_path_buf()), not_the_token());
    let env = a_directory(&format!("repin-env-{named}")).within(".env");
    let companion = env.with_file_name("companion");
    let _ = fs::create_dir_all(&companion);
    let _ = lemonfiber_core::certificate::kept_or_made(&lemonfiber_adapters::Disk, &companion);
    let _ = identifier::kept_or_minted(&companion, &FixedRandom(Some(vec![7; 16])));
    let _ = served::record(
        &companion,
        Served {
            port: 8443,
            encrypted: true,
            network: true,
        },
    );
    ctx.settings.env_file = Some(env.to_path_buf());
    ctx.settings.stack_dir = env.parent().map(|dir| dir.join("stack"));
    ctx.settings.companion = Some(companion.clone());
    ctx.settings.household_host = Some("den.local".to_owned());
    let admitting = unhoused();
    let (router, token) = surface(ctx.holding(env).holding(admission), &admitting);
    (router, token.as_str().to_owned(), companion)
}

/// The fingerprint of the certificate kept in `companion`.
fn pinned(companion: &Path) -> Option<String> {
    lemonfiber_core::certificate::kept(&lemonfiber_adapters::Disk, companion)
        .ok()
        .flatten()
        .map(|kept| kept.fingerprint)
}

/// The text at `pointer` in a reply's body.
fn said(body: &str, pointer: &str) -> String {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|reply| {
            reply
                .pointer(pointer)
                .and_then(|at| at.as_str().map(str::to_owned))
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn the_reading_replaces_nothing_and_its_offer_and_password_replace_it() {
    let (router, token, companion) = served_machine("replaced");
    let before = pinned(&companion);

    let (read, _) = sent(
        router.clone(),
        "POST",
        REPLACING,
        &token,
        Some((HERE, false)),
        "{}",
    )
    .await;
    assert_eq!(read.status, StatusCode::OK, "{}", read.body);
    let offer = said(&read.body, "/data/offer");
    assert!(!offer.is_empty(), "{}", read.body);
    assert_eq!(pinned(&companion), before);

    let yes = serde_json::json!({ "offer": offer, "password": chosen() }).to_string();
    let (done, _) = sent(
        router.clone(),
        "POST",
        REPLACING,
        &token,
        Some((HERE, false)),
        &yes,
    )
    .await;
    assert_eq!(done.status, StatusCode::OK, "{}", done.body);
    let after = pinned(&companion);
    assert_ne!(after, before);
    assert_eq!(
        Some(said(&done.body, "/data/pairing/material/fingerprint")),
        after,
        "{}",
        done.body
    );
    assert_eq!(
        said(&done.body, "/data/pairing/material/stack"),
        "07".repeat(16),
        "{}",
        done.body
    );
    assert!(!done.body.contains(&chosen()));
}

#[tokio::test]
async fn a_yes_without_the_password_replaces_nothing() {
    let (router, token, companion) = served_machine("unproven");
    let before = pinned(&companion);
    let (read, _) = sent(
        router.clone(),
        "POST",
        REPLACING,
        &token,
        Some((NEXT_DOOR, true)),
        "{}",
    )
    .await;
    let yes = serde_json::json!({
        "offer": said(&read.body, "/data/offer"),
        "password": nobodys(),
    })
    .to_string();

    let (refused, _) = sent(
        router.clone(),
        "POST",
        REPLACING,
        &token,
        Some((NEXT_DOOR, true)),
        &yes,
    )
    .await;

    assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "{}", refused.body);
    assert_eq!(pinned(&companion), before);
}

#[tokio::test]
async fn a_yes_for_another_certificate_is_refused_with_its_own_code() {
    let (router, token, companion) = served_machine("moved");
    let before = pinned(&companion);
    let yes = serde_json::json!({ "offer": "00000000", "password": chosen() }).to_string();

    let (refused, _) = sent(
        router.clone(),
        "POST",
        REPLACING,
        &token,
        Some((HERE, false)),
        &yes,
    )
    .await;

    assert_eq!(code(&refused), "PAIR-6", "{}", refused.body);
    assert_eq!(pinned(&companion), before);
}
