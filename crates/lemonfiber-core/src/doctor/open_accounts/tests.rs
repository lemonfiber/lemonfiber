use std::sync::Arc;

use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::scratch::Scratch;

use super::{CHECK, OpenAccountsCheck};
use crate::accesses::{Accesses, Answered, Chosen, Tried, Way};
use crate::app::Ctx;
use crate::config::paths::{ACCESSES, INVITATIONS};
use crate::doctor::{Category, Check as _, Finding, Verdict};
use crate::error::codes::open::TO_ANYBODY;
use crate::error::{Problem, Remedy};
use crate::invitation::{Offer, Offers};
use crate::ports::service::Member;
use crate::test_support::{a_context, media};

/// A machine whose media server holds `accounts`, or does not answer.
pub(in crate::doctor) fn machine(tag: &str, accounts: Option<&[Member]>) -> Ctx {
    let scratch = Scratch::named(&format!("open-accounts-{tag}"));
    let _ = std::fs::create_dir_all(&scratch);
    let household = accounts.map_or_else(media::refusing, |accounts| media::answered(&accounts));
    let http = Fake::by_path_in_turn(vec![
        (media::identity("household"), vec![household]),
        (
            media::identity("passwords_changed"),
            vec![media::changed(&[])],
        ),
    ]);
    let env = scratch.join(".env");
    let mut ctx = a_context()
        .holding(scratch)
        .engine(Arc::new(media::running()))
        .build()
        .with_http(http);
    ctx.settings.env_file = Some(env);
    media::moved_in(&ctx);
    ctx
}

/// Account `id`, of which the media server says it has a password where `says`, or does not say.
fn account(id: &str, says: Option<bool>) -> Member {
    let mut member = media::member(id, &format!("somebody-{id}"), says.unwrap_or(true));
    member.tells_password = says.is_some();
    member
}

async fn found(ctx: &Ctx) -> Vec<Finding> {
    OpenAccountsCheck::new(ctx.clone()).run().await
}

/// Each finding's name, and what the operator reads and is told to run.
pub(in crate::doctor) fn said(found: &[Finding]) -> Vec<(String, String)> {
    let words = |finding: &Finding| match &finding.verdict {
        Verdict::Warn(problem) | Verdict::Fail(problem) => format!("warn {problem:?}"),
        Verdict::Unverified { reason, remedy } => format!("unknown {reason} {remedy:?}"),
        Verdict::Pass { .. } => "pass".to_owned(),
        Verdict::Skipped { .. } => "skipped".to_owned(),
    };
    found
        .iter()
        .map(|finding| (finding.check.clone(), words(finding)))
        .collect()
}

/// An account that opens to anybody is named with what closes it: a reissue, or a password at
/// the media server for the one that administers it.
#[tokio::test]
async fn an_account_that_opens_to_anybody_is_named_with_what_closes_it() {
    let mut owner = account("2", Some(false));
    owner.access.administrator = true;
    let mut off = account("3", Some(false));
    off.access.disabled = true;
    let ctx = machine("open", Some(&[account("1", Some(false)), owner, off]));

    let said = said(&found(&ctx).await);

    let names: Vec<&str> = said.iter().map(|(check, _)| check.as_str()).collect();
    assert_eq!(
        names,
        ["services.open-accounts.1", "services.open-accounts.2"]
    );
    let [(_, member), (_, owner)] = said.as_slice() else {
        unreachable!("two accounts open to anybody")
    };
    assert!(member.contains("OPEN-1") && member.contains("lemonfiber reissue somebody-1"));
    assert!(owner.contains("OPEN-1") && owner.contains("at the media server"));
    assert!(!owner.contains("lemonfiber reissue"), "{owner}");
}

/// An account of which it is not known is said as that, never as closed, and one tried and
/// found to ask for a password is.
#[tokio::test]
async fn an_account_of_which_it_is_not_known_is_never_called_closed() {
    let ctx = machine(
        "unsure",
        Some(&[account("1", None), account("2", Some(true))]),
    );

    let before = said(&found(&ctx).await);
    assert!(
        matches!(before.as_slice(), [(check, words)] if check == CHECK
            && words.starts_with("unknown") && words.contains("somebody-1")
            && !words.contains("somebody-2")),
        "{before:?}"
    );

    let mut held = Accesses::default();
    held.accounts.entry("1".to_owned()).or_default().tried = Some(Tried {
        at: ctx.stamp(),
        answered: Answered::Asks,
        because: None,
        signed_in_before: None,
        active_before: None,
        left: None,
    });
    crate::app::record::keep_beside(&ctx, ACCESSES, &held);

    let after = said(&found(&ctx).await);
    assert_eq!(after, [(CHECK.to_owned(), "pass".to_owned())]);
}

/// An account with an invitation out is never tried, so where it is not known whether its person
/// chose a password the doctor does not send anybody to a try that would tell nothing.
#[tokio::test]
async fn an_invited_account_of_which_it_is_not_known_is_not_sent_to_a_try() {
    let ctx = machine("invited", Some(&[account("1", None)]));
    let offered = ctx.hours_ago(2);
    let offer = Offer {
        stage: crate::invitation::Stage::Ready,
        ..Offer::begun(offered)
    };
    crate::app::record::keep_beside(
        &ctx,
        INVITATIONS,
        &Offers::from_iter([("1".to_owned(), offer)]),
    );
    let mut held = Accesses::default();
    held.accounts.entry("1".to_owned()).or_default().chosen = Some(Chosen {
        at: ctx.hours_ago(1),
        by: Way::Page,
        finished: false,
    });
    crate::app::record::keep_beside(&ctx, ACCESSES, &held);

    let said = said(&found(&ctx).await);

    let [(check, words)] = said.as_slice() else {
        unreachable!("it is said once: {said:?}")
    };
    assert_eq!(check, CHECK);
    assert!(words.starts_with("unknown"), "{words}");
    assert!(words.contains("lemonfiber status"), "{words}");
    assert!(!words.contains("--only services"), "{words}");
}

