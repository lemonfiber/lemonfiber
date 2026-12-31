//! What a full reset reverts, or would.

use lemonfiber_core::model::{ResetReport, ResetStop};
use lemonfiber_error::shell::word;

use super::super::Lines;

/// What a full reset did, or — until confirmed — would do: the edits it reverts to
/// lemonfiber's own state, named with what is lost, so nothing is discarded unseen; each
/// part it could not claim back, and each its stop left running.
pub(in crate::render) fn reset(report: &ResetReport) -> Lines {
    let mut lines = reverting(report);
    for wiring in &report.not_put_back {
        lines.extend(super::super::seed::connection(wiring));
    }
    lines.extend(super::super::first::left_running(&report.unstopped));
    lines.extend(super::super::moving::guards(&report.guards));
    lines.extend(super::super::left_over::watched(report.watched.as_deref()));
    lines.extend(super::super::left_over::unsettled(&report.unsettled));
    lines
}

/// The edits and connections a reset reverts, the parts it stops and the files it writes, or
/// would; and where answering its offer would change something, the command that does.
fn reverting(report: &ResetReport) -> Lines {
    let mut lines = Lines::default();
    let count = report.reverted.len() + report.reverted_connections.len();
    let nothing = count == 0 && report.stops.is_empty() && report.writes.is_empty();
    if nothing && !report.pending {
        lines.put(if report.not_put_back.is_empty() {
            "Nothing to reset — the stack is already lemonfiber's own."
        } else {
            "Nothing a reset would change. What it could not put back:"
        });
        return lines;
    }
    if report.pending {
        lines.put(format!(
            "A reset would change what follows — run `lemonfiber reset --offer {}` to do it.",
            word(&report.offer)
        ));
    }
    if count > 0 {
        lines.put(if report.confirmed {
            format!("Reverted {count} change(s) to lemonfiber's state:")
        } else {
            format!("It would revert these {count} change(s) to lemonfiber's state:")
        });
    }
    for connection in &report.reverted_connections {
        lines.put(format!("  · {connection}"));
    }
    for edit in &report.reverted {
        lines.spaced(format!("  {}", edit.path));
        lines.block(&edit.diff);
    }
    for stop in &report.stops {
        lines.put(stopping(stop, report.confirmed));
    }
    for path in &report.writes {
        lines.put(if report.confirmed {
            format!("Wrote {path}")
        } else {
            format!("It would write {path}")
        });
    }
    if let Some(records) = &report.records {
        let wrote = if report.confirmed {
            "Wrote"
        } else {
            "It would write"
        };
        lines.put(format!(
            "{wrote} lemonfiber's own records of it in {records}"
        ));
    }
    lines
}

/// What a reset, `confirmed` or only read, says of `stop`.
fn stopping(stop: &ResetStop, confirmed: bool) -> String {
    let ResetStop {
        part,
        services,
        unless_claimed,
    } = stop;
    let services = services.join(", ");
    match (confirmed, unless_claimed) {
        (false, false) => {
            format!("It would stop {services}, because nothing says who holds {part}")
        }
        (false, true) => format!("It would stop {services}, where it cannot claim {part} back"),
        (true, false) => format!("Told to stop: {services}, because nothing says who holds {part}"),
        (true, true) => format!("Told to stop where {part} could not be claimed back: {services}"),
    }
}
