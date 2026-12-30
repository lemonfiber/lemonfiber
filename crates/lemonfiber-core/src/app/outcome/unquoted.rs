//! What an act came to, as a key is handed it: without the lines a service wrote.

use crate::app::engine::first::withheld;
use crate::error::unquoted;
use crate::model::{BootReport, LifecycleReport, Unsettled};
use crate::update::run::{Moved, Report};

/// `report` without the last lines of each service that did not stay up, nor any line it
/// quotes.
pub(crate) fn lifecycle(mut report: LifecycleReport) -> LifecycleReport {
    for down in &mut report.down {
        down.said.clear();
    }
    report.first = withheld::unquoted(report.first);
    after(&mut report.unsettled, &mut report.guards);
    report
}

/// `report` without any line of a service it quotes.
pub(crate) fn update(mut report: Report) -> Report {
    report.first = withheld::unquoted(report.first);
    after(&mut report.unsettled, &mut report.guards);
    after(&mut [], &mut report.moved);
    for one in &mut report.stayed_down {
        cut(&mut one.because);
    }
    if let Some(halted) = &mut report.halted {
        cut(halted);
    }
    report
}

/// `report` without any line of a service what its verifications left quotes.
pub(crate) fn boot(mut report: BootReport) -> BootReport {
    let kept = [&mut report.verified, &mut report.last_verified];
    for verification in kept.into_iter().flatten() {
        after(&mut verification.unsettled, &mut []);
    }
    report
}

/// Each step left after an act and each move it could not take, without any line of a service
/// it quotes.
fn after(unsettled: &mut [Unsettled], moved: &mut [Moved]) {
    let left = unsettled.iter_mut().map(|one| &mut one.why);
    for why in left.chain(moved.iter_mut().filter_map(|one| one.why.as_mut())) {
        cut(why);
    }
}

/// `words` up to the lines of a service they quote.
fn cut(words: &mut String) {
    *words = unquoted(words).to_owned();
}

#[cfg(test)]
mod tests;
