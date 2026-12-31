use super::invitation;
use crate::render::fixtures::drawn_under;
use lemonfiber_core::app::Outcome;
use lemonfiber_core::asking::Policy;
use lemonfiber_core::model::{
    Applied, Invitation, InvitationEntry, InvitationStanding, LimitPart, LimitStands, Linked,
    NotTakenBack, StuckReport,
};
use lemonfiber_core::ports::service::Unrated;

fn offered(withdrawn: Vec<String>) -> Invitation {
    Invitation {
        name: "ana".to_owned(),
        address: "http://192.168.1.20:8096".to_owned(),
        join: None,
        unjoinable: None,
        caution: None,
        hours: 48,
        withdrawn,
        suspended: Vec::new(),
        not_taken_back: Vec::new(),
        rehearsed: false,
        standing: InvitationStanding::Made,
        linked: Linked::Made,
        entry: InvitationEntry::default(),
        applied: None,
    }
}

/// An invitation whose address is a number, which a router can hand elsewhere.
fn numbered() -> Invitation {
    Invitation {
        caution: Some(
            "That address is a number, and routers hand out different \
                       ones — so it can stop working."
                .to_owned(),
        ),
        ..offered(Vec::new())
    }
}

/// The same invitation, said by a run that wrote nothing.
fn rehearsed(withdrawn: Vec<String>) -> Invitation {
    Invitation {
        rehearsed: true,
        ..offered(withdrawn)
    }
}

/// The same person, whose invitation was already out and still stands.
fn waiting() -> Invitation {
    Invitation {
        standing: InvitationStanding::Waiting,
        ..offered(Vec::new())
    }
}

/// The same person, who has already set a password.
fn joined() -> Invitation {
    Invitation {
        standing: InvitationStanding::Joined,
        ..offered(Vec::new())
    }
}

/// The same person, whose password has just been taken off.
fn reset() -> Invitation {
    Invitation {
        standing: InvitationStanding::Reset,
        ..offered(Vec::new())
    }
}

/// A reset says what stopped working, and what it costs to leave it.
///
/// Both halves matter and neither is obvious from the other. The first is what the
/// operator is about to be asked — why the old password does not open it. The second
/// is the consequence they have to be able to pass on: this window ends in the
/// account being **switched off** until the operator does it again, and unlike an
/// invitation nobody took up, that account is one somebody has watched on. "Lapses" is
/// not a strong enough word for that, so this view does not use it here.
#[test]
fn a_reset_says_what_stopped_working_and_what_leaving_it_costs() {
    let said = invitation(&reset()).text();

    assert!(
        said.contains("old password no longer works"),
        "a reset did not say the thing the person will ask about: {said}"
    );
    assert!(
        said.contains("48 hours")
            && said.contains("nobody gets in to it until you invite them again"),
        "a reset did not say the window or what happens at the end of it: {said}"
    );
    assert!(
        said.contains("the password they choose"),
        "a reset left out how to claim the account again: {said}"
    );
    assert!(
        said.contains('\u{2588}'),
        "a reset lost the code that makes the address easy to take: {said}"
    );
}

/// An invitation still standing is a message to send again, not a refusal.
///
/// Offering somebody twice is a thing operators do — the first message went
/// unanswered, or they forgot — and what they want is the thing to send. Its link is a new
/// one, so they are told that the one they sent first opens nothing.
#[test]
fn an_invitation_still_standing_is_handed_over_again() {
    let said = invitation(&waiting()).text();

    assert!(
        said.contains("already invited") && said.contains("an older one opens nothing"),
        "{said}"
    );
    assert!(said.contains("http://192.168.1.20:8096"), "{said}");
    assert!(
        said.contains('\u{2588}'),
        "the message to send again lost the code that makes it easy: {said}"
    );
}

/// Somebody already in the house is told so, and asked to claim nothing. The address
/// they sign in at is still offered as a code beside its text.
#[test]
fn somebody_already_in_the_house_is_asked_to_claim_nothing() {
    let said = invitation(&joined()).text();

    assert!(said.contains("already in the house"), "{said}");
    assert!(
        !said.contains("password they choose"),
        "somebody already in was told to claim an account: {said}"
    );
    assert!(said.contains("To sign in from a browser, this:"), "{said}");
}

