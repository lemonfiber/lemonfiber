//! What the decline service is handed at a media server lemonfiber does not run.

use super::*;
use crate::ports::digest::sha256;
use crate::ports::service::{ActedOn, LocksOf};

/// What a seed comes to beside a connected server where lemonfiber made ana's account, for a
/// decline service declaring `spoken` that holds a key there: what is said, what it was told it
/// acts on, and the keys that were revoked.
async fn at_theirs(tag: &str, spoken: &str) -> (Option<State>, Option<ActedOn>, Vec<String>) {
    let mut declared = lemonfiber_fixtures::declaring::enforceable();
    declared.ports.internal_tls = Some(8920);
    let http = Fake::by_path(vec![
        (media::serve("filed_as"), media::answered(&["kept"])),
        (media::serve("declared"), media::answered(&declared)),
        (media::serve("revoke"), media::taken()),
    ]);
    let (ctx, at, decline) = decline_ctx(tag, true, Some("kept"), http.clone());
    let mut speaking = a_contracted_decline();
    for placed in &mut speaking.services {
        placed.speaks = vec![spoken.to_owned()];
    }
    let installed: Vec<_> = media::moved().into_iter().chain([speaking]).collect();
    let trusted = super::super::beside_the_bundle(&DECLINE_TRUSTED);
    let fillers = super::super::fillers_trusting(stack(true), &installed, &at, &trusted);
    let service = crate::app::targets::declined_server(&fillers).map(|one| one.id().to_owned());
    let record = serde_json::json!({
        "service": service, "mark": "a1b2c3", "reach": "open",
        "server": { "id": "4815162342", "name": "Living room", "version": "10.11.11" },
        "address": "http://192.168.1.20:8096",
        "account": { "name": "lemonfiber-a1b2c3", "id": "ours" },
        "people": [{ "name": "ana", "id": "9" }],
        "keys": [{ "app": format!("{APP}-a1b2c3"), "sha256": sha256("kept") }],
        "line": { "address": "http://192.168.1.20:8096", "port": 8096, "tls_port": 8920 },
    });
    let written = std::fs::write(at.join(crate::config::paths::CONNECTED), record.to_string());
    assert!(written.is_ok());

    let (state, revoked) = seeded_over(&ctx, &http, true, &fillers).await;

    let held = crate::ports::service::Declining::held(decline.as_ref()).await;
    let told = held.ok().flatten().and_then(|held| held.server);
    (state, told, revoked)
}

/// It is told the accounts lemonfiber made and nobody else's.
#[tokio::test]
async fn it_may_take_over_the_locks_of_accounts_lemonfiber_made_alone() {
    let (state, told, revoked) = at_theirs("decline-theirs", "invite.decline@1.2").await;

    assert_eq!(state, Some(State::Wired));
    assert!(revoked.is_empty(), "{revoked:?}");
    assert_eq!(
        told.and_then(|server| server.locks),
        Some(LocksOf::Named {
            accounts: vec!["9".to_owned()]
        })
    );
}

/// One that cannot be told whose locks it may take over holds no key there.
#[tokio::test]
async fn one_that_cannot_be_told_whose_holds_no_key_there() {
    for (tag, spoken) in [
        ("decline-theirs-first", "invite.decline@1"),
        ("decline-theirs-older", "invite.decline@1.1"),
    ] {
        let (state, told, revoked) = at_theirs(tag, spoken).await;

        assert!(
            matches!(&state, Some(State::Skipped { reason }) if reason.contains("update its")),
            "{tag}: {state:?}"
        );
        assert_eq!(told, None, "{tag}");
        assert_eq!(revoked, ["kept"], "{tag}");
    }
}
