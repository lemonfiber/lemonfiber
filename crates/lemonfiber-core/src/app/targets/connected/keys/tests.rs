use std::sync::Arc;

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::Contracted;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::scratch::Scratch;

use super::super::holding::{ENDED, MISREAD};
use super::super::{permit, recorded, Connected};
use super::{Made, NOT_ALL_OURS, NOT_OURS};
use crate::app::Ctx;
use crate::app_keys::{GATE_APP, OURS};
use crate::config::paths::CONNECTED;
use crate::ports::digest::sha256;
use crate::ports::service::{AppKeys, Failure};
use crate::test_support::a_context;

const SERVER: &str = "media-upstream";
const MARKED: &str = "lemonfiber-request-gate-a1b2c3";
const OUR_KEY: &str = "0123456789abcdef0123456789abcdef";
const THEIR_KEY: &str = "fedcba9876543210fedcba9876543210";

/// A connection holding [`OUR_KEY`] where `holding`, as the record holds it.
fn connection(holding: bool) -> Connected {
    Connected {
        reach: super::super::Reach::Open,
        service: SERVER.to_owned(),
        mark: "a1b2c3".to_owned(),
        server: super::super::Server {
            id: "4815162342".to_owned(),
            name: "Living room".to_owned(),
            version: "12.4".to_owned(),
        },
        address: "http://192.168.1.20:8096".to_owned(),
        household: None,
        account: None,
        line: crate::line::Line {
            address: "http://host.docker.internal:8096".to_owned(),
            certificate_sha256: None,
            this_machine: Vec::new(),
            port: 8096,
            tls_port: 8920,
        },
        letting_in: Vec::new(),
        keys: holding
            .then(|| Made {
                app: MARKED.to_owned(),
                sha256: sha256(OUR_KEY),
            })
            .into_iter()
            .collect(),
        minting: Vec::new(),
        people: Vec::new(),
        inviting: Vec::new(),
        leaving: None,
        own_going: false,
        returning: false,
        code: None,
        starting_over: None,
    }
}

/// A server holding `connection` on this machine and answering every call `answer`: what
/// it is asked over, and as its keys.
fn connected(
    tag: &str,
    connection: &Connected,
    answer: Answer,
) -> (Scratch, Ctx, Arc<Fake>, serve::Adapter) {
    let kept = Scratch::new(&format!("connected-keys-{tag}"));
    let written = serde_json::to_string(connection).unwrap_or_default();
    let _ = std::fs::write(kept.join(CONNECTED), written);
    let mut ctx = a_context().build();
    ctx.settings.env_file = Some(kept.join(".env"));
    let fake = Fake::always(answer);
    let adapter = Contracted::new(fake.clone(), "http://127.0.0.1:8080", SERVER, "the-key");
    let Some(permit) = permit(&ctx, SERVER, true) else {
        unreachable!("the record names the server");
    };
    (
        kept,
        ctx,
        fake,
        serve::Adapter(adapter.permitted_by(permit)),
    )
}

/// The record as it stands.
fn standing(ctx: &Ctx) -> Option<Connected> {
    recorded(ctx).ok().flatten()
}

fn posted(fake: &Fake) -> Vec<String> {
    fake.requests()
        .into_iter()
        .filter_map(|request| request.body)
        .collect()
}