/// The personal link comes first, and each address is offered as a code of its own, labelled,
/// in the order they are said.
#[test]
fn each_address_is_offered_as_a_labelled_code_the_personal_link_first() {
    let report = Invitation {
        join: Some("lemonfiber://join?address=x&name=ana&claim=c".to_owned()),
        entry: InvitationEntry {
            link: Some("http://192.168.1.20:5056/invitation/7f3c".to_owned()),
            code: Some("bcdfghjkmn".to_owned()),
            with_code: true,
            ..InvitationEntry::default()
        },
        ..offered(Vec::new())
    };
    let said = invitation(&report).text();

    let at = |text: &str| said.find(text);
    assert!(
        said.contains("  lemonfiber://join?address=x&name=ana&claim=c"),
        "{said}"
    );
    let order = [
        at("To choose a password or decline, point their phone's camera at this:"),
        at("To open it in the app, point their phone's camera at this:"),
        at("To sign in from a browser, this:"),
    ];
    assert!(order.iter().all(Option::is_some), "{said}");
    assert!(order.is_sorted(), "{said}");
    for (label, text) in [
        (
            "To open it in the app, point their phone's camera at this:",
            "lemonfiber://join?address=x&name=ana&claim=c",
        ),
        ("To sign in from a browser, this:", report.address.as_str()),
        (
            "To choose a password or decline, point their phone's camera at this:",
            "http://192.168.1.20:5056/invitation/7f3c",
        ),
    ] {
        assert!(drawn_under(&said, label, text), "{label} {text} in {said}");
    }
}

/// Where there is no join link, why is said with the invitation, and no code for one
/// is drawn.
#[test]
fn why_there_is_no_join_link_is_said_with_the_invitation() {
    let said = invitation(&Invitation {
        unjoinable: Some("The app cannot be handed this invitation, because x.".to_owned()),
        ..offered(Vec::new())
    })
    .text();

    assert!(
        said.contains("  The app cannot be handed this invitation, because x."),
        "{said}"
    );
    assert!(!said.contains("To open it in the app"), "{said}");
}

/// What the sweep took back is said whatever was found under the name asked for.
///
/// The withdrawals are other people's, and an operator who invited somebody last
/// week is owed them regardless of whose invitation this run was about.
#[test]
fn withdrawals_are_named_even_where_the_person_was_already_in() {
    let already_in = Invitation {
        withdrawn: vec!["bo".to_owned()],
        suspended: Vec::new(),
        ..joined()
    };

    let said = invitation(&already_in).text();

    assert!(said.contains("withdrawn"), "{said}");
    assert!(said.contains("bo"), "{said}");
}

/// The answer first: who, then the one address to send.
///
/// An operator reading two lines has the message they need to pass on. Anything
/// that pushed the address further down would make them read to find it.
#[test]
fn the_name_is_the_first_line_and_the_address_the_second() {
    let said = invitation(&offered(Vec::new())).text();
    let mut lines = said.lines();

    assert!(
        lines.next().is_some_and(|first| first.contains("ana")),
        "{said}"
    );
    assert_eq!(lines.next(), Some("  http://192.168.1.20:8096"));
}

/// What they are owed before they accept, said where they are being asked.
///
/// Telling somebody afterwards is telling them once they have already put their
/// watching on a machine somebody else administers.
#[test]
fn the_operator_is_told_to_pass_on_that_watching_is_visible() {
    let said = invitation(&offered(Vec::new())).text();

    assert!(
        said.contains("can see what they watch"),
        "the household is not told the operator can see what they watch: {said}"
    );
}

/// Where the address works is said beside it, not left to be discovered.
///
/// Somebody who tries it from mobile data and is told nothing reads a working
/// invitation as a dead link.
#[test]
fn the_invitation_says_the_address_works_at_home_only() {
    let said = invitation(&offered(Vec::new())).text();
    let address = said.lines().position(|line| line.contains("192.168.1.20"));
    let where_it_works = said.lines().position(|line| line.contains("home network"));

    assert!(
        where_it_works.is_some_and(|note| address.is_some_and(|at| note == at + 1)),
        "where the address works must sit beside it: address {address:?}, note {where_it_works:?}"
    );
}

/// The address is drawn as well as written, and after it.
#[test]
fn the_address_is_drawn_for_a_camera_as_well_as_written() {
    let said = invitation(&offered(Vec::new())).text();
    let written = said.lines().position(|line| line.contains("192.168.1.20"));
    let drawn = said.lines().position(|line| line.contains('\u{2588}'));

    assert!(
        written.is_some_and(|written| drawn.is_some_and(|drawn| drawn > written)),
        "written at {written:?}, drawn at {drawn:?}: it needs to be both, in that order"
    );
}

