use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::scratch::Scratch;

use super::{NeverLockedCheck, CHECK};
use crate::accesses::{Accesses, Chosen, Way};
use crate::app::Ctx;
use crate::config::paths::{ACCESSES, INVITATIONS};
use crate::doctor::{Check, Finding, Mend as _, Verdict};
use crate::instant::Instant;
use crate::invitation::SECONDS_TO_PUT_BACK;
use crate::ports::service::{LockedOuts, Locks, Member};
use crate::repair::Attempt;
use crate::test_support::guards::{with_decline, Decline};
use crate::test_support::{a_context, media};

/// A machine whose media server answers `household` in turn, and takes a number as `taking`.
fn machine(tag: &str, household: Vec<Answer>, taking: Answer) -> (Ctx, Arc<Fake>) {
    let scratch = Scratch::named(&format!("never-locked-{tag}"));
    let _ = std::fs::create_dir_all(&scratch);
    let http = Fake::by_path_in_turn(vec![
        (media::identity("household"), household),
        (media::identity("lock_after"), vec![taking]),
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

/// Account `id`, locked as `locks` says.
fn account(id: &str, locks: Option<Locks>) -> Member {
    let mut member = media::member(id, &format!("somebody-{id}"), true);
    member.locks = locks;
    member
}

fn check(ctx: &Ctx) -> NeverLockedCheck {
    NeverLockedCheck::new(ctx.clone(), Some("jellyfin".to_owned()))
}

/// Each finding's name, how it stands and what the operator reads.
fn said(found: &[Finding]) -> Vec<(String, &'static str, String)> {
    let words = |finding: &Finding| match &finding.verdict {
        Verdict::Warn(problem) | Verdict::Fail(problem) => ("warn", format!("{problem:?}")),
        Verdict::Unverified { reason, .. } => ("unknown", reason.clone()),
        Verdict::Pass { note } => ("pass", note.clone().unwrap_or_default()),
        Verdict::Skipped { reason } => ("skipped", reason.clone()),
    };
    found
        .iter()
        .map(|finding| {
            let (stands, words) = words(finding);
            (finding.check.clone(), stands, words)
        })
        .collect()
}

/// What the check says of `accounts`, and how many repairs it offers.
async fn of(tag: &str, accounts: &[Member]) -> (Vec<(String, &'static str, String)>, usize) {
    let (ctx, _) = machine(tag, vec![media::answered(&accounts)], media::taken());
    let check = check(&ctx);
    let found = check.run().await;
    (said(&found), check.repairs(&found).len())
}

/// Each account that is never locked is named with a repair of its own, an administrator's
/// first. One that is switched off and lemonfiber's own are left out.
#[tokio::test]
async fn each_account_that_is_never_locked_is_named_an_administrators_first() {
    let mut runs_it = account("2", Some(Locks::Never));
    runs_it.access.administrator = true;
    let mut off = account("3", Some(Locks::Never));
    off.access.disabled = true;
    let mut own = account("4", Some(Locks::Never));
    own.name = "Admin".to_owned();
    own.access.administrator = true;
    let locked = account("5", Some(Locks::After { wrong: 3 }));
    let accounts = [account("1", Some(Locks::Never)), runs_it, off, own, locked];

    let (said, offered) = of("named", &accounts).await;

    let names: Vec<&str> = said.iter().map(|(check, ..)| check.as_str()).collect();
    assert_eq!(
        names,
        ["services.never-locked.2", "services.never-locked.1"]
    );
    assert!(said.iter().all(|(_, stands, words)| *stands == "warn"
        && words.contains("LOCKOUT-6")
        && words.contains("without end")));
    assert_eq!(offered, 2);
}

/// A version that locks nobody is said as that and offered nothing, and neither is an account
/// of which it is not known, which is never called unprotected or safe.
#[tokio::test]
async fn nothing_is_offered_where_no_number_helps_or_it_is_not_known() {
    let (unable, offered) = of("unable", &[account("1", Some(Locks::Unable))]).await;
    assert!(
        matches!(unable.as_slice(), [(check, "warn", words)] if check == CHECK
            && words.contains("LOCKOUT-7") && words.contains("somebody-1"))
    );
    assert_eq!(offered, 0);

    let some = [
        account("1", None),
        account("2", Some(Locks::After { wrong: 5 })),
    ];
    let (untold, offered) = of("untold", &some).await;
    assert!(
        matches!(untold.as_slice(), [(check, "unknown", words)] if check == CHECK
            && words.contains("somebody-1") && !words.contains("somebody-2"))
    );
    assert_eq!(offered, 0);
}

/// What to do about a version that locks nobody is an update only where one is on offer that
/// brings another. Where this build ships the version that runs, or an older one no update goes
/// back to, no command is named.
#[tokio::test]
async fn an_update_is_named_only_where_one_brings_another_version() {
    for (tag, runs, updates) in [
        ("behind", Some("10.0.1"), true),
        ("level", None, false),
        ("ahead", Some("999.0.0"), false),
    ] {
        let accounts = [account("1", Some(Locks::Unable))];
        let (ctx, _) = machine(tag, vec![media::answered(&accounts)], media::taken());
        let installed = media::moved().map(|mut installed| {
            for placed in &mut installed.services {
                if placed.service == media::PLUGIN {
                    placed.tag = runs.map_or_else(|| placed.tag.clone(), str::to_owned);
                }
            }
            installed
        });
        let Some(installed) = installed else {
            unreachable!("the bundle pins the media server")
        };
        media::MOVED.moved_in_as(&ctx, installed);

        let server = Some(media::ADAPTER.to_owned());
        let found = NeverLockedCheck::new(ctx.clone(), server).run().await;

        let said = said(&found);
        assert!(
            matches!(said.as_slice(), [(_, "warn", words)]
                if words.contains("lemonfiber update stack") == updates
                    && words.contains("brings no other version") != updates
                    && words.contains("from 10.0.1 to ") == updates),
            "{tag}"
        );
    }
}

/// Where every account is locked, by a number or by a rule of the server's own, the check
/// passes and says which.
#[tokio::test]
async fn a_household_whose_accounts_are_locked_passes_and_says_how() {
    let (numbered, _) = of("numbered", &[account("1", Some(Locks::After { wrong: 9 }))]).await;
    assert!(matches!(numbered.as_slice(), [(_, "pass", words)] if words.contains("a number")));
    let (own_rule, _) = of("own-rule", &[account("1", Some(Locks::OwnRule))]).await;
    assert!(matches!(own_rule.as_slice(), [(_, "pass", words)] if words.contains("its own")));
}

/// lemonfiber's own account is named as the one that was not looked at, beside the others that
/// are locked. Where a host outside the stack holds the accounts, one of that name is
/// somebody's, and is looked at like any other.
#[tokio::test]
async fn lemonfibers_own_is_said_not_to_be_looked_at_and_is_somebodys_where_accounts_are_outside() {
    for (tag, locks, says) in [
        ("own-number", Locks::After { wrong: 9 }, "after a number"),
        ("own-by-rule", Locks::OwnRule, "a rule of its own"),
    ] {
        let mut own = account("4", Some(Locks::Never));
        own.name = "Admin".to_owned();
        let (said, _) = of(tag, &[account("1", Some(locks)), own]).await;
        assert!(
            matches!(said.as_slice(), [(_, "pass", words)] if words.contains(says)
                && words.contains("but lemonfiber's own, Admin, which was not looked at")),
            "{said:?}"
        );
    }

    let mut theirs = account("4", Some(Locks::Never));
    theirs.name = "Admin".to_owned();
    let accounts = [theirs];
    let (ctx, _) = machine("outside", vec![media::answered(&accounts)], media::taken());
    let Some(mut installed) = media::moved() else {
        unreachable!("the bundle pins the media server")
    };
    for placed in &mut installed.services {
        placed.fields.accounts_at = Some("accounts.example".to_owned());
    }
    media::MOVED.moved_in_as(&ctx, installed);

    let said = said(&check(&ctx).run().await);

    assert!(
        matches!(said.as_slice(), [(check, "warn", _)] if check == "services.never-locked.4"),
        "{said:?}"
    );
}

/// A server that does not answer leaves it not known, and a stack without one has nobody.
#[tokio::test]
async fn a_server_that_does_not_answer_leaves_it_not_known() {
    let (ctx, _) = machine("silent", vec![media::refusing()], media::taken());
    let silent = check(&ctx);
    let found = silent.run().await;
    assert!(matches!(said(&found).as_slice(), [(_, "unknown", _)]));
    assert!(silent.repairs(&found).is_empty());

    let nobody = NeverLockedCheck::new(a_context().build(), None);
    let found = nobody.run().await;
    assert!(matches!(said(&found).as_slice(), [(_, "skipped", _)]));
    assert_eq!(nobody.reports().and_then(|one| one.service), None);
}

/// Account 1 answered as one locked as `locks` says.
fn locked_as(locks: Locks) -> Answer {
    media::answered(&[account("1", Some(locks))])
}

/// Carry out the one repair offered where the server first says never and then each of `after`,
/// and takes the number as `taking`.
async fn mended(tag: &str, after: Vec<Answer>, taking: Answer) -> (Attempt, Arc<Fake>) {
    let answers = std::iter::once(locked_as(Locks::Never)).chain(after);
    let (ctx, http) = machine(tag, answers.collect(), taking);
    let check = check(&ctx);
    let found = check.run().await;
    let repairs = check.repairs(&found);
    let [repair] = repairs.as_slice() else {
        unreachable!("one account is never locked")
    };
    assert_eq!(check.writes_to(repair), ["jellyfin"]);
    (check.mend(repair).await, http)
}

/// The number is set to five, and it is carried out only where the server says it locks now.
#[tokio::test]
async fn an_account_is_locked_after_five_and_read_back() {
    let never = || locked_as(Locks::Never);
    let locked = || locked_as(Locks::After { wrong: 5 });
    let (attempt, http) = mended("mended", vec![never(), locked()], media::taken()).await;
    assert_eq!(attempt, Attempt::carried());
    assert_eq!(
        media::asked(&http.requests(), "lock_after"),
        [serde_json::json!({"id": "1", "wrong": 5})]
    );

    for (tag, after, taking) in [
        ("refused", vec![never(), locked()], media::refusing()),
        ("unmoved", vec![never()], media::taken()),
        ("unread", vec![never(), media::refusing()], media::taken()),
    ] {
        let (attempt, _) = mended(tag, after, taking).await;
        assert!(
            matches!(&attempt, Attempt::Stopped { leaving } if leaving.contains("somebody-1")),
            "{tag}"
        );
    }
}

/// A number the decline service never put back is reported once its time is over. One that was
/// written between the look and the repair stays, and an account the server says nothing of any
/// more is left.
#[tokio::test]
async fn a_number_never_put_back_is_reported_and_one_written_meanwhile_stays() {
    let nobody: [Member; 0] = [];
    for (tag, now, carried) in [
        ("written", locked_as(Locks::After { wrong: 9 }), true),
        ("left", media::answered(&nobody), false),
        ("mute", media::refusing(), false),
    ] {
        let answers = vec![locked_as(Locks::Never), now];
        let (ctx, http) = machine(&format!("meanwhile-{tag}"), answers, media::taken());
        let over = ctx.stamp().earlier(SECONDS_TO_PUT_BACK);
        let offer = serde_json::json!({"offered": ctx.hours_ago(48), "lapses": over});
        offers(&ctx, &media::on_offer(&serde_json::json!({"1": offer})));

        let check = check(&ctx);
        let found = check.run().await;
        let repairs = check.repairs(&found);
        let [repair] = repairs.as_slice() else {
            unreachable!("{tag}: one account is never locked")
        };
        let attempt = check.mend(repair).await;

        assert_eq!(attempt == Attempt::carried(), carried, "{tag}");
        assert!(media::asked(&http.requests(), "lock_after").is_empty());
    }
}

/// A repair of an account this run did not find changes nothing, and neither does one where
/// the media server is gone.
#[tokio::test]
async fn a_repair_nothing_answers_to_changes_nothing() {
    let accounts = [account("1", Some(Locks::Never))];
    let (ctx, http) = machine("astray", vec![media::answered(&accounts)], media::taken());
    let ran = check(&ctx);
    let found = ran.run().await;
    let repairs = ran.repairs(&found);
    let [repair] = repairs.as_slice() else {
        unreachable!("one account is never locked")
    };

    let fresh = check(&ctx);
    assert!(
        fresh.repairs(&found).is_empty(),
        "nothing was looked at yet"
    );
    let mut settled = found.clone();
    for finding in &mut settled {
        finding.verdict = Verdict::Pass { note: None };
    }
    assert!(
        ran.repairs(&settled).is_empty(),
        "nothing is wrong any more"
    );
    assert!(matches!(fresh.mend(repair).await, Attempt::Stopped { .. }));
    let gone = super::locking(&a_context().build(), &accounts[0]).await;
    assert!(matches!(gone, Attempt::Stopped { .. }));
    assert!(media::asked(&http.requests(), "lock_after").is_empty());
}

/// What is agreed to says whether a locked account is let in again by itself.
#[tokio::test]
async fn what_is_agreed_to_says_whether_a_locked_account_is_let_in_again() {
    let accounts = [account("1", Some(Locks::Never))];
    for (tag, watched, says) in [
        ("lifted", true, "after 15 minutes"),
        ("left", false, "until you switch it on"),
    ] {
        let (ctx, _) = machine(tag, vec![media::answered(&accounts)], media::taken());
        let decline = Decline::default().locking(LockedOuts::default());
        let ctx = if watched {
            with_decline(ctx, &Arc::new(decline))
        } else {
            ctx
        };
        let check = check(&ctx);
        let found = check.run().await;
        let effects: Vec<String> = check
            .repairs(&found)
            .into_iter()
            .flat_map(|repair| repair.effects)
            .collect();
        assert!(effects.iter().any(|effect| effect.contains(says)), "{tag}");
    }
}

/// Write `kept` where the invitations of `ctx`'s machine are kept.
fn offers(ctx: &Ctx, kept: &str) {
    let at = ctx.settings.env_file.as_ref();
    let at = at.map(|env| env.with_file_name(INVITATIONS));
    assert!(at.is_some_and(|at| std::fs::write(at, kept).is_ok()));
}

/// An invitation of each of `ids`, made an hour ago and over `hours` from now.
fn open_for(ctx: &Ctx, ids: &[&str], hours: i64) -> String {
    let offer =
        || serde_json::json!({"offered": ctx.hours_ago(1), "lapses": ctx.hours_ago(-hours)});
    let each = ids.iter().map(|id| ((*id).to_owned(), offer()));
    media::on_offer(&serde_json::Value::Object(each.collect()))
}

/// An account has no number on purpose while its invitation is open, so it is not named. An
/// administrator's is, since nobody puts its number back, and so is one whose invitation is over.
#[tokio::test]
async fn an_account_whose_invitation_is_open_is_named_only_where_it_administers_the_server() {
    let mut runs_it = account("2", Some(Locks::Never));
    runs_it.access.administrator = true;
    let accounts = [account("1", Some(Locks::Never)), runs_it];
    for (tag, hours, named) in [
        ("open", 2, vec!["services.never-locked.2"]),
        (
            "over",
            -1,
            vec!["services.never-locked.2", "services.never-locked.1"],
        ),
    ] {
        let (ctx, _) = machine(tag, vec![media::answered(&accounts)], media::taken());
        offers(&ctx, &open_for(&ctx, &["1", "2"], hours));

        let check = check(&ctx);
        let found = check.run().await;

        let names: Vec<&str> = found.iter().map(|one| one.check.as_str()).collect();
        assert_eq!(names, named, "{tag}");
        assert_eq!(check.repairs(&found).len(), named.len(), "{tag}");
    }
}

/// An account an invitation is making has its offer on record only once it is made, so it is left
/// out until then. One whose making was cut off is named: nobody puts its number back.
#[tokio::test]
async fn an_account_an_invitation_is_making_is_left_out_until_that_was_cut_off() {
    let accounts = [account("1", Some(Locks::Never))];
    for (tag, seconds, repairs) in [("making", 1, 0), ("cut-off", 60 * 60, 1)] {
        let (ctx, _) = machine(tag, vec![media::answered(&accounts)], media::taken());
        let making = serde_json::json!({"somebody-1": ctx.stamp().earlier(seconds)});
        let record = serde_json::json!({"format": 2, "offers": {}, "making": making});
        offers(&ctx, &record.to_string());

        assert_eq!(named(&ctx).await.1, repairs, "{tag}");
    }
}

/// Where it cannot be read who has an open invitation, nobody is named and nothing is offered.
#[tokio::test]
async fn invitations_that_cannot_be_read_leave_it_not_known() {
    let accounts = [account("1", Some(Locks::Never))];
    let (ctx, _) = machine(
        "offers-unread",
        vec![media::answered(&accounts)],
        media::taken(),
    );
    offers(&ctx, "not a record");
    let check = check(&ctx);

    let found = check.run().await;

    assert!(matches!(said(&found).as_slice(), [(check, "unknown", _)] if check == CHECK));
    assert!(check.repairs(&found).is_empty());
}

/// An invitation made between the look and the yes stops the repair, and so does a record of
/// them that cannot be read by then.
#[tokio::test]
async fn an_invitation_made_since_the_look_stops_the_repair() {
    let accounts = [account("1", Some(Locks::Never))];
    for tag in ["made-since", "unread-since"] {
        let (ctx, http) = machine(tag, vec![media::answered(&accounts)], media::taken());
        let check = check(&ctx);
        let found = check.run().await;
        let repairs = check.repairs(&found);
        let [repair] = repairs.as_slice() else {
            unreachable!("one account is never locked")
        };
        let kept = match tag {
            "made-since" => open_for(&ctx, &["1"], 2),
            _ => "not a record".to_owned(),
        };
        offers(&ctx, &kept);

        let attempt = check.mend(repair).await;

        assert!(matches!(attempt, Attempt::Stopped { .. }), "{tag}");
        assert!(
            media::asked(&http.requests(), "lock_after").is_empty(),
            "{tag}"
        );
    }
}

/// The accounts named, and how many repairs are offered, on `ctx`.
async fn named(ctx: &Ctx) -> (Vec<String>, usize) {
    let check = check(ctx);
    let found = check.run().await;
    let names = found.iter().map(|one| one.check.clone()).collect();
    (names, check.repairs(&found).len())
}

/// The decline service puts an account's number back shortly after its invitation is over, so
/// until it had the time the account is not named and nothing is offered, whether the window
/// closed or a password was chosen. After that it is.
#[tokio::test]
async fn an_account_whose_invitation_was_just_over_is_left_to_the_decline_service() {
    let accounts = [account("1", Some(Locks::Never))];
    for (tag, seconds, repairs) in [("just-over", 359, 0), ("long-over", 360, 1)] {
        let over = |ctx: &Ctx| ctx.stamp().earlier(seconds);

        let (ctx, _) = machine(tag, vec![media::answered(&accounts)], media::taken());
        let offer = serde_json::json!({"offered": ctx.hours_ago(48), "lapses": over(&ctx)});
        offers(&ctx, &media::on_offer(&serde_json::json!({"1": offer})));
        assert_eq!(named(&ctx).await.1, repairs, "{tag}, closed");
        let words = said(&check(&ctx).run().await);
        let left_out = matches!(words.as_slice(), [(_, "pass", words)]
            if words.contains("on purpose: somebody-1"));
        assert_eq!(left_out, repairs == 0, "{tag}");

        let tag = format!("{tag}-chosen");
        let (ctx, _) = machine(&tag, vec![media::answered(&accounts)], media::taken());
        offers(&ctx, &open_for(&ctx, &["1"], 2));
        chose(&ctx, over(&ctx));
        assert_eq!(named(&ctx).await.1, repairs, "{tag}");
    }
}

/// Record that account 1's password was chosen `at`.
fn chose(ctx: &Ctx, at: Instant) {
    let mut held = Accesses::default();
    held.accounts.entry("1".to_owned()).or_default().chosen = Some(Chosen {
        at,
        by: Way::Page,
        finished: true,
    });
    crate::app::record::keep_beside(ctx, ACCESSES, &held);
}

/// Where the decline service does not say who chose a password, or the record of it cannot be
/// read, nobody is named and nothing is offered.
#[tokio::test]
async fn nobody_is_named_where_who_just_chose_a_password_is_not_known() {
    let accounts = [account("1", Some(Locks::Never))];
    let (ctx, _) = machine("unsaid", vec![media::answered(&accounts)], media::taken());
    let ctx = with_decline(ctx, &Arc::new(Decline::default().refusing(&["claims"])));
    assert_eq!(named(&ctx).await, (vec![CHECK.to_owned()], 0));

    let (ctx, _) = machine(
        "unread-held",
        vec![media::answered(&accounts)],
        media::taken(),
    );
    let at = ctx.settings.env_file.as_ref();
    let at = at.map(|env| env.with_file_name(ACCESSES));
    assert!(at.is_some_and(|at| std::fs::write(at, "not a record").is_ok()));
    assert_eq!(named(&ctx).await, (vec![CHECK.to_owned()], 0));
}