#[tokio::test]
async fn a_key_is_made_under_a_name_of_this_stack_and_written_down_by_its_hash() {
    let answer = Answer::reply(200, format!("\"{OUR_KEY}\""));
    let (kept, ctx, fake, server) = connected("minted", &connection(false), answer);

    assert_eq!(server.mint(GATE_APP).await.ok().as_deref(), Some(OUR_KEY));

    assert_eq!(posted(&fake), [format!(r#"{{"app":"{MARKED}"}}"#)]);
    assert_eq!(standing(&ctx), Some(connection(true)));
    let written = std::fs::read_to_string(kept.join(CONNECTED)).unwrap_or_default();
    assert!(!written.contains(OUR_KEY), "the key itself is never kept");
}

#[tokio::test]
async fn a_key_begun_and_never_read_back_stays_named_in_the_record() {
    let (_kept, ctx, _, server) =
        connected("cut-off", &connection(false), Answer::went_quiet("gone"));

    assert!(server.mint(GATE_APP).await.is_err());
    assert!(server.mint(GATE_APP).await.is_err());

    let standing = standing(&ctx);
    assert_eq!(
        standing.as_ref().map(|one| one.minting.as_slice()),
        Some([MARKED, MARKED].map(str::to_owned).as_slice())
    );
    assert!(standing.is_some_and(|one| one.keys.is_empty()));
}

/// A key made without its answer being read is there still once another is made under its name.
#[tokio::test]
async fn a_key_never_read_back_stays_named_once_another_is_made() {
    let (_kept, ctx, fake, server) =
        connected("lost", &connection(false), Answer::went_quiet("gone"));
    assert!(server.mint(GATE_APP).await.is_err());

    fake.from_now("/mint", vec![Answer::reply(200, format!("\"{OUR_KEY}\""))]);
    assert!(server.mint(GATE_APP).await.is_ok());

    let standing = standing(&ctx);
    assert_eq!(
        standing.map(|one| (one.minting, one.keys)),
        Some((vec![MARKED.to_owned()], connection(true).keys))
    );
}

#[tokio::test]
async fn a_key_the_server_was_never_asked_for_is_not_named() {
    let (_kept, ctx, _, server) =
        connected("unasked", &connection(false), Answer::unreached("gone"));

    assert!(server.mint(GATE_APP).await.is_err());

    assert_eq!(standing(&ctx), Some(connection(false)));
}

#[tokio::test]
async fn no_key_is_made_where_it_could_not_be_written_down() {
    let answer = Answer::reply(200, format!("\"{OUR_KEY}\""));
    let (kept, _, fake, server) = connected("ended", &connection(false), answer);
    let _ = std::fs::remove_file(kept.join(CONNECTED));

    assert!(matches!(
        server.mint(GATE_APP).await,
        Err(Failure::LeftToOperator { detail, .. }) if detail == ENDED
    ));
    assert!(fake.requests().is_empty());
}

#[tokio::test]
async fn a_key_lemonfiber_made_is_revoked_and_forgotten() {
    let (_kept, ctx, fake, server) =
        connected("revoked", &connection(true), Answer::reply(200, "null"));

    assert!(server.revoke(OUR_KEY).await.is_ok());

    assert_eq!(fake.requests().len(), 1);
    assert_eq!(standing(&ctx), Some(connection(false)));
}

#[tokio::test]
async fn a_key_the_server_would_not_revoke_stays_written_down() {
    let (_kept, ctx, _, server) =
        connected("unrevoked", &connection(true), Answer::unreached("gone"));

    assert!(server.revoke(OUR_KEY).await.is_err());

    assert_eq!(standing(&ctx), Some(connection(true)));
}

#[tokio::test]
async fn a_key_lemonfiber_did_not_make_is_never_revoked() {
    let (_kept, ctx, fake, server) =
        connected("theirs", &connection(true), Answer::reply(200, "null"));

    assert!(matches!(
        server.revoke(THEIR_KEY).await,
        Err(Failure::LeftToOperator { detail, .. }) if detail == NOT_OURS
    ));

    assert!(fake.requests().is_empty());
    assert_eq!(standing(&ctx), Some(connection(true)));
}

#[tokio::test]
async fn a_key_filed_under_a_name_of_lemonfibers_is_not_its_own_by_that_name() {
    let answer = || Answer::reply(200, format!(r#"["{THEIR_KEY}","{OUR_KEY}"]"#));
    let (_kept, _, _, server) = connected("filed", &connection(true), answer());
    assert_eq!(
        server.filed_as(GATE_APP).await.ok(),
        Some(vec![OUR_KEY.to_owned()])
    );

    let (_kept, _, fake, server) = connected("filed-ours", &connection(false), answer());
    assert_eq!(
        crate::app_keys::revoke_ours(&server).await.ok(),
        Some(false),
        "a key filed as {OURS} there is somebody else's"
    );
    assert!(!fake.asked_for("/revoke"));
}

#[tokio::test]
async fn how_old_keys_are_is_said_only_where_lemonfiber_made_them_all() {
    let one = Answer::reply(200, r#"[{"created":null,"last_used":null}]"#);
    let (_kept, _, _, server) = connected("dated", &connection(true), one);
    assert_eq!(
        server.dated(GATE_APP).await.ok().map(|dated| dated.len()),
        Some(1)
    );

    let two = r#"[{"created":null,"last_used":null},{"created":null,"last_used":null}]"#;
    let (_kept, _, _, server) =
        connected("dated-theirs", &connection(true), Answer::reply(200, two));
    assert!(matches!(
        server.dated(GATE_APP).await,
        Err(Failure::Refused { detail, .. }) if detail == NOT_ALL_OURS
    ));
}

#[tokio::test]
async fn an_answer_about_keys_that_does_not_read_is_refused_and_nothing_is_forgotten() {
    let (_kept, ctx, _, server) = connected("misread", &connection(true), Answer::reply(200, "7"));

    assert!(matches!(
        server.filed_as(GATE_APP).await,
        Err(Failure::Refused { detail, .. }) if detail == MISREAD
    ));
    assert!(matches!(
        server.mint(GATE_APP).await,
        Err(Failure::Refused { detail, .. }) if detail == MISREAD
    ));
    assert_eq!(
        standing(&ctx).map(|one| one.keys),
        Some(connection(true).keys)
    );
}

#[tokio::test]
async fn an_outside_account_is_asked_for_by_the_name_the_key_is_filed_under() {
    let (_kept, _, fake, server) = connected("astray", &connection(true), Answer::reply(200, "[]"));

    assert!(server.astray(GATE_APP).await.is_ok());

    assert_eq!(posted(&fake), [format!(r#"{{"app":"{MARKED}"}}"#)]);
}