/// An address too long to draw still gets the words.
///
/// The code is the convenience; the address and the name are the message. A
/// drawing that could not be made must not take the sentence with it.
#[test]
fn an_address_too_long_to_draw_still_carries_the_words() {
    let mut far_too_long = offered(Vec::new());
    far_too_long.address = format!("http://{}", "h".repeat(8000));

    let said = invitation(&far_too_long).text();

    assert!(said.contains("ana"), "{}", &said[..said.len().min(200)]);
    assert!(
        !said.contains('\u{2588}'),
        "an address that fits in no code was drawn as one anyway"
    );
}

/// Reached the way every surface reaches it, not only by calling the renderer.
#[test]
fn the_dispatch_draws_an_invitation() {
    let said = crate::render::shaped(&lemonfiber_core::app::Outcome::Invitation(offered(
        Vec::new(),
    )))
    .text();

    assert!(said.contains("ana"), "{said}");
}

/// An invitation taken back is reported rather than done quietly.
///
/// Somebody who invited a person last week and heard nothing would otherwise have
/// no way to learn the account is gone.
#[test]
fn invitations_taken_back_are_named() {
    let said = invitation(&offered(vec!["bo".to_owned()])).text();

    assert!(said.contains("withdrawn"), "{said}");
    assert!(
        said.contains("bo"),
        "the one taken back was not named: {said}"
    );
}

/// What is worth knowing about the address travels with the address.
///
/// This is the copy somebody keeps. A bookmark made from a number stops working
/// when the router hands it elsewhere, and the person it stops working for is
/// not the one who could find out why.
#[test]
fn an_address_that_is_a_number_carries_its_warning() {
    let said = invitation(&numbered()).text();

    assert!(said.contains("routers hand out different"), "{said}");
    assert!(
        !invitation(&offered(Vec::new()))
            .text()
            .contains("routers hand out different"),
        "an address that is a name was warned about anyway"
    );
}

/// A rehearsal says so before anything that reads as an account that exists.
#[test]
fn a_rehearsal_says_nothing_was_made_before_it_says_anything_else() {
    let said = invitation(&rehearsed(Vec::new())).text();

    assert!(
        said.lines()
            .next()
            .is_some_and(|first| first.contains("Nothing was made")),
        "a run that wrote nothing opened as though it had: {said}"
    );
}

/// What a rehearsal would take back is said as *would*, not as done.
///
/// The same list under the same heading is the difference between telling an
/// operator an account is gone and telling them it is about to be.
#[test]
fn a_rehearsal_says_what_would_be_withdrawn_rather_than_what_was() {
    let said = invitation(&rehearsed(vec!["bo".to_owned()])).text();

    assert!(said.contains("would be withdrawn"), "{said}");
    assert!(
        !said.contains("have been withdrawn"),
        "a rehearsal reported taking an account back: {said}"
    );
}

/// A link that could not be made is said, and says there is nothing to undo.
///
/// The fear on reading that a second service was unreachable is that half a thing
/// was made and somebody has to go and tidy it up. Nothing was, so it says so.
#[test]
fn a_link_that_could_not_be_made_is_said_and_says_nothing_needs_undoing() {
    let unlinked = Invitation {
        linked: Linked::NotYet,
        ..offered(Vec::new())
    };

    let text = invitation(&unlinked).text();
    assert!(
        text.contains("can watch but cannot ask for anything yet"),
        "{text}"
    );
    assert!(text.contains("Nothing is half-made"), "{text}");
}

/// The ordinary case says nothing about it, and neither does a rehearsal.
///
/// A member the request service already knows about needs no line: the invitation
/// is what the operator is reading, and a sentence that is true of every ordinary
/// run is one they learn to skip — taking the unusual one with it.
#[test]
fn a_link_that_was_made_or_never_tried_says_nothing_about_it() {
    for report in [
        offered(Vec::new()),
        Invitation {
            linked: Linked::NotTried,
            ..offered(Vec::new())
        },
    ] {
        let text = invitation(&report).text();
        assert!(
            !text.contains("cannot ask for anything yet"),
            "an ordinary invitation explained a link nobody asked about: {text}"
        );
    }
}

/// Somebody already in the house is told it too, on the path that returns early.
///
/// Both endings of this view go through one footer, so a caveat owed on one is
/// owed on the other — this is what holds that, since the early return is the
/// place it would be forgotten.
#[test]
fn somebody_already_here_is_told_about_the_link_as_well() {
    let unlinked = Invitation {
        linked: Linked::NotYet,
        ..joined()
    };

    // Bound once rather than called again in the message: an argument only
    // evaluated on failure is a line the coverage gate never sees run.
    let text = invitation(&unlinked).text();
    assert!(text.contains("cannot ask for anything yet"), "{text}");
}

