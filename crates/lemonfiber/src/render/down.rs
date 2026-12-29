//! The services a start brought up that did not stay up, as `up` says them.

use lemonfiber_core::model::{Down, Fell};
use lemonfiber_words::text::plain;

use super::Lines;

/// Each service that did not stay up: how that was seen, what the disk says of it, and the
/// last it wrote.
pub(super) fn down(services: &[Down]) -> Lines {
    let mut lines = Lines::default();
    for one in services {
        lines.spaced(format!(
            "{} {}.",
            plain(&one.name),
            match one.how {
                Fell::KeepsRestarting => "keeps restarting and is not usable",
                Fell::Stopped => "failed and is not running",
                Fell::Undecided => "had not yet stayed up when the wait for it ended",
            }
        ));
        if let Some(because) = &one.because {
            lines.put(format!("  The disk may be why: {}.", plain(because)));
        }
        if !one.said.is_empty() {
            lines.put("  The last it wrote:");
        }
        for said in &one.said {
            lines.put(format!("    {}", plain(said)));
        }
    }
    lines
}

#[cfg(test)]
mod tests;
