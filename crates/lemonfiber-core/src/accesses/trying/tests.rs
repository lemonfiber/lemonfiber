use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::scratch::Scratch;

use super::asked_for;
use crate::accesses::{on_record, Accesses, Answered, OnRecord, Tried};
use crate::app::{dispatch, Command, Ctx, Diagnosing};
use crate::config::paths::{ACCESSES, INVITATIONS};
use crate::doctor::{Category, Narrowing};
use crate::household::run::household;
use crate::instant::Instant;
use crate::model::WayIn;
use crate::ports::service::{Member, Opening, Untried};
use crate::test_support::{a_context, blocking, media};

const fn at(seconds: u64) -> Instant {
    Instant::from_seconds(seconds)
}

/// Account `id`, of which the media server does not say whether it has a password, last used
/// at `used`.
fn somebody(id: &str, used: u64) -> Member {
    let mut member = media::member(id, &format!("somebody-{id}"), true);
    member.tells_password = false;
    member.last_seen = Some(at(used));
    member.last_signed_in = Some(at(used));
    member
}

/// A machine whose media server holds `before`, and `after` once it was asked again, and
/// answers a try with `opening`.
fn machine(tag: &str, before: &[Member], after: &[Member], opening: Answer) -> (Ctx, Arc<Fake>) {
    let scratch = Scratch::named(&format!("trying-{tag}"));
    let _ = std::fs::create_dir_all(&scratch);
    let http = Fake::by_path_in_turn(vec![
        (
            media::identity("household"),
            vec![media::answered(&before), media::answered(&after)],
        ),
        (
            media::identity("passwords_changed"),
            vec![media::changed(&[])],
        ),
        (media::identity("opens_without_password"), vec![opening]),
    ]);
    let env = scratch.join(".env");
    let mut ctx = a_context()
        .holding(scratch)
        .engine(Arc::new(media::running()))
        .build()
        .with_http(http.clone());
    ctx.settings.env_file = Some(env);
    media::moved_in(&ctx);
    (ctx, http)
}

const fn asked(narrowing: Narrowing, by_hand: bool) -> Diagnosing {
    Diagnosing {
        narrowing,
        disruptive: false,
        by_hand,
        accept: None,
    }
}

/// Who was tried without a password.
fn tried(http: &Fake) -> Vec<String> {
    media::asked_about(&http.requests(), "opens_without_password")
}

/// The try on record of account `id`.
fn kept(ctx: &Ctx, id: &str) -> Option<Tried> {
    on_record(ctx)
        .of(id)
        .and_then(|access| access.tried.clone())
}

/// How the household listing says the one account there is got in to, and when that was tried.
async fn listed(ctx: &Ctx) -> Option<(WayIn, Instant)> {
    let report = household(ctx, None).await.ok()?;
    let entry = report.members.into_iter().next()?.entry;
    Some((entry.way_in?, entry.tried_at?))
}

/// A try that opens is kept with what the server said of the account's use before it, and what
/// it said right after, so the try is never taken for its person.
#[tokio::test]
async fn a_try_that_opens_is_kept_with_what_was_said_before_and_after() {
    let answer = media::answered(&Opening::Opens);
    let (ctx, http) = machine("opens", &[somebody("1", 10)], &[somebody("1", 99)], answer);

    asked_for(&ctx, &asked(Narrowing::Suite, true)).await;

    assert_eq!(tried(&http), ["1"]);
    assert_eq!(
        kept(&ctx, "1"),
        Some(Tried {
            at: ctx.stamp(),
            answered: Answered::Opens,
            because: None,
            signed_in_before: Some(at(10)),
            active_before: Some(at(10)),
            left: Some(at(99)),
        })
    );
}

/// What a try came to is kept as it was told, with why where it told nothing.
#[tokio::test]
async fn what_a_try_came_to_is_kept_with_why_it_told_nothing() {
    let locked = Opening::Untried {
        because: Untried::Locked,
    };
    for (tag, answer, answered, why) in [
        (
            "asks",
            media::answered(&Opening::Asks),
            Answered::Asks,
            false,
        ),
        ("locked", media::answered(&locked), Answered::Untried, true),
        ("refusing", media::refusing(), Answered::Untried, true),
    ] {
        let accounts = [somebody("1", 10)];
        let (ctx, _) = machine(tag, &accounts, &accounts, answer);

        asked_for(&ctx, &asked(Narrowing::Suite, true)).await;

        let kept = kept(&ctx, "1");
        assert_eq!(
            kept.as_ref().map(|one| one.answered),
            Some(answered),
            "{tag}"
        );
        let said = kept.and_then(|one| one.because);
        assert_eq!(said.is_some(), why, "{tag}: {said:?}");
    }
}

