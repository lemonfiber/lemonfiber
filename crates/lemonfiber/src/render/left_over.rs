//! What a start says of the services its project does not run: the pass service it left out,
//! and every container left of a service the stack no longer has.

use lemonfiber_core::model::LifecycleReport;
use lemonfiber_words::text::plain;

use super::Lines;

/// Why the pass service is left out, or what taking its old container away means, then each
/// container left over with the command that removes it.
pub(super) fn left_over(report: &LifecycleReport) -> Lines {
    let mut lines = Lines::default();
    if let Some(unwatched) = &report.unwatched {
        lines.put(plain(unwatched));
    } else if let Some(passing) = &report.passing {
        lines.put(format!(
            "left out: {} — {passing}",
            lemonfiber_core::pass::SERVICE
        ));
    }
    for one in &report.left_over {
        let service = plain(&one.service);
        lines.put(format!(
            "still there, though the stack no longer has it: {service}. lemonfiber leaves it \
             alone. Remove it with `{}`",
            plain(&one.remove)
        ));
        if one.cut_off {
            lines.put(format!(
                "  the stack needed the addresses of its network, so {service} is cut off"
            ));
        }
    }
    lines
}

#[cfg(test)]
mod tests;
