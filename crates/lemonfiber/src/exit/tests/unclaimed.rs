//! A seed or a reset that could not claim a part: a failure, and the refusal of a part
//! still running where its stop failed too, whatever else the run came to.

use std::process::ExitCode;

use lemonfiber_core::app::Outcome;
use lemonfiber_core::model::{ResetReport, Unstopped};
use lemonfiber_core::seed::{
    Assessment, Report as SeedReport, Severity as SeedSeverity, State as SeedState, Wiring,
};
use lemonfiber_error::codes::{leaves, life::UNCLAIMED_RUNNING};

use super::super::{settled, shown, FAILURE, VALIDATION};

/// The part a stop left running.
fn still_running() -> Vec<Unstopped> {
    vec![Unstopped {
        service: "answering".to_owned(),
        because: "it would not stop".to_owned(),
    }]
}

/// The claim of a part a run could not claim, stopped again or refused.
fn unclaimed(state: SeedState) -> Wiring {
    Wiring {
        connection: "Answering claimed".to_owned(),
        state,
        severity: SeedSeverity::Informational,
    }
}

/// A failed claim, as a stop of the part says it.
fn failed() -> SeedState {
    SeedState::Failed {
        detail: "nothing says lemonfiber or somebody else holds answering".to_owned(),
    }
}

/// What a reset came to, confirmed where `confirmed`, with `not_put_back` and what its stop
/// left `unstopped`.
fn reset(confirmed: bool, not_put_back: Vec<Wiring>, unstopped: Vec<Unstopped>) -> ResetReport {
    ResetReport {
        rehearsed: false,
        reverted: Vec::new(),
        reverted_connections: Vec::new(),
        not_put_back,
        unstopped,
        offer: "00000000-00000000-00000000".to_owned(),
        confirmed,
        guards: Vec::new(),
        unsettled: Vec::new(),
        ..ResetReport::default()
    }
}

/// What a run that leaves a part it could not claim running exits on.
fn running() -> ExitCode {
    ExitCode::from(leaves(UNCLAIMED_RUNNING).exit())
}

#[test]
fn a_seed_whose_stop_of_a_part_failed_exits_as_a_part_still_running_whatever_else_it_left() {
    let refused = SeedState::Refused {
        reason: "two arrs".to_owned(),
    };
    let seed = SeedReport {
        wirings: vec![unclaimed(failed()), unclaimed(refused)],
        assessment: Assessment::Assessed,
        rehearsed: false,
        unstopped: still_running(),
        stopped: Vec::new(),
    };

    assert_eq!(shown(settled(&Outcome::Seed(seed))), shown(running()));
}

#[test]
fn a_confirmed_reset_that_could_not_claim_a_part_back_fails() {
    let stopped = reset(true, vec![unclaimed(failed())], Vec::new());
    let left = reset(true, vec![unclaimed(failed())], still_running());

    assert_eq!(
        shown(settled(&Outcome::Reset(stopped))),
        shown(ExitCode::from(FAILURE))
    );
    assert_eq!(shown(settled(&Outcome::Reset(left))), shown(running()));
}

/// A reading waits for a yes only where one would change something, and otherwise fails over
/// what no yes puts back.
#[test]
fn a_reading_of_a_reset_waits_for_a_yes_only_where_it_would_change_something() {
    for state in [
        failed(),
        SeedState::Refused {
            reason: "somebody else holds it".to_owned(),
        },
    ] {
        let settled_as = |pending: bool| {
            let read = ResetReport {
                pending,
                ..reset(false, vec![unclaimed(state.clone())], Vec::new())
            };
            shown(settled(&Outcome::Reset(read)))
        };

        assert_eq!(settled_as(true), shown(ExitCode::from(VALIDATION)));
        assert_eq!(settled_as(false), shown(ExitCode::from(FAILURE)));
    }
}