/// An account switched off rather than removed is named apart from the ones removed.
///
/// The two are different news: one is gone, and one is waiting for a reissue.
#[test]
fn a_reset_switched_off_is_named_apart_from_one_removed() {
    let done = Invitation {
        suspended: vec!["cy".to_owned()],
        ..offered(vec!["bo".to_owned()])
    };
    let would = Invitation {
        rehearsed: true,
        ..done.clone()
    };

    let said = invitation(&done).text();
    let rehearsal = invitation(&would).text();

    assert!(said.contains("have been switched off and kept"), "{said}");
    assert!(said.contains("  cy"), "{said}");
    assert!(said.contains("have been withdrawn"), "{said}");
    assert!(
        rehearsal.contains("would be switched off and kept"),
        "{rehearsal}"
    );
    assert!(
        !invitation(&offered(Vec::new()))
            .text()
            .contains("switched off"),
        "a run that switched nothing off said it had"
    );
}

#[test]
fn nothing_is_said_about_withdrawals_where_there_were_none() {
    let said = invitation(&offered(Vec::new())).text();

    assert!(
        !said.contains("withdrawn"),
        "a run that took nothing back said it had: {said}"
    );
}

/// A rehearsal mints no link, and says that one comes with the real run.
#[test]
fn a_rehearsal_says_the_link_comes_with_the_real_run() {
    let said = invitation(&rehearsed(Vec::new())).text();
    assert!(said.contains(super::NO_LINK_YET), "{said}");

    let already = Invitation {
        rehearsed: true,
        ..joined()
    };
    assert!(!invitation(&already).text().contains(super::NO_LINK_YET));
}

/// What a narrowed member is offered, as a rehearsal hands it back.
fn narrowing(asking: Option<Policy>, requesting: Linked) -> Invitation {
    Invitation {
        applied: Some(Applied {
            stands: None,
            not_held: Vec::new(),
            narrower: Vec::new(),
            every_library: false,
            limit: Some("nothing above about 12".to_owned()),
            libraries: vec!["Films".to_owned()],
            unrated: Unrated::HeldBack,
            requesting,
            asking,
            filtering: "These limits are a content filter, not a lock".to_owned(),
        }),
        ..rehearsed(Vec::new())
    }
}

/// A rehearsal states what the invitation grants before it is sent: what they may
/// watch, what becomes of what they ask for, and what a limit here is not.
#[test]
fn a_rehearsal_states_what_the_invitation_grants() {
    let said = invitation(&narrowing(Some(Policy::EverythingWaits), Linked::Made)).text();

    assert!(
        said.contains("They may watch: Films; nothing above about 12; nothing unrated"),
        "{said}"
    );
    assert!(
        said.contains(&format!(
            "What they ask for: {}",
            Policy::EverythingWaits.means()
        )),
        "{said}"
    );
    assert!(said.contains("not a lock"), "{said}");
}

/// A request service that would not hold them is said, rather than left to read as
/// nothing to ask for.
#[test]
fn what_they_ask_for_not_held_is_said() {
    let said = invitation(&narrowing(None, Linked::NotYet)).text();

    assert!(said.contains(super::NOT_HELD), "{said}");
    assert!(!said.contains(Policy::EverythingWaits.means()), "{said}");
}

/// An offer naming no library lets them watch every library, and says so.
#[test]
fn an_offer_naming_no_library_lets_them_watch_every_library() {
    let mut everywhere = narrowing(Some(Policy::EverythingWaits), Linked::Made);
    if let Some(applied) = everywhere.applied.as_mut() {
        applied.every_library = true;
        applied.libraries.clear();
    }
    let said = invitation(&everywhere).text();

    assert!(
        said.contains("They may watch: every library; nothing above about 12"),
        "{said}"
    );
}

