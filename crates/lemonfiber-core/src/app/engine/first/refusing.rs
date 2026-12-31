//! Why a start refuses where it left a part it could not claim, and what it says of the
//! rest of what its first start came to.

use crate::error::codes::life::{UNCLAIMED_RUNNING, UNCLAIMED_STOPPED};
use crate::error::{Problem, Remedy};
use crate::model::FirstStart;

/// Why `first` refuses, in one sentence, where it left a part unclaimed; nothing otherwise.
pub(crate) fn refusal(first: &FirstStart) -> Option<String> {
    refused(first).err().map(|refused| refused.summary)
}

/// Nothing where `first` left no part it could not claim.
///
/// # Errors
///
/// [`UNCLAIMED_STOPPED`], naming each part it could not claim, the adapter asked to claim
/// it and why it could not; [`UNCLAIMED_RUNNING`] in its place where one of those parts is
/// still running since its stop failed, naming as well each still running and why it could
/// not be stopped.
pub(crate) fn refused(first: &FirstStart) -> Result<(), Box<Problem>> {
    if first.unclaimed.is_empty() {
        return Ok(());
    }
    let running = |service: &str| first.unstopped.iter().any(|one| one.service == service);
    let (left, halted): (Vec<&str>, Vec<&str>) = first
        .unclaimed
        .iter()
        .map(|one| one.service.as_str())
        .partition(|service| running(service));
    let summary = [
        (!halted.is_empty()).then(|| {
            format!(
                "{} could not be claimed when it started, so it was stopped again",
                halted.join(", ")
            )
        }),
        (!left.is_empty()).then(|| {
            format!(
                "{} could not be claimed when it started, and is still running",
                left.join(", ")
            )
        }),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join("; ");
    let problem = if left.is_empty() {
        Problem::new(
            UNCLAIMED_STOPPED,
            summary,
            "A part nobody holds answers whoever on the network registers first, so lemonfiber \
             stops it again. Every value given was kept.",
            Remedy::new(
                "Put right what stopped the claim, then start a form that holds it: that start \
                 claims it again",
            ),
        )
    } else {
        Problem::new(
            UNCLAIMED_RUNNING,
            summary,
            "A part nobody holds answers whoever on the network registers first, and stopping \
             it again failed, so it is still running. Every value given was kept.",
            Remedy::new(
                "Stop what is still running yourself, put right what stopped the claim, then \
                 start a form that holds it: that start claims it again",
            ),
        )
    };
    Err(Box::new(
        problem
            .with_detail(said(first).join("; "))
            .quoting(quoted(first)),
    ))
}

/// Each line of a service that why `first` left a part unclaimed or unchecked quotes, after
/// the part it is said of.
fn quoted(first: &FirstStart) -> Vec<String> {
    let unclaimed = first.unclaimed.iter().map(|one| (&one.service, &one.why));
    let unchecked = first.unchecked.iter().map(|one| (&one.service, &one.why));
    unclaimed
        .chain(unchecked)
        .flat_map(|(service, why)| {
            why.lines()
                .into_iter()
                .map(move |line| format!("{service}: {line}"))
        })
        .collect()
}

/// Each part `first` could not claim, the adapter asked to claim it and why it could not;
/// each it could not check who holds, left running; each service stopped again because a
/// proof did not hold; each still running, with why; and why the proofs could not be
/// asked, where they could not.
fn said(first: &FirstStart) -> Vec<String> {
    first
        .unclaimed
        .iter()
        .map(|one| match &one.adapter {
            Some(adapter) => format!(
                "{}, claimed through {adapter}: {}",
                one.service,
                one.why.why()
            ),
            None => format!("{}: {}", one.service, one.why.why()),
        })
        .chain(first.unchecked.iter().map(|one| {
            format!(
                "who holds {}, asked through {}, could not be checked, so it was left running: {}",
                one.service,
                one.adapter,
                one.why.why()
            )
        }))
        .chain(first.stopped.iter().map(|service| {
            format!("{service} was stopped again, since a proof owed it did not hold")
        }))
        .chain(first.unstopped.iter().map(|one| {
            format!(
                "{} is still running, though it was to be stopped again: {}",
                one.service, one.because
            )
        }))
        .chain(
            first
                .unasked
                .iter()
                .map(|why| format!("the proofs owed what it started were not asked: {why}")),
        )
        .collect()
}

/// `problem`, a start's that ended before it settled, saying too what its first start came
/// to: each service stopped again, each still running and why the proofs were not asked,
/// where there is any. Where that first start left a part unclaimed, its refusal instead,
/// saying too how the start then ended.
pub(crate) fn carried(problem: Box<Problem>, first: &FirstStart) -> Box<Problem> {
    if let Err(refusal) = refused(first) {
        let ended = std::iter::once(format!(
            "the start then ended before it settled: {}",
            problem.with_why()
        ));
        let detail: Vec<String> = refusal.detail.clone().into_iter().chain(ended).collect();
        return Box::new((*refusal).with_detail(detail.join("; ")));
    }
    let mut detail: Vec<String> = problem.detail.clone().into_iter().collect();
    let left = said(first);
    if left.is_empty() {
        return problem;
    }
    detail.extend(left);
    Box::new(
        (*problem)
            .with_detail(detail.join("; "))
            .quoting(quoted(first)),
    )
}
