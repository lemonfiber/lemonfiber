//! What undoing an update of a plugin is refused with.

use crate::error::codes::undo::CANNOT_SUCCEED;
use crate::error::{Problem, Remedy};
use crate::journal::Change;
use crate::plugin::Update;

/// The update `change` says cannot be undone for `why`, with nothing changed.
pub(super) fn cannot(change: &Change, why: &str, remedy: impl Into<String>) -> Box<Problem> {
    Box::new(Problem::new(
        CANNOT_SUCCEED,
        format!("The update of {} cannot be undone", change.target),
        format!("{why}. Nothing was changed."),
        Remedy::new(remedy),
    ))
}

/// What `account` leaves of a plugin whose version could not be put back whole.
fn unwhole(account: &Update) -> String {
    let back = account.install.reversed.clone().unwrap_or_default();
    let left = back
        .left
        .iter()
        .map(|one| format!("{}: {}", one.target, one.because));
    let stopped = format!("{} stays stopped", account.interrupts.join(", "));
    let stopped =
        (!crate::app::plugins::reversing::stands(&back, &account.plugin)).then_some(stopped);
    left.chain(stopped).collect::<Vec<_>>().join("; ")
}

/// The version `change` replaced was put back on and did not hold, as `account` says.
pub(super) fn unheld(change: &Change, account: &Update) -> Problem {
    let why = account.stopped.clone().unwrap_or_else(|| {
        "a proof it declares, or a check of the stack, did not hold on it".to_owned()
    });
    let plugin = &account.plugin;
    let on = match account
        .restored
        .as_ref()
        .map(|one| (one.placed, one.running))
    {
        Some((true, true)) => format!("{plugin} {} is on again, with its data", account.from),
        Some((true, false)) => format!(
            "{plugin} {} is in place again with its data, and its containers are not running",
            account.from
        ),
        _ => format!(
            "{plugin} {} could not be put back whole: {}. The next command tries again",
            account.from,
            unwhole(account)
        ),
    };
    Problem::new(
        CANNOT_SUCCEED,
        format!("The update of {} was not undone", change.target),
        format!("{} was put back on and did not hold. {on}.", account.to),
        Remedy::new("Read why it did not hold, fix that, then undo the update again"),
    )
    .with_detail(why)
}
