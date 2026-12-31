//! A reset for a lost device that cannot be finished: everything that keeps the device out is
//! done all the same, each whatever became of the others, and what was not is said.

use lemonfiber_core::app::{Command, Outcome, Reissuing};
use lemonfiber_core::error::Problem;
use lemonfiber_core::model::Invitation;
use lemonfiber_core::ports::docker::Lifecycle;
use lemonfiber_core::ports::service::Session;
use lemonfiber_fixtures::http::Answer;
use lemonfiber_testing::guards::DECLINE;
use lemonfiber_testing::requests::REQUESTS;
use lemonfiber_testing::{media, requests};

use crate::common::losing::{lost_by_record, Home};

/// The code `refused` carries and every command its remedies name.
fn told(refused: Result<Invitation, Box<Problem>>) -> (String, Vec<String>) {
    let Err(problem) = refused else {
        return (String::new(), Vec::new());
    };
    let named = problem.remedies.into_iter().filter_map(|one| one.detail);
    (problem.code.as_str().to_owned(), named.collect())
}

/// The command that starts the service invitations are answered by.
const STARTS_IT: &str = "lemonfiber up --service decline";

/// The command that keeps a lost device out and finishes the reset.
const FINISHES_IT: &str = "lemonfiber reissue ana --lost --confirm";

/// The service invitations are answered by is down while a phone is lost: the account is
/// switched off at once and stays so, its old offer goes, and the same command finishes the
/// reset once the service is back.
#[tokio::test]
async fn a_lost_phone_is_kept_out_while_nothing_answers_invitations() {
    let home = Home::new(
        "lost-down",
        Lifecycle::Running,
        vec![
            (
                media::declining("page"),
                vec![Answer::Silent, media::answered(&"/invitation/{token}")],
            ),
            (requests::intake("end_sessions"), vec![media::taken()]),
        ],
    );
    home.offering();

    let first = told(home.reset(true, true).await);

    assert_eq!(
        first,
        (
            "REISSUE-7".to_owned(),
            vec![STARTS_IT.to_owned(), FINISHES_IT.to_owned()]
        )
    );
    assert_eq!(home.asked("suspend"), ["9"]);
    assert!(home.asked("reset").is_empty() && home.asked("claimable").is_empty());
    assert!(!home.offered());
    assert!(home.ended());

    let second = home.reset(true, true).await;

    assert!(second.is_ok_and(|one| one.entry.link.is_some()));
    assert_eq!(home.asked("suspend"), ["9"]);
    assert_eq!(home.asked("reset"), ["9"]);
    assert_eq!(home.asked("claimable"), ["9"]);
    assert!(home.offered());
}

/// A service that answers and does not take what it is handed keeps a new way in from being
/// made as well.
#[tokio::test]
async fn a_lost_phone_is_kept_out_where_the_offer_is_not_taken() {
    let home = Home::new(
        "lost-untaken",
        Lifecycle::Running,
        vec![(
            media::declining("apply_invitations"),
            vec![media::refusing()],
        )],
    );

    let (code, named) = told(home.reset(true, true).await);

    assert_eq!(code, "REISSUE-7");
    assert!(named.contains(&STARTS_IT.to_owned()), "{named:?}");
    assert_eq!(home.asked("suspend"), ["9"]);
    assert!(home.asked("reset").is_empty() && !home.offered());
}

/// What was said where the account is on still, after a reset for a lost device in `home`.
async fn still_on(home: &Home) -> String {
    let refused = home.reset(true, true).await.err();
    assert_eq!(
        refused.as_ref().map(|problem| problem.code.as_str()),
        Some("REISSUE-8")
    );
    let last = refused.as_ref().and_then(|problem| problem.remedies.last());
    assert_eq!(
        last.and_then(|remedy| remedy.detail.as_deref()),
        Some(FINISHES_IT)
    );
    refused.map(|problem| problem.meaning).unwrap_or_default()
}

/// The devices signed in to ana's account, and the media server ending the sessions of each.
fn two_devices() -> Vec<(&'static str, Vec<Answer>)> {
    let signed_in = ["phone", "tablet"].map(|device| Session {
        device_id: device.to_owned(),
        device: device.to_owned(),
        client: "player".to_owned(),
        last_seen: None,
    });
    vec![
        (
            media::identity("sessions"),
            vec![media::answered(&signed_in)],
        ),
        (media::serve("sign_out"), vec![media::taken()]),
        (requests::intake("end_sessions"), vec![media::taken()]),
    ]
}

