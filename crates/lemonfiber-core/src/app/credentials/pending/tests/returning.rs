//! The password before the one held, tried once and put back.

use super::super::returned;
use super::*;
use crate::doctor::administrator::{Administrator, AdministratorCheck, OnRecord};
use crate::doctor::{Check, Verdict};
use crate::repair::Attempt;

/// What a sign-in the server takes answers.
fn signed() -> Answer {
    Answer::reply(200, r#"{"id":"admin","token":"granted"}"#)
}

/// A contracted media server whose administrator's password `held` replaced `earlier`, its
/// adapter answering each sign-in in turn.
fn replaced_one(name: &str, signs_in: Vec<Answer>) -> (Ctx, MediaServer, PathBuf, Arc<Fake>) {
    let (ctx, server, project, asked) = left_part_way(name, Some("earlier"), signs_in);
    forgotten(&ctx, &server.setting);
    let _ = record_secret(&ctx, &server.setting, "held", OPERATION);
    (ctx, server, project, asked)
}

/// How often the server was asked to sign its administrator in.
fn tries(asked: &Fake) -> usize {
    asked
        .requests()
        .iter()
        .filter(|one| one.url.ends_with("identity.source/v1/whoever"))
        .count()
}

/// **The password before this one is asked about once, and is in force again where the
/// server takes it**, with its adapter handed it.
#[tokio::test]
async fn the_earlier_password_is_tried_once_and_held_again_where_the_server_takes_it() {
    let (ctx, server, project, asked) = replaced_one("pending-returned", vec![signed()]);

    assert_eq!(returned(&ctx, &server).await, Ok(()));

    assert_eq!(
        recorded_secret(&ctx, &server.setting).as_deref(),
        Some("earlier")
    );
    assert_eq!(tries(&asked), 1);
    let upstream = service_config_dir(&project, MEDIA_ADAPTER).join(UPSTREAM_FILE);
    let handed: BTreeMap<String, String> = std::fs::read(upstream)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    assert_eq!(
        handed.get(UPSTREAM_PASSWORD).map(String::as_str),
        Some("earlier")
    );
}

/// **A server that locked the account is waited out and asked once more**, so the right
/// password is not taken for a wrong one.
#[tokio::test(start_paused = true)]
async fn a_server_that_does_not_say_is_asked_once_more_after_a_while() {
    let unsaid = crate::test_support::media::refused(lemonfiber_contract::wire::Kind::Unavailable);
    let (ctx, server, _, asked) = replaced_one("returned-locked", vec![unsaid, signed()]);
    let began = tokio::time::Instant::now();

    assert_eq!(returned(&ctx, &server).await, Ok(()));

    assert!(began.elapsed() >= std::time::Duration::from_secs(60));
    assert_eq!(tries(&asked), 2);
    assert_eq!(
        recorded_secret(&ctx, &server.setting).as_deref(),
        Some("earlier")
    );
}

/// A server that takes neither, or goes on not saying, leaves the one held.
#[tokio::test(start_paused = true)]
async fn an_earlier_password_the_server_does_not_take_changes_nothing() {
    let unsaid =
        || crate::test_support::media::refused(lemonfiber_contract::wire::Kind::Unavailable);
    for (name, answer, said, asks) in [
        ("returned-neither", Answer::reply(200, "null"), "either", 1),
        ("returned-unsaid", unsaid(), "did not say", 2),
    ] {
        let (ctx, server, _, asked) = replaced_one(name, vec![answer]);

        let came = returned(&ctx, &server).await;

        assert!(
            came.as_ref()
                .is_err_and(|why| why.contains(said) && why.contains("nothing was changed")),
            "{name}: {came:?}"
        );
        assert_eq!(
            recorded_secret(&ctx, &server.setting).as_deref(),
            Some("held"),
            "{name}"
        );
        assert_eq!(tries(&asked), asks, "{name}");
    }
}

/// Where the password held replaced none, there is none to try and nobody is asked.
#[tokio::test]
async fn without_an_earlier_password_nobody_is_asked() {
    let (ctx, server, _, asked) = left_part_way("returned-none", Some("held"), Vec::new());
    forgotten(&ctx, &server.setting);

    let came = returned(&ctx, &server).await;

    assert!(came.is_err_and(|why| why.contains("no earlier password")));
    assert_eq!(tries(&asked), 0);
}

/// **The doctor offers that where the server refuses the password held, and carries it
/// out**, and offers nothing where nothing was found wrong.
#[tokio::test]
async fn the_doctor_offers_the_earlier_password_and_puts_it_back() {
    let (ctx, server, _, _) = replaced_one("returned-repaired", vec![signed()]);
    let setting = server.setting.clone();
    let check = AdministratorCheck::new(Some(Administrator {
        id: "jellyfin".to_owned(),
        name: "Jellyfin".to_owned(),
        setting: setting.clone(),
        on_record: OnRecord::Neither,
        asked: None,
        ctx: ctx.clone(),
        earlier: Some(server),
    }));

    let found = check.run().await;

    let said = format!("{found:?}");
    assert!(said.contains("lemonfiber doctor --fix"), "{said}");
    assert!(
        matches!(found.as_slice(), [one] if matches!(&one.verdict, Verdict::Fail(raised)
            if raised.state.mendable())),
        "{said}"
    );
    let Some(mender) = check.mender() else {
        unreachable!("the check mends");
    };
    assert!(mender.repairs(&[]).is_empty());
    let offered = mender.repairs(&found);
    let [repair] = offered.as_slice() else {
        unreachable!("one repair is offered: {offered:?}");
    };
    assert_eq!(repair.check, "credentials.jellyfin");
    assert_eq!(mender.writes_to(repair), vec![setting.clone()]);
    assert_eq!(mender.mend(repair).await, Attempt::carried());
    assert_eq!(recorded_secret(&ctx, &setting).as_deref(), Some("earlier"));
}
