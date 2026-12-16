//! What one hourly wake learned, on a terminal.

use lemonfiber_core::app::upkeep::UpkeepReport;

use super::Lines;

/// The line as the wake read it, then where this copy of lemonfiber stands.
pub(crate) fn upkept(report: &UpkeepReport) -> Lines {
    let mut lines = Lines::default();
    if let Some(line) = &report.line {
        lines.extend(super::bandwidth::sharing(line));
    } else if let Some(why) = &report.unread {
        lines.put(format!("The line could not be read: {why}"));
    }
    lines.put("");
    lines.extend(super::self_update::standing(&report.update));
    lines
}

#[cfg(test)]
mod tests;
