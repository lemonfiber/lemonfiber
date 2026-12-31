//! An account with no password that lemonfiber never offered is not an invitation, however
//! old it is: no reading of the household and no invitation to somebody else removes it or
//! switches it off, and whoever runs the house is told it stands there.
//!
//! What is taken back is judged again on what the media server holds just before.

use std::path::Path;
use std::sync::Arc;

use crate::common::household::recorded_admin;
use lemonfiber_core::app::{dispatch, Allowance, Command, Inviting, Outcome, Reissuing, Whom};
use lemonfiber_core::config::Settings;
use lemonfiber_core::instant::Instant;
use lemonfiber_core::model::{HouseholdReport, Invitation, InvitationStanding, MemberStanding};
use lemonfiber_core::ports::http::Request;
use lemonfiber_core::ports::service::{Invited, Member};
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_testing::media;

/// The fourth of January, long past every window on the test clock.
const JANUARY: Instant = Instant::from_seconds(1_767_517_200);

/// The account `id` as somebody made it in the media server: no password, and signed in to
/// where `seen`.
fn made_by_hand(id: &str, name: &str, seen: bool) -> Member {
    let mut member = media::member(id, name, false);
    member.last_seen = seen.then_some(JANUARY);
    member
}

/// The owner, who administers the server, with a password on the account where `claimed`.
fn owner(claimed: bool) -> Member {
    let mut owner = media::member("1", "owner", claimed);
    owner.access.administrator = true;
    owner
}

/// The household: the owner, `guest` nobody ever signed in to, and `den` somebody has.
fn household() -> Vec<Member> {
    vec![
        owner(true),
        made_by_hand("7", "guest", false),
        made_by_hand("5", "den", true),
    ]
}

/// What the media server remembers of `guest` being made. It holds no record of `den`.
fn remembered() -> Vec<Invited> {
    vec![Invited {
        member: "7".to_owned(),
        at: Some(JANUARY),
    }]
}

/// A record naming each of `ids` as offered in January.
fn offered_in_january(ids: &[&str]) -> String {
    let lapses = JANUARY.later(2 * 86_400);
    let offers: serde_json::Map<String, serde_json::Value> = ids
        .iter()
        .map(|id| {
            let offer = serde_json::json!({"offered": JANUARY, "lapses": lapses});
            ((*id).to_owned(), offer)
        })
        .collect();
    media::on_offer(&serde_json::Value::Object(offers))
}

/// What one run answered, and everything it sent.
struct Ran {
    report: Option<HouseholdReport>,
    invitation: Option<Invitation>,
    sent: Vec<Request>,
    /// The record of offers, as the run left it.
    kept: String,
}

impl Ran {
    /// The accounts it asked to have removed or switched off.
    fn taken(&self) -> Vec<String> {
        ["withdraw", "suspend"]
            .iter()
            .flat_map(|operation| media::asked_about(&self.sent, operation))
            .collect()
    }

    /// What it told whoever runs the house.
    fn noted(&self) -> Vec<String> {
        self.report
            .as_ref()
            .map(|report| report.noted.clone())
            .unwrap_or_default()
    }

    /// Where it says `name` stands.
    fn standing(&self, name: &str) -> Option<MemberStanding> {
        self.report
            .as_ref()?
            .members
            .iter()
            .find(|member| member.name == name)
            .map(|member| member.standing)
    }
}

/// Run `command` against a media server answering who is in the household with `answers`, in
/// turn, and remembering `since`, with `record` as what this program wrote down offering.
async fn running(
    scratch: &str,
    command: Command,
    answers: Vec<Answer>,
    since: &[Invited],
    record: Option<&str>,
) -> Ran {
    remembering(
        scratch,
        command,
        answers,
        vec![media::changed(since)],
        record,
    )
    .await
}

