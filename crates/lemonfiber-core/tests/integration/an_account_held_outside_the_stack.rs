//! A household whose accounts a service outside the stack holds: inviting somebody shares the
//! media server with the account they have there, and nothing here sets or resets a password.

use lemonfiber_core::app::{Allowance, Command, Inviting, Outcome};
use lemonfiber_core::error::Problem;
use lemonfiber_core::model::{
    HouseholdMember, Invitation, InvitationStanding, MemberStanding, WayIn,
};
use lemonfiber_core::ports::docker::Lifecycle;
use lemonfiber_core::ports::service::Member;
use lemonfiber_fixtures::http::Answer;
use lemonfiber_testing::{media, requests};

use crate::common::losing::Home;

/// The host that holds the accounts.
const HOST: &str = "accounts.example";

/// Somebody the media server is shared with, who accepted where `accepted`.
fn sharing(id: &str, name: &str, accepted: bool) -> Member {
    let mut member = media::member(id, name, accepted);
    member.tells_password = false;
    member.locks = None;
    member.last_seen = None;
    member
}

/// A house whose accounts are held at [`HOST`], shared with `members`, answering `first` before
/// what every other operation answers.
fn house(tag: &str, first: Vec<(&'static str, Vec<Answer>)>, members: &[Member]) -> Home {
    let mut routes = first;
    routes.push((
        media::identity("invite"),
        vec![media::answered(&sharing("9", "ana", false))],
    ));
    Home::of(tag, Lifecycle::Running, routes, members).held_at(HOST)
}

/// Ana invited, or what that would come to where not `confirm`.
fn inviting(confirm: bool, with_code: bool) -> Command {
    Command::Invite(Inviting {
        name: "ana".to_owned(),
        allowance: Allowance::default(),
        confirm,
        with_code,
    })
}

/// The invitation `ran` answered with.
fn invitation(ran: Result<Outcome, Box<Problem>>) -> Invitation {
    match ran {
        Ok(Outcome::Invitation(invitation)) => invitation,
        other => unreachable!("an offer answers with an invitation, not {other:?}"),
    }
}

/// The code `ran` was refused with, what it means and every action and command it names.
fn refused(ran: Result<Outcome, Box<Problem>>) -> (String, String, String) {
    let Err(problem) = ran else {
        return Default::default();
    };
    let named = problem.remedies.iter().map(|one| {
        format!(
            "{} {}",
            one.action,
            one.detail.as_deref().unwrap_or_default()
        )
    });
    let named: Vec<String> = named.collect();
    (
        problem.code.as_str().to_owned(),
        problem.meaning,
        named.join("\n"),
    )
}

/// Whether anything was asked of the service that serves the page a password is chosen on.
fn asked_for_a_page(home: &Home) -> bool {
    let requests = home.http.requests();
    ["page", "apply_invitations"].iter().any(|operation| {
        requests
            .iter()
            .any(|asked| asked.url.contains(media::declining(operation)))
    })
}

/// Nobody is given a password, a link or a code: the media server is shared with the account
/// they have, the offer is written down with when it runs out, and the answer says where they
/// accept it.
#[tokio::test]
async fn an_invitation_is_a_share_with_no_link_and_no_password() {
    let home = house("outside-invited", Vec::new(), &[]);

    let would = invitation(home.run(inviting(false, false)).await);
    assert!(would.rehearsed && !home.offered());
    assert_eq!(would.entry.own_account.as_deref(), Some(HOST));

    let made = invitation(home.run(inviting(true, false)).await);

    assert_eq!(made.standing, InvitationStanding::Made);
    assert_eq!(made.entry.own_account.as_deref(), Some(HOST));
    assert!(made.entry.link.is_none() && made.entry.code.is_none());
    let asked = media::asked(&home.http.requests(), "invite");
    assert_eq!(asked.len(), 1);
    assert!(asked
        .iter()
        .all(|one| one.get("password").is_none_or(serde_json::Value::is_null)));
    assert_eq!(home.asked("claimable"), ["9"]);
    assert!(home.offered() && !asked_for_a_page(&home));
}

/// A share nobody accepted yet is dated again, and one that was accepted is somebody already
/// here.
#[tokio::test]
async fn a_share_is_offered_again_until_it_is_accepted() {
    for (tag, accepted, standing, readied) in [
        ("outside-again", false, InvitationStanding::Waiting, 1),
        ("outside-joined", true, InvitationStanding::Joined, 0),
    ] {
        let home = house(tag, Vec::new(), &[sharing("9", "ana", accepted)]);
        home.offering();

        let again = invitation(home.run(inviting(true, false)).await);

        assert_eq!(again.standing, standing);
        assert!(media::asked(&home.http.requests(), "invite").is_empty());
        assert_eq!(home.asked("claimable").len(), readied);
        assert!(!asked_for_a_page(&home));
    }
}

/// A share that cannot be offered again keeps the offer it had, and one lemonfiber made no offer
/// on gets none, so nothing later takes back what somebody else shared.
#[tokio::test]
async fn a_share_that_is_not_offered_again_is_left_as_it_was() {
    for (tag, ours) in [("outside-kept", true), ("outside-not-ours", false)] {
        let refusing = vec![(media::identity("claimable"), vec![media::refusing()])];
        let home = house(tag, refusing, &[sharing("9", "ana", false)]);
        if ours {
            home.offering();
        }

        let (code, ..) = refused(home.run(inviting(true, false)).await);

        assert_eq!(code, "INVITE-10");
        assert_eq!(home.offered(), ours, "{tag}");
        assert!(home.asked("withdraw").is_empty(), "{tag}");
    }
}

/// A one-time code stands in for a password nobody here gives.
#[tokio::test]
async fn no_code_is_given_and_nothing_is_shared_for_one() {
    let home = house("outside-code", Vec::new(), &[]);

    let (code, meaning, _) = refused(home.run(inviting(true, true)).await);

    assert_eq!(code, "INVITE-19");
    assert!(meaning.contains("Nothing was made"), "{meaning}");
    assert!(media::asked(&home.http.requests(), "invite").is_empty());
}

/// A share that cannot be held to what was chosen is taken back, and one that cannot be is named
/// as what it is: something its person can still accept.
#[tokio::test]
async fn a_share_that_is_not_as_it_was_chosen_is_taken_back() {
    for (tag, taking_back, left) in [
        ("outside-unready", media::taken(), false),
        ("outside-stranded", media::refusing(), true),
    ] {
        let home = house(
            tag,
            vec![
                (media::identity("claimable"), vec![media::refusing()]),
                (media::identity("withdraw"), vec![taking_back]),
            ],
            &[],
        );

        let (code, _, named) = refused(home.run(inviting(true, false)).await);

        assert_eq!(code, "INVITE-10");
        assert_eq!(home.asked("withdraw"), ["9"]);
        assert_eq!(
            named.contains("can accept it all the same"),
            left,
            "{named}"
        );
        assert!(!named.contains("nobody gets in"), "{named}");
    }
}

/// A share the media server never answered for may be there all the same, and is named so.
#[tokio::test]
async fn a_share_nothing_was_said_of_is_named() {
    let silent = vec![
        (media::identity("invite"), vec![Answer::Silent]),
        (
            media::identity("household"),
            vec![media::answered(&Vec::<Member>::new()), Answer::Silent],
        ),
    ];
    let home = house("outside-unanswered", silent, &[]);

    let (_, _, named) = refused(home.run(inviting(true, false)).await);

    assert!(named.contains("may have been made all the same"), "{named}");
    assert!(named.contains("can accept it all the same"), "{named}");
}

/// Nobody's password is reset: it is at the service that holds it, and that is said with how
/// they are taken out of the household instead.
#[tokio::test]
async fn a_password_held_elsewhere_is_not_reset() {
    let home = house("outside-reset", Vec::new(), &[sharing("9", "ana", true)]);

    let (code, meaning, named) = refused(home.reset(false, false).await.map(Outcome::Invitation));

    assert_eq!(code, "REISSUE-9");
    assert!(meaning.contains("Nothing was reset"), "{meaning}");
    assert!(named.contains(HOST) && named.contains("lemonfiber remove ana"));
    for operation in ["reset", "suspend", "claimable"] {
        assert!(home.asked(operation).is_empty(), "{operation}");
    }
}

/// A lost device: before it is agreed to, what that does is named; after, everybody is signed
/// out of the request service, and the share is said to stay, whether or not the media server
/// answers.
#[tokio::test]
async fn a_lost_device_ends_what_can_be_ended_and_the_share_is_said_to_stay() {
    let ending = || (requests::intake("end_sessions"), vec![media::taken()]);
    let home = house("outside-lost", vec![ending()], &[sharing("9", "ana", true)]);

    let (code, _, named) = refused(home.reset(true, false).await.map(Outcome::Invitation));
    assert_eq!(code, "REISSUE-9");
    assert!(
        named.contains("lemonfiber reissue ana --lost --confirm"),
        "{named}"
    );
    assert!(!home.ended());

    let (code, meaning, named) = refused(home.reset(true, true).await.map(Outcome::Invitation));
    assert_eq!(code, "REISSUE-10");
    assert!(meaning.contains("can go on watching"), "{meaning}");
    assert!(meaning.contains("or of lemonfiber"), "{meaning}");
    assert!(meaning.contains("Everybody is signed out of"), "{meaning}");
    assert!(named.contains(HOST) && named.contains("lemonfiber remove ana"));
    assert!(home.ended() && home.asked("suspend").is_empty());

    let down = vec![
        ending(),
        (media::identity("household"), vec![Answer::Silent]),
    ];
    let home = house("outside-lost-down", down, &[]);
    let (code, ..) = refused(home.reset(true, true).await.map(Outcome::Invitation));
    assert_eq!(code, "REISSUE-10");
    assert!(home.ended());

    let home = house("outside-lost-nobody", vec![ending()], &[]);
    let (code, ..) = refused(home.reset(true, true).await.map(Outcome::Invitation));
    assert_eq!(code, "REISSUE-2");
    assert!(!home.ended());
}

/// The household says of each whether they accepted, as the service that holds the accounts
/// answers it, never of a password; one nobody accepted in time is taken back, and one this
/// program did not share with is left.
#[tokio::test]
async fn the_household_says_who_accepted() {
    let home = house(
        "outside-listed",
        Vec::new(),
        &[sharing("9", "ana", false), sharing("7", "bo", true)],
    );
    home.offering();
    let another = house("outside-another", Vec::new(), &[sharing("4", "cy", false)]);

    let ana = listed(&home, "ana").await;
    let bo = listed(&home, "bo").await;
    let cy = listed(&another, "cy").await;

    for (member, way, words) in [
        (&ana, WayIn::Invited, "is good still"),
        (&bo, WayIn::Password, "with the account they have at"),
        (&cy, WayIn::Invited, "did not invite them"),
    ] {
        assert_eq!(member.entry.way_in, Some(way), "{member:?}");
        let said = member.entry.way_said.clone().unwrap_or_default();
        assert!(said.contains(words) && said.contains(HOST), "{said}");
    }
    assert!(ana.entry.invited_at.is_some() && ana.entry.link_until.is_none());
    assert_eq!(bo.standing, MemberStanding::Active);
    assert!(home.asked("withdraw").is_empty() && another.asked("withdraw").is_empty());
    assert!(media::asked(&home.http.requests(), "passwords_changed").is_empty());
}

/// `name` as the household of `home` lists them.
async fn listed(home: &Home, name: &str) -> HouseholdMember {
    let said = home.run(Command::Household { member: None }).await;
    let Ok(Outcome::Household(report)) = said else {
        unreachable!("the household is read: {said:?}")
    };
    let found = report.members.into_iter().find(|one| one.name == name);
    found.unwrap_or_else(|| unreachable!("{name} is in the household"))
}
