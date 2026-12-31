use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};

use super::super::left_behind;
use super::super::tests::{asked, at, kept, machine, ours, told, who, ID};
use super::resumed;
use crate::app::targets::connected::{recorded, Account, Connected, Reach};
use crate::app::{Ctx, Leaving, Owning};
use crate::config::paths::CONNECTED;
use crate::error::codes::connect as codes;
use crate::model::{ConnectionReport, ConnectionStanding};
use crate::ports::digest::sha256;
use crate::test_support::adapted::{answered, taken, unavailable};
use crate::test_support::guards::Serving;
use crate::test_support::media;
use crate::test_support::requests::intake;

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
        (intake("initialized"), answered(&false)),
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
    connected.reach = Reach::Open;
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

/// `ctx`, its media servers and its request service answering over `http` from now on, beside a
/// request gate and a decline service that hold nothing.
fn answered_by(ctx: Ctx, http: &Arc<Fake>) -> Ctx {
    let beside = Arc::clone(http) as Arc<dyn crate::ports::http::Http>;
    let guards = Serving::beside(beside).gate(&Arc::default());
    ctx.with_http(guards.decline(&Arc::default()).transport())
}

fn leaving(remove: &[&str], forget: bool, agreement: Option<&str>) -> Owning {
    Owning::Disconnect(Leaving {
        remove: remove.iter().map(|&name| name.to_owned()).collect(),
        forget,
        agreement: agreement.map(str::to_owned),
        agree_start_over: false,
    })
}

/// The offer to leave the server that answers as `there`, and leaving under it, the one
/// lemonfiber runs answering over `http` after that.
async fn agreed_of(
    (ctx, http): (&Ctx, &Fake),
    there: Answer,
    remove: &[&str],
    forget: bool,
) -> Option<ConnectionReport> {
    let offered = told(ctx, &leaving(remove, forget, None)).await.ok()?;
    assert_eq!(offered.standing, ConnectionStanding::Leaving);
    let name = offered.agreement?;
    http.from_now(at("who"), vec![there, ours()]);
    told(ctx, &leaving(remove, forget, Some(&name))).await.ok()
}

/// [`agreed_of`], the connected server answering.
async fn agreed(
    (ctx, http): (&Ctx, &Fake),
    remove: &[&str],
    forget: bool,
) -> Option<ConnectionReport> {
    agreed_of((ctx, http), who(ID, true), remove, forget).await
}

/// What `http` was asked to revoke, remove and leave, in turn, up to the last of the leaving.
fn acted(http: &Fake) -> Vec<String> {
    let sent = http.requests();
    let last = sent.iter().rposition(|one| one.url.ends_with(at("leave")));
    let whole = sent.len();
    sent.into_iter()
        .take(last.map_or(whole, |last| last + 1))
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

    let report = agreed((&ctx, &http), &["bo"], false).await;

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

    let report = agreed((&ctx, &http), &["bo"], false).await;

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
    again.from_now(at("who"), vec![who(ID, true), ours()]);
    let ctx = answered_by(ctx, &again);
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
    assert!(agreed((&ctx, &refusing), &[], false).await.is_some());
    let another = serving(who("another", true), &[]);
    let ctx = answered_by(ctx, &another);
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
        let http = serving(answer.clone(), &[]);
        let ctx = connected(tag, &http);
        assert_eq!(
            told(&ctx, &leaving(&[], false, None)).await.err(),
            Some(codes::NOT_ANSWERING_TO_LEAVE),
            "{tag}"
        );

        let report = agreed_of((&ctx, &http), answer, &["bo"], true).await;

        let left: Vec<String> = report
            .and_then(|one| one.leaving)
            .map(|one| one.left.into_iter().map(|one| one.what).collect())
            .unwrap_or_default();
        assert_eq!(left, ["lemonfiber-a1b2c3", "gate-a1b2c3"], "{tag}");
        assert!(asked(&http, "leave").is_empty(), "{tag}");
        assert!(!http.asked_for(media::identity("withdraw")), "{tag}");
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

    let report = agreed((&ctx, &http), &["carol"], false).await;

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
            connected.minting = ["lost-a1b2c3"; 2].map(str::to_owned).to_vec();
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
    assert_eq!(named(offered), ["dee", "lost-a1b2c3"]);
    let report = agreed((&ctx, &http), &[], false).await;
    assert_eq!(named(report), ["dee", "lost-a1b2c3"]);
    assert!(!kept(&ctx));
}

#[tokio::test(start_paused = true)]
async fn a_leave_that_cannot_be_finished_ends_where_it_is_to_be_forgotten() {
    let http = serving(who(ID, true), &[media::serve("revoke"), at("leave")]);
    let ctx = connected("stuck", &http);
    assert!(agreed((&ctx, &http), &[], false).await.is_some());
    assert!(kept(&ctx));

    http.from_now(at("who"), vec![who(ID, true)]);
    let report = agreed((&ctx, &http), &[], true).await;

    let left = report.and_then(|one| one.leaving).map(|one| one.left.len());
    assert_eq!(left, Some(1));
    assert!(asked(&http, "leave").is_empty(), "its account goes last");
    assert!(!kept(&ctx));
}

/// Cut off once its own account was asked to go, lemonfiber can sign in there no more, and the
/// next run ends the connection all the same.
#[tokio::test(start_paused = true)]
async fn a_leave_cut_off_after_its_own_account_went_is_finished_by_the_next_run() {
    let http = serving(who(ID, true), &[]);
    let ctx = connected("own-gone", &http);
    http.from_now(at("leave"), vec![Answer::went_quiet("no answer")]);
    assert!(agreed((&ctx, &http), &[], false).await.is_some());
    assert!(kept(&ctx));

    let after = serving(who(ID, true), &[]);
    after.from_now(at("leave"), vec![Answer::reply(401, "")]);
    after.from_now(at("who"), vec![who(ID, true), ours()]);
    let ctx = answered_by(ctx, &after);

    assert_eq!(resumed(&ctx).await.map_err(|why| why.code), Ok(()));
    assert!(!kept(&ctx));
}

