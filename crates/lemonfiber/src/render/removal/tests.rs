use super::removal;
use lemonfiber_core::model::{HouseholdRemoval, Revoked};
use lemonfiber_core::ports::service::TakenOut;

/// What a removal that reached the media server says of the watch history.
const WENT: &str = "Their watch history went with the account, and cannot be got back.";

/// A removal as it stands before anything is done to it.
fn asked(requests: usize) -> HouseholdRemoval {
    HouseholdRemoval {
        rehearsed: false,
        name: "ana".to_owned(),
        confirmed: false,
        offer: "00000000-00000000-00000000".to_owned(),
        requests,
        asks_through_the_request_service: true,
        revoked: Revoked::Nothing,
        watch_history: "Their watch history goes with the account, and cannot be got back."
            .to_owned(),
        own_account: None,
        taken_out: TakenOut::NotKnown,
        findings: Vec::new(),
    }
}

/// The cost leads, and the confirmation is the last thing said.
///
/// An operator reading this is deciding, so what they lose has to be above the line
/// that tells them how to go ahead — not underneath it where they scroll past.
#[test]
fn what_goes_is_said_before_how_to_go_ahead() {
    let text = removal(&asked(2)).text();
    let cost = text.find("watch history");
    let confirm = text.find("--offer 00000000-00000000-00000000");

    assert!(cost.is_some() && confirm.is_some(), "{text}");
    assert!(
        cost < confirm,
        "the confirmation came before the cost: {text}"
    );
    assert!(
        text.contains("Removing ana would take all of this:"),
        "{text}"
    );
}

#[test]
fn the_watch_history_is_said_in_the_stacks_words() {
    let asked = asked(0);
    let text = removal(&asked).text();
    assert!(text.contains(&asked.watch_history), "{text}");
}

/// Requests stop existing rather than moving somewhere, and the number is exact.
#[test]
fn the_requests_are_counted_and_said_to_stop_existing() {
    assert!(removal(&asked(2))
        .text()
        .contains("The 2 things they asked for, which stop existing"));
    assert!(removal(&asked(1))
        .text()
        .contains("The one thing they asked for, which stops existing"));
    assert!(removal(&asked(0)).text().contains("Nothing they asked for"));
}

/// Somebody the request service never knew is said so, rather than left silent.
#[test]
fn never_having_asked_for_anything_is_said_rather_than_left_blank() {
    let never = HouseholdRemoval {
        asks_through_the_request_service: false,
        ..asked(0)
    };
    // Bound once: an argument only evaluated on failure is a line nothing runs.
    let text = removal(&never).text();
    assert!(text.contains("holds no account for them"), "{text}");
    // The same report twice is the same report — held here so the equality the
    // machine-readable contract rests on is exercised rather than only derived.
    assert_eq!(never, never.clone(), "two readings of one removal differ");
}

/// Done, it says so in the past tense and names how far it got.
#[test]
fn a_confirmed_removal_says_what_it_did_and_how_far_it_reached() {
    let done = HouseholdRemoval {
        confirmed: true,
        offer: "00000000-00000000-00000000".to_owned(),
        revoked: Revoked::Everywhere,
        watch_history: WENT.to_owned(),
        ..asked(1)
    };
    let text = removal(&done).text();
    assert!(
        text.contains("ana is no longer in this household."),
        "{text}"
    );
    assert!(text.contains("Both accounts are gone."), "{text}");
    assert!(text.contains("which no longer exist"), "{text}");
    assert!(
        !text.contains("--offer"),
        "a done removal still asked: {text}"
    );
}

/// The dispatcher draws a removal, which is how every surface reaches this.
///
/// Calling the renderer directly proves what it writes; this proves the outcome
/// arrives at it, which is the half a renderer's own tests cannot see.
#[test]
fn the_dispatch_draws_a_removal() {
    let drawn = crate::render::shaped(&lemonfiber_core::app::Outcome::Removal(asked(1))).text();

    assert!(
        drawn.contains("Removing ana would take all of this:"),
        "{drawn}"
    );
}

/// Several requests read as several, and in the tense of a run that has happened.
#[test]
fn more_than_one_request_reads_as_more_than_one() {
    let done = HouseholdRemoval {
        confirmed: true,
        offer: "00000000-00000000-00000000".to_owned(),
        revoked: Revoked::Everywhere,
        watch_history: WENT.to_owned(),
        ..asked(3)
    };
    let text = removal(&done).text();
    assert!(
        text.contains("The 3 things they asked for, which no longer exist"),
        "{text}"
    );
}

/// One that reached only the media server says which half is outstanding.
#[test]
fn a_partial_removal_names_the_half_that_is_left() {
    let half = HouseholdRemoval {
        confirmed: true,
        offer: "00000000-00000000-00000000".to_owned(),
        revoked: Revoked::MediaServerOnly,
        watch_history: WENT.to_owned(),
        findings: vec!["the request service still holds an account".to_owned()],
        ..asked(1)
    };
    let text = removal(&half).text();
    assert!(text.contains("The request service's is not"), "{text}");
    assert!(text.contains("! the request service still holds"), "{text}");
}

/// A choice for somebody a restore brought back is said as one, and any other answer is not.
#[test]
fn a_choice_before_a_restore_lets_anybody_in_is_said_beside_a_removal() {
    use lemonfiber_core::app::Outcome;
    use lemonfiber_core::model::{Choice, HouseholdChoice};

    let choice = HouseholdChoice {
        rehearsed: false,
        name: Some("Bea".to_owned()),
        names: Vec::new(),
        kept_out: Vec::new(),
        role_ended: Vec::new(),
        choice: Choice::KeepOut,
        done: true,
        said: "Bea is kept out".to_owned(),
        offer: "00000000".to_owned(),
        next: "lemonfiber up".to_owned(),
    };
    let said = super::going(&Outcome::HouseholdChoice(choice)).text();
    assert!(said.contains("Bea is kept out"), "{said}");
    let gone = super::going(&Outcome::Removal(asked(0))).text();
    assert!(gone.contains("Removing ana"), "{gone}");
    let copying = Outcome::Copying(lemonfiber_core::copying::Copying::default());
    assert_eq!(super::going(&copying).text(), "");
}

/// Where their account is held outside the stack, no account is said to be gone: what ended is
/// the sharing.
#[test]
fn a_share_that_ended_is_not_called_an_account_that_is_gone() {
    for (revoked, words) in [
        (
            Revoked::Everywhere,
            "Nothing here is shared with them any more.",
        ),
        (
            Revoked::MediaServerOnly,
            "The media server is not shared with them any more.",
        ),
    ] {
        let done = HouseholdRemoval {
            confirmed: true,
            revoked,
            own_account: Some("accounts.example".to_owned()),
            ..asked(0)
        };

        let text = removal(&done).text();

        assert!(text.contains(words), "{text}");
        assert!(
            !text.contains("accounts are gone") && !text.contains("account is gone"),
            "{text}"
        );
    }
}

/// A name a shell would read as more than one word is quoted in the command to copy.
#[test]
fn the_command_to_go_ahead_quotes_a_name_with_a_space() {
    let named = HouseholdRemoval {
        name: "ana b".to_owned(),
        ..asked(0)
    };
    let text = removal(&named).text();

    assert!(
        text.contains("lemonfiber remove \"ana b\" --offer 00000000-00000000-00000000"),
        "{text}"
    );
}
