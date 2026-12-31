//! What an update would change, and what a run of one came to.
//!
//! Two readings of one report, and which one is worth printing is decided by
//! whether anything was agreed to: before, the whole point is the list of steps and
//! what each of them costs; after, it is which services moved and how to get back
//! from the ones that did not.
//!
//! A stack already on every pinned version, with no move in place on offer or taken, ends
//! after one line. Nothing is offered, nothing is suggested, and there is no second
//! sentence asking again — staying on the versions you have is a position this product
//! supports rather than one it argues with.

use lemonfiber_core::migration::version::Jump;
use lemonfiber_core::space::Room;
use lemonfiber_core::update::run::Report;
use lemonfiber_core::update::{Applied, Change, Ending, Reversal, State};
use lemonfiber_words::text::plain;

use super::Lines;

/// What an update would change, or what one did.
pub(crate) fn update(report: &Report) -> Lines {
    read(report, true)
}

/// What an update would change, as it is shown before the operator is asked to take it at
/// a terminal: the same reading without the command that takes it.
pub(crate) fn asking(report: &Report) -> Lines {
    read(report, false)
}

/// What an update would change, or what one did, with the command that takes the steps
/// where `telling` says so.
fn read(report: &Report, telling: bool) -> Lines {
    let mut lines = said(report, telling);
    lines.extend(super::carrying::said(&report.carried_over));
    lines.extend(super::left_over::watched(report.watched.as_deref()));
    lines.extend(super::left_over::unsettled(&report.unsettled));
    lines
}

/// What an update would change, or what one did, without what did not follow it.
fn said(report: &Report, telling: bool) -> Lines {
    let mut lines = Lines::default();
    let services = report.services();
    let current = services == State::Current;
    let behind = report.moves.iter().any(|one| one.from.is_some());
    if current && behind {
        lines.put(
            "Every service the stack runs itself is on the version this build of lemonfiber pins, \
             and what is installed from an earlier release is not:",
        );
    } else if current {
        lines.put("Every service is on the version this build of lemonfiber pins.");
    } else {
        lines.put(heading(services));
        for change in &report.changes {
            lines.extend(step(change));
        }
    }
    if !report.confirmed {
        lines.extend(stopping(report));
        lines.extend(transfers(report));
    }
    if current && report.moves.is_empty() && report.moved.is_empty() {
        lines.extend(super::moving::guards(&report.guards));
        return lines;
    }
    lines.extend(super::overlay::unvetted(report.unvetted.as_ref()));
    lines.extend(super::moving::moved(&report.moved));
    lines.extend(super::moving::guards(&report.guards));
    lines.extend(super::moving::offered(&report.moves));
    if report.confirmed {
        lines.extend(carried(report));
    } else {
        // Before the agreement and not after it. What the pins came from is what
        // somebody deciding is weighing; somebody reading a finished run wants to
        // know which services moved, and this would be between them and it.
        lines.extend(super::changelog::brought(&report.changelog));
        if telling {
            let approving: String = report
                .moves
                .iter()
                .flat_map(|one| &one.approvals)
                .flat_map(|approval| [" --approve ", approval.as_str()])
                .collect();
            lines.spaced(
                [
                    "Take them with:  lemonfiber update stack --confirm",
                    &plain(&approving),
                ]
                .concat(),
            );
        }
    }
    lines
}

/// The line the report opens with: the one word the stack's own services came to. What is
/// installed beside them is said after it.
fn heading(state: State) -> &'static str {
    match state {
        State::Current | State::UpdatesAvailable => {
            "Newer versions are pinned than what is running:"
        }
        State::Updated => "Updated:",
        State::Partial => {
            "Partly updated — the run stopped at the first service that did not come back:"
        }
        State::Failed => "Nothing was updated — the run stopped at the first service:",
    }
}

/// One step, with the size of it and what taking it means.
pub(super) fn step(change: &Change) -> Lines {
    let mut lines = Lines::default();
    lines.put(format!(
        "  {}  {} to {}  ({})",
        change.service,
        change.current,
        change.target,
        size(change.jump)
    ));
    if change.jump == Jump::Major {
        lines.put(
            "    A first-number change. Versions that move it carry changes that break \
             configurations far more often than the two behind it.",
        );
    }
    if change.refused {
        lines.put(format!("    Refused: {}", change.because));
        return lines;
    }
    if change.irreversible {
        lines.put(format!("    {}", change.because));
    }
    lines
}

/// How large a step reads, in the words an operator weighs it in.
fn size(jump: Jump) -> &'static str {
    match jump {
        Jump::Major => "major",
        Jump::Minor => "minor",
        Jump::Patch => "patch",
        Jump::Untellable => "size unknown",
    }
}