/// The same, with what the media server answers when asked what it remembers.
async fn remembering(
    scratch: &str,
    command: Command,
    answers: Vec<Answer>,
    remembers: Vec<Answer>,
    record: Option<&str>,
) -> Ran {
    let env = recorded_admin(&format!("never-offered-{scratch}"));
    if let Some(record) = record {
        let _ = std::fs::write(env.with_file_name("invitations.json"), record);
    }
    let mut routes = vec![
        (media::identity("household"), answers),
        (media::identity("passwords_changed"), remembers),
    ];
    routes.extend(media::household(
        &[],
        &media::member("4", "dee", false),
        &[],
    ));
    let http = media::keeping(Fake::by_path_in_turn(routes));
    let ctx = media::inviting_in(
        lemonfiber_testing::a_context()
            .engine(Arc::new(media::running_to_invite()))
            .settings(Settings {
                env_file: Some(env.to_path_buf()),
                household_host: Some("192.168.1.20".to_owned()),
                ..Settings::default()
            })
            .build()
            .with_http(http.clone()),
    );

    let said = dispatch(command, &ctx).await;
    let kept = std::fs::read_to_string(env.with_file_name("invitations.json")).unwrap_or_default();
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(Path::new("/")));
    let (report, invitation) = match said {
        Ok(Outcome::Household(report)) => (Some(report), None),
        Ok(Outcome::Invitation(invitation)) => (None, Some(invitation)),
        _ => (None, None),
    };
    Ran {
        report,
        invitation,
        sent: http.requests(),
        kept,
    }
}

/// The whole household read, as whoever runs the house reads it.
const fn everybody() -> Command {
    Command::Household { member: None }
}

/// `name` offered an account.
fn inviting(name: &str) -> Command {
    Command::Invite(Inviting {
        name: name.to_owned(),
        allowance: Allowance::default(),
        confirm: true,
        with_code: false,
    })
}

/// Neither of them is taken back by a reading of the household, by a member reading their
/// own, or by an invitation to somebody else, whether the record is empty, cannot be read
/// or names somebody else. The account an invitation makes and cannot write down is `4`,
/// which it takes back itself.
#[tokio::test]
async fn nothing_takes_back_an_account_lemonfiber_never_offered() {
    let elsewhere = offered_in_january(&["12"]);
    let nobody = offered_in_january(&[]);
    for record in [
        None,
        Some(&*nobody),
        Some("not a record"),
        Some(&*elsewhere),
    ] {
        for command in [
            everybody(),
            Command::Household {
                member: Some(Whom::Named("5".to_owned())),
            },
            inviting("dee"),
        ] {
            let ran = running(
                "left",
                command,
                vec![media::answered(&household())],
                &remembered(),
                record,
            )
            .await;

            let mut taken = ran.taken();
            taken.retain(|id| id != "4");
            assert!(taken.is_empty(), "{record:?}: {taken:?}");
        }
    }
}

/// Whoever runs the house is told of each, with what to do about it, and neither reads as
/// an invitation.
#[tokio::test]
async fn whoever_runs_the_house_is_told_of_each() {
    let ran = running(
        "named",
        everybody(),
        vec![media::answered(&household())],
        &remembered(),
        None,
    )
    .await;

    for name in ["guest", "den"] {
        assert_eq!(ran.standing(name), Some(MemberStanding::Active), "{name}");
        assert!(
            ran.noted().iter().any(|note| {
                note.starts_with(&format!("{name}'s account has no password"))
                    && note.contains(&format!("reissue {name}"))
            }),
            "{name} was not named: {:?}",
            ran.noted()
        );
    }
}

/// A member reading their own household is told of nobody else's account.
#[tokio::test]
async fn a_member_is_told_of_nobody_elses_account() {
    let ran = running(
        "member",
        Command::Household {
            member: Some(Whom::Named("5".to_owned())),
        },
        vec![media::answered(&household())],
        &remembered(),
        None,
    )
    .await;

    assert!(ran.report.is_some());
    assert!(
        ran.noted()
            .iter()
            .all(|note| !note.contains("has no password")),
        "{:?}",
        ran.noted()
    );
}

/// An administrator with no password is named too, and is never offered a reissue.
#[tokio::test]
async fn an_administrator_with_no_password_is_named() {
    let ran = running(
        "administrator",
        everybody(),
        vec![media::answered(&[owner(false)])],
        &[],
        None,
    )
    .await;

    assert_eq!(ran.standing("owner"), Some(MemberStanding::Active));
    assert!(
        ran.noted().iter().any(|note| note
            .starts_with("owner administers the media server and has no password")
            && !note.contains("reissue")),
        "{:?}",
        ran.noted()
    );
    assert!(ran.taken().is_empty());
}

