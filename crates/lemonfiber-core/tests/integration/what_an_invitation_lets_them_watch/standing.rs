//! What the media server holds of a limit after it said that it took it.

use std::sync::Arc;

use super::{a_household_of, a_server_holding_nobody, answering, driving};
use lemonfiber_core::app::{Allowance, Outcome};
use lemonfiber_core::model::{Applied, LimitPart, LimitStands};
use lemonfiber_core::ports::http::Http as _;
use lemonfiber_core::ports::service::{Member, Unrated};
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_testing::media;

/// What an invitation held to twelve and to `libraries` asks for.
fn twelve(libraries: &[&str]) -> Allowance {
    Allowance {
        libraries: libraries.iter().map(|one| (*one).to_owned()).collect(),
        age_limit: Some(12),
        unrated: None,
    }
}

/// Ana in the household already, opening the films alone and held to no age.
fn ana_at_home() -> Member {
    let mut ana = media::member("9", "ana", true);
    ana.access.every_library = false;
    ana.access.libraries = vec!["db4c17".to_owned()];
    ana
}

/// What the answer says Ana may watch.
fn applied(made: Option<Outcome>) -> Option<Applied> {
    match made {
        Some(Outcome::Invitation(invitation)) => invitation.applied,
        _ => None,
    }
}

/// A limit the media server lost is written once more, and the invitation says it stands.
#[tokio::test]
async fn a_limit_that_was_lost_once_is_written_again() {
    let server = media::losing(a_server_holding_nobody(), "claimable", 1);

    let (sent, made) = driving("lost-once", server, twelve(&["Films"])).await;

    assert_eq!(media::asked_about(&sent, "claimable"), ["9", "9"]);
    let said = applied(made);
    assert_eq!(
        said.as_ref().and_then(|said| said.stands),
        Some(LimitStands::AsAsked)
    );
    assert!(said.is_some_and(|said| said.libraries == ["Films"] && !said.every_library));
}

/// An invitation whose limit does not stand after a second try, or cannot be read back, is not
/// handed out, and its account is taken back.
#[tokio::test]
async fn an_invitation_is_not_handed_out_while_its_limit_does_not_stand() {
    let lost = media::losing(a_server_holding_nobody(), "claimable", usize::MAX);
    let unread = {
        let server = a_server_holding_nobody();
        let refusing = Fake::always(media::refusing());
        let written = Arc::new(std::sync::atomic::AtomicBool::new(false));
        Fake::handing(move |request| {
            use std::sync::atomic::Ordering::SeqCst;
            if request.url.ends_with(media::identity("claimable")) {
                written.store(true, SeqCst);
            }
            let unread =
                written.load(SeqCst) && request.url.ends_with(media::identity("household"));
            let answering = Arc::clone(if unread { &refusing } else { &server });
            Box::pin(async move { answering.send(&request).await })
        })
    };
    for (scratch, server) in [("lost-for-good", lost), ("lost-unread", unread)] {
        let (sent, made) = driving(scratch, server, twelve(&[])).await;

        assert!(made.is_none(), "{scratch}: an invitation was handed out");
        assert_eq!(media::asked(&sent, "claimable").len(), 2, "{scratch}");
        assert_eq!(media::asked_about(&sent, "withdraw"), ["9"], "{scratch}");
    }
}

/// Where no limit was asked for nothing is read back, and nothing holds the invitation up.
#[tokio::test]
async fn an_invitation_without_a_limit_waits_for_nothing() {
    let server = media::losing(a_server_holding_nobody(), "claimable", usize::MAX);

    let (sent, made) = driving("no-limit", server, Allowance::default()).await;

    assert!(made.is_some());
    assert_eq!(media::asked(&sent, "claimable").len(), 1);
}

/// An account that was switched off before is switched off again where its limit does not stand.
#[tokio::test]
async fn an_account_that_was_off_is_off_again_where_its_limit_does_not_stand() {
    let mut ana = media::member("9", "ana", false);
    ana.access.disabled = true;
    let server = media::losing(a_household_of(&[ana]), "claimable", usize::MAX);

    let (sent, made) = driving("off-again", server, twelve(&[])).await;

    assert!(made.is_none());
    assert_eq!(media::asked_about(&sent, "suspend"), ["9"]);
    assert!(media::asked(&sent, "withdraw").is_empty());
}

/// Somebody already in the household is said to be held to what the media server holds: the
/// libraries nobody mentioned too.
#[tokio::test]
async fn what_a_member_may_watch_is_what_the_server_holds() {
    let (_, made) = driving("held", a_household_of(&[ana_at_home()]), twelve(&[])).await;

    let said = applied(made).unwrap_or_else(|| unreachable!("a limit was asked for"));
    assert_eq!(said.stands, Some(LimitStands::AsAsked));
    assert!(!said.every_library && said.libraries == ["Films"]);
    assert!(said.limit.is_some_and(|limit| limit.contains("12A")));
    assert_eq!(said.unrated, Unrated::HeldBack);
}