/// Refused outright the first time, its own account is there still, and stays named.
#[tokio::test(start_paused = true)]
async fn an_account_that_could_not_sign_in_to_go_is_not_taken_for_gone() {
    let http = serving(who(ID, true), &[]);
    let ctx = connected("own-refused", &http);
    http.from_now(at("leave"), vec![Answer::reply(401, "")]);
    assert!(agreed((&ctx, &http), &[], false).await.is_some());

    http.from_now(at("who"), vec![who(ID, true)]);
    let refused = resumed(&ctx).await.err();

    let named = refused.map(|why| (why.code, why.meaning.contains("lemonfiber-a1b2c3")));
    assert_eq!(named, Some((codes::THERE_STILL, true)));
    assert!(kept(&ctx));
}

#[tokio::test(start_paused = true)]
async fn what_stays_there_after_an_uninstall_is_named() {
    let http = serving(who(ID, true), &[]);
    let ctx = connected("behind", &http);
    let named = left_behind(&ctx).map(|one| one.what).unwrap_or_default();
    for one in [
        "Living room",
        "lemonfiber-a1b2c3",
        "gate-a1b2c3",
        "ana",
        "bo",
    ] {
        assert!(named.contains(one), "{one}: {named}");
    }

    let at = crate::app::targets::beside_env(&ctx, CONNECTED).unwrap_or_default();
    assert!(std::fs::write(&at, "not a record").is_ok());
    assert!(left_behind(&ctx).is_some_and(|one| one.what.contains("can't be read")));
    assert!(std::fs::write(&at, "null").is_ok());
    assert_eq!(left_behind(&ctx), None);
}

/// What is left half done is said as that, with what is there still, and the same command
/// finishes it.
#[tokio::test(start_paused = true)]
async fn a_half_finished_leave_is_said_and_disconnecting_again_finishes_it() {
    let http = serving(who(ID, true), &[media::serve("revoke")]);
    let ctx = connected("half", &http);
    let first = agreed((&ctx, &http), &["bo"], false).await;
    assert_eq!(
        first.map(|one| one.standing),
        Some(ConnectionStanding::HalfLeft)
    );
    let read = told(&ctx, &Owning::Read).await.ok();
    let keys = read.as_ref().and_then(|one| one.leaving.as_ref());
    assert_eq!(
        read.as_ref().map(|one| one.standing),
        Some(ConnectionStanding::HalfLeft)
    );
    assert_eq!(keys.map(|one| one.keys.len()), Some(1));

    let again = serving(who(ID, true), &[]);
    let ctx = answered_by(ctx, &again);
    again.from_now(at("who"), vec![who(ID, true)]);
    let asked = told(&ctx, &leaving(&[], false, None)).await.ok();
    let offer = asked.and_then(|one| one.agreement);
    assert!(offer.is_some() && acted(&again).is_empty());
    again.from_now(at("who"), vec![who(ID, true), ours()]);
    let ended = told(&ctx, &leaving(&[], false, offer.as_deref())).await;

    assert_eq!(ended.map(|one| one.standing), Ok(ConnectionStanding::None));
    assert!(!kept(&ctx));
}

/// Once the server is being left nothing is made there, and what was made just before is named
/// and keeps lemonfiber's own account.
#[tokio::test(start_paused = true)]
async fn a_key_made_while_leaving_keeps_the_account_and_is_named() {
    let http = serving(who(ID, true), &[]);
    let ctx = connected("meanwhile", &http);
    let before = recorded(&ctx).ok().flatten();
    let before = before.unwrap_or_else(|| unreachable!("it is connected"));
    let changed = crate::app::record::changed::<Option<Connected>>(&ctx, CONNECTED, &mut |kept| {
        if let Some(connected) = kept {
            connected.people.push(Account {
                name: "carol".to_owned(),
                id: "9".to_owned(),
            });
            let late = connected.keys.first().cloned();
            connected.keys.extend(late.map(|mut key| {
                key.app = "late-a1b2c3".to_owned();
                key
            }));
        }
    });
    assert!(changed.is_ok());

    let since = super::super::taking_out::made_since(&ctx, &before, &[]);

    let named: Vec<String> = since
        .map(|since| since.into_iter().map(|one| one.what).collect())
        .unwrap_or_default();
    assert!(named.contains(&"late-a1b2c3".to_owned()), "{named:?}");
    assert!(named.contains(&"carol".to_owned()), "{named:?}");
}

/// Where the server is silent nobody is written down to be removed, since the offer said that
/// everybody stays.
#[tokio::test(start_paused = true)]
async fn forgetting_a_silent_server_writes_nobody_down_to_be_removed() {
    let http = serving(Answer::unreached("refused"), &[]);
    let ctx = connected("forgotten", &http);
    let offer = told(&ctx, &leaving(&["bo"], true, None)).await.ok();
    let offer = offer.and_then(|one| one.agreement);
    let silent = Answer::unreached("refused");
    let asks = usize::try_from(crate::patience::RESTART.asks).unwrap_or_default();
    http.from_now(at("who"), vec![silent; asks + 1]);

    let left = told(&ctx, &leaving(&["bo"], true, offer.as_deref())).await;

    assert_eq!(left.err(), Some(codes::OURS_NOT_BACK));
    let going = recorded(&ctx).ok().flatten().and_then(|one| one.leaving);
    assert_eq!(going, Some(Vec::new()));
}