/// A member who claimed what they were offered and took the password off again keeps their
/// account: the media server remembers it moving after the offer was made.
#[tokio::test]
async fn a_member_who_took_their_password_off_keeps_their_account() {
    let since = [Invited {
        member: "5".to_owned(),
        at: Some(JANUARY.later(12 * 3_600)),
    }];
    let record = offered_in_january(&["5"]);
    for command in [everybody(), inviting("dee")] {
        let ran = running(
            "took-off",
            command,
            vec![media::answered(&household())],
            &since,
            Some(&record),
        )
        .await;

        assert!(ran.taken().is_empty(), "{:?}", ran.taken());
    }
}

/// Offering one of them an account by name is an offer of lemonfiber's from then on, on the
/// account that is there.
#[tokio::test]
async fn one_invited_by_name_is_offered_the_account_that_is_there() {
    let ran = running(
        "invited",
        inviting("guest"),
        vec![media::answered(&household())],
        &remembered(),
        None,
    )
    .await;

    assert_eq!(
        ran.invitation.as_ref().map(|one| one.standing),
        Some(InvitationStanding::Made)
    );
    assert_eq!(media::asked_about(&ran.sent, "claimable"), ["7"]);
    assert!(media::asked(&ran.sent, "invite").is_empty());
    assert!(ran.taken().is_empty(), "{:?}", ran.taken());
}

/// An invitation that ran out and is claimed while the household is being read is a member
/// by the time it would be taken back, so it stays and nothing is said to have failed.
#[tokio::test]
async fn an_invitation_claimed_in_the_meantime_is_not_taken_back() {
    let since = [Invited {
        member: "7".to_owned(),
        at: Some(JANUARY.later(12 * 3_600)),
    }];
    let ran = remembering(
        "claimed-meanwhile",
        everybody(),
        vec![
            media::answered(&household()),
            media::answered(&[owner(true), media::member("7", "guest", true)]),
        ],
        vec![media::changed(&[]), media::changed(&since)],
        Some(&offered_in_january(&["7"])),
    )
    .await;

    assert!(ran.taken().is_empty(), "{:?}", ran.taken());
    assert!(
        ran.noted()
            .iter()
            .all(|note| !note.contains("could not be taken back")),
        "{:?}",
        ran.noted()
    );
}

/// Where the media server will not say how an invitation that ran out stands now, it is left
/// and said.
#[tokio::test]
async fn an_invitation_that_cannot_be_read_again_is_left_and_said() {
    let ran = running(
        "unread-again",
        everybody(),
        vec![media::answered(&household()), media::refusing()],
        &[],
        Some(&offered_in_january(&["7"])),
    )
    .await;

    assert!(ran.taken().is_empty(), "{:?}", ran.taken());
    assert!(
        ran.noted()
            .iter()
            .any(|note| note.starts_with("guest's invitation ran out and could not be taken back")),
        "{:?}",
        ran.noted()
    );
}

/// A media server that will not say what it remembers, or who is in the household, closes
/// nobody's invitation: offering somebody else an account, or a reset of theirs, leaves every
/// other offer on record.
#[tokio::test]
async fn a_silent_media_server_forgets_nobody_elses_invitation() {
    let record = offered_in_january(&["7"]);
    let mut den = household();
    den.push(media::member("12", "fay", true));
    let reissuing = Command::Reissue(Reissuing::at_the_terminal("fay".to_owned()));
    for (command, household, recorded) in [
        (inviting("dee"), vec![media::answered(&den)], r#""4""#),
        (
            inviting("dee"),
            vec![media::refusing(), media::answered(&den)],
            r#""4""#,
        ),
        (reissuing, vec![media::answered(&den)], r#""12""#),
    ] {
        let ran = remembering(
            "silent",
            command,
            household,
            vec![media::refusing()],
            Some(&record),
        )
        .await;

        assert!(ran.invitation.is_some());
        assert!(ran.taken().is_empty(), "{:?}", ran.taken());
        for id in [r#""7""#, recorded] {
            assert!(ran.kept.contains(id), "{id} is gone: {}", ran.kept);
        }
    }
}

/// An open account the record does not name is named to whoever runs the house even where
/// the media server will not say what it remembers.
#[tokio::test]
async fn an_account_off_the_record_is_named_where_nothing_is_remembered() {
    let ran = remembering(
        "off-the-record",
        everybody(),
        vec![media::answered(&household())],
        vec![media::refusing()],
        Some(&offered_in_january(&[])),
    )
    .await;

    assert!(ran.taken().is_empty());
    assert!(
        ran.noted()
            .iter()
            .any(|note| note.starts_with("guest's account has no password")),
        "{:?}",
        ran.noted()
    );
}
