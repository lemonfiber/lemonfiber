//! The services a start brought up that did not stay up, as `up` says them.

use lemonfiber_core::model::Down;
use lemonfiber_words::text::plain;

use super::Lines;

/// Each service that did not stay up: whether it keeps restarting or stopped, what the disk
/// says of it, and the last it wrote.
pub(super) fn down(services: &[Down]) -> Lines {
    let mut lines = Lines::default();
    for one in services {
        lines.spaced(format!(
            "{} {}.",
            plain(&one.name),
            if one.restarting {
                "keeps restarting and is not usable"
            } else {
                "stopped with an error and is not running"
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
