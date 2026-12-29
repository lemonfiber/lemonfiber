use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};

use super::super::tests::{asked, at, kept, machine, told, who, ID};
use super::resumed;
use crate::app::targets::connected::{recorded, Account, Connected};
use crate::app::{Ctx, Leaving, Owning};
use crate::config::paths::CONNECTED;
use crate::error::codes::connect as codes;
use crate::model::{ConnectionReport, ConnectionStanding};
use crate::ports::digest::sha256;
use crate::test_support::adapted::{answered, taken, unavailable};
use crate::test_support::media;

const OUR_KEY: &str = "0123456789abcdef0123456789abcdef";

const THEIR_KEY: &str = "fedcba9876543210fedcba9876543210";

/// The connected server answering as `who`, holding a key of theirs beside lemonfiber's
/// under one name, and taking every act but those in `refusing`.
fn serving(who: Answer, refusing: &[&'static str]) -> Arc<Fake> {
    let act = |path: &'static str| {
        let answer = if refusing.contains(&path) {
            unavailable()
        } else {
            taken()
        };
        (path, answer)
    };
    Fake::by_path(vec![
        (at("who"), who),
        (
            media::serve("filed_as"),
            answered(&[OUR_KEY.to_owned(), THEIR_KEY.to_owned()]),
        ),
        (
            media::identity("household"),
            answered(&[
                media::member("7", "ana", false),
                media::member("8", "bo", false),
            ]),
        ),
        act(media::serve("revoke")),
        act(media::identity("withdraw")),
        act(at("leave")),
    ])
}

/// The machine `name`, connected with an account of lemonfiber's own, one key and the
/// accounts of ana and bo.
fn connected(name: &str, http: &Arc<Fake>) -> Ctx {
    let ctx = machine(
        &format!("leaving-{name}"),
        http,
        &crate::test_support::egress::ran(),
    );
    let person = |name: &str, id: &str| Account {
        name: name.to_owned(),
        id: id.to_owned(),
    };
    let service = super::Candidate::here(&ctx)
        .map(|one| one.server.id().to_owned())
        .unwrap_or_default();
    let record = format!(
        r#"{{"service":"{service}","mark":"a1b2c3",
            "server":{{"id":"{ID}","name":"Living room","version":"10.11.11"}},
            "address":"http://192.168.1.20:8096",
            "line":{{"address":"http://192.168.1.20:8096","port":8096,"tls_port":8920}}}}"#
    );
    let mut connected: Connected =
        serde_json::from_str(&record).unwrap_or_else(|why| unreachable!("{why}"));
    connected.account = Some(person("lemonfiber-a1b2c3", "ours"));
    connected.people = vec![person("ana", "7"), person("bo", "8")];
    connected.keys = serde_json::from_value(serde_json::json!([
        { "app": "gate-a1b2c3", "sha256": sha256(OUR_KEY) }
    ]))
    .unwrap_or_default();
    let written = serde_json::to_string(&connected).unwrap_or_default();
    let path = crate::app::targets::beside_env(&ctx, CONNECTED).unwrap_or_default();
    assert!(std::fs::write(path, written).is_ok());
    ctx
}

fn leaving(remove: &[&str], forget: bool, agreement: Option<&str>) -> Owning {
    Owning::Disconnect(Leaving {
        remove: remove.iter().map(|&name| name.to_owned()).collect(),
        forget,
        agreement: agreement.map(str::to_owned),
    })
}

/// The offer to leave, and leaving under it.
async fn agreed(ctx: &Ctx, remove: &[&str], forget: bool) -> Option<ConnectionReport> {
    let offered = told(ctx, &leaving(remove, forget, None)).await.ok()?;
    assert_eq!(offered.standing, ConnectionStanding::Leaving);
    let name = offered.agreement?;
    told(ctx, &leaving(remove, forget, Some(&name))).await.ok()
}

