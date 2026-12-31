//! The containers created again before they start.

use lemonfiber_words::text::plain;

use lemonfiber_core::model::CreatedAgain;

use super::Lines;

/// Each of `created` whose container is created again before it starts, or on a rehearsal would
/// be, and why; then each of them that still runs and is interrupted.
pub(super) fn said(created: &[CreatedAgain], rehearsed: bool) -> Lines {
    let mut lines = Lines::default();
    if created.is_empty() {
        return lines;
    }
    lines.put(format!(
        "{} again before starting, because a network it was on is gone or is made anew by \
         this start: {}. What is stored stays.",
        if rehearsed {
            "would be created"
        } else {
            "created"
        },
        named(created.iter())
    ));
    let running = named(created.iter().filter(|one| one.running));
    if !running.is_empty() {
        lines.put(format!(
            "still running, without a network since the service it runs inside stopped, and \
             interrupted by this: {running}. Without that network it could not be asked what it \
             is doing, so it cannot be told whether anything is downloading there."
        ));
    }
    lines
}

/// The services of `created`, in one line.
fn named<'a>(created: impl Iterator<Item = &'a CreatedAgain>) -> String {
    let services: Vec<&str> = created.map(|one| one.service.as_str()).collect();
    plain(&services.join(", "))
}
