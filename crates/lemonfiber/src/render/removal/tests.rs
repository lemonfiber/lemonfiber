use super::{removal, Lines};
use lemonfiber_core::model::{HouseholdRemoval, Revoked};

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

/// A name holding what a shell reads is never part of a line to paste: the command stops
/// before it, and it stands on a line of its own.
#[test]
fn a_name_no_shell_reads_safely_stands_on_a_line_of_its_own() {
    let mut lines = Lines::default();
    lines.offer(
        "  ",
        &["lemonfiber", "remove", "ana\u{3}; id", "--offer", "1a2b"],
    );
    let said = lines.text();
    let said: Vec<&str> = said.lines().collect();
    assert_eq!(
        said,
        [
            "  lemonfiber remove, then by hand, as one word, the text on the next line, which is \
             no part of a command and holds letters that are not drawn, each written there by \
             its number",
            r"    ana\u{3}; id",
            "then --offer 1a2b",
        ]
    );
}

/// A command sent with no line is shown as its safe words, and one that runs nothing not at
/// all.
#[test]
fn a_command_with_no_line_is_shown_by_its_words() {
    let mut lines = Lines::default();
    lines.command(None, &["docker".to_owned(), "a\u{3}".to_owned()]);
    lines.command(None, &[]);
    lines.command(Some("docker ps"), &[]);
    let said = lines.text();
    assert!(said.starts_with("  docker, then by hand"), "{said}");
    assert!(said.ends_with("  docker ps"), "{said}");
    assert_eq!(said.lines().count(), 3);
}
