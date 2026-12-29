//! The containers created again before they start.

use lemonfiber_words::text::plain;

use super::Lines;

/// Each stopped service of `services` whose container is created again before it starts, or
/// on a rehearsal would be, and why.
pub(super) fn said(services: &[String], rehearsed: bool) -> Lines {
    let mut lines = Lines::default();
    if !services.is_empty() {
        lines.put(format!(
            "{} again before starting, because a network it was on is gone: {}. What is \
             stored stays.",
            if rehearsed {
                "would be created"
            } else {
                "created"
            },
            plain(&services.join(", "))
        ));
    }
    lines
}
