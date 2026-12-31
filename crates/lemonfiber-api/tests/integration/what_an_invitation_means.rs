//! What a browser may ask when somebody new moves in, or when somebody already here
//! has lost the way back in.
//!
//! Two actions and one argument each — which is why they share a file rather than
//! having one apiece: everything interesting about either is who it is *for*, and a
//! reissue ends in the same invitation an invite does, so a browser has one shape to
//! render for both.
//!
//! The name is required and the refusal names the argument rather than the action,
//! which is what lets a form put the message beside the field somebody typed in
//! rather than at the top of the page.

use lemonfiber_api::actions::{named, Arguments, Refused};
use lemonfiber_core::app::{AskedWhere, Command, Inviting, Outcome, Reissuing};
use lemonfiber_core::model::{Invitation, InvitationStanding, Linked};

/// What an action came to, or nothing where it was refused.
fn command(action: &str, given: Arguments) -> Option<Command> {
    named(action, given).ok()
}

/// Why an action was refused, or nothing where it was not.
fn refusal(action: &str, given: Arguments) -> Option<Refused> {
    named(action, given).err()
}

#[test]
fn an_invitation_carries_the_name_it_is_for() {
    let with_name = Arguments {
        name: Some("ana".to_owned()),
        ..Arguments::default()
    };

    assert!(matches!(
        command("invite", with_name),
        Some(Command::Invite(Inviting { name, allowance, confirm, with_code: false }))
            if name == "ana" && allowance == lemonfiber_core::app::Allowance::default() && !confirm
    ));
}

/// Unconfirmed, an invitation is the offer: what it would grant and for how long, with
/// nothing made. The yes is what makes the account.
#[test]
fn an_invitation_is_made_only_once_it_is_confirmed() {
    let confirmed = Arguments {
        name: Some("ana".to_owned()),
        confirm: true,
        ..Arguments::default()
    };

    assert!(matches!(
        command("invite", confirmed),
        Some(Command::Invite(Inviting { confirm: true, .. }))
    ));
}

/// What an invitation is told the person may watch reaches the command whole: the
/// libraries by the names they were given, and the age limit as the age it was given
/// as, which is what the media server keeps.
///
/// Both together rather than one each, because they are one decision made at one
/// moment and a carrier that dropped either would still be carrying an invitation.
#[test]
fn an_invitation_carries_what_they_may_watch() {
    let narrowed = Arguments {
        name: Some("ana".to_owned()),
        libraries: vec!["Films".to_owned(), "Shows".to_owned()],
        age_limit: Some(12),
        ..Arguments::default()
    };

    assert!(
        matches!(
            command("invite", narrowed),
            Some(Command::Invite(Inviting { allowance, .. }))
                if allowance.libraries == ["Films", "Shows"] && allowance.age_limit == Some(12)
        ),
        "an invitation reached the core without what it was told they may watch"
    );
}

/// Neither reaches the two household actions that make no account. A reissue takes a
/// password off an account somebody already chose the access for, and a removal takes
/// the account away — so both are refused by name rather than taken and dropped.
#[test]
fn what_somebody_may_watch_is_refused_to_the_actions_that_make_no_account() {
    for action in ["reissue", "remove"] {
        for (argument, given) in [
            (
                "libraries",
                Arguments {
                    name: Some("ana".to_owned()),
                    libraries: vec!["Films".to_owned()],
                    ..Arguments::default()
                },
            ),
            (
                "age_limit",
                Arguments {
                    name: Some("ana".to_owned()),
                    age_limit: Some(15),
                    ..Arguments::default()
                },
            ),
        ] {
            assert!(
                matches!(
                    refusal(action, given),
                    Some(Refused::Unwanted { argument: named, .. }) if named == argument
                ),
                "{action} took {argument} rather than refusing it"
            );
        }
    }
}

/// An invitation for nobody is refused, and the refusal names the argument.
#[test]
fn an_invitation_for_nobody_is_refused_by_the_argument_it_lacks() {
    assert!(
        matches!(
            refusal("invite", Arguments::default()),
            Some(Refused::Missing { argument, .. }) if argument == "name"
        ),
        "an invitation for nobody was accepted"
    );
}

/// What a browser is handed once the job finishes, written from this side of it.
///
/// The job runner hands back whatever the outcome serialises to, and that happens
/// here rather than in the core: this crate compiles its own copy of the envelope,
/// so a shape only ever proved on the other side of the boundary is one nothing has
/// checked on the side a browser actually talks to.
#[test]
fn an_invitation_reaches_a_browser_under_its_own_name() {
    let made = Outcome::Invitation(Invitation {
        name: "ana".to_owned(),
        address: "http://192.168.1.20:8096".to_owned(),
        join: None,
        unjoinable: None,
        caution: None,
        hours: 48,
        withdrawn: vec!["bo".to_owned()],
        suspended: Vec::new(),
        rehearsed: false,
        offer: None,
        standing: InvitationStanding::Made,
        linked: Linked::Made,
        entry: lemonfiber_core::model::InvitationEntry::default(),
        applied: None,
    });

    let json = made.envelope().to_json().unwrap_or_default();

    assert!(json.contains(r#""kind":"invitation""#), "{json}");
    assert!(json.contains("ana"), "{json}");
    assert!(
        json.contains("bo"),
        "an invitation taken back was dropped on the way to a browser: {json}"
    );
}

/// A reissue carries the name it is for, the same way an invitation does.
#[test]
fn a_reissue_carries_the_name_it_is_for() {
    let with_name = Arguments {
        name: Some("ana".to_owned()),
        ..Arguments::default()
    };

    assert!(matches!(
        command("reissue", with_name),
        Some(Command::Reissue(Reissuing { name, asked: AskedWhere::Surface, .. })) if name == "ana"
    ));
}

/// A reissue for nobody is refused by the argument it lacks.
#[test]
fn a_reissue_for_nobody_is_refused_by_the_argument_it_lacks() {
    assert!(
        matches!(
            refusal("reissue", Arguments::default()),
            Some(Refused::Missing { argument, .. }) if argument == "name"
        ),
        "a reset for nobody was accepted"
    );
}

/// A reissue takes the offer of its reading as its yes, as the removal it sits beside does, and
/// a bare yes is refused rather than read as one.
///
/// Worth stating from this side because a browser decides whether to put a
/// confirmation in front of somebody by asking here. The password their person has now
/// stops working, so nobody ends it by asking what that would come to.
#[test]
fn a_reissue_carries_the_offer_it_is_agreed_to_by() {
    let named = |offer: Option<&str>, confirm| Arguments {
        name: Some("ana".to_owned()),
        offer: offer.map(str::to_owned),
        confirm,
        ..Arguments::default()
    };

    for offer in [None, Some("00000000-00000000-00000000")] {
        assert!(matches!(
            command("reissue", named(offer, false)),
            Some(Command::Reissue(Reissuing { agreement, .. })) if agreement.as_deref() == offer
        ));
    }
    assert_eq!(
        refusal("reissue", named(None, true)),
        Some(Refused::Unwanted {
            action: "reissue".to_owned(),
            argument: "confirm".to_owned()
        })
    );
}