/// Only a run somebody started tries anybody, only where it reaches the finding, and never a
/// rehearsal.
#[tokio::test]
async fn only_a_run_somebody_started_tries_anybody() {
    let named = |name: &str| Narrowing::Check(name.to_owned());
    for (tag, narrowing, by_hand, dry_run, tries) in [
        ("suite", Narrowing::Suite, true, false, true),
        (
            "family",
            Narrowing::Category(Category::Services),
            true,
            false,
            true,
        ),
        (
            "named",
            named("services.open-accounts.1"),
            true,
            false,
            true,
        ),
        ("read", Narrowing::Suite, false, false, false),
        ("rehearsed", Narrowing::Suite, true, true, false),
        (
            "elsewhere",
            Narrowing::Category(Category::Storage),
            true,
            false,
            false,
        ),
        ("other", named("services.fence"), true, false, false),
    ] {
        let accounts = [somebody("1", 10)];
        let answer = media::answered(&Opening::Asks);
        let (mut ctx, http) = machine(tag, &accounts, &accounts, answer);
        ctx.dry_run = dry_run;

        let named = asked_for(&ctx, &asked(narrowing, by_hand)).await;

        assert_eq!(!tried(&http).is_empty(), tries, "{tag}");
        assert_eq!(named == ["somebody-1"], tries, "{tag}");
    }
}

/// An account the server tells of, one that is switched off, one whose invitation is still open
/// and one tried within the hour are left alone.
#[tokio::test]
async fn nobody_is_tried_who_need_not_or_may_not_be() {
    let mut told = somebody("told", 10);
    told.tells_password = true;
    let mut off = somebody("off", 10);
    off.access.disabled = true;
    let accounts = [told, off, somebody("out", 10), somebody("1", 10)];
    let answer = media::answered(&Opening::Asks);
    let (ctx, http) = machine("due", &accounts, &accounts, answer);
    let offer = serde_json::json!({"out": {
        "offered": ctx.hours_ago(1), "lapses": ctx.hours_ago(-47),
    }});
    let offers = ctx
        .settings
        .env_file
        .as_ref()
        .map(|env| env.with_file_name(INVITATIONS));
    assert!(offers.is_some_and(|at| std::fs::write(at, media::on_offer(&offer)).is_ok()));

    asked_for(&ctx, &asked(Narrowing::Suite, true)).await;
    asked_for(&ctx, &asked(Narrowing::Suite, true)).await;

    assert_eq!(tried(&http), ["1"], "once, though asked for twice");
}

/// Where a record cannot be read, or a try could not be put on record, nobody is tried.
#[tokio::test]
async fn nobody_is_tried_where_the_record_cannot_be_read_or_written() {
    for name in [ACCESSES, INVITATIONS] {
        let accounts = [somebody("1", 10)];
        let answer = media::answered(&Opening::Opens);
        let (ctx, http) = machine(&format!("unread-{name}"), &accounts, &accounts, answer);
        let at = ctx
            .settings
            .env_file
            .as_ref()
            .map(|env| env.with_file_name(name));
        assert!(at.is_some_and(|at| std::fs::write(at, "not a record").is_ok()));

        asked_for(&ctx, &asked(Narrowing::Suite, true)).await;

        assert!(tried(&http).is_empty(), "{name}");
    }
}

/// A try from more than an hour ago is due again, and its answer replaced. The mark it left at
/// the media server is still nobody's use of the account.
#[tokio::test]
async fn an_account_is_tried_again_after_an_hour() {
    let accounts = [somebody("1", 10)];
    let answer = media::answered(&Opening::Asks);
    let (ctx, http) = machine("again", &accounts, &accounts, answer);
    let mut held = Accesses::default();
    held.accounts.entry("1".to_owned()).or_default().tried = Some(Tried {
        at: ctx.hours_ago(2),
        answered: Answered::Opens,
        because: None,
        signed_in_before: Some(at(3)),
        active_before: Some(at(4)),
        left: Some(at(10)),
    });
    crate::app::record::keep_beside(&ctx, ACCESSES, &held);
    assert!(matches!(on_record(&ctx), OnRecord::Read(_)));

    asked_for(&ctx, &asked(Narrowing::Suite, true)).await;

    assert_eq!(tried(&http), ["1"]);
    assert_eq!(
        kept(&ctx, "1").map(|one| one.answered),
        Some(Answered::Asks)
    );
}

