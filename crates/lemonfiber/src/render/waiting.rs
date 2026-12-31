//! The services held back until the operator gives what they need to start, said the one
//! way status, the doctor and every rehearsal say them.

use lemonfiber_core::model::{Waiting, Wanted};
use lemonfiber_words::text::plain;

use super::Lines;

/// Each service held back, with everything it waits for, and how to give it.
pub(super) fn waiting(held: &[Waiting]) -> Lines {
    let mut lines = Lines::default();
    if held.is_empty() {
        return lines;
    }
    lines.spaced("Held back until you give what they need to start:");
    for one in held {
        lines.put(format!("  {}", plain(&one.said())));
        for (setting, description) in one.wants.iter().filter_map(|want| match want {
            Wanted::Setting {
                setting,
                description: Some(description),
                ..
            } => Some((setting, description)),
            _ => None,
        }) {
            lines.put(format!("    {setting}: {description}"));
        }
    }
    if held
        .iter()
        .flat_map(|one| &one.wants)
        .any(|want| matches!(want, Wanted::Setting { .. }))
    {
        lines.put("Give a setting with lemonfiber settings set <setting>=<value>.");
    }
    if held
        .iter()
        .flat_map(|one| &one.wants)
        .any(|want| matches!(want, Wanted::Secret { .. }))
    {
        lines.put("Give a secret with lemonfiber settings secret <secret>.");
    }
    let choosing = held
        .iter()
        .flat_map(|one| &one.wants)
        .any(|want| matches!(want, Wanted::Guard { candidates, .. } if !candidates.is_empty()));
    if choosing {
        lines.put("Choose a guard with lemonfiber wiring fill <capability> <service>.");
    }
    lines
}

#[cfg(test)]
mod tests;
