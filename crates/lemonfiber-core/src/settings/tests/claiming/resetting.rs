//! A reset over a part claimed over `owner.claim` that lemonfiber recorded as its own: a
//! part it cannot claim back is stopped again and reported beside the rest, and the offer
//! it was agreed to names each such part, one whose adapter does not offer to say who
//! holds it among them.

use lemonfiber_fixtures::http::{Answer, Fake};

use super::{answering, asked_at, claiming_from, stopped_the_part, Machine, CLAIM, OWNER, READY};
use crate::app::{dispatch, Command, Outcome};
use crate::error::codes::stack::RESET_MOVED;
use crate::seed::State;

/// The answering machine over `http`, its part recorded as lemonfiber's.
fn recorded(name: &str, http: std::sync::Arc<Fake>) -> Machine {
    recorded_as(name, http, "ours")
}

/// The answering machine over `http`, its part recorded as `holder` says.
fn recorded_as(name: &str, http: std::sync::Arc<Fake>, holder: &str) -> Machine {
    let machine = claiming_from(name, http, &super::unheld::needing_nothing());
    let mut baseline = crate::baseline::Baseline::new();
    baseline.record(
        "answering",
        crate::seed::run::owning::FIELD,
        holder,
        machine.ctx.stamp(),
    );
    crate::seed::run::save_baseline(&machine.ctx, &baseline);
    machine
}

/// The stop of the part with its adapter, only where claiming it back does not hold where
/// `unless_claimed` says so.
fn stop(unless_claimed: bool) -> crate::model::ResetStop {
    crate::model::ResetStop {
        part: "answering".to_owned(),
        services: vec!["answering".to_owned(), super::ADAPTER.to_owned()],
        unless_claimed,
    }
}

/// What a reset of `machine` answering `agreement` came to.
async fn reset(
    machine: &Machine,
    agreement: Option<String>,
) -> Result<crate::model::ResetReport, Box<crate::error::Problem>> {
    match dispatch(Command::Reset { agreement }, &machine.ctx).await {
        Ok(Outcome::Reset(report)) => Ok(report),
        Ok(other) => unreachable!("a reset answers with its report: {other:?}"),
        Err(problem) => Err(problem),
    }
}

#[tokio::test(start_paused = true)]
async fn a_reset_that_cannot_claim_a_part_back_stops_it_and_reports_it_beside_the_rest() {
    let http = answering(&["open"], &["open"]);
    let machine = recorded("resetting-open", http.clone());

    let Ok(read) = reset(&machine, None).await else {
        unreachable!("a reading of a reset is made")
    };
    let confirmed = reset(&machine, Some(read.offer)).await;

    let Ok(report) = confirmed else {
        unreachable!("the reset ran: {confirmed:?}")
    };
    assert!(report.confirmed);
    assert!(
        matches!(report.not_put_back.as_slice(), [one]
            if matches!(&one.state, State::Failed { detail }
                if detail.contains("so lemonfiber stops it again"))),
        "{report:?}"
    );
    assert!(report.unstopped.is_empty(), "{report:?}");
    assert_eq!(asked_at(&http, CLAIM), 1);
    let seen = machine.runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_reset_agreed_to_before_a_part_it_could_not_claim_back_came_or_went_is_refused() {
    for (name, owner) in [
        ("resetting-came", ["ours", "theirs"]),
        ("resetting-went", ["theirs", "ours"]),
    ] {
        let http = answering(&[], &owner);
        let machine = recorded(name, http.clone());

        let Ok(read) = reset(&machine, None).await else {
            unreachable!("{name}: a reading of a reset is made")
        };
        let confirmed = reset(&machine, Some(read.offer)).await;

        assert_eq!(
            confirmed.as_ref().err().map(|problem| problem.code),
            Some(RESET_MOVED),
            "{name}: {confirmed:?}"
        );
        assert_eq!(asked_at(&http, CLAIM), 0, "{name}");
        let seen = machine.runner.seen();
        assert!(!stopped_the_part(&seen), "{name}: {seen:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_part_whose_adapter_does_not_offer_to_say_who_holds_it_is_not_said_put_back() {
    let unsupported = Answer::served(
        500,
        crate::ports::http::PROBLEM,
        r#"{"type":"unsupported","detail":"it is held with no outside account"}"#,
    );
    let http = Fake::by_path(vec![
        (READY, Answer::reply(200, "true")),
        (OWNER, unsupported),
    ]);
    let machine = recorded_as("resetting-unmatched", http.clone(), "not-ours");

    let Ok(read) = reset(&machine, None).await else {
        unreachable!("a reading of a reset is made")
    };

    assert!(
        matches!(read.not_put_back.as_slice(), [one]
            if matches!(&one.state, State::Unmatched { reason }
                if reason.contains("does not offer this"))),
        "{read:?}"
    );
    assert!(read.pending, "{read:?}");
    assert_eq!(read.stops, [stop(false)]);
    assert!(read.reverted_connections.is_empty(), "{read:?}");
    let confirmed = reset(&machine, Some(read.offer)).await;
    let Ok(report) = confirmed else {
        unreachable!("the reset ran: {confirmed:?}")
    };
    assert!(report.confirmed);
    assert_eq!(report.not_put_back.len(), 1, "{report:?}");
    assert_eq!(report.stops, [stop(false)]);
    assert!(!report.pending);
    assert_eq!(asked_at(&http, CLAIM), 0);
    let seen = machine.runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_reset_that_claims_a_part_back_says_it_put_it_back() {
    let http = answering(&["ours"], &["open"]);
    let machine = recorded("resetting-back", http.clone());
    let claimed_back =
        |connections: &[String]| matches!(connections, [one] if one.ends_with("claimed"));

    let Ok(read) = reset(&machine, None).await else {
        unreachable!("a reading of a reset is made")
    };

    assert!(read.not_put_back.is_empty(), "{read:?}");
    assert!(claimed_back(&read.reverted_connections), "{read:?}");
    assert_eq!(read.stops, [stop(true)]);
    assert_eq!(asked_at(&http, CLAIM), 0);
    let confirmed = reset(&machine, Some(read.offer)).await;
    let Ok(report) = confirmed else {
        unreachable!("the reset ran: {confirmed:?}")
    };
    assert!(report.not_put_back.is_empty(), "{report:?}");
    assert!(claimed_back(&report.reverted_connections), "{report:?}");
    assert_eq!(asked_at(&http, CLAIM), 1);
    let seen = machine.runner.seen();
    assert!(!stopped_the_part(&seen), "{seen:?}");
}

/// A part somebody else holds is named and stopped by no yes, and once nothing is left to
/// write the reading waits for none.
#[tokio::test(start_paused = true)]
async fn a_reading_no_yes_would_change_anything_in_waits_for_none() {
    let http = answering(&[], &["theirs"]);
    let machine = recorded("resetting-settled", http.clone());
    let Ok(first) = reset(&machine, None).await else {
        unreachable!("a reading of a reset is made")
    };
    assert!(first.stops.is_empty(), "{first:?}");
    assert!(reset(&machine, Some(first.offer)).await.is_ok());

    let Ok(read) = reset(&machine, None).await else {
        unreachable!("a reading of a reset is made")
    };

    assert!(read.writes.is_empty(), "{read:?}");
    assert!(read.stops.is_empty(), "{read:?}");
    assert_eq!(read.pending, !read.guards.is_empty(), "{read:?}");
    let seen = machine.runner.seen();
    assert!(!stopped_the_part(&seen), "{seen:?}");
}
