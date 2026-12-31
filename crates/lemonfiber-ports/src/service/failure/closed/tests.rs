use super::{Closed, ClosedBy};
use crate::service::{Diagnose as _, Failure};
use crate::Instant;

/// The failure over an account closed `by` this, `until` then, opened as `opens` says.
fn failure(by: ClosedBy, until: Option<Instant>, opens: &str) -> Failure {
    Failure::Closed {
        service: "Jellyfin".to_owned(),
        closed: Closed {
            by,
            until,
            opens: opens.to_owned(),
        },
    }
}

/// The two causes are told apart where the service does, and where it does not both are named.
/// The password is blamed in none of them.
#[test]
fn a_closed_account_is_said_by_its_cause_and_blames_no_password() {
    for (by, words, never) in [
        (ClosedBy::Locked, "is locked", "switched off"),
        (ClosedBy::SwitchedOff, "was switched off", "is locked"),
        (ClosedBy::NotTold, "or was switched off", "rejected"),
    ] {
        let failure = failure(by, None, "Switch it on under Users");

        let problem = failure.problem();

        assert!(problem.summary.contains(words), "{}", problem.summary);
        assert!(!problem.summary.contains(never), "{}", problem.summary);
        assert_eq!(problem.summary, failure.to_string());
        assert_eq!(problem.code.as_str(), "SEED-7");
        assert!(problem.meaning.contains("nothing against the password"));
        assert!(!problem.meaning.contains("opens by itself"));
        let action = problem.remedies.first().map(|one| one.action.as_str());
        assert_eq!(action, Some("Switch it on under Users"));
    }
}

/// An end is named only where the service gave one, and a service that does not say what opens
/// the account is where somebody looks.
#[test]
fn an_end_is_said_where_the_service_gives_one() {
    let until = Instant::from_seconds(1_800_000_000);

    let problem = failure(ClosedBy::Locked, Some(until), "").problem();

    assert!(
        problem.meaning.contains(&until.said()),
        "{}",
        problem.meaning
    );
    let first = problem.remedies.first();
    assert!(first.is_some_and(|one| one.action.contains("in Jellyfin itself")));
}