/// Where a member's limit does not stand after a second try, the answer says what the media
/// server holds instead and which parts it did not keep.
#[tokio::test]
async fn a_members_limit_that_does_not_stand_is_said_with_what_is_held() {
    let server = media::losing(a_household_of(&[ana_at_home()]), "allow", usize::MAX);

    let (sent, made) = driving("not-held", server, twelve(&["Shows"])).await;

    assert_eq!(media::asked(&sent, "allow").len(), 2);
    let said = applied(made).unwrap_or_else(|| unreachable!("a member keeps their account"));
    assert_eq!(said.stands, Some(LimitStands::Differs));
    assert_eq!(
        said.not_held,
        [
            LimitPart::Libraries,
            LimitPart::AgeLimit,
            LimitPart::Unrated
        ]
    );
    assert_eq!(said.libraries, ["Films"]);
    assert_eq!(said.limit, None);
    assert_eq!(said.unrated, Unrated::LetThrough);
}

/// A household server that keeps the age `asked` as `kept`.
fn keeping_an_age(asked: u32, kept: u32) -> Arc<Fake> {
    let server = a_server_holding_nobody();
    Fake::handing(move |mut request| {
        if request.url.ends_with(media::identity("claimable")) {
            request.body = request.body.map(|body| {
                body.replace(
                    &format!("\"age_limit\":{asked}"),
                    &format!("\"age_limit\":{kept}"),
                )
            });
        }
        let server = Arc::clone(&server);
        Box::pin(async move { server.send(&request).await })
    })
}

/// A server that keeps an age lower than the one asked for, or a higher one that admits no
/// certificate more, as Plex gives ten back as eleven, holds nothing up. Only what is less is
/// said to be.
#[tokio::test]
async fn an_age_that_admits_no_more_is_handed_out() {
    for (scratch, asked, kept, narrower) in [
        ("kept-lower", 15, 12, vec![LimitPart::AgeLimit]),
        ("ten-as-eleven", 10, 11, vec![]),
    ] {
        let allowance = Allowance {
            age_limit: Some(asked),
            ..twelve(&[])
        };

        let (_, made) = driving(scratch, keeping_an_age(asked, kept), allowance).await;

        let said = applied(made).unwrap_or_else(|| unreachable!("the invitation is handed out"));
        assert_eq!(said.stands, Some(LimitStands::AsAsked), "{scratch}");
        assert_eq!(said.narrower, narrower, "{scratch}");
        assert!(said.not_held.is_empty(), "{scratch}");
        assert!(said
            .limit
            .is_some_and(|limit| limit.contains(&kept.to_string())));
    }
}

/// A rehearsal says what would be held, and nothing of how it stands.
#[tokio::test]
async fn a_rehearsal_says_what_would_be_held() {
    for (scratch, server, libraries) in [
        (
            "would-member",
            a_household_of(&[ana_at_home()]),
            vec!["Films"],
        ),
        ("would-new", a_server_holding_nobody(), Vec::new()),
    ] {
        let (_, made) = answering(scratch, server, twelve(&[]), false).await;

        let said = applied(made).unwrap_or_else(|| unreachable!("a limit was asked for"));
        assert_eq!(said.stands, None, "{scratch}");
        assert_eq!(said.every_library, libraries.is_empty(), "{scratch}");
        assert_eq!(said.libraries, libraries, "{scratch}");
    }
}

/// A media server that names no certificates holds up no invitation whose age it keeps as asked.
#[tokio::test]
async fn a_server_without_certificates_hands_an_age_limit_out() {
    let mut routes = vec![(media::identity("ratings"), vec![media::refusing()])];
    routes.extend(media::household(&[], &super::ana(), &[]));
    let server = media::keeping(Fake::by_path_in_turn(routes));

    let (sent, made) = driving("no-certificates", server, twelve(&[])).await;

    assert_eq!(media::asked(&sent, "claimable").len(), 1);
    assert_eq!(
        applied(made).and_then(|said| said.stands),
        Some(LimitStands::AsAsked)
    );
}

/// A media server that does not name its libraries costs their names and not the answer.
#[tokio::test]
async fn a_library_the_server_does_not_name_is_said_by_its_identifier() {
    let mut routes = vec![(media::identity("libraries"), vec![Answer::reply(500, "no")])];
    routes.extend(media::household(&[ana_at_home()], &ana_at_home(), &[]));
    let server = media::keeping(Fake::by_path_in_turn(routes));

    let (_, made) = driving("unnamed", server, twelve(&[])).await;

    assert!(applied(made).is_some_and(|said| said.libraries == ["db4c17"]));
}
