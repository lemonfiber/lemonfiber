//! A grant ending the sessions the core opened for it, and no other.

use std::sync::Arc;

use lemonfiber_fixtures::http::Fake as Transport;

use super::{PHONE, asked, ctx_over, for_the_phone, server, session};
use crate::app::Ctx;
use crate::ports::service::{PLAYER, Session};
use crate::screening::{lapsed, leaving, signed_in_as, viewed};
use crate::test_support::media;

/// What is kept beside the configuration about grants, as written.
fn kept(ctx: &Ctx) -> Option<String> {
    crate::app::targets::beside_env(ctx, "grants.json")
        .and_then(|kept| std::fs::read_to_string(kept).ok())
}

/// Keep `written` beside the configuration as what is known about grants.
fn keeping(ctx: &Ctx, written: &serde_json::Value) {
    if let Some(at) = crate::app::targets::beside_env(ctx, "grants.json") {
        let _ = std::fs::write(at, written.to_string());
    }
}

/// Ada's grant, renewed on `renewed`, with the sessions the core opened under `ids`.
fn adas(renewed: &str, ids: &[&str]) -> serde_json::Value {
    serde_json::json!({ "a7f3": { "renewed": renewed, "signed_in_as": ids } })
}

/// The device ids `member`'s grant keeps in `kept`, as written.
pub(in crate::screening) fn ids(kept: &serde_json::Value, member: &str) -> serde_json::Value {
    kept.get(member)
        .and_then(|grant| grant.get("signed_in_as"))
        .cloned()
        .unwrap_or_default()
}

/// Every device id the media server was asked to sign out.
fn signed_out(transport: &Transport) -> Vec<serde_json::Value> {
    asked(transport)
        .into_iter()
        .filter(|(operation, _)| operation == "sign_out")
        .filter_map(|(_, with)| with.get("device").cloned())
        .collect()
}

/// The media server listing, for Ada, a session under the caller's own client and one the
/// core never opened under its own client, and ending whatever it is asked to.
fn listing_strangers() -> Arc<Transport> {
    let device = |id: &str, client: &str| Session {
        device_id: id.to_owned(),
        device: id.to_owned(),
        client: client.to_owned(),
        last_seen: None,
    };
    server(vec![
        (
            media::identity("sessions"),
            media::answered(&[device("forged", PLAYER), device("tv", "Jellyfin TV")]),
        ),
        (media::serve("sign_out"), media::taken()),
    ])
}

#[tokio::test]
async fn a_grant_keeps_the_device_id_it_signed_in_under_and_a_rehearsal_keeps_nothing() {
    let transport = server(vec![(
        media::serve("signed_in"),
        media::answered(&Some(session())),
    )]);
    let ctx = ctx_over(Arc::clone(&transport), "grant-kept");
    let _ = viewed(&ctx, for_the_phone()).await;
    let held: serde_json::Value =
        serde_json::from_str(&kept(&ctx).unwrap_or_default()).unwrap_or_default();
    assert_eq!(
        ids(&held, "a7f3"),
        serde_json::json!([signed_in_as(&["a7f3", PHONE])])
    );
    let mut rehearsed = ctx_over(server(Vec::new()), "grant-rehearsed-keeps-nothing");
    rehearsed.dry_run = true;
    let _ = viewed(&rehearsed, for_the_phone()).await;
    assert_eq!(kept(&rehearsed), None);
}

#[tokio::test]
async fn a_lapsed_grant_ends_only_the_sessions_the_core_opened_and_forgets_them() {
    let transport = listing_strangers();
    let ctx = ctx_over(Arc::clone(&transport), "lapsed");
    keeping(&ctx, &adas("2020-01-01", &["0a", "0b"]));
    lapsed(&ctx).await;
    assert_eq!(signed_out(&transport), vec!["0a", "0b"]);
    assert!(
        !asked(&transport)
            .iter()
            .any(|(operation, _)| operation == "sessions")
    );
    assert_eq!(kept(&ctx).as_deref().map(str::trim), Some("{}"));
}

#[tokio::test]
async fn a_grant_still_held_ends_nothing() {
    let transport = listing_strangers();
    let ctx = ctx_over(Arc::clone(&transport), "lapsed-not-yet");
    let today = crate::screening::grants::written(ctx.today());
    keeping(&ctx, &adas(&today, &["0a"]));
    lapsed(&ctx).await;
    assert!(signed_out(&transport).is_empty());
    assert_eq!(kept(&ctx), Some(adas(&today, &["0a"]).to_string()));
}

/// A session the media server would not end keeps its id, so the next run asks again.
#[tokio::test]
async fn a_lapsed_grant_whose_session_will_not_end_keeps_that_id() {
    let transport = server(vec![(media::serve("sign_out"), media::unavailable())]);
    let ctx = ctx_over(Arc::clone(&transport), "lapsed-unended");
    keeping(&ctx, &adas("2020-01-01", &["0a"]));
    lapsed(&ctx).await;
    assert_eq!(signed_out(&transport), vec!["0a"]);
    let held: serde_json::Value =
        serde_json::from_str(&kept(&ctx).unwrap_or_default()).unwrap_or_default();
    assert_eq!(held, adas("2020-01-01", &["0a"]));
}

#[tokio::test]
async fn a_member_leaving_ends_only_the_sessions_the_core_opened_for_them() {
    let transport = listing_strangers();
    let ctx = ctx_over(Arc::clone(&transport), "leaving");
    let today = crate::screening::grants::written(ctx.today());
    keeping(
        &ctx,
        &serde_json::json!({
            "a7f3": { "renewed": today, "signed_in_as": ["0a"] },
            "b9e1": { "renewed": today, "signed_in_as": ["0c"] },
        }),
    );
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    if let Some(manifest) = manifest {
        leaving(&ctx, &manifest, "a7f3").await;
    }
    assert_eq!(signed_out(&transport), vec!["0a"]);
    let left: serde_json::Value =
        serde_json::from_str(&kept(&ctx).unwrap_or_default()).unwrap_or_default();
    assert_eq!(ids(&left, "a7f3"), serde_json::json!([]));
    assert_eq!(ids(&left, "b9e1"), serde_json::json!(["0c"]));
}
