mod changing;
mod checking;

use crate::app::putting_back::Noted;
use crate::app::Outcome;
use crate::error::{Reason, Remedy};
use crate::model::{
    AfterRestore, BootOutcome, BootReport, BootTunnel, BootVerification, HouseholdRestored,
    Unchecked, Unclaimed, Unran, Unsettled,
};
use crate::update::run::Moved;

/// Why something did not come up, quoting a line its service wrote.
fn why() -> Reason {
    Reason::quoting(
        "it did not become healthy",
        vec!["a line it wrote".to_owned()],
    )
}

/// A step left after an act, and a move that could not be taken and left one too, each
/// quoting a line.
fn left() -> (Vec<Unsettled>, Vec<Moved>) {
    let unsettled = vec![Unsettled {
        step: "a step".to_owned(),
        why: why(),
        remedy: Remedy::new("try again"),
    }];
    (
        unsettled.clone(),
        vec![Moved {
            plugin: "door".to_owned(),
            service: "door".to_owned(),
            from: None,
            taken: false,
            why: Some(why()),
            unsettled,
            watched: None,
        }],
    )
}

/// `outcome` as a key and as a member are handed it, and as the operator is.
fn told(outcome: &Outcome) -> [String; 3] {
    [
        outcome.clone().for_a_key(),
        outcome.clone().for_household().outcome,
        outcome.clone(),
    ]
    .map(|outcome| outcome.envelope().to_json().unwrap_or_default())
}

/// A key and a member are handed `outcome` with each why it gives and none of the lines, and
/// the operator with `quoted` of them.
fn assert_unquoted(outcome: &Outcome, quoted: usize) {
    let [key, member, operator] = told(outcome);
    assert_eq!(
        operator.matches("a line it wrote").count(),
        quoted,
        "{operator}"
    );
    for theirs in [key, member] {
        assert!(!theirs.contains("a line it wrote"), "{theirs}");
        assert_eq!(
            theirs.matches("it did not become healthy").count(),
            quoted,
            "{theirs}"
        );
    }
}

/// **A start quotes a service's lines to the operator alone**, wherever in it they stand.
#[test]
fn a_start_reaches_a_key_and_a_member_without_the_lines_it_quotes() {
    let mut started = crate::app::boot::nothing_started("");
    (started.unsettled, started.guards) = left();
    started.first.unclaimed = vec![Unclaimed {
        service: "server".to_owned(),
        adapter: None,
        why: why(),
    }];
    started.first.unchecked = vec![Unchecked {
        service: "reader".to_owned(),
        adapter: "reader-adapter".to_owned(),
        why: why(),
    }];
    started.after_restore = Some(AfterRestore {
        household: Some(HouseholdRestored {
            household_noted: vec![Noted {
                target: "Ada".to_owned(),
                because: why(),
            }],
            ..HouseholdRestored::default()
        }),
        ..AfterRestore::default()
    });

    let mut proof = crate::plugin::speaking("server");
    proof.said = vec!["a line it wrote".to_owned()];
    let mut proving = started.clone();
    assert_unquoted(&Outcome::from(started), 5);

    proving.first.proved = vec![proof];
    let [key, member, operator] = told(&Outcome::from(proving));
    assert_eq!(operator.matches("a line it wrote").count(), 6, "{operator}");
    assert!(!key.contains("a line it wrote") && !member.contains("a line it wrote"));
}

/// **An update quotes a service's lines to the operator alone**, wherever in it they stand.
#[test]
fn an_update_reaches_a_key_and_a_member_without_the_lines_it_quotes() {
    let mut updated = crate::update::run::Report::proposed(
        Vec::new(),
        crate::app::InFlightReport::default(),
        true,
    );
    (updated.unsettled, updated.guards) = left();
    updated.moved.clone_from(&updated.guards);
    updated.stayed_down = vec![Unran {
        service: "server".to_owned(),
        because: why(),
    }];
    updated.first.unclaimed = vec![Unclaimed {
        service: "server".to_owned(),
        adapter: None,
        why: why(),
    }];

    assert_unquoted(&Outcome::from(updated), 5);
}

/// **What a boot left quotes a service's lines to the operator alone**, in each verification
/// kept.
#[test]
fn a_boot_reaches_a_key_and_a_member_without_the_lines_it_quotes() {
    let verified = Some(BootVerification {
        against: None,
        at: 1,
        outcome: BootOutcome::Passed,
        not_back: Vec::new(),
        tunnel: BootTunnel::NotChecked,
        port: None,
        unsettled: left().0,
        said: None,
    });
    let booted = BootReport {
        last_verified: verified.clone(),
        verified,
        ..BootReport::default()
    };

    assert_unquoted(&Outcome::Boot(booted), 2);
}
