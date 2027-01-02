//! A house that updates from 0.19.2 keeps the record of offers that release wrote: each offer by
//! its account, on accounts without a password.
//!
//! Inviting goes on over such a record. Whoever 0.19.2 invited is named until their invitation
//! runs out, and is then switched off and never removed, since that record does not say who made
//! their account.

use crate::common::losing::Home;
use lemonfiber_core::app::{Command, Diagnosing, Outcome, Reissuing};
use lemonfiber_core::doctor::{Narrowing, Verdict};
use lemonfiber_core::model::{HouseholdReport, InvitationStanding, MemberStanding, WayIn};
use lemonfiber_core::ports::service::{Declined, Lapsed, Member, PasswordsChanged, TakenBack};
use lemonfiber_fixtures::http::Answer;
use lemonfiber_fixtures::ports::{HOUR, moment};
use lemonfiber_testing::guards::DECLINE;
use lemonfiber_testing::media;
use lunarlight_token::Hash;

/// The hash the decline service knows bo's invitation by.
fn bos() -> String {
    Hash::of("bo-declines").hex()
}

/// The record 0.19.2 wrote of an offer to bo's account `7`, made `ago` hours ago.
fn earlier(ago: i64) -> String {
    serde_json::json!({"7": {
        "offered": moment(-ago * HOUR),
        "lapses": moment((48 - ago) * HOUR),
        "decline": bos(),
        "claim": Hash::of("bo-joins").hex(),
    }})
    .to_string()
}

/// Bo's account, which nobody was ever seen in, with a password where `claimed`.
fn bo(claimed: bool) -> Member {
    Member {
        last_seen: None,
        ..media::member("7", "bo", claimed)
    }
}

