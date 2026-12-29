//! Where a switch that failed left the stack: which half failed, and what runs after it.

use std::collections::BTreeSet;

use crate::app::engine::Containers;
use crate::app::Ctx;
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
