//! A household whose accounts a service outside the stack holds: inviting somebody shares the
//! media server with the account they have there, and nothing here sets or resets a password.

use lemonfiber_core::app::{Allowance, Command, Inviting, Outcome};
use lemonfiber_core::error::Problem;
use lemonfiber_core::model::{
    HouseholdMember, HouseholdRemoval, Invitation, InvitationStanding, MemberStanding,
};
use lemonfiber_core::ports::docker::Lifecycle;
use lemonfiber_core::ports::service::{Member, TakenOut};
use lemonfiber_fixtures::http::Answer;
use lemonfiber_testing::{media, requests};

use crate::common::losing::{Home, lost_by_record};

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
    assert!(
        asked
            .iter()
            .all(|one| one.get("password").is_none_or(serde_json::Value::is_null))
    );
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
        assert!(!again.entry.shared_before, "{tag}");
        assert!(media::asked(&home.http.requests(), "invite").is_empty());
        assert_eq!(home.asked("claimable").len(), readied);
        assert!(!asked_for_a_page(&home));
    }
}

/// A share somebody else made and nobody accepted is taken up by the offer, and that is said
/// before it is done and after: it stood already, and it goes when the offer lapses.
#[tokio::test]
async fn an_open_share_somebody_else_made_is_named_as_that() {
    let home = house("outside-before", Vec::new(), &[sharing("9", "ana", false)]);

    let would = invitation(home.run(inviting(false, false)).await);
    assert!(would.rehearsed && would.entry.shared_before);
    assert!(!home.offered() && home.asked("claimable").is_empty());

    let made = invitation(home.run(inviting(true, false)).await);
    assert!(made.entry.shared_before && home.offered());
    assert!(media::asked(&home.http.requests(), "invite").is_empty());

    home.offered_hours_ago(96);
    let _ = home.run(Command::Household { member: None }).await;
    assert_eq!(home.asked("withdraw"), ["9"]);
}

