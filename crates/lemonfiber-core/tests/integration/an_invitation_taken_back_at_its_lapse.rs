//! An invitation the decline service took back when its window closed still reads as one
//! that ran out: a reset it switched off is expired rather than suspended, and an account
//! it removed is still listed, as expired, rather than vanishing as if nobody had been
//! invited. An account that vanished with no lapse recorded for it is not reported.

use std::path::Path;
use std::sync::Arc;

use crate::common::household::recorded_admin;
use crate::common::losing::Home;
use lemonfiber_core::app::{dispatch, Command, Outcome};
use lemonfiber_core::config::Settings;
use lemonfiber_core::instant::Instant;
use lemonfiber_core::model::{HouseholdReport, MemberStanding};
use lemonfiber_core::ports::docker::Lifecycle;
use lemonfiber_core::ports::http::Request;
use lemonfiber_core::ports::service::{Lapsed, LeftBecause, Member, TakenBack};
use lemonfiber_core::stack::Source;
use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::ports::{moment, DAY, HOUR};
use lemonfiber_sidecar::TokenHash;
use lemonfiber_testing::guards::{with_decline, Decline};
use lemonfiber_testing::media;

/// The shipped stack, which runs the decline service, under a scratch directory of its
/// own.
fn stack_with_decline(tag: &str) -> lemonfiber_fixtures::scratch::Scratch {
    let to = lemonfiber_fixtures::scratch::Scratch::named(&format!("lapsed-{tag}"));
    lemonfiber_fixtures::stack::manifest_into(&to);
    to
}

/// A media server holding the owner and `others`, taking every write.
fn holding(others: &[Member]) -> Arc<Fake> {
    let mut owner = media::member("1", "owner", true);
    owner.access.administrator = true;
    let household: Vec<Member> = std::iter::once(owner.clone())
        .chain(others.iter().cloned())
        .collect();
    media::keeping(Fake::by_path_in_turn(media::household(
        &household,
        &owner,
        &[],
    )))
}

/// Ana's account: unclaimed, last seen in March, and switched off where `disabled`.
fn ana_seen(disabled: bool) -> Member {
    let mut ana = media::member("9", "ana", false);
    ana.last_seen = Some(Instant::from_seconds(1_772_359_200));
    ana.access.disabled = disabled;
    ana
}

/// Whether `sent` wrote anything about Ana's account.
fn wrote_on_ana(sent: &[Request]) -> bool {
    ["withdraw", "suspend", "claimable", "allow", "reset"]
        .iter()
        .any(|operation| media::asked_about(sent, operation).contains(&"9".to_owned()))
}

/// `hours` from now, as the core records a moment.
fn at(hours: i64) -> String {
    jiff::Timestamp::now()
        .checked_add(jiff::SignedDuration::from_hours(hours))
        .map(|moment| moment.strftime("%Y-%m-%dT%H:%M:%SZ").to_string())
        .unwrap_or_default()
}

/// An offer to ana's account `9`, made fifty hours ago and run out two hours ago, and a
/// decline service answering what it did with it at the lapse, where it did anything.
fn offered_and_lapsed(env: &Path, done: Option<TakenBack>) -> Arc<Decline> {
    let record = serde_json::json!({
        "9": {"offered": at(-50), "lapses": at(-2), "claim": TokenHash::of("ana-token").as_str()}
    });
    let _ = std::fs::write(
        env.with_file_name("invitations.json"),
        media::on_offer(&record),
    );
    let lapses = done
        .map(|outcome| Lapsed {
            token: TokenHash::of("ana-token").as_str().to_owned(),
            account: "9".to_owned(),
            name: "ana".to_owned(),
            issued: 1,
            at: 2,
            outcome,
        })
        .into_iter()
        .collect();
    Arc::new(Decline::default().lapsing(lapses))
}

/// What a household read says, what was sent, and the core's offer record after it.
struct Read {
    report: Option<HouseholdReport>,
    sent: Vec<Request>,
    record: String,
}

