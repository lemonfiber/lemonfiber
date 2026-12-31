//! What a start says of the services its project does not run: the pass service it left out,
//! and every container left of a service the stack no longer has; and what a stop says of
//! each run it does not reach; and what an act says of each step after it that did not come
//! through.

use lemonfiber_core::model::{LifecycleReport, StillGoing, Unsettled};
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

/// Each run of a service on its schedule that went on after a stop, with what ends it.
pub(super) fn still_going(runs: &[StillGoing]) -> Lines {
    let mut lines = Lines::default();
    for run in runs {
        lines.put(format!(
            "still going: a run of {}, which runs once on its schedule and which a stop does \
             not reach. It ends by itself. End it now with `{}`",
            plain(&run.service),
            plain(&run.stop)
        ));
    }
    lines
}

/// What an act took from the outside watcher, or would, or why it kept it back.
pub(super) fn watched(said: Option<&str>) -> Lines {
    let mut lines = Lines::default();
    if let Some(said) = said {
        lines.spaced(plain(said));
    }
    lines
}

/// Each step that did not follow what an act did, with why and what to do about it.
pub(super) fn unsettled(steps: &[Unsettled]) -> Lines {
    left_open("What was done left this open:", steps)
}

/// The same of an act that failed, whose failure is said before it.
pub(super) fn unsettled_before_failing(steps: &[Unsettled]) -> Lines {
    left_open("What was done before it failed left this open:", steps)
}

/// `steps` under `opening`, and nothing where there are none.
fn left_open(opening: &str, steps: &[Unsettled]) -> Lines {
    let mut lines = Lines::default();
    if steps.is_empty() {
        return lines;
    }
    lines.spaced(opening);
    for one in steps {
        lines.put(format!("  {}: {}", plain(&one.step), plain(&one.why)));
        let action = plain(&one.remedy.action);
        match &one.remedy.detail {
            Some(detail) if one.remedy.by_hand => lines.block(&format!("    {action}: {detail}")),
            Some(command) => lines.put(format!("    {action}: `{}`", plain(command))),
            None => lines.put(format!("    {action}")),
        }
    }
    lines
}

#[cfg(test)]
mod tests;