/// A share that was accepted is never taken back by a lapse, whoever made it and whatever offer
/// is still on record of it.
#[tokio::test]
async fn an_accepted_share_is_never_taken_back() {
    for (tag, offered) in [("outside-accepted", true), ("outside-accepted-bare", false)] {
        let home = house(tag, Vec::new(), &[sharing("9", "ana", true)]);
        if offered {
            home.offered_hours_ago(96);
        }

        let again = invitation(home.run(inviting(true, false)).await);
        let _ = home.run(Command::Household { member: None }).await;

        assert_eq!(again.standing, InvitationStanding::Joined);
        assert!(!again.entry.shared_before);
        assert!(home.asked("withdraw").is_empty(), "{tag}");
        assert!(home.asked("suspend").is_empty(), "{tag}");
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
/// they are taken out of the household instead and what that does to their account.
#[tokio::test]
async fn a_password_held_elsewhere_is_not_reset() {
    for (tag, taken_out, does) in [
        (
            "outside-kept-there",
            TakenOut::Kept,
            "leaves their account at",
        ),
        (
            "outside-deleted",
            TakenOut::Deleted,
            "deletes their account at",
        ),
        (
            "outside-untold",
            TakenOut::NotKnown,
            "may delete their account at",
        ),
    ] {
        let mut ana = sharing("9", "ana", true);
        ana.taken_out = taken_out;
        let home = house(tag, Vec::new(), &[ana]);

        let (code, meaning, named) =
            refused(home.reset(false, false).await.map(Outcome::Invitation));

        assert_eq!(code, "REISSUE-9");
        assert!(meaning.contains("Nothing was reset"), "{meaning}");
        assert!(named.contains(HOST) && named.contains("lemonfiber remove ana"));
        assert!(named.contains(does), "{named}");
        for operation in ["reset", "suspend", "claimable"] {
            assert!(home.asked(operation).is_empty(), "{operation}");
        }

        let would = removal(home.run(removing(None)).await);
        assert!(!would.confirmed && home.asked("withdraw").is_empty());
        let done = removal(home.run(removing(Some(would.offer.clone()))).await);
        assert!(done.confirmed);
        assert_eq!(home.asked("withdraw"), ["9"]);
        for said in [&would, &done] {
            assert_eq!(said.taken_out, taken_out);
            assert_eq!(said.own_account.as_deref(), Some(HOST));
            assert!(said.watch_history.contains("is not known"));
            assert!(
                said.findings.iter().any(|one| one.contains(does)),
                "{said:?}"
            );
        }
    }
}

/// Ana taken out of the household, or what that comes to where no offer is answered.
fn removing(agreement: Option<String>) -> Command {
    Command::Remove {
        name: "ana".to_owned(),
        agreement,
    }
}

/// The removal `ran` answered with.
fn removal(ran: Result<Outcome, Box<Problem>>) -> HouseholdRemoval {
    match ran {
        Ok(Outcome::Removal(removal)) => removal,
        other => unreachable!("a removal answers with one, not {other:?}"),
    }
}

/// A lost device's sessions at lemonfiber end at that moment, whether the process that holds
/// them did it or another on this machine. Nobody else's do, and one opened after stands.
#[tokio::test]
async fn a_lost_device_ends_every_session_of_theirs_in_whichever_process() {
    for (tag, elsewhere) in [("outside-here", false), ("outside-elsewhere", true)] {
        let standing = (media::identity("standing"), vec![media::answered(&true)]);
        let members = [sharing("9", "ana", true), sharing("7", "bo", true)];
        let home = house(tag, vec![standing], &members);
        home.recorded(r#"{"accounts":{"7":{"name":"bo"}}}"#);
        let (ana, bo) = (home.session("9", 0).await, home.session("7", 0).await);
        assert!(home.admits(&ana).await && home.admits(&bo).await, "{tag}");

        let lost = if elsewhere {
            home.lost_elsewhere().await
        } else {
            home.reset(true, true).await.map(Outcome::Invitation)
        };
        let (code, meaning, _) = refused(lost);

        assert_eq!(code, "REISSUE-10");
        assert!(
            meaning.contains("ana is signed out of lemonfiber."),
            "{meaning}"
        );
        assert!(!home.admits(&ana).await, "{tag}: a lost device was let in");
        assert!(
            home.admits(&bo).await,
            "{tag}: somebody else was signed out"
        );
        let after = home.session("9", 60).await;
        assert!(home.admits(&after).await, "{tag}: nobody gets in again");
    }
}

/// Where the record that ends a session cannot be written, that is said, and no member is let in
/// on a session it may have ended.
#[tokio::test]
async fn a_session_that_could_not_be_ended_is_said_and_admits_nobody() {
    let standing = (media::identity("standing"), vec![media::answered(&true)]);
    let home = house(
        "outside-unwritten",
        vec![standing],
        &[sharing("9", "ana", true)],
    );
    let ana = home.session("9", 0).await;
    home.recorded("not a record");

    let (code, meaning, _) = refused(home.reset(true, true).await.map(Outcome::Invitation));

    assert_eq!(code, "REISSUE-10");
    assert!(
        meaning.contains("could not be signed out of lemonfiber"),
        "{meaning}"
    );
    assert!(!home.admits(&ana).await);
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
    assert!(named.contains("revokes every key made for them"), "{named}");
    assert!(!home.ended());

    let (code, meaning, named) = refused(home.reset(true, true).await.map(Outcome::Invitation));
    assert_eq!(code, "REISSUE-10");
    assert!(meaning.contains("can go on watching"), "{meaning}");
    assert!(
        meaning.contains("ana is signed out of lemonfiber."),
        "{meaning}"
    );
    assert!(meaning.contains("Everybody is signed out of"), "{meaning}");
    assert!(named.contains(HOST) && named.contains("lemonfiber remove ana"));
    assert!(home.ended() && home.asked("suspend").is_empty());

    let down = vec![
        ending(),
        (media::identity("household"), vec![Answer::Silent]),
    ];
    let home = house("outside-lost-down", down, &[]);
    let (code, meaning, _) = refused(home.reset(true, true).await.map(Outcome::Invitation));
    assert_eq!(code, "REISSUE-10");
    assert!(meaning.contains("could not be told"), "{meaning}");
    assert!(home.ended());

    let home = house("outside-lost-nobody", vec![ending()], &[]);
    let (code, ..) = refused(home.reset(true, true).await.map(Outcome::Invitation));
    assert_eq!(code, "REISSUE-2");
    assert!(!home.ended());
}

/// The same where the media server does not say who is in the household: what lemonfiber itself
/// holds ends for the one person on record under the name, and nothing at the media server.
#[tokio::test]
async fn a_name_on_record_ends_what_is_lemonfibers_own_where_the_share_stays() {
    lost_by_record("outside", house, "REISSUE-10").await;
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

    for (member, accepted, invited) in
        [(&ana, false, true), (&bo, true, false), (&cy, false, false)]
    {
        let entry = &member.entry;
        assert_eq!(entry.own_account.as_deref(), Some(HOST), "{member:?}");
        assert_eq!(entry.accepted, Some(accepted), "{member:?}");
        assert_eq!(entry.invited_at.is_some(), invited, "{member:?}");
        assert_eq!(entry.taken_out, Some(TakenOut::NotKnown));
        assert!(entry.way_in.is_none() && entry.way_said.is_none());
        assert!(entry.link_until.is_none() && entry.chosen.is_none());
    }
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