/// An account by the name of one whose making was cut off is named with what settles whose it is,
/// and nothing of it is written down.
#[tokio::test]
async fn an_account_by_the_name_of_one_cut_off_is_named_with_what_settles_it() {
    let never_in = Member {
        last_seen: None,
        ..account("1", None)
    };
    let ctx = machine("cut-off", Some(&[never_in]));
    let mut offers = Offers::default();
    offers
        .making
        .insert("somebody-1".to_owned(), ctx.hours_ago(1));
    crate::app::record::keep_beside(&ctx, INVITATIONS, &offers);

    let said = said(&found(&ctx).await);

    let [(check, words)] = said.as_slice() else {
        unreachable!("it is said once: {said:?}")
    };
    assert_eq!(check, CHECK);
    assert!(words.starts_with("unknown"), "{words}");
    assert!(words.contains("lemonfiber reissue somebody-1"), "{words}");
    assert!(crate::invitation::on_record(&ctx).is_ok_and(|kept| kept == offers));
}

/// A media server that does not answer, or a record that cannot be read, leaves it not known.
#[tokio::test]
async fn what_cannot_be_read_leaves_it_not_known() {
    let silent = said(&found(&machine("silent", None)).await);
    assert!(silent.iter().all(|(_, words)| words.starts_with("unknown")));
    assert_eq!(silent.len(), 1);

    for name in [ACCESSES, INVITATIONS] {
        let ctx = machine(&format!("unread-{name}"), Some(&[account("1", Some(true))]));
        let at = ctx
            .settings
            .env_file
            .as_ref()
            .map(|env| env.with_file_name(name));
        assert!(at.is_some_and(|at| std::fs::write(at, "not a record").is_ok()));

        let said = said(&found(&ctx).await);

        assert!(
            matches!(said.as_slice(), [(check, words)] if check == CHECK
                && words.starts_with("unknown")),
            "{name}: {said:?}"
        );
    }
}

/// A stack without a media server has nobody to say it of.
#[tokio::test]
async fn a_stack_without_a_media_server_has_nobody_to_say_it_of() {
    let said = said(&found(&a_context().build()).await);
    assert_eq!(said, [(CHECK.to_owned(), "skipped".to_owned())]);
}

/// Where a service outside the stack holds the accounts, that is said once, and nobody is called
/// closed or open.
#[tokio::test]
async fn accounts_held_outside_the_stack_are_said_once_to_be_untold() {
    let ctx = machine(
        "outside",
        Some(&[account("1", None), account("2", Some(false))]),
    );
    media::held_at(&ctx, "accounts.example");

    let found = found(&ctx).await;

    let [
        Finding {
            check,
            verdict: Verdict::Skipped { reason },
            ..
        },
    ] = found.as_slice()
    else {
        unreachable!("the accounts are said once: {found:?}")
    };
    assert_eq!(check, CHECK);
    assert!(reason.contains("accounts.example"), "{reason}");
}

/// What to do about a record that cannot be read is what its problem says first, or to look at it.
#[test]
fn a_record_that_cannot_be_read_always_says_what_to_do() {
    let mut problem = super::open(&account("1", Some(false)), "is open", None);
    let first = problem.remedies.first().map(|remedy| remedy.action.clone());
    assert_eq!(Some(super::what_to_do(&problem).action), first);

    problem.remedies.clear();
    assert_eq!(
        super::what_to_do(&problem).action,
        "Look at the file it names"
    );
}

/// A run that tried accounts says so on what it found about them, whatever that is, and one that
/// tried nobody says nothing.
#[test]
fn a_run_that_tried_accounts_says_so_on_what_it_found() {
    let finding =
        |check: &str, verdict| Finding::in_category(Category::Services, check, "accounts", verdict);
    let remedy = || Remedy::new("look again");
    let names = ["ana".to_owned(), "bo".to_owned()];
    let sentence = "This run tried once without a password, which counts at the media server as a \
                    sign-in: ana, bo";
    for verdict in [
        Verdict::Pass { note: None },
        Verdict::Pass {
            note: Some("nobody gets in".to_owned()),
        },
        Verdict::Warn(Problem::new(
            TO_ANYBODY,
            "open",
            "Anybody gets in.",
            remedy(),
        )),
        Verdict::Unverified {
            reason: "not told".to_owned(),
            remedy: remedy(),
        },
        Verdict::Skipped {
            reason: "held elsewhere".to_owned(),
        },
    ] {
        let mut findings = vec![
            finding("services.fence", Verdict::Pass { note: None }),
            finding("services.open-accounts.9", verdict),
        ];
        let before = findings.clone();

        super::tried(&mut findings, &[]);
        assert_eq!(findings, before);
        super::tried(&mut findings, &names);

        assert_eq!(findings.first(), before.first());
        let said = findings.get(1).map(|one| format!("{:?}", one.verdict));
        assert!(
            said.as_deref().is_some_and(|said| said.contains(sentence)),
            "{said:?}"
        );
        assert!(!said.unwrap_or_default().contains(".. This run"));
    }

    let mut none = Vec::new();
    super::tried(&mut none, &names);
    assert_eq!(
        none.first().map(|one| &one.verdict),
        Some(&Verdict::Pass {
            note: Some(sentence.to_owned())
        })
    );
}
