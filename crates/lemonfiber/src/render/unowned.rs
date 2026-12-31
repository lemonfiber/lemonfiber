//! The services that belong to whoever comes to them first and that lemonfiber does not
//! hold, said the one way status, a start and a change of a setting say them.

use lemonfiber_core::model::{Ownerless, Unowned};
use lemonfiber_words::text::plain;

use super::Lines;

/// Each of `unowned`, those closed to the household apart from every other, with what to do about
/// each.
pub(super) fn unowned(unowned: &[Unowned]) -> Lines {
    let mut lines = Lines::default();
    let closed = |one: &&Unowned| {
        matches!(
            one.standing,
            Ownerless::Closed | Ownerless::Unrecorded | Ownerless::Elsewhere
        )
    };
    for (heading, said) in [
        (
            "Not open to the household yet:",
            unowned.iter().filter(closed).collect::<Vec<_>>(),
        ),
        (
            "Not held by lemonfiber for certain:",
            unowned.iter().filter(|one| !closed(one)).collect(),
        ),
    ] {
        if said.is_empty() {
            continue;
        }
        lines.spaced(heading);
        for one in said {
            lines.put(format!("  {}.", plain(&one.why)));
            let command = one
                .remedy
                .detail
                .as_ref()
                .map_or_else(String::new, |command| format!(": {command}"));
            lines.put(format!("    {}{command}", plain(&one.remedy.action)));
        }
    }
    lines
}

#[cfg(test)]
mod tests;