/// Where the answer has to be one document, that accounts are tried is said beside it.
#[tokio::test]
async fn that_accounts_are_tried_is_said_beside_an_answer_that_is_one_document() {
    let accounts = [somebody("1", 10)];
    let answer = media::answered(&Opening::Asks);
    let (ctx, http) = machine("beside", &accounts, &accounts, answer);
    let (narrated, aside) = (Arc::new(Heard::default()), Arc::new(Heard::default()));
    let ctx = ctx
        .with_narrator(narrated.clone())
        .with_aside(aside.clone());
    let asked = asked(
        Narrowing::Check("services.open-accounts.1".to_owned()),
        true,
    );

    let told = dispatch(Command::Doctor(asked), &ctx).await;

    assert!(told.is_ok(), "{told:?}");
    assert_eq!(tried(&http), ["1"]);
    let said = aside.said();
    assert!(
        said.iter().any(
            |line| line.contains("each account is tried once without one")
                && line.contains("counts at the media server as a sign-in")
        ),
        "{said:?}"
    );
    assert!(narrated.said().is_empty(), "{:?}", narrated.said());
}

/// The household listing says what the newest try came to and when that was, and tries nobody
/// itself.
#[tokio::test]
async fn the_listing_says_the_newest_try_with_its_time_and_tries_nobody() {
    let accounts = [somebody("1", 10)];
    let answer = media::answered(&Opening::Asks);
    let (ctx, http) = machine("listed", &accounts, &accounts, answer);
    let mut held = Accesses::default();
    held.accounts.entry("1".to_owned()).or_default().tried = Some(Tried {
        at: ctx.hours_ago(2),
        answered: Answered::Opens,
        because: None,
        signed_in_before: Some(at(3)),
        active_before: Some(at(4)),
        left: Some(at(10)),
    });
    crate::app::record::keep_beside(&ctx, ACCESSES, &held);

    let before = listed(&ctx).await;
    assert!(tried(&http).is_empty(), "tried by the listing");
    asked_for(&ctx, &asked(Narrowing::Suite, true)).await;
    let after = listed(&ctx).await;

    assert_eq!(before, Some((WayIn::Open, ctx.hours_ago(2))));
    assert_eq!(after, Some((WayIn::Password, ctx.stamp())));
    assert_eq!(tried(&http), ["1"], "once, by the doctor");
}

/// Nobody is tried whose account a service outside the stack holds.
#[tokio::test]
async fn nobody_is_tried_whose_account_is_held_outside_the_stack() {
    let accounts = [somebody("1", 10)];
    let answer = media::answered(&Opening::Opens);
    let (ctx, http) = machine("outside", &accounts, &accounts, answer);
    media::held_at(&ctx, "accounts.example");

    asked_for(&ctx, &asked(Narrowing::Suite, true)).await;

    assert!(tried(&http).is_empty());
}

/// Nobody is tried where the try could not be put on record first.
#[tokio::test]
async fn nobody_is_tried_where_it_cannot_be_put_on_record() {
    let accounts = [somebody("1", 10), somebody("2", 10)];
    let answer = media::answered(&Opening::Asks);
    let (ctx, http) = machine("unrecorded", &accounts, &accounts, answer);
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let _ = blocking(&env.with_file_name(ACCESSES));

    asked_for(&ctx, &asked(Narrowing::Suite, true)).await;

    assert!(tried(&http).is_empty());
}

/// A try the media server never answers is given up on, and says so.
#[tokio::test(start_paused = true)]
async fn a_try_nobody_answers_is_given_up_on() {
    let accounts = [somebody("1", 10)];
    let (ctx, _) = machine("hanging", &accounts, &accounts, Answer::Hanging);

    asked_for(&ctx, &asked(Narrowing::Suite, true)).await;

    let kept = kept(&ctx, "1");
    assert!(
        kept.as_ref().is_some_and(|one| {
            one.answered == Answered::Untried
                && one
                    .because
                    .as_deref()
                    .is_some_and(|why| why.contains("in time"))
        }),
        "{kept:?}"
    );
}

/// Without a media server there is nobody to try.
#[tokio::test]
async fn nobody_is_tried_without_a_media_server() {
    let accounts = [somebody("1", 10)];
    let answer = media::answered(&Opening::Opens);
    let (mut ctx, http) = machine("serverless", &accounts, &accounts, answer);
    ctx.stack = crate::test_support::nowhere();

    asked_for(&ctx, &asked(Narrowing::Suite, true)).await;

    assert!(tried(&http).is_empty());
}
