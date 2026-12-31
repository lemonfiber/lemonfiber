//! Further tries at the connections a pass found not answering.

use std::future::Future;
use std::time::Duration;

use crate::error::Problem;
use crate::patience::Patience;
use crate::seed::{Report, State, Wiring, NOT_ANSWERING};

/// How long a service still starting is given to answer a connection it was not answering:
/// a pass again every fifteen seconds for a minute, past a solver's first solve.
pub(super) const UNANSWERED: Patience = Patience {
    between: Duration::from_secs(15),
    asks: 4,
};

/// What `first` came to once every connection it found not answering is tried again by
/// `pass` as `patience` allows, until none is left not answering or the tries run out.
/// Where a later pass stops on a problem, what the passes before it did is kept, and each
/// connection still not answering is failed for that problem.
pub(super) async fn settled<Passing, Passed>(
    first: Report,
    patience: Patience,
    mut pass: Passing,
) -> Report
where
    Passing: FnMut() -> Passed,
    Passed: Future<Output = Result<Report, Box<Problem>>>,
{
    let mut reported = first;
    for _ in 0..patience.asks {
        if !reported.wirings.iter().any(unanswered) {
            break;
        }
        tokio::time::sleep(patience.between).await;
        let later = match pass().await {
            Ok(later) => later,
            Err(problem) => return unpassed(reported, &problem),
        };
        reported = retried(reported, &later);
    }
    reported
}

/// `first`, each connection it found not answering failed for `problem`, which stopped
/// the pass that would have tried it again.
fn unpassed(first: Report, problem: &Problem) -> Report {
    let wirings = first
        .wirings
        .into_iter()
        .map(|wiring| {
            if !unanswered(&wiring) {
                return wiring;
            }
            let detail = format!(
                "its service was not answering, and it could not be tried again: {}",
                problem.summary
            );
            Wiring::settled(wiring.connection, State::Failed { detail })
        })
        .collect();
    Report { wirings, ..first }
}

/// Whether a pass skipped `wiring` because the service it reaches was not answering.
pub(super) fn unanswered(wiring: &Wiring) -> bool {
    matches!(&wiring.state, State::Skipped { reason } if reason == NOT_ANSWERING)
}

/// Whether `wiring` says a media server did not list its keys, which a later pass may since
/// have had it do.
fn unlisted(wiring: &Wiring) -> bool {
    matches!(&wiring.state, State::Skipped { reason } if reason == super::enveloping::UNLISTED)
}

/// What `first` found, each connection it found not answering, with a key left open or with a
/// key list unread as `later` found it, each part whose holder it could not check as `later` found it where
/// `later` answered, each thing `later` took away, and each part a stop of either stopped and
/// each service it left running.
pub(super) fn retried(first: Report, later: &Report) -> Report {
    let gone = later.wirings.iter().filter(|again| {
        again.state == State::TakenBack && !first.wirings.iter().any(|seen| seen == *again)
    });
    let gone: Vec<Wiring> = gone.cloned().collect();
    let wirings = first
        .wirings
        .into_iter()
        .map(|wiring| {
            let unsure = super::owning::said_unchecked(&wiring);
            let left = super::minted::left_open(&wiring) || unlisted(&wiring);
            if !unanswered(&wiring) && !unsure && !left {
                return wiring;
            }
            later
                .wirings
                .iter()
                .find(|again| {
                    again.connection == wiring.connection && !(unsure && unanswered(again))
                })
                .cloned()
                .unwrap_or(wiring)
        })
        .chain(gone)
        .collect();
    Report {
        wirings,
        assessment: first.assessment,
        rehearsed: first.rehearsed,
        unstopped: joined(first.unstopped, &later.unstopped, |one| &one.service),
        stopped: joined(first.stopped, &later.stopped, |one| &one.service),
    }
}

/// `first`, then each of `later` whose service, as `service` reads it, none of `first`
/// names.
fn joined<T: Clone>(mut first: Vec<T>, later: &[T], service: fn(&T) -> &String) -> Vec<T> {
    let fresh: Vec<T> = later
        .iter()
        .filter(|one| !first.iter().any(|seen| service(seen) == service(one)))
        .cloned()
        .collect();
    first.extend(fresh);
    first
}

#[cfg(test)]
mod tests;
