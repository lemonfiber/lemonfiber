//! A setting changed and a secret entered each saying every part they left running whose
//! holder could not be checked.

use lemonfiber_core::model::{Owner, SecretEntered, SettingsReport, Unchecked};

/// A part left running on lemonfiber's record, its adapter not answering.
fn unchecked() -> Vec<Unchecked> {
    vec![Unchecked {
        service: "trackarr".to_owned(),
        adapter: "trackarr-adapter".to_owned(),
        why: "the adapter did not answer".to_owned(),
    }]
}

/// The warning said of that part.
const WARNED: &str = "Warning: who holds trackarr could not be checked through \
                      trackarr-adapter, so it was left running, as lemonfiber's record says it \
                      holds it: the adapter did not answer. Run lemonfiber doctor once it answers.";

/// Whether `text` says the warning, as one line.
fn warns(text: &str) -> bool {
    text.lines().any(|line| line.trim() == WARNED)
}

#[test]
fn a_change_says_each_part_it_left_running_unchecked() {
    let change = lemonfiber_core::model::SettingChange {
        unchecked: unchecked(),
        ..super::change(Some("Belgium"), true)
    };

    let said = super::super::changed(&change, false).text();

    assert!(warns(&said), "{said}");
    assert!(!warns(
        &super::super::changed(&super::change(Some("Belgium"), true), false).text()
    ));
}

/// What a change opened to the household is said, and what it left closed.
#[test]
fn a_change_says_what_the_household_reaches_after_it() {
    let change = lemonfiber_core::model::SettingChange {
        opened: vec![lemonfiber_core::seed::Wiring::settled(
            "Seerr open to the household".to_owned(),
            lemonfiber_core::seed::State::Wired,
        )],
        unowned: vec![lemonfiber_core::model::Unowned::of(
            "ombi",
            "Ombi",
            lemonfiber_core::model::Ownerless::Closed,
        )],
        ..super::change(Some("Belgium"), true)
    };

    let said = super::super::changed(&change, false).text();

    assert!(said.contains("Seerr open to the household"), "{said}");
    assert!(said.contains("Not open to the household yet:"), "{said}");
}

#[test]
fn a_secret_entered_says_each_part_it_left_running_unchecked() {
    let entered = SettingsReport {
        entered: Some(SecretEntered {
            secret: "trackarr:announce".to_owned(),
            whose: Owner::Namespace {
                namespace: "trackarr".to_owned(),
            },
            held: true,
            restarts: Vec::new(),
            starts: vec!["trackarr".to_owned()],
            deferred: Vec::new(),
            unrestarted: None,
            proved: Vec::new(),
            stopped: Vec::new(),
            unstopped: Vec::new(),
            unchecked: unchecked(),
            unasked: None,
            claimed: Vec::new(),
            opened: Vec::new(),
            unowned: Vec::new(),
        }),
        ..super::listing()
    };

    let said = super::super::settings(&entered).text();

    assert!(warns(&said), "{said}");
}
