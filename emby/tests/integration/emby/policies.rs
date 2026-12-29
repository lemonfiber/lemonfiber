use super::{reader, sent, MEMBER, SIGNED_IN};
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{Allowed, Failure, Household, Unrated};

const HELD: &str = r#"{"Id":"4f53cda18c2baa0c0354bb5f9a3ecbe5","Policy":{"IsHidden":true,"EnableAllFolders":true,"EnabledFolders":[],"InvalidLoginAttemptCount":3,"LockedOutDate":1700000000000,"IsDisabled":true,"SimultaneousStreamLimit":2}}"#;

fn written(answers: Vec<Answer>) -> std::sync::Arc<Fake> {
    let mut all = vec![Answer::reply(200, SIGNED_IN), Answer::reply(200, HELD)];
    all.extend(answers);
    Fake::in_turn(all)
}

fn policy(fake: &Fake) -> serde_json::Value {
    sent(fake, Method::Post, &format!("/Users/{MEMBER}/Policy"))
}

#[tokio::test]
async fn what_an_account_may_watch_is_written_over_its_own_policy_with_the_age_as_emby_s_level() {
    let fake = written(vec![Answer::reply(204, "")]);
    let allowed = Allowed {
        libraries: Some(vec!["a2a9b93ad0ac47e5b9640b87906d04f4".to_owned()]),
        age_limit: Some(12),
        unrated: Some(Unrated::HeldBack),
    };
    assert!(reader(&fake).allow(MEMBER, &allowed).await.is_ok());
    assert_eq!(
        policy(&fake),
        serde_json::json!({
            "IsHidden": true,
            "EnableAllFolders": false,
            "EnabledFolders": ["a2a9b93ad0ac47e5b9640b87906d04f4"],
            "MaxParentalRating": 7,
            "BlockUnratedItems": ["Movie","Trailer","Series","Music","Game","Book","LiveTvChannel","LiveTvProgram","ChannelContent","Other"],
            "InvalidLoginAttemptCount": 3,
            "LockedOutDate": 1_700_000_000_000_i64,
            "IsDisabled": true,
            "SimultaneousStreamLimit": 2
        })
    );
}

#[tokio::test]
async fn nothing_named_leaves_the_policy_as_it_was_and_unrated_content_may_be_let_through() {
    let fake = written(vec![Answer::reply(204, "")]);
    let allowed = Allowed {
        libraries: None,
        age_limit: None,
        unrated: Some(Unrated::LetThrough),
    };
    assert!(reader(&fake).allow(MEMBER, &allowed).await.is_ok());
    let mut expected: serde_json::Value = serde_json::from_str(HELD).unwrap_or_default();
    if let Some(held) = expected
        .get_mut("Policy")
        .and_then(serde_json::Value::as_object_mut)
    {
        held.insert("BlockUnratedItems".to_owned(), serde_json::json!([]));
    }
    assert_eq!(Some(&policy(&fake)), expected.get("Policy"));
}

#[tokio::test]
async fn a_claimable_account_is_switched_on_with_its_wrong_passwords_and_lockout_forgotten() {
    let fake = written(vec![Answer::reply(204, "")]);
    let allowed = Allowed {
        libraries: Some(Vec::new()),
        age_limit: None,
        unrated: None,
    };
    assert!(reader(&fake).claimable(MEMBER, &allowed).await.is_ok());
    let written = policy(&fake);
    assert_eq!(written.get("IsDisabled"), Some(&serde_json::json!(false)));
    assert_eq!(
        written.get("InvalidLoginAttemptCount"),
        Some(&serde_json::json!(0))
    );
    assert_eq!(written.get("LockedOutDate"), Some(&serde_json::json!(0)));
    assert_eq!(
        written.get("EnableAllFolders"),
        Some(&serde_json::json!(false))
    );
    assert_eq!(
        written.get("EnabledFolders"),
        Some(&serde_json::json!(serde_json::json!([])))
    );
    assert_eq!(written.get("IsHidden"), Some(&serde_json::json!(true)));
}

#[tokio::test]
async fn a_suspended_account_is_switched_off_and_kept() {
    let fake = written(vec![Answer::reply(204, "")]);
    assert!(reader(&fake).suspend(MEMBER).await.is_ok());
    assert_eq!(
        policy(&fake).get("IsDisabled"),
        Some(&serde_json::json!(true))
    );
}

/// What suspending an account came to, `times` over, where it reads as `held` at first and as
/// `after` from then on, and Emby answers each writing of its policy as `writes` says in turn.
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
        came.push(client.suspend(MEMBER).await.map_err(|why| why.to_string()));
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
    for failing in [
        Answer::reply(500, ""),
        Answer::reply(400, ""),
        Answer::unreached("gone"),
    ] {
        let writes = vec![Answer::reply(204, ""), failing, Answer::reply(204, "")];
        let (came, written) = suspended(ADMINISTERS, A_MEMBER, writes, 2).await;
        assert!(
            matches!(came.as_slice(), [Err(why), Ok(())]
                if why.contains("administers Emby no more and is still switched on")),
            "{came:?}"
        );
        assert_eq!(written, [(false, false), (false, true), (false, true)]);
    }
}

#[tokio::test]
async fn the_only_administrator_keeps_the_role_and_is_not_switched_off() {
    for (refused, said) in [
        (
            Answer::reply(400, "There must be at least one user"),
            "the only account that has it",
        ),
        (Answer::reply(500, "no"), "HTTP 500"),
    ] {
        let (came, written) = suspended(ADMINISTERS, ADMINISTERS, vec![refused], 1).await;
        assert!(
            matches!(came.as_slice(), [Err(why)] if why.contains(said)),
            "{came:?}"
        );
        assert_eq!(written, [(false, false)]);
    }
}

#[tokio::test]
async fn a_policy_write_emby_refuses_is_an_error_and_an_account_without_one_is_refused() {
    let refused = written(vec![Answer::reply(400, "")]);
    assert!(reader(&refused).suspend(MEMBER).await.is_err());
    let bare = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(
            200,
            r#"{"Id":"4f53cda18c2baa0c0354bb5f9a3ecbe5","Policy":[]}"#,
        ),
    ]);
    assert!(matches!(
        reader(&bare).suspend(MEMBER).await,
        Err(Failure::Refused { .. })
    ));
    let silent = Fake::silent();
    assert!(matches!(
        reader(&silent).suspend("../Users").await,
        Err(Failure::Refused { .. })
    ));
    assert!(silent.requests().is_empty());
}