/// A media server that says it switched the account off and holds it on is asked once more, and
/// is never said to have done it.
#[tokio::test]
async fn an_account_said_to_be_off_and_held_on_is_not_said_to_be_off() {
    let mut routes = two_devices();
    routes.push((media::declining("page"), vec![Answer::Silent]));
    let home = Home::new("lost-held-on", Lifecycle::Running, routes);
    let home = home.over(media::losing(home.http.clone(), "suspend", usize::MAX));

    let said = still_on(&home).await;

    assert!(said.contains("does not say that it is"), "{said}");
    assert_eq!(home.asked("suspend"), ["9", "9"]);
    assert_eq!(home.signed_out(), ["phone", "tablet"]);
}

/// A media server that does not switch the account off is never said to have done it: every
/// device it names is signed out instead, and the offer it may be claimed by stays on record.
#[tokio::test]
async fn an_account_that_stays_on_has_its_devices_signed_out() {
    let mut routes = two_devices();
    routes.push((media::declining("page"), vec![Answer::Silent]));
    routes.push((media::identity("suspend"), vec![media::refusing()]));
    let home = Home::new("lost-still-on", Lifecycle::Running, routes);
    home.offering();

    let said = still_on(&home).await;

    assert!(said.contains("Every device it named"), "{said}");
    assert!(said.contains("whoever knows the password"), "{said}");
    assert_eq!(home.signed_out(), ["phone", "tablet"]);
    assert!(home.offered() && home.ended());
}

/// A media server that neither switches the account off nor names its devices is said to keep the
/// lost one signed in.
#[tokio::test]
async fn devices_the_media_server_does_not_name_are_said_to_be_signed_in() {
    let refusing = |operation| (media::identity(operation), vec![media::refusing()]);
    let home = Home::new(
        "lost-unnamed-devices",
        Lifecycle::Running,
        vec![
            (media::declining("page"), vec![Answer::Silent]),
            refusing("suspend"),
            refusing("sessions"),
        ],
    );

    let said = still_on(&home).await;

    assert!(said.contains("may still be signed in there"), "{said}");
    assert!(home.signed_out().is_empty());
}

/// The first device that will not be signed out keeps none of the others in, and is not called
/// signed out.
#[tokio::test]
async fn one_device_that_stays_signed_in_does_not_spare_the_next() {
    let mut routes = vec![(
        media::serve("sign_out"),
        vec![media::refusing(), media::taken()],
    )];
    routes.extend(two_devices());
    routes.push((media::declining("page"), vec![Answer::Silent]));
    routes.push((media::identity("suspend"), vec![media::refusing()]));
    let home = Home::new("lost-one-stays", Lifecycle::Running, routes);

    let said = still_on(&home).await;

    assert!(said.contains("may still be signed in there"), "{said}");
    assert_eq!(home.signed_out(), ["phone", "tablet"]);
}

