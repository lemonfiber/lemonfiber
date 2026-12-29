use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{Allowed, Household as _, Unrated};

use super::{reader, SIGNED_IN};

const ANA: &str = "a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3";

const HELD: &str =
    r#"{"Policy":{"EnableAllFolders":true,"IsDisabled":true,"EnableRemoteAccess":false}}"#;

async fn written(
    edit: impl AsyncFnOnce(&jellyfin_adapter::jellyfin::Jellyfin) -> bool,
) -> serde_json::Value {
    let fake = Fake::by_route(vec![
        (
            Method::Post,
            "/Users/AuthenticateByName",
            Answer::reply(200, SIGNED_IN),
        ),
        (Method::Post, "/Policy", Answer::reply(204, "")),
        (Method::Get, "/Users/", Answer::reply(200, HELD)),
    ]);
    assert!(edit(&reader(&fake)).await, "the edit was not accepted");
    fake.requests()
        .into_iter()
        .find(|request| request.url.ends_with(&format!("/Users/{ANA}/Policy")))
        .and_then(|request| request.body)
        .and_then(|body| serde_json::from_str(&body).ok())
        .unwrap_or_default()
}

#[tokio::test]
async fn suspending_switches_the_account_off_and_keeps_every_other_key() {
    let policy = written(async |client| client.suspend(ANA).await.is_ok()).await;
    assert_eq!(policy.get("IsDisabled"), Some(&serde_json::json!(true)));
    assert_eq!(
        policy.get("EnableRemoteAccess"),
        Some(&serde_json::json!(false))
    );
}

/// What suspending an account came to where it reads as `held` at first and as `after` from
/// then on, and Jellyfin answers each writing of its policy as `writes` says in turn.
async fn suspended(
    held: &str,
    after: &str,
    writes: Vec<Answer>,
    times: usize,
) -> (Vec<Result<(), String>>, Vec<(bool, bool)>) {
    let fake = Fake::by_route_in_turn(vec![
        (
            Method::Post,
            "/Users/AuthenticateByName",
            vec![Answer::reply(200, SIGNED_IN)],
        ),
        (Method::Post, "/Policy", writes),
        (
            Method::Get,
            "/Users/",
            vec![Answer::reply(200, held), Answer::reply(200, after)],
        ),
    ]);
    let client = reader(&fake);
    let mut came = Vec::new();
    for _ in 0..times {
        came.push(client.suspend(ANA).await.map_err(|why| why.to_string()));
    }
    let said = |policy: &serde_json::Value, key: &str| {
        policy
            .get(key)
            .and_then(serde_json::Value::as_bool)
            .unwrap_or_default()
    };
    let written = fake
        .requests()
        .into_iter()
        .filter(|request| request.url.ends_with("/Policy"))
        .filter_map(|request| serde_json::from_str(&request.body?).ok())
        .map(|policy| {
            (
                said(&policy, "IsAdministrator"),
                said(&policy, "IsDisabled"),
            )
        })
        .collect();
    (came, written)
}

const ADMINISTERS: &str = r#"{"Policy":{"IsAdministrator":true,"IsDisabled":false}}"#;

const A_MEMBER: &str = r#"{"Policy":{"IsAdministrator":false,"IsDisabled":false}}"#;

#[tokio::test]
async fn an_administrator_loses_the_role_and_is_then_switched_off() {
    let taken = || Answer::reply(204, "");
    let (came, written) = suspended(ADMINISTERS, A_MEMBER, vec![taken()], 1).await;
    assert_eq!(came, [Ok(())]);
    assert_eq!(written, [(false, false), (false, true)]);

    let (came, written) = suspended(A_MEMBER, A_MEMBER, vec![taken()], 1).await;
    assert_eq!(came, [Ok(())]);
    assert_eq!(written, [(false, true)]);

    let broken = Answer::reply(500, "no");
    let (came, written) = suspended(A_MEMBER, A_MEMBER, vec![broken], 1).await;
    assert!(
        matches!(came.as_slice(), [Err(why)] if why.contains("HTTP 500")
            && !why.contains("administers")),
        "{came:?}"
    );
    assert_eq!(written, [(false, true)]);
}

#[tokio::test]
async fn one_who_lost_the_role_and_is_still_on_is_said_and_finished_when_asked_again() {
    let refused = || Answer::reply(403, "");
    for failing in [
        vec![Answer::reply(500, "")],
        vec![refused(), refused()],
        vec![Answer::unreached("gone")],
    ] {
        let mut expected = vec![(false, false)];
        expected.extend(failing.iter().map(|_| (false, true)));
        expected.push((false, true));
        let mut writes = vec![Answer::reply(204, "")];
        writes.extend(failing);
        writes.push(Answer::reply(204, ""));
        let (came, written) = suspended(ADMINISTERS, A_MEMBER, writes, 2).await;
        assert!(
            matches!(came.as_slice(), [Err(why), Ok(())]
                if why.contains("administers Jellyfin no more and is still switched on")),
            "{came:?}"
        );
        assert_eq!(written, expected);
    }
}

#[tokio::test]
async fn the_only_administrator_keeps_the_role_and_is_not_switched_off() {
    let refused = Answer::reply(403, "There must be at least one user");
    let (came, written) = suspended(ADMINISTERS, ADMINISTERS, vec![refused], 1).await;
    assert!(
        matches!(came.as_slice(), [Err(why)] if why.contains("the only account that has it")
            && why.contains("still switched on")),
        "{came:?}"
    );
    assert_eq!(written, [(false, false), (false, false)]);

    let broken = Answer::reply(500, "no");
    let (came, written) = suspended(ADMINISTERS, ADMINISTERS, vec![broken], 1).await;
    assert!(
        matches!(came.as_slice(), [Err(why)] if why.contains("HTTP 500")),
        "{came:?}"
    );
    assert_eq!(written, [(false, false)]);
}

#[tokio::test]
async fn a_claimable_account_is_switched_on_bounded_and_narrowed() {
    let chosen = Allowed {
        libraries: Some(vec!["films".to_owned()]),
        age_limit: None,
        unrated: Some(Unrated::HeldBack),
    };
    let policy = written(async |client| client.claimable(ANA, &chosen).await.is_ok()).await;
    assert_eq!(policy.get("IsDisabled"), Some(&serde_json::json!(false)));
    assert_eq!(
        policy.get("InvalidLoginAttemptCount"),
        Some(&serde_json::json!(0))
    );
    assert_eq!(
        policy.get("LoginAttemptsBeforeLockout"),
        Some(&serde_json::json!(5))
    );
    assert_eq!(
        policy.get("EnableAllFolders"),
        Some(&serde_json::json!(false))
    );
    assert_eq!(
        policy.get("EnabledFolders"),
        Some(&serde_json::json!(["films"]))
    );
    assert_eq!(
        policy
            .get("BlockUnratedItems")
            .and_then(serde_json::Value::as_array)
            .map(Vec::len),
        Some(9)
    );
    assert_eq!(
        policy.get("EnableRemoteAccess"),
        Some(&serde_json::json!(false))
    );
}

#[tokio::test]
async fn letting_unrated_things_through_holds_none_back() {
    let chosen = Allowed {
        libraries: None,
        age_limit: None,
        unrated: Some(Unrated::LetThrough),
    };
    let policy = written(async |client| client.allow(ANA, &chosen).await.is_ok()).await;
    assert_eq!(
        policy.get("BlockUnratedItems"),
        Some(&serde_json::json!([]))
    );
}