async fn read(tag: &str, others: &[Member], lapsed: Option<TakenBack>) -> Read {
    let env = recorded_admin(&format!("lapsed-{tag}"));
    let stack_dir = stack_with_decline(tag);
    let stack = stack_dir.leaked();
    let decline = offered_and_lapsed(&env, lapsed);
    let http = holding(others);
    let ctx = media::keyed_in(
        lemonfiber_testing::a_context()
            .over(Source::External(stack))
            .engine(Arc::new(media::running()))
            .clock(Arc::new(lemonfiber_adapters::System))
            .settings(Settings {
                env_file: Some(env.to_path_buf()),
                household_host: Some("192.168.1.20".to_owned()),
                ..Settings::default()
            })
            .build()
            .with_http(http.clone()),
    );
    let ctx = with_decline(ctx, &decline);

    let said = dispatch(Command::Household { member: None }, &ctx).await;
    let record =
        std::fs::read_to_string(env.with_file_name("invitations.json")).unwrap_or_default();
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(Path::new("/")));
    let _ = std::fs::remove_dir_all(stack);
    Read {
        report: match said {
            Ok(Outcome::Household(report)) => Some(report),
            _ => None,
        },
        sent: http.requests(),
        record,
    }
}

fn ana(report: Option<&HouseholdReport>) -> Option<MemberStanding> {
    report?
        .members
        .iter()
        .find(|member| member.name == "ana")
        .map(|member| member.standing)
}

/// A reset the decline service switched off at its lapse reads as expired, not as an
/// account the operator suspended, and nothing more is written to it.
#[tokio::test]
async fn a_reset_switched_off_at_its_lapse_stands_as_expired() {
    let read = read(
        "switched-off",
        &[ana_seen(true)],
        Some(TakenBack::SwitchedOff),
    )
    .await;

    assert_eq!(ana(read.report.as_ref()), Some(MemberStanding::Expired));
    assert!(!wrote_on_ana(&read.sent));
}

