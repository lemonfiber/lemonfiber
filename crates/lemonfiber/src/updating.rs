//! Whether an update takes the steps it rehearses, as the operator answers it at a terminal.
//!
//! A run that typed none of its answer, at a terminal, is rehearsed first and shown; the
//! operator is then asked to take the steps, whether to interrupt what is still coming down
//! where they did not say, and each approval a move in place on offer lists on its own,
//! apart from that yes. Only a yes to every one of them takes
//! anything, and the update then carries the offer it was shown, so a release that arrived
//! in between is refused rather than taken. A run with nobody at a terminal, a
//! machine-readable run, a rehearsal and a run that typed `--confirm`, `--offer` or
//! `--approve` are asked nothing and go ahead as they were typed.

use std::process::ExitCode;

use lemonfiber_core::app::{Command, Ctx, Outcome, dispatch};
use lemonfiber_core::update::run::{Asked, Report, Underway};

use crate::exit::settled;
use crate::installing::{approving, is_yes};
use crate::render::Lines;

/// What is put to the operator once the steps an update would take are shown.
pub(crate) const ASK_TO_UPDATE: &str = "Take these steps now? [y/N]";

/// What is put to the operator once they agreed to the steps, where something is still
/// coming down and nothing typed says what to do about it.
pub(crate) const ASK_TO_INTERRUPT: &str = "Interrupt what is still coming down? [y/N]";

/// What is said once the operator turned the steps down.
const TURNED_DOWN: &str = "Nothing was updated.";

/// What the operator made of the steps an update rehearsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Agreed {
    /// Nothing is there to take, so nothing is asked.
    Nothing,
    /// The operator agreed to the steps and to every approval, and this is the update
    /// that takes them.
    Yes(Asked),
    /// Something is there to take and the operator turned it, or an approval, down.
    No,
}

/// The update `asked` names, answered at `ask` where `at_a_terminal` says somebody is
/// there, the run is neither machine-readable (`json`) nor a rehearsal, and nothing of
/// the answer was typed.
///
/// A rehearsal that is refused is answered as the update typed, which says why.
///
/// # Errors
///
/// The code to exit with where the operator took nothing, once the rehearsal is shown.
pub(crate) async fn answered(
    ctx: &Ctx,
    asked: Asked,
    json: bool,
    at_a_terminal: bool,
    ask: &dyn Fn(&str) -> String,
) -> Result<Command, ExitCode> {
    if json || ctx.dry_run || !at_a_terminal || typed(&asked) {
        return Ok(Command::Update(asked));
    }
    let Ok(Outcome::Update(report)) = dispatch(Command::Update(asked.clone()), ctx).await else {
        return Ok(Command::Update(asked));
    };
    crate::render::update::asking(&report).print();
    let agreed = agreed(asked, &report, ask);
    settled_by(agreed, *report)
}

/// The update `agreed` takes, or the code to exit with where it takes nothing, once a
/// turned-down update says that nothing was updated.
///
/// # Errors
///
/// Where the operator took nothing, with the code `report`, the rehearsal, exits with.
fn settled_by(agreed: Agreed, report: Report) -> Result<Command, ExitCode> {
    match agreed {
        Agreed::Yes(confirmed) => Ok(Command::Update(confirmed)),
        Agreed::No => {
            let mut said = Lines::default();
            said.spaced(TURNED_DOWN);
            said.print();
            Err(settled(&Outcome::from(report)))
        }
        Agreed::Nothing => Err(settled(&Outcome::from(report))),
    }
}

/// Whether any of the answer to an update was typed: its yes, the offer it answers or an
/// approval.
const fn typed(asked: &Asked) -> bool {
    asked.confirm || asked.offer.is_some() || !asked.approved.is_empty()
}

/// What the operator makes of `report`, the rehearsal of `asked`, at `ask`: the steps put
/// first, then what is still coming down, then each approval its moves in place list, each
/// on its own.
pub(crate) fn agreed(asked: Asked, report: &Report, ask: &dyn Fn(&str) -> String) -> Agreed {
    if !takes_anything(report) {
        return Agreed::Nothing;
    }
    if !is_yes(&ask(ASK_TO_UPDATE)) {
        return Agreed::No;
    }
    let settled = report.in_flight.is_empty() && report.in_flight_unread.is_empty();
    let underway = if settled || asked.underway != Underway::Unsaid {
        asked.underway
    } else if is_yes(&ask(ASK_TO_INTERRUPT)) {
        Underway::Interrupted
    } else {
        return Agreed::No;
    };
    let listed = report.moves.iter().flat_map(|one| &one.approvals);
    approving(listed, ask).map_or(Agreed::No, |approved| {
        Agreed::Yes(Asked {
            confirm: true,
            underway,
            offer: Some(report.offer.clone()),
            approved,
            ..asked
        })
    })
}

/// Whether a confirmed run of `report` would take anything: a step not refused, or a move
/// in place.
fn takes_anything(report: &Report) -> bool {
    report.changes.iter().any(|change| !change.refused) || !report.moves.is_empty()
}

#[cfg(test)]
mod tests;