/// What the update stops and starts again, each service by name, and what that means for whoever
/// opens one by its name.
fn stopping(report: &Report) -> Lines {
    let mut lines = Lines::default();
    if report.interrupts.is_empty() {
        return lines;
    }
    lines.spaced(if report.backs_up {
        "Everything running stops while the backup is made, and starts again after it:"
    } else {
        "Taking them stops these, and starts them again:"
    });
    lines.put(format!("  {}", plain(&report.interrupts.join(", "))));
    if let Some(proxy) = &report.proxy {
        lines.put(format!(
            "While {} is stopped, nothing answers at the names your household opens.",
            plain(proxy)
        ));
    }
    lines
}

/// What is still coming down, where anything is.
fn transfers(report: &Report) -> Lines {
    let mut lines = Lines::default();
    if report.in_flight.is_empty() && report.in_flight_unread.is_empty() {
        return lines;
    }
    if !report.in_flight.is_empty() {
        lines.spaced("Still coming down, and updating stops the download clients:");
    }
    for one in &report.in_flight {
        lines.put(format!("  {one}"));
    }
    lines.extend(super::downloads::silent(&report.in_flight_unread));
    lines.put("Let them finish first with:  lemonfiber update stack --confirm --wait");
    lines.put("Interrupt them with:  lemonfiber update stack --confirm --interrupt");
    lines
}

/// What the run itself did: the backup it took, each service, and where it stopped.
fn carried(report: &Report) -> Lines {
    let mut lines = Lines::default();
    if !report.interrupted.is_empty() {
        lines.spaced("Interrupted, and not certain to resume where they left off:");
    }
    for one in &report.interrupted {
        lines.put(format!("  {}", plain(one)));
    }
    if let Some(why) = lemonfiber_core::app::Unread::why(&report.interrupted_unread) {
        lines.spaced(format!(
            "Before the stop, {}, so it cannot be told whether anything there was interrupted.",
            plain(&why)
        ));
    }
    if let Some(Room::Unverified { reason }) = &report.pulled_into {
        lines.spaced(format!(
            "Room for the new images was not checked before they were fetched: {reason}."
        ));
    }
    if let Some(path) = &report.backup {
        lines.spaced(format!("Backed up to {path} before anything was started."));
    }
    if !report.applied.is_empty() {
        lines.spaced("Service by service:");
    }
    for one in &report.applied {
        lines.extend(service(one));
    }
    if let Some(halted) = &report.halted {
        lines.spaced(halted.clone());
    }
    lines.extend(super::first::first(&report.first));
    if !report.stayed_down.is_empty() {
        lines.spaced("Stopped for the backup and not started again, as each is held back:");
    }
    for one in &report.stayed_down {
        lines.put(format!("  {}", plain(&one.because.to_the_operator())));
    }
    if !report.left_stopped.is_empty() {
        lines.spaced(format!(
            "Stopped again, since it did not run before the update: {}. `lemonfiber up` with the \
             name of a form starts what that form holds.",
            plain(&report.left_stopped.join(", "))
        ));
    }
    if !report.held.is_empty() {
        lines.spaced(format!(
            "Not moved, as each is held back: {}. Each stays on offer here, and its first start \
             runs the version this build pins.",
            report.held.join(", ")
        ));
    }
    for edit in &report.stack_edits {
        lines.spaced(format!(
            "{} is yours — it was left exactly as you set it, and this is what was held back:",
            edit.path
        ));
        lines.block(&edit.diff);
    }
    lines
}

/// What became of one service, and how to put it back.
fn service(one: &Applied) -> Lines {
    let mut lines = Lines::default();
    lines.put(format!(
        "  {}  {} to {}  — {}",
        one.service,
        one.from,
        one.to,
        ended(one.ending)
    ));
    if let Some(detail) = &one.detail {
        lines.put(format!("    {detail}"));
    }
    if one.ending != Ending::Updated {
        lines.put(format!("    {}", back(one.reversal)));
    }
    lines
}

/// How one service ended, in one phrase.
fn ended(ending: Ending) -> &'static str {
    match ending {
        Ending::Updated => "updated",
        Ending::NotFetched => "not fetched, so it is still on the version it was",
        Ending::NotStarted => "started and did not come back",
        Ending::NotReached => "not reached, so it is still on the version it was",
        Ending::LeftAsItWas => "left as it was, so it is still on the version it was",
    }
}

/// The one way back that can actually work for a service that ended this way.
fn back(reversal: Reversal) -> &'static str {
    match reversal {
        Reversal::Rollback => {
            "Nothing of it opened the newer image, so starting it again puts it back as it was."
        }
        Reversal::Restore => {
            "It opened its state on the newer image, so the backup is the way back: \
             lemonfiber restore <archive>"
        }
    }
}

#[cfg(test)]
mod tests;
