//! What a full reset says it did, or would do.

use lemonfiber_core::model::{ResetReport, StackEdit};

use crate::render::fixtures::*;
use crate::render::stack::reset;

#[test]
fn a_reset_names_every_change_it_would_revert() {
    let report = ResetReport {
        rehearsed: false,
        reverted: vec![StackEdit {
            path: "compose.generated.yml".to_owned(),
            diff: "-yours\n+ours\n".to_owned(),
        }],
        reverted_connections: vec!["sonarr → sabnzbd".to_owned()],
        not_put_back: Vec::new(),
        unstopped: Vec::new(),
        offer: "00000000-00000000".to_owned(),
        confirmed: false,
        guards: Vec::new(),
        unsettled: Vec::new(),
        pending: true,
        records: Some("/config/lemonfiber".to_owned()),
        ..ResetReport::default()
    };
    let text = reset(&report).text();
    assert!(text.contains("would revert these 2 change(s)"));
    assert!(text.contains("It would write lemonfiber's own records of it in /config/lemonfiber"));
    assert!(text.contains("· sonarr → sabnzbd"));
    assert!(text.contains("compose.generated.yml"));
    assert!(text.contains("-yours"));
    // Confirmed, it reports what it did rather than what it would do.
    let done = ResetReport {
        confirmed: true,
        pending: false,
        ..report
    };
    assert!(reset(&done).text().contains("Reverted 2 change(s)"));
    assert!(reset(&done)
        .text()
        .contains("Wrote lemonfiber's own records"));
    // Nothing to revert is not an empty list.
    let clean = ResetReport {
        rehearsed: false,
        reverted: Vec::new(),
        reverted_connections: Vec::new(),
        not_put_back: Vec::new(),
        unstopped: Vec::new(),
        offer: "00000000-00000000".to_owned(),
        confirmed: false,
        guards: Vec::new(),
        unsettled: Vec::new(),
        ..ResetReport::default()
    };
    assert!(reset(&clean).text().contains("already lemonfiber's own"));
}

#[test]
fn a_reset_that_could_not_claim_a_part_back_says_so_and_what_it_left_running() {
    let report = ResetReport {
        rehearsed: false,
        reverted: Vec::new(),
        reverted_connections: Vec::new(),
        not_put_back: vec![wiring(
            "Answering claimed",
            lemonfiber_core::seed::State::Failed {
                detail: "nothing says lemonfiber or somebody else holds answering".to_owned(),
            },
        )],
        unstopped: vec![lemonfiber_core::model::Unstopped {
            service: "answering".to_owned(),
            because: "it would not stop".to_owned(),
        }],
        offer: "00000000-00000000-00000000".to_owned(),
        confirmed: true,
        guards: Vec::new(),
        unsettled: Vec::new(),
        ..ResetReport::default()
    };

    let text = reset(&report).text();

    assert!(!text.contains("Nothing to reset"), "{text}");
    assert!(text.contains("Answering claimed"), "{text}");
    assert!(
        text.contains(
            "LIFE-19: answering could not be claimed and is still running, since stopping it \
             again failed: it would not stop"
        ),
        "{text}"
    );
}

/// The command that answers a reading is printed where a yes would change something, beside
/// everything it would stop and write, and not where it would change nothing.
#[test]
fn a_reading_of_a_reset_names_what_a_yes_stops_and_writes_and_offers_it_only_then() {
    let stop = |unless_claimed| lemonfiber_core::model::ResetStop {
        part: "answering".to_owned(),
        services: vec!["answering".to_owned(), "answering-adapter".to_owned()],
        unless_claimed,
    };
    let read = ResetReport {
        stops: vec![stop(false), stop(true)],
        writes: vec!["/srv/secrets/answering.env".to_owned()],
        pending: true,
        offer: "00000000-00000000".to_owned(),
        ..ResetReport::default()
    };

    let text = reset(&read).text();

    assert!(text.contains("reset --offer"), "{text}");
    assert!(
        text.contains("would stop answering, answering-adapter"),
        "{text}"
    );
    assert!(
        text.contains("where it cannot claim answering back"),
        "{text}"
    );
    assert!(text.contains("would write /srv/secrets/answering.env"));
    let done = ResetReport {
        confirmed: true,
        pending: false,
        ..read
    };
    let text = reset(&done).text();
    assert!(
        !text.contains("--offer") && !text.contains("would"),
        "{text}"
    );
    assert!(text.contains("Wrote /srv/secrets/answering.env"), "{text}");

    let unput = ResetReport {
        not_put_back: vec![wiring(
            "Answering claimed",
            lemonfiber_core::seed::State::Failed {
                detail: "somebody else holds it".to_owned(),
            },
        )],
        ..ResetReport::default()
    };
    let text = reset(&unput).text();
    assert!(!text.contains("--offer"), "{text}");
    assert!(text.contains("Nothing a reset would change"), "{text}");
    assert!(text.contains("Answering claimed"), "{text}");
}
