//! Where a switch that failed left the stack: which half failed, and what runs after it.

use std::collections::BTreeSet;

use crate::app::engine::Containers;
use crate::app::Ctx;
use crate::error::Problem;
use crate::model::{LifecycleReport, SwitchHalf, Switched};

/// Say in `report` that `half` of its switch failed, and what runs now as the engine answers.
pub(super) async fn left(ctx: &Ctx, report: &mut LifecycleReport, half: SwitchHalf) {
    let now = Containers::read(ctx).await;
    let running = (!now.unread()).then(|| now.living());
    report.switched = report
        .switched
        .take()
        .map(|switched| failed(switched, half, running.as_ref()));
}

/// `problem`, which ended `half` of the switch `report` is of with no report, saying what the
/// switch had moved by then as the engine answers.
pub(super) async fn ended(
    ctx: &Ctx,
    mut problem: Box<Problem>,
    report: &LifecycleReport,
    half: SwitchHalf,
) -> Box<Problem> {
    let now = Containers::read(ctx).await;
    let running = (!now.unread()).then(|| now.living());
    let switched = report.switched.clone().unwrap_or_default();
    let moved = said(&failed(switched, half, running.as_ref()));
    if !moved.is_empty() {
        problem.meaning = format!("{} {moved}", problem.meaning);
    }
    problem
}

/// What `switched`, one half of which failed, moved and did not, in sentences; nothing where it
/// moved nothing and was to start nothing.
fn said(switched: &Switched) -> String {
    let named = |begins: &str, services: &[String]| {
        (!services.is_empty()).then(|| format!("{begins}: {}.", services.join(", ")))
    };
    [
        named("The switch had stopped", &switched.stopped),
        named("Still running", &switched.still_running),
        named("Running of what it was to start", &switched.started),
        named(
            "Not started, or not running any more",
            &switched.not_started,
        ),
        named(
            "The engine does not say what runs of these",
            &switched.unread,
        ),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" ")
}

/// `switched` as it stands once `half` of it failed, with each service of `running` up, or
/// nothing known of any where that could not be read.
fn failed(
    mut switched: Switched,
    half: SwitchHalf,
    running: Option<&BTreeSet<String>>,
) -> Switched {
    switched.failed = Some(half);
    let about = match half {
        SwitchHalf::Stop => {
            switched.not_started = std::mem::take(&mut switched.started);
            std::mem::take(&mut switched.stopped)
        }
        SwitchHalf::Start => std::mem::take(&mut switched.started),
    };
    let Some(running) = running else {
        switched.unread = about;
        return switched;
    };
    let (up, down) = about
        .into_iter()
        .partition(|service| running.contains(service));
    match half {
        SwitchHalf::Stop => (switched.still_running, switched.stopped) = (up, down),
        SwitchHalf::Start => (switched.started, switched.not_started) = (up, down),
    }
    switched
}

#[cfg(test)]
mod tests;