/// An account the decline service removed at its lapse is still listed, as expired, and
/// nothing is said about it having gone; the offer is kept for the next read.
#[tokio::test]
async fn an_account_removed_at_its_lapse_is_listed_as_expired_and_not_as_missing() {
    let read = read("removed", &[], Some(TakenBack::Removed)).await;

    assert_eq!(ana(read.report.as_ref()), Some(MemberStanding::Expired));
    let findings = read.report.map(|report| report.noted).unwrap_or_default();
    assert!(
        !findings.iter().any(|finding| finding.contains("ana")),
        "{findings:?}"
    );
    assert!(read.record.contains(r#""9""#), "{}", read.record);
}

/// An account that is gone with no removal recorded for its offer is not listed at all,
/// and its offer comes off the record.
#[tokio::test]
async fn an_account_gone_with_no_lapse_recorded_is_not_listed() {
    for lapsed in [
        None,
        Some(TakenBack::Left {
            why: LeftBecause::Gone,
        }),
    ] {
        let read = read("vanished", &[], lapsed).await;

        assert_eq!(ana(read.report.as_ref()), None);
        assert!(!read.record.contains(r#""9""#), "{}", read.record);
    }
}

/// The core's own sweep reads somebody having been in an account the way the decline
/// service does: an account the media server has seen anybody in is switched off and
/// kept rather than removed.
#[tokio::test]
async fn an_account_somebody_has_been_in_is_switched_off_by_the_sweep_not_removed() {
    let read = read("signed-in-once", &[ana_seen(false)], None).await;

    assert!(media::asked_about(&read.sent, "withdraw").is_empty());
    assert_eq!(media::asked_about(&read.sent, "suspend"), ["9"]);
    assert_eq!(ana(read.report.as_ref()), Some(MemberStanding::Expired));
}

/// An hour past the window of an offer made as the day begins.
const PAST_THE_WINDOW: u64 = 49 * 60 * 60;

/// Ana's account, which nobody was ever seen in, with a password where `claimed`.
fn ana_never_in(claimed: bool) -> Member {
    Member {
        last_seen: None,
        ..media::member("9", "ana", claimed)
    }
}

/// Whether the last invitations handed over in `home` had any account to keep.
fn told_to_keep(home: &Home) -> bool {
    let handed = home.http.requests().into_iter().rev();
    let last = handed
        .filter(|asked| asked.url.contains(media::declining("apply_invitations")))
        .find_map(|asked| asked.body);
    let last = last.unwrap_or_default();
    assert!(last.contains("ana"), "{last}");
    last.contains(r#""keep":true"#)
}

/// What the media server was asked to remove and to switch off by a reading of the household in
/// `home` once an offer made in it ran out.
async fn at_the_end(home: Home) -> (Vec<String>, Vec<String>) {
    let home = home.later(PAST_THE_WINDOW);
    let listed = home.run(Command::Household { member: None }).await;
    assert!(listed.is_ok(), "{listed:?}");
    (home.asked("withdraw"), home.asked("suspend"))
}

/// An account lemonfiber did not make, offered in `home` with a password it had where `reset`, is
/// handed over as one to keep, and switched off and never removed where nobody takes that up.
async fn kept_at_the_end(tag: &str, reset: bool) {
    let home = Home::of(tag, Lifecycle::Running, Vec::new(), &[ana_never_in(reset)]);
    let offered = if reset {
        home.reset(false, false).await
    } else {
        home.invite().await
    };
    assert!(offered.is_ok(), "{offered:?}");
    assert!(home.offered() && told_to_keep(&home));

    let (removed, switched_off) = at_the_end(home).await;

    assert_eq!(removed, Vec::<String>::new());
    assert_eq!(switched_off, ["9"]);
}

#[tokio::test]
async fn an_account_made_by_hand_and_reset_is_switched_off_and_never_removed() {
    kept_at_the_end("by-hand-reset", true).await;
}

#[tokio::test]
async fn an_account_made_by_hand_and_invited_is_switched_off_and_never_removed() {
    kept_at_the_end("by-hand-invited", false).await;
}

/// An account made by hand whose person took up a reset is still not one lemonfiber made: reset
/// again, it is handed over as one to keep and switched off at the end.
#[tokio::test]
async fn an_account_made_by_hand_taken_up_and_reset_again_is_kept() {
    let hour = 60 * 60;
    let home = Home::of(
        "by-hand-taken-up",
        Lifecycle::Running,
        Vec::new(),
        &[ana_never_in(true)],
    );
    assert!(home.reset(false, false).await.is_ok());
    let chosen = serde_json::json!({"at": moment(HOUR), "by": "page", "finished": true});
    let accounts = serde_json::json!({"9": {"name": "ana", "chosen": chosen}});
    home.recorded(&serde_json::json!({ "accounts": accounts }).to_string());

    let home = home.later(2 * hour);
    let listed = home.run(Command::Household { member: None }).await;
    assert!(listed.is_ok() && !home.offered(), "{listed:?}");
    let home = home.later(3 * hour);
    let again = home.reset(false, false).await;
    assert!(again.is_ok(), "{again:?}");
    assert!(home.offered() && told_to_keep(&home));
    let home = home.later(3 * hour + PAST_THE_WINDOW);
    assert!(home.run(Command::Household { member: None }).await.is_ok());

    assert_eq!(home.asked("withdraw"), Vec::<String>::new());
    assert_eq!(home.asked("suspend"), ["9"]);
}

/// An account lemonfiber made for an invitation is removed where nobody takes that up, also
/// where it was given a new way in since.
#[tokio::test]
async fn an_account_made_for_an_invitation_is_removed() {
    for (tag, again) in [("made-here", false), ("made-here-again", true)] {
        let nobody: [Member; 0] = [];
        let household = vec![(
            media::identity("household"),
            vec![
                media::answered(&nobody),
                media::answered(&[ana_never_in(true)]),
            ],
        )];
        let home = Home::of(tag, Lifecycle::Running, household, &[]);
        let offered = home.invite().await;
        assert!(offered.is_ok(), "{tag}: {offered:?}");
        if again {
            let reset = home.reset(false, false).await;
            assert!(reset.is_ok(), "{tag}: {reset:?}");
        }
        assert!(!told_to_keep(&home), "{tag}");

        let (removed, switched_off) = at_the_end(home).await;

        assert_eq!(removed, ["9"], "{tag}");
        assert_eq!(switched_off, Vec::<String>::new(), "{tag}");
    }
}

/// Where the media server does not finish a reset, the refusal says when the account is taken
/// back unless somebody finishes it, and then it is switched off and kept.
#[tokio::test]
async fn a_reset_that_was_not_finished_says_when_the_account_is_taken_back() {
    let refusing = vec![(media::identity("reset"), vec![media::refusing()])];
    let home = Home::of(
        "unfinished",
        Lifecycle::Running,
        refusing,
        &[ana_never_in(true)],
    );

    let refused = home.reset(false, false).await.err();

    let until = moment(2 * DAY).said();
    let said = refused.map(|problem| problem.meaning).unwrap_or_default();
    assert!(
        said.contains(&format!("finished by {until}")) && said.contains("no password opens it"),
        "{said}"
    );
    assert_eq!(at_the_end(home).await, (Vec::new(), vec!["9".to_owned()]));
}