/// A house of `members` that 0.19.2 left the offer to bo in, made `ago` hours ago, answering
/// `first` before what every other operation answers.
fn house(tag: &str, ago: i64, first: Vec<(&'static str, Vec<Answer>)>, members: &[Member]) -> Home {
    let home = Home::running(&format!("from-before-{tag}"), first, members);
    home.offers(&earlier(ago));
    home
}

/// A media server whose log no longer reaches back to the offer.
fn forgetful() -> Answer {
    media::answered(&PasswordsChanged {
        reaches_back: false,
        changed: Vec::new(),
    })
}

/// The household as it reads in `home`.
async fn listed(home: &Home) -> HouseholdReport {
    let read = home.run(Command::Household { member: None }).await;
    let Ok(Outcome::Household(report)) = read else {
        unreachable!("the household is read: {read:?}")
    };
    report
}

/// How bo stands in `report` and how he gets in.
fn bo_in(report: &HouseholdReport) -> Option<(MemberStanding, Option<WayIn>)> {
    let bo = report.members.iter().find(|member| member.name == "bo")?;
    Some((bo.standing, bo.entry.way_in))
}

/// What is on record of offers in `home`.
fn on_record(home: &Home) -> serde_json::Value {
    std::fs::read_to_string(home.env.with_file_name("invitations.json"))
        .ok()
        .and_then(|held| serde_json::from_str(&held).ok())
        .unwrap_or_default()
}

/// What is on record of the offer on account `id` in `home`.
fn offer(home: &Home, id: &str) -> serde_json::Value {
    let held = on_record(home);
    let offer = held.pointer(&format!("/offers/{id}"));
    offer.cloned().unwrap_or_default()
}

/// Somebody new is invited, bo's offer stays on record beside theirs with its times, and nothing
/// is done to bo's account.
#[tokio::test]
async fn somebody_is_invited_and_the_offer_from_before_is_kept() {
    let home = house("invites", 2, Vec::new(), &[bo(false)]);

    let invited = home.invite().await;

    assert!(
        invited.as_ref().is_ok_and(|one| one.entry.link.is_some()),
        "{invited:?}"
    );
    let shape = on_record(&home).get("format").cloned();
    assert_eq!(shape, Some(serde_json::json!(2)));
    assert!(offer(&home, "9").get("sealed").is_some());
    let theirs = serde_json::json!({
        "offered": moment(-2 * HOUR),
        "lapses": moment(46 * HOUR),
        "claim": bos(),
        "stage": "open",
    });
    assert_eq!(offer(&home, "7"), theirs);
    for operation in ["withdraw", "suspend", "reset"] {
        assert!(home.asked(operation).is_empty(), "{operation}");
    }
}

/// The listing says bo is invited, that his account opens to anybody, and what closes it, each
/// time it is read.
#[tokio::test]
async fn whoever_was_invited_before_is_named_in_the_listing() {
    let home = house("listed", 2, Vec::new(), &[bo(false)]);

    for _ in 0..2 {
        let report = listed(&home).await;

        assert_eq!(
            bo_in(&report),
            Some((MemberStanding::Invited, Some(WayIn::Open)))
        );
        let noted = report.noted.join("\n");
        assert!(
            noted.contains("bo was invited by an earlier version")
                && noted.contains("lemonfiber reissue bo"),
            "{noted}"
        );
    }
}

/// What the doctor finds of accounts that open without a password in `home`.
async fn diagnosed(home: &Home) -> Vec<Verdict> {
    let asked = Diagnosing {
        narrowing: Narrowing::Check("services.open-accounts".to_owned()),
        disruptive: false,
        by_hand: false,
        accept: None,
    };

    let read = home.run(Command::Doctor(asked)).await;

    let Ok(Outcome::Doctor(report)) = read else {
        unreachable!("the doctor reads: {read:?}")
    };
    report.findings.into_iter().map(|one| one.verdict).collect()
}

/// The command that closes bo's account.
const REISSUE: Option<&str> = Some("lemonfiber reissue bo");

/// The listing and the doctor name bo with the command that closes his account, and say what
/// becomes of it otherwise: closed by a decline service that can be told to keep the account, and
/// by nothing that is sure where it cannot.
#[tokio::test]
async fn what_becomes_of_an_open_account_is_said_by_the_listing_and_the_doctor() {
    for (spoken, said) in [
        (
            "invite.decline@1.2",
            "is switched off once the invitation runs out",
        ),
        ("invite.decline@1.1", "nothing is sure to close the account"),
    ] {
        let home = house(spoken, 2, Vec::new(), &[bo(false)]).speaking(DECLINE, spoken);

        let noted = listed(&home).await.noted.join("\n");
        assert!(noted.contains(said), "{spoken}: {noted}");

        let found = diagnosed(&home).await;
        let warned = found.iter().find_map(|one| match one {
            Verdict::Warn(problem) => Some(problem),
            _ => None,
        });
        assert!(
            warned.is_some_and(|problem| problem.summary.contains("bo")
                && problem.meaning.contains(said)
                && problem
                    .remedies
                    .iter()
                    .any(|one| one.detail.as_deref() == REISSUE)),
            "{spoken}: {found:?}"
        );
    }
}

/// Inviting somebody hands bo's invitation to the decline service beside theirs, to switch his
/// account off and never remove it, where that service can be told so, and not otherwise.
#[tokio::test]
async fn an_open_invitation_is_handed_over_only_to_a_service_that_keeps_its_account() {
    for (spoken, handed) in [("invite.decline@1.2", true), ("invite.decline@1.1", false)] {
        let tag = format!("handed-{spoken}");
        let home = house(&tag, 2, Vec::new(), &[bo(false)]).speaking(DECLINE, spoken);

        let invited = home.invite().await;

        assert!(invited.is_ok(), "{spoken}: {invited:?}");
        let table = home.http.requests().into_iter().rev();
        let table = table
            .filter(|asked| asked.url.contains(media::declining("apply_invitations")))
            .find_map(|asked| asked.body)
            .unwrap_or_default();
        assert!(table.contains(r#""account":"9""#), "{table}");
        assert_eq!(table.contains(&bos()), handed, "{spoken}: {table}");
        assert_eq!(
            table.contains(r#""keep":true"#),
            handed,
            "{spoken}: {table}"
        );
    }
}

/// Somebody first seen with a password after their invitation ran out is not vouched for: they are
/// listed as expired, the offer stays, nothing is done to the account, and the listing and the
/// doctor give the one command that puts it right, which then works.
#[tokio::test]
async fn somebody_first_seen_with_a_password_too_late_is_given_a_new_way_in_by_one_command() {
    let first = vec![(media::identity("passwords_changed"), vec![forgetful()])];
    let home = house("late", 50, first, &[bo(true)]);

    for _ in 0..2 {
        let report = listed(&home).await;
        assert_eq!(
            bo_in(&report),
            Some((MemberStanding::Expired, Some(WayIn::NotKnown)))
        );
        let noted = report.noted.join("\n");
        assert!(
            noted.contains("whether bo chose it is not known")
                && noted.contains("lemonfiber reissue bo"),
            "{noted}"
        );
        assert!(on_record(&home).to_string().contains(&bos()));
    }
    let found = diagnosed(&home).await;
    assert!(
        found
            .iter()
            .any(|one| matches!(one, Verdict::Unverified { remedy, .. }
            if remedy.detail.as_deref() == REISSUE)),
        "{found:?}"
    );
    assert!(home.asked("suspend").is_empty() && home.asked("withdraw").is_empty());

    let again = Reissuing::at_the_terminal("bo".to_owned());
    let again = home.run(Command::Reissue(again)).await;
    assert!(again.is_ok(), "{again:?}");
    assert_eq!(home.asked("reset"), ["7"]);
    assert!(offer(&home, "7").get("sealed").is_some());
}

/// Bo is offered his account again, by an invitation and by a reset: it holds a password from
/// then on, and the offer is one of this build.
#[tokio::test]
async fn whoever_was_invited_before_is_given_a_personal_link() {
    let ana = Member {
        id: "7".to_owned(),
        name: "ana".to_owned(),
        ..bo(false)
    };
    for reset in [false, true] {
        let home = house(
            &format!("again-{reset}"),
            2,
            Vec::new(),
            std::slice::from_ref(&ana),
        );

        let again = if reset {
            home.reset(false, false).await
        } else {
            home.invite().await
        };

        assert!(
            again.as_ref().is_ok_and(|one| one.entry.link.is_some()),
            "{again:?}"
        );
        if !reset {
            let standing = again.map(|one| one.standing).ok();
            assert_eq!(standing, Some(InvitationStanding::Waiting));
        }
        assert_eq!(home.asked("reset"), ["7"]);
        let offer = offer(&home, "7");
        assert!(
            offer.get("sealed").is_some() && offer.get("stage").is_none(),
            "{offer}"
        );
    }
}

/// An offer from before that ran out is taken back as any other, and bo is listed as expired.
#[tokio::test]
async fn an_offer_from_before_that_ran_out_is_switched_off_and_never_removed() {
    let home = house("ran-out", 50, Vec::new(), &[bo(false)]);

    let report = listed(&home).await;

    assert_eq!(
        bo_in(&report).map(|(standing, _)| standing),
        Some(MemberStanding::Expired)
    );
    assert_eq!(home.asked("suspend"), ["7"]);
    assert!(home.asked("withdraw").is_empty());
    let noted = report.noted.join("\n");
    assert!(!noted.contains("earlier version"), "{noted}");
}

/// Somebody who chose a password before the update is in the household, though the media server's
/// log no longer says when, and their offer goes off the record.
#[tokio::test]
async fn somebody_who_chose_a_password_before_the_update_is_in() {
    let first = vec![(media::identity("passwords_changed"), vec![forgetful()])];
    let home = house("chose", 2, first, &[bo(true)]);

    let report = listed(&home).await;

    assert_eq!(
        bo_in(&report),
        Some((MemberStanding::Active, Some(WayIn::Password)))
    );
    assert_eq!(offer(&home, "7"), serde_json::Value::Null);
}

/// A refusal and a removal the decline service recorded before the update are still bo's.
#[tokio::test]
async fn what_the_decline_service_recorded_before_the_update_is_still_told() {
    let declined = Declined {
        token: bos(),
        account: "7".to_owned(),
        at: 1,
    };
    let first = vec![(
        media::declining("refusals"),
        vec![media::answered(&[declined])],
    )];
    let mut off = bo(false);
    off.access.disabled = true;
    let report = listed(&house("declined", 2, first, &[off])).await;
    assert_eq!(
        bo_in(&report).map(|(standing, _)| standing),
        Some(MemberStanding::Declined)
    );

    let removed = Lapsed {
        token: bos(),
        account: "7".to_owned(),
        name: "bo".to_owned(),
        issued: 1,
        at: 2,
        outcome: TakenBack::Removed,
    };
    let first = vec![(
        media::declining("lapses"),
        vec![media::answered(&[removed])],
    )];
    let nobody: [Member; 0] = [];
    let report = listed(&house("removed", 50, first, &nobody)).await;
    assert_eq!(
        bo_in(&report).map(|(standing, _)| standing),
        Some(MemberStanding::Expired)
    );
}

/// Where the account is gone, as on a media server that started afresh, the listing says that
/// somebody has no way in for as long as the invitation would have been good, also after
/// somebody else was invited.
#[tokio::test]
async fn somebody_whose_account_is_gone_is_told_of_until_the_invitation_runs_out() {
    let nobody: [Member; 0] = [];
    let home = house("gone", 2, Vec::new(), &nobody);
    assert!(home.invite().await.is_ok());

    for _ in 0..2 {
        let noted = listed(&home).await.noted.join("\n");
        assert!(noted.contains("1 had an account"), "{noted}");
    }

    let home = home.later(47 * 60 * 60);
    let noted = listed(&home).await.noted.join("\n");
    assert!(!noted.contains("had an account"), "{noted}");
    assert!(offer(&home, "7").is_null());
}

/// A backup of 0.19.2 put back over this build's record is read as it was before, and a record
/// that is neither is refused and left as it is.
#[tokio::test]
async fn a_record_put_back_is_read_again_and_a_damaged_one_is_left_as_it_is() {
    let home = house("put-back", 2, Vec::new(), &[bo(false)]);
    assert!(home.invite().await.is_ok());
    home.offers(&earlier(3));

    let report = listed(&home).await;
    assert_eq!(
        bo_in(&report).map(|(standing, _)| standing),
        Some(MemberStanding::Invited)
    );

    let damaged = r#"{"7":{"offered":1}}"#;
    home.offers(damaged);
    assert!(home.invite().await.is_err());
    let left = std::fs::read_to_string(home.env.with_file_name("invitations.json"));
    assert_eq!(left.ok().as_deref(), Some(damaged));
}