/// What the media server did not keep is named with how to set it again, and what could not be
/// read is said not to be known. What stands is said without either.
#[test]
fn a_limit_that_does_not_stand_is_said_with_how_to_set_it_again() {
    let held = |stands: LimitStands, not_held: Vec<LimitPart>| {
        let mut report = narrowing(None, Linked::NotTried);
        report.applied = report.applied.map(|applied| Applied {
            stands: Some(stands),
            not_held,
            ..applied
        });
        invitation(&report).text()
    };
    let differs = held(LimitStands::Differs, vec![LimitPart::AgeLimit]);
    assert!(
        differs.contains("did not keep the age limit") && differs.contains("same command again"),
        "{differs}"
    );
    let unread = held(LimitStands::NotKnown, Vec::new());
    assert!(unread.contains("not known whether"), "{unread}");
    let stands = held(LimitStands::AsAsked, Vec::new());
    assert!(!stands.contains("same command again"), "{stands}");
}

/// A limit the media server keeps closer than it was chosen is said, without advice to try again.
#[test]
fn a_limit_kept_closer_than_chosen_is_said_without_trying_again() {
    let mut report = narrowing(None, Linked::NotTried);
    if let Some(applied) = report.applied.as_mut() {
        applied.stands = Some(LimitStands::AsAsked);
        applied.narrower = vec![LimitPart::AgeLimit];
    }
    let said = invitation(&report).text();

    assert!(
        said.contains("less than you chose, as said above: the age limit"),
        "{said}"
    );
    assert!(!said.contains("same command again"), "{said}");
}

/// Somebody who may open no library is not said to open every one.
#[test]
fn somebody_who_opens_no_library_is_said_to_open_none() {
    let mut closed = narrowing(None, Linked::NotTried);
    if let Some(applied) = closed.applied.as_mut() {
        applied.libraries.clear();
    }

    assert!(invitation(&closed)
        .text()
        .contains("They may watch: no library"));
}

/// An account that was not taken back is named with whether it can still be opened.
#[test]
fn an_account_that_was_not_taken_back_is_named() {
    let report = Invitation {
        not_taken_back: vec![
            NotTakenBack {
                name: "bo".to_owned(),
                known: true,
            },
            NotTakenBack {
                name: "cy".to_owned(),
                known: false,
            },
        ],
        ..offered(Vec::new())
    };
    let said = invitation(&report).text();

    for one in &report.not_taken_back {
        assert!(said.contains(&one.said()), "{said}");
    }
}

/// Where the request service was never asked to hold them, nothing is said about what
/// becomes of what they ask for.
#[test]
fn what_they_ask_for_is_not_mentioned_where_nothing_was_asked_of_the_request_service() {
    for requesting in [Linked::Made, Linked::NotTried] {
        let said = invitation(&narrowing(None, requesting)).text();

        assert!(said.contains("They may watch: Films"), "{said}");
        assert!(!said.contains("What they ask for:"), "{said}");
    }
}

/// An offer that set nothing about access says nothing about it.
#[test]
fn an_offer_that_set_nothing_says_nothing_about_access() {
    let said = invitation(&rehearsed(Vec::new())).text();

    assert!(!said.contains("They may watch:"), "{said}");
    assert!(!said.contains("What they ask for:"), "{said}");
}

#[test]
fn an_invitation_is_said_as_offered_and_any_other_outcome_says_nothing_here() {
    assert_eq!(
        super::offered(&Outcome::Invitation(waiting())).text(),
        invitation(&waiting()).text()
    );
    assert!(super::offered(&Outcome::Stuck(StuckReport::default()))
        .text()
        .is_empty());
}

/// Somebody whose account is held outside the stack is told where they accept, and nothing of a
/// link or a password chosen here.
#[test]
fn somebody_shared_with_is_told_where_they_accept() {
    for (standing, words) in [
        (InvitationStanding::Made, "is invited"),
        (InvitationStanding::Waiting, "was already invited"),
    ] {
        let report = Invitation {
            standing,
            rehearsed: true,
            entry: InvitationEntry {
                own_account: Some("accounts.example".to_owned()),
                ..InvitationEntry::default()
            },
            ..offered(Vec::new())
        };

        let said = invitation(&report).text();
        let before = Invitation {
            entry: InvitationEntry {
                shared_before: true,
                ..report.entry.clone()
            },
            ..report
        };

        assert!(said.contains(words), "{said}");
        assert!(said.contains("accept it at accounts.example"), "{said}");
        assert!(!said.contains("shared with them already"), "{said}");
        let said_before = invitation(&before).text();
        assert!(
            said_before.contains("shared with them already, and not by lemonfiber")
                && said_before.contains("taken back too"),
            "{said_before}"
        );
        assert!(
            said.contains("the account they have at accounts.example"),
            "{said}"
        );
        assert!(
            !said.contains("link") && !said.contains("password"),
            "{said}"
        );
    }
}