/// What `http` was asked to revoke, remove and leave, in turn.
fn acted(http: &Fake) -> Vec<String> {
    http.requests()
        .into_iter()
        .filter_map(|one| {
            let act = one.url.rsplit('/').next()?.to_owned();
            ["revoke", "withdraw", "leave"]
                .contains(&act.as_str())
                .then(|| format!("{act} {}", one.body.unwrap_or_default()))
        })
        .collect()
}

#[tokio::test(start_paused = true)]
async fn what_goes_and_who_stays_is_listed_before_anything_is_taken_out() {
    let http = serving(who(ID, true), &[]);
    let ctx = connected("offer", &http);

    let offered = told(&ctx, &leaving(&["Bo"], false, None)).await;

    let leaving_it = offered.ok().and_then(|one| one.leaving);
    assert_eq!(
        leaving_it.map(|one| {
            let people: Vec<(String, bool)> = one
                .people
                .into_iter()
                .map(|person| (person.name, person.stays))
                .collect();
            (one.account, one.keys, people, one.forgets)
        }),
        Some((
            Some("lemonfiber-a1b2c3".to_owned()),
            vec!["gate-a1b2c3".to_owned()],
            vec![("ana".to_owned(), true), ("bo".to_owned(), false)],
            false
        ))
    );
    assert_eq!(
        told(&ctx, &leaving(&[], false, Some("another")))
            .await
            .err(),
        Some(codes::CONNECTION_OFFER_MOVED)
    );
    assert_eq!(
        told(&ctx, &leaving(&["carol"], false, None)).await.err(),
        Some(codes::NOT_MADE_FOR)
    );
    assert!(acted(&http).is_empty() && kept(&ctx));
}

