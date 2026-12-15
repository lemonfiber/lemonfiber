//! A member's grant to play is renewed by `spoke` alone: sent by their own client, for
//! them and nobody else, and refused to everybody who holds no grant.

use lemonfiber_core::config::paths::GRANTS;

use crate::door::*;
use crate::what_a_key_admits::{code, keeping_keys, presented, HERE};
use crate::what_a_member_may_ask_for::{signed_in, MEMBER};

/// A grant last renewed long before anything here ran.
const LONG_AGO: &str = "2000-01-01";

/// A surface keeping a member's grant renewed long ago, the member's session on it, the
/// grants as they are kept, and the scratch they lie in.
async fn renewed_long_ago(
    named: &str,
) -> (
    axum::Router,
    Vec<(&'static str, String)>,
    impl Fn() -> String,
    Scratch,
) {
    let kept = keeping(named);
    let ctx = keeping_at(
        world(Some(kept.path().to_path_buf()), not_the_token()),
        kept.path(),
    );
    let (router, _) = surface(ctx, &housed(Recognising::knowing(MEMBER)));
    let mut carried = from_here();
    carried.push((TOKEN_HEADER, signed_in(router.clone()).await));
    let grants = kept.path().with_file_name(GRANTS);
    let long_ago = serde_json::json!({ MEMBER: LONG_AGO }).to_string();
    assert!(std::fs::write(&grants, long_ago).is_ok());
    let held = move || std::fs::read_to_string(&grants).unwrap_or_default();
    (router, carried, held, kept)
}

#[tokio::test]
async fn spoke_renews_the_grant_of_the_member_who_sent_it() {
    let (router, carried, held, _kept) = renewed_long_ago("spoke-renews").await;

    let answer = asked(router, "POST", "/api/actions/spoke", &carried, "{}").await;

    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    let said: serde_json::Value = serde_json::from_str(&answer.body).unwrap_or_default();
    assert_eq!(
        said.pointer("/kind"),
        Some(&serde_json::json!("renewed")),
        "{}",
        answer.body
    );
    assert_eq!(
        said.pointer("/data/member"),
        Some(&serde_json::json!(MEMBER)),
        "{}",
        answer.body
    );
    assert_eq!(
        said.pointer("/data/rehearsed"),
        Some(&serde_json::json!(false)),
        "{}",
        answer.body
    );
    assert!(
        held().contains(MEMBER) && !held().contains(LONG_AGO),
        "spoke left the grant unrenewed: {}",
        held()
    );
}

#[tokio::test]
async fn a_rehearsed_spoke_renews_nothing() {
    let (router, carried, held, _kept) = renewed_long_ago("spoke-rehearsed").await;
    let before = held();

    let answer = asked(
        router,
        "POST",
        "/api/actions/spoke",
        &carried,
        r#"{"dry_run":true}"#,
    )
    .await;

    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    let said: serde_json::Value = serde_json::from_str(&answer.body).unwrap_or_default();
    assert_eq!(
        said.pointer("/data/rehearsed"),
        Some(&serde_json::json!(true)),
        "{}",
        answer.body
    );
    assert_eq!(held(), before, "a rehearsal renewed the grant");
}

#[tokio::test]
async fn a_read_and_another_action_leave_the_grant_as_it_was() {
    let (router, carried, held, _kept) = renewed_long_ago("spoke-alone").await;
    let before = held();

    let read = asked(router.clone(), "GET", "/api/requests", &carried, "").await;
    assert_ne!(read.status, StatusCode::FORBIDDEN, "{}", read.body);
    assert_eq!(held(), before, "a read renewed the grant");

    let acted = asked(
        router,
        "POST",
        "/api/actions/watched",
        &carried,
        r#"{"id":"0123456789abcdef0123456789abcdef","position":1}"#,
    )
    .await;
    assert_ne!(acted.status, StatusCode::FORBIDDEN, "{}", acted.body);
    assert_eq!(held(), before, "another action renewed the grant");
}

#[tokio::test]
async fn the_operator_and_the_machine_are_refused_spoke() {
    let kept = keeping("spoke-operator");
    let (router, token, _) = door(Some(kept.path()), not_the_token());
    let opened = asked(
        router.clone(),
        "POST",
        SESSION,
        &from_here(),
        &offering(&chosen()),
    )
    .await;
    assert_eq!(opened.status, StatusCode::OK, "{}", opened.body);

    for (who, credential) in [
        ("the operator", session(&opened.body)),
        ("the machine", token.as_str().to_owned()),
    ] {
        let mut carried = from_here();
        carried.push((TOKEN_HEADER, credential));
        let refused = asked(router.clone(), "POST", "/api/actions/spoke", &carried, "{}").await;
        assert_eq!(
            refused.status,
            StatusCode::FORBIDDEN,
            "{who}: {}",
            refused.body
        );
    }
}

#[tokio::test]
async fn a_key_naming_nobody_is_refused_spoke_and_a_members_key_is_not() {
    let keys = keeping_keys("spoke-keys");
    let (router, _) = surface(
        keeping_at(world(None, Chance::cycling()), &keys.kept),
        &housed(Recognising::knowing(MEMBER)),
    );
    let spoke = |secret: &str| {
        let router = router.clone();
        let secret = secret.to_owned();
        async move {
            presented(
                router,
                "POST",
                "/api/actions/spoke",
                &secret,
                Some((HERE, false)),
            )
            .await
        }
    };

    for (scope, secret) in [("read", keys.read.as_str()), ("act", keys.act.as_str())] {
        let refused = spoke(secret).await;
        assert_eq!(
            refused.status,
            StatusCode::FORBIDDEN,
            "{scope}: {}",
            refused.body
        );
    }
    let theirs = spoke(keys.member.as_str()).await;
    assert_ne!(theirs.status, StatusCode::FORBIDDEN, "{}", theirs.body);
    assert_ne!(code(&theirs), "ADMIT-12", "{}", theirs.body);
}
