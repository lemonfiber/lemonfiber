use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_ports::service::{Household as _, Opening, Untried};

use super::{reader, SIGNED_IN};

const ANA: &str = "a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3";

/// The account `ANA` with `more` over a policy of nothing wrong.
fn account(more: &serde_json::Value) -> Answer {
    let mut policy = serde_json::json!({
        "IsDisabled": false,
        "InvalidLoginAttemptCount": 0,
        "LoginAttemptsBeforeLockout": 5,
        "AuthenticationProviderId": "Jellyfin.Server.Implementations.Users.DefaultAuthenticationProvider",
    });
    let more = more.as_object().cloned().unwrap_or_default();
    if let Some(policy) = policy.as_object_mut() {
        policy.extend(more);
    }
    let account = serde_json::json!({ "Name": "Bea", "Policy": policy });
    Answer::reply(200, account.to_string())
}

/// A server whose account reads as each of `reads` in turn and answers a sign-in without a
/// password as `tried`.
fn holding(reads: Vec<Answer>, tried: Answer) -> Arc<Fake> {
    let mut routes = vec![
        ("/Users/AuthenticateByName", Some(r#""Pw":"""#), vec![tried]),
        (
            "/Users/AuthenticateByName",
            None,
            vec![Answer::reply(200, SIGNED_IN)],
        ),
        ("/Sessions/Logout", None, vec![Answer::reply(204, "")]),
        ("/Policy", None, vec![Answer::reply(204, "")]),
    ];
    routes.push(("/Users/", None, reads));
    Fake::by_call(routes)
}

/// Where a try is noted, in a directory of its own.
fn configuration(name: &str) -> Scratch {
    let kept = Scratch::named(name);
    assert!(std::fs::create_dir_all(&*kept).is_ok());
    kept
}

/// Every policy `fake` was asked to keep.
fn written(fake: &Fake) -> Vec<serde_json::Value> {
    fake.requests()
        .into_iter()
        .filter(|request| request.url.ends_with("/Policy"))
        .filter_map(|request| serde_json::from_str(&request.body?).ok())
        .collect()
}

/// How often `fake` was signed in to without a password.
fn tries(fake: &Fake) -> usize {
    let requests = fake.requests();
    let bodies = requests
        .iter()
        .filter_map(|request| request.body.as_deref());
    bodies.filter(|body| body.contains(r#""Pw":"""#)).count()
}

#[tokio::test]
async fn an_account_is_told_to_open_or_to_ask_by_one_sign_in() {
    let kept = configuration("opening-told");
    let none = serde_json::json!({});
    let fake = holding(
        vec![account(&none)],
        Answer::reply(200, r#"{"AccessToken":"hers"}"#),
    );
    let client = reader(&fake).trying_beneath(&kept);
    let told = client.opens_without_password(ANA).await;
    assert_eq!(told.ok(), Some(Opening::Opens));
    assert!(fake.asked_for("/Sessions/Logout"));

    let one = serde_json::json!({ "InvalidLoginAttemptCount": 1 });
    let fake = holding(vec![account(&none), account(&one)], Answer::reply(401, ""));
    let client = reader(&fake).trying_beneath(&kept);
    let told = client.opens_without_password(ANA).await;
    assert_eq!(told.ok(), Some(Opening::Asks));
    assert_eq!(tries(&fake), 1);
    let counts: Vec<_> = written(&fake)
        .iter()
        .filter_map(|policy| policy.get("InvalidLoginAttemptCount")?.as_i64())
        .collect();
    assert_eq!(counts, [0]);
}

/// An account Jellyfin locked, switched off, closed or has another provider answer is told
/// apart, and nobody signs in to it.
#[tokio::test]
async fn an_account_not_to_be_tried_is_told_apart() {
    let kept = configuration("opening-apart");
    for (more, because) in [
        (
            serde_json::json!({ "IsDisabled": true, "InvalidLoginAttemptCount": 6 }),
            Untried::Locked,
        ),
        (serde_json::json!({ "IsDisabled": true }), Untried::Off),
        (
            serde_json::json!({ "AuthenticationProviderId":
                "Jellyfin.Server.Implementations.Users.InvalidAuthProvider" }),
            Untried::Closed,
        ),
        (
            serde_json::json!({ "AuthenticationProviderId": "A.Plugin.Of.Its.Own" }),
            Untried::Outside {
                by: "A.Plugin.Of.Its.Own".to_owned(),
            },
        ),
    ] {
        let fake = holding(vec![account(&more)], Answer::reply(401, ""));
        let client = reader(&fake).trying_beneath(&kept);

        let told = client.opens_without_password(ANA).await;

        assert_eq!(told.ok(), Some(Opening::Untried { because }), "{more}");
        assert_eq!(tries(&fake), 0, "{more}");
    }
}

#[tokio::test]
async fn an_account_is_tried_only_by_its_id_and_where_the_try_can_be_noted() {
    let kept = configuration("opening-nowhere");
    let fake = Fake::silent();
    let client = reader(&fake).trying_beneath(&kept);
    assert!(client.opens_without_password("../System").await.is_err());
    assert!(reader(&fake).opens_without_password(ANA).await.is_err());
    assert!(fake.requests().is_empty());
}

/// Switching an account off forgets its wrong passwords, and a note that would put them back.
#[tokio::test]
async fn switching_an_account_off_forgets_its_wrong_passwords() {
    let kept = configuration("opening-suspended");
    let left = format!(r#"{{"id":"{ANA}","count":4}}"#);
    let at = kept.join("tried.json");
    assert!(std::fs::write(&at, left).is_ok());
    let four = serde_json::json!({ "InvalidLoginAttemptCount": 4 });
    let fake = holding(vec![account(&four)], Answer::reply(401, ""));
    let client = Arc::new(reader(&fake).trying_beneath(&kept));

    assert!(client.suspend(ANA).await.is_ok());

    assert!(!at.exists());
    let last = written(&fake).pop().unwrap_or_default();
    assert_eq!(last.get("InvalidLoginAttemptCount"), Some(&0.into()));
    assert_eq!(last.get("IsDisabled"), Some(&true.into()));

    assert!(std::fs::write(&at, "{").is_ok());
    assert!(client.suspend(ANA).await.is_err());
}

/// A try that was cut off is settled when the adapter starts, and one with nothing to settle
/// or nowhere to note asks nothing.
#[tokio::test]
async fn a_try_that_was_cut_off_is_settled_at_the_start() {
    let kept = configuration("opening-settled");
    let left = format!(r#"{{"id":"{ANA}","count":4}}"#);
    assert!(std::fs::write(kept.join("tried.json"), left).is_ok());
    let none = serde_json::json!({});
    let fake = holding(vec![account(&none)], Answer::reply(401, ""));
    let client = Arc::new(reader(&fake).trying_beneath(&kept));

    Arc::clone(&client).settling().await;

    let counts: Vec<_> = written(&fake)
        .iter()
        .filter_map(|policy| policy.get("InvalidLoginAttemptCount")?.as_i64())
        .collect();
    assert_eq!(counts, [4]);
    assert_eq!(tries(&fake), 0);

    let silent = Fake::silent();
    Arc::new(reader(&silent)).settling().await;
    assert!(silent.requests().is_empty());
}