/// A media server that answers nothing keeps nothing else from being ended: everybody is signed
/// out of the request service, whatever is on record of the name.
#[tokio::test]
async fn a_media_server_that_is_down_does_not_spare_the_request_service() {
    for (tag, recorded) in [("lost-server-down", true), ("lost-server-unknown", false)] {
        let home = Home::new(
            tag,
            Lifecycle::Running,
            vec![
                (media::identity("household"), vec![Answer::Silent]),
                (media::identity("suspend"), vec![Answer::Silent]),
                (requests::intake("end_sessions"), vec![media::taken()]),
            ],
        );
        if recorded {
            home.recorded(r#"{"accounts":{"9":{"name":"Ana"}}}"#);
        }

        let said = still_on(&home).await;

        assert!(said.contains("could not be told"), "{said}");
        assert!(said.contains("may still be signed in there"), "{said}");
        assert!(said.contains("Everybody is signed out of"), "{said}");
        assert!(home.ended());
        assert!(home.asked("suspend").is_empty());
    }
}

/// Where the media server does not say who is in the household, what lemonfiber itself holds ends
/// for the one person on record under the name, and the media server is asked to change nothing.
#[tokio::test]
async fn a_name_on_record_ends_only_what_is_lemonfibers_own() {
    lost_by_record("switched", Home::running, "REISSUE-8").await;
}

/// A request service that is down keeps the account from being switched off no more than any
/// other, and is not said to have signed anybody out.
#[tokio::test]
async fn a_request_service_that_is_down_does_not_spare_the_account() {
    let home = Home::new(
        "lost-requests-down",
        Lifecycle::Running,
        vec![
            (media::declining("page"), vec![Answer::Silent]),
            (requests::intake("end_sessions"), vec![Answer::Silent]),
        ],
    );

    let refused = home.reset(true, true).await.err();

    let said = refused.map(|one| (one.code.as_str().to_owned(), one.meaning));
    assert!(
        said.as_ref()
            .is_some_and(|(code, meaning)| code == "REISSUE-7"
                && meaning.contains("could not be told")
                && !meaning.contains("Everybody is signed out of")),
        "{said:?}"
    );
    assert_eq!(home.asked("suspend"), ["9"]);
}

/// With both down each is asked all the same, and neither is said to have ended anything.
#[tokio::test]
async fn both_being_down_is_said_of_each() {
    let home = Home::new(
        "lost-both-down",
        Lifecycle::Running,
        vec![
            (media::identity("household"), vec![Answer::Silent]),
            (media::identity("suspend"), vec![Answer::Silent]),
            (requests::intake("end_sessions"), vec![Answer::Silent]),
        ],
    );
    home.recorded(r#"{"accounts":{"9":{"name":"ana"}}}"#);

    let said = still_on(&home).await;

    assert!(said.contains("may still be signed in there"), "{said}");
    assert!(!said.contains("Everybody is signed out of"), "{said}");
    assert!(home.ended());
    assert!(home.asked("suspend").is_empty());
}

/// A record of accounts that cannot be read stops the reset, and never the switching off.
#[tokio::test]
async fn a_record_that_cannot_be_read_does_not_spare_the_account() {
    let home = Home::new(
        "lost-unreadable",
        Lifecycle::Running,
        vec![(requests::intake("end_sessions"), vec![media::taken()])],
    );
    home.recorded("not a record");

    let (code, named) = told(home.reset(true, true).await);

    assert_eq!(code, "REISSUE-7");
    assert_eq!(named.last().map(String::as_str), Some(FINISHES_IT));
    assert_eq!(home.asked("suspend"), ["9"]);
    assert!(home.asked("reset").is_empty() && home.ended());
}

/// An administrator is never switched off, which would take their right away, whether or not
/// another one is left: their devices are signed out, and the account is said to be on still.
#[tokio::test]
async fn an_administrator_is_signed_out_and_never_switched_off() {
    let administrator = |id: &str, name: &str| {
        let mut member = media::member(id, name, true);
        member.access.administrator = true;
        member
    };
    for (tag, members) in [
        (
            "lost-administrator",
            vec![administrator("9", "ana"), administrator("1", "owner")],
        ),
        ("lost-last-administrator", vec![administrator("9", "ana")]),
    ] {
        let mut routes = two_devices();
        routes.push((media::identity("reset"), vec![media::refusing()]));
        let home = Home::of(tag, Lifecycle::Running, routes, &members);

        let said = still_on(&home).await;

        assert!(said.contains("It administers the media server"), "{said}");
        assert!(said.contains("whoever knows the password"), "{said}");
        assert!(home.asked("suspend").is_empty());
        assert_eq!(home.signed_out(), ["phone", "tablet"]);
        assert!(home.ended());
    }
}

/// Nobody by that name is here, so nobody is signed out of anything.
#[tokio::test]
async fn a_name_nobody_has_signs_nobody_out() {
    let home = Home::of(
        "lost-nobody",
        Lifecycle::Running,
        vec![(requests::intake("end_sessions"), vec![media::taken()])],
        &[media::member("3", "bo", true)],
    );

    let (code, named) = told(home.reset(true, true).await);

    assert_eq!(code, "REISSUE-2");
    assert!(!named.contains(&FINISHES_IT.to_owned()), "{named:?}");
    assert!(home.asked("suspend").is_empty() && !home.ended());
}

/// Before it is agreed to nothing is switched off, and the command that does it all the same is
/// named beside the one that starts the service.
#[tokio::test]
async fn keeping_a_lost_phone_out_is_named_before_it_is_agreed_to() {
    let home = Home::new(
        "lost-down-asked",
        Lifecycle::Running,
        vec![(media::declining("page"), vec![Answer::Silent])],
    );

    let (code, named) = told(home.reset(true, false).await);

    assert_eq!(code, "INVITE-18");
    assert_eq!(named, [STARTS_IT, FINISHES_IT]);
    assert!(home.asked("suspend").is_empty() && home.asked("reset").is_empty());
}

/// An ordinary reset changes nothing while the service is down, and names what starts it.
#[tokio::test]
async fn an_ordinary_reset_changes_nothing_while_nothing_answers_invitations() {
    let home = Home::new(
        "not-lost-down",
        Lifecycle::Running,
        vec![(media::declining("page"), vec![Answer::Silent])],
    );
    home.offering();

    let (code, named) = told(home.reset(false, true).await);

    assert_eq!(code, "INVITE-18");
    assert_eq!(named, [STARTS_IT]);
    assert!(home.asked("suspend").is_empty() && home.asked("reset").is_empty());
    assert!(home.offered());
}

/// Where the container engine answers nothing, neither service can be asked: the account is
/// said to be on still, and the request service to keep the device.
#[tokio::test]
async fn an_engine_that_answers_nothing_is_said_of_both() {
    let home = Home::new("lost-engineless", Lifecycle::Running, Vec::new()).without_an_engine();
    home.recorded(r#"{"accounts":{"9":{"name":"ana"}}}"#);

    let said = still_on(&home).await;

    assert!(said.contains("may still be signed in there"), "{said}");
    assert!(said.contains("Nothing was done at"), "{said}");
    assert!(home.asked("suspend").is_empty() && !home.ended());
}

/// A media server whose devices cannot be signed out one by one is not said to have signed any
/// out.
#[tokio::test]
async fn devices_nothing_can_sign_out_are_said_to_be_signed_in() {
    let mut routes = two_devices();
    routes.push((media::declining("page"), vec![Answer::Silent]));
    routes.push((media::identity("suspend"), vec![media::refusing()]));
    let home = Home::new("lost-unserved", Lifecycle::Running, routes)
        .never_speaking(media::MOVED, "media.serve");

    let said = still_on(&home).await;

    assert!(said.contains("may still be signed in there"), "{said}");
    assert!(home.signed_out().is_empty());
}

/// What `home` refuses a reset of `name` with, for a `lost` device or not.
async fn refusal(home: &Home, name: &str, lost: bool) -> Option<Box<Problem>> {
    let asked = Reissuing {
        lost,
        confirm: true,
        ..Reissuing::at_the_terminal(name.to_owned())
    };
    home.run(Command::Reissue(asked)).await.err()
}

/// Where nobody is named, or the stack cannot be read, there is nothing to keep a device out
/// of, so a lost one is answered as any reset is.
#[tokio::test]
async fn with_nobody_or_nothing_to_ask_a_lost_device_is_answered_as_any_reset() {
    let home = Home::new("lost-unnamed", Lifecycle::Running, Vec::new());
    let named = refusal(&home, "", false).await;
    assert!(named.is_some());
    assert_eq!(refusal(&home, "", true).await, named);

    let home = Home::new("lost-stackless", Lifecycle::Running, Vec::new()).without_a_stack();
    let unread = refusal(&home, "ana", false).await;
    assert!(unread.is_some());
    assert_eq!(refusal(&home, "ana", true).await, unread);
}

/// Ana and the owner, both administrators.
fn administrators() -> [lemonfiber_core::ports::service::Member; 2] {
    [("9", "ana"), ("1", "owner")].map(|(id, name)| {
        let mut member = media::member(id, name, true);
        member.access.administrator = true;
        member
    })
}

/// What another administrator's reset would come to is said before it is agreed to, and nothing
/// is reset.
#[tokio::test]
async fn an_administrators_lost_device_is_said_before_it_is_agreed_to() {
    let members = administrators();
    let home = Home::of(
        "lost-administrator-asked",
        Lifecycle::Running,
        Vec::new(),
        &members,
    );
    let asked = Reissuing {
        lost: true,
        ..Reissuing::at_the_terminal("ana".to_owned())
    };

    let would = home.run(Command::Reissue(asked)).await;

    let Ok(Outcome::AdministratorReset(would)) = would else {
        unreachable!("an administrator is answered with their own reset: {would:?}")
    };
    assert!(would.rehearsed && would.password.is_none() && !would.restored);
    assert!(!would.signed_out.is_empty());
    assert!(home.asked("reset").is_empty() && !home.ended());
}

/// An administrator gets no link, so the service that answers one is not needed to reset them.
#[tokio::test]
async fn an_administrator_is_reset_without_the_service_that_answers_links() {
    let members = administrators();
    let home = Home::of(
        "administrator-unanswered",
        Lifecycle::Running,
        Vec::new(),
        &members,
    )
    .unkeyed(DECLINE);

    let done = home
        .run(Command::Reissue(Reissuing::at_the_terminal(
            "ana".to_owned(),
        )))
        .await;

    let Ok(Outcome::AdministratorReset(done)) = done else {
        unreachable!("an administrator is answered with their own reset: {done:?}")
    };
    assert!(done.password.is_some());
    assert_eq!(home.asked("reset"), ["9"]);
}

/// A request service that cannot be asked, and one the engine would not stop, are each said to
/// keep the device, though its person was given a new way in.
#[tokio::test]
async fn a_request_service_that_is_not_asked_is_said_to_keep_the_device() {
    let unasked = Home::new("lost-unkeyed", Lifecycle::Running, Vec::new()).unkeyed(REQUESTS);
    let unstopped = Home::new("lost-unstopped", Lifecycle::Running, Vec::new()).stopping_nothing();
    for (home, told) in [
        (unasked, "could not be asked"),
        (unstopped, "Nobody could be signed out of"),
    ] {
        let done = home.reset(true, true).await;

        let places = done.map(|done| done.entry.signed_out).unwrap_or_default();
        assert!(
            places.iter().any(|one| one.said.contains(told)),
            "{places:?}"
        );
        assert!(!home.ended());
    }
}