#[tokio::test(start_paused = true)]
async fn only_what_lemonfiber_made_is_taken_out_and_its_own_account_goes_last() {
    let http = serving(who(ID, true), &[]);
    let ctx = connected("taken", &http);

    let report = agreed(&ctx, &["bo"], false).await;

    assert_eq!(
        report.map(|one| (one.standing, one.leaving.map(|one| one.left.len()))),
        Some((ConnectionStanding::None, Some(0)))
    );
    assert_eq!(
        acted(&http),
        [
            r#"withdraw {"id":"8"}"#.to_owned(),
            format!(r#"revoke {{"key":"{OUR_KEY}"}}"#),
            r#"leave {"id":"ours"}"#.to_owned(),
        ]
    );
    assert!(!kept(&ctx));
}

#[tokio::test(start_paused = true)]
async fn what_could_not_be_taken_out_is_named_and_the_next_run_finishes_it() {
    let http = serving(who(ID, true), &[media::serve("revoke")]);
    let ctx = connected("cut-off", &http);

    let report = agreed(&ctx, &["bo"], false).await;

    let left = report.and_then(|one| one.leaving).map(|one| {
        one.left
            .into_iter()
            .map(|one| one.what)
            .collect::<Vec<String>>()
    });
    assert_eq!(left, Some(vec!["gate-a1b2c3".to_owned()]));
    assert!(asked(&http, "leave").is_empty(), "its account goes last");
    let begun = recorded(&ctx).ok().flatten().and_then(|one| one.leaving);
    assert_eq!(begun, Some(vec!["8".to_owned()]));

    let again = serving(who(ID, true), &[]);
    let ctx = ctx.with_http(Arc::clone(&again) as Arc<dyn crate::ports::http::Http>);
    assert_eq!(resumed(&ctx).await.map_err(|why| why.code), Ok(()));

    assert_eq!(asked(&again, "leave").len(), 1);
    assert!(!kept(&ctx));
}

#[tokio::test(start_paused = true)]
async fn nothing_is_resumed_that_nobody_agreed_to_and_nothing_at_another_server() {
    let http = serving(who(ID, true), &[]);
    let ctx = connected("unasked", &http);
    assert!(resumed(&ctx).await.is_ok());
    assert!(acted(&http).is_empty() && kept(&ctx));

    let refusing = serving(who(ID, true), &[media::serve("revoke")]);
    let ctx = connected("elsewhere", &refusing);
    assert!(agreed(&ctx, &[], false).await.is_some());
    let another = serving(who("another", true), &[]);
    let ctx = ctx.with_http(Arc::clone(&another) as Arc<dyn crate::ports::http::Http>);
    assert_eq!(
        resumed(&ctx).await.err().map(|why| why.code),
        Some(codes::NOT_ANSWERING_TO_LEAVE)
    );
    assert!(acted(&another).is_empty() && kept(&ctx));
}

#[tokio::test(start_paused = true)]
async fn a_server_that_does_not_answer_is_left_only_where_it_is_to_be_forgotten() {
    for (tag, answer) in [
        ("silent", Answer::unreached("refused")),
        ("another", who("another", true)),
    ] {
        let http = serving(answer, &[]);
        let ctx = connected(tag, &http);
        assert_eq!(
            told(&ctx, &leaving(&[], false, None)).await.err(),
            Some(codes::NOT_ANSWERING_TO_LEAVE),
            "{tag}"
        );

        let report = agreed(&ctx, &["bo"], true).await;

        let left: Vec<String> = report
            .and_then(|one| one.leaving)
            .map(|one| one.left.into_iter().map(|one| one.what).collect())
            .unwrap_or_default();
        assert_eq!(left, ["lemonfiber-a1b2c3", "gate-a1b2c3"], "{tag}");
        assert!(acted(&http).is_empty(), "{tag}: nothing is sent to it");
        assert!(!kept(&ctx), "{tag}");
    }
}

#[tokio::test(start_paused = true)]
async fn somebody_already_removed_there_is_no_obstacle() {
    let http = serving(who(ID, true), &[media::identity("withdraw")]);
    let ctx = connected("gone", &http);
    let changed = crate::app::record::changed::<Option<Connected>>(&ctx, CONNECTED, &mut |kept| {
        if let Some(connected) = kept {
            connected.people.push(Account {
                name: "carol".to_owned(),
                id: "9".to_owned(),
            });
        }
    });
    assert!(changed.is_ok());

    let report = agreed(&ctx, &["carol"], false).await;

    assert_eq!(
        report.map(|one| one.standing),
        Some(ConnectionStanding::None)
    );
    assert_eq!(
        acted(&http),
        [
            format!(r#"revoke {{"key":"{OUR_KEY}"}}"#),
            r#"leave {"id":"ours"}"#.to_owned(),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn what_was_begun_and_never_read_back_is_named_from_the_offer_on() {
    let http = serving(who(ID, true), &[]);
    let ctx = connected("begun", &http);
    let changed = crate::app::record::changed::<Option<Connected>>(&ctx, CONNECTED, &mut |kept| {
        if let Some(connected) = kept {
            connected.minting = vec!["lost-a1b2c3".to_owned()];
            connected.inviting = vec!["dee".to_owned()];
        }
    });
    assert!(changed.is_ok());
    let named = |report: Option<ConnectionReport>| -> Vec<String> {
        report
            .and_then(|one| one.leaving)
            .map(|one| one.left.into_iter().map(|one| one.what).collect())
            .unwrap_or_default()
    };

    let offered = told(&ctx, &leaving(&[], false, None)).await.ok();
    assert_eq!(named(offered), ["lost-a1b2c3", "dee"]);
    let report = agreed(&ctx, &[], false).await;
    assert_eq!(named(report), ["lost-a1b2c3", "dee"]);
    assert!(!kept(&ctx));
}

#[tokio::test(start_paused = true)]
async fn a_leave_that_cannot_be_finished_ends_where_it_is_to_be_forgotten() {
    let http = serving(who(ID, true), &[media::serve("revoke"), at("leave")]);
    let ctx = connected("stuck", &http);
    assert!(agreed(&ctx, &[], false).await.is_some());
    assert!(kept(&ctx));

    let report = agreed(&ctx, &[], true).await;

    let left = report.and_then(|one| one.leaving).map(|one| one.left.len());
    assert_eq!(left, Some(1));
    assert!(asked(&http, "leave").is_empty(), "its account goes last");
    assert!(!kept(&ctx));
}
