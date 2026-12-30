//! What the first start after a restore did of what that restore owes, and what is still owed.

use lemonfiber_core::model::{AfterRestore, CredentialState, OwedAfterRestore, RestoredCredential};
use lemonfiber_words::text::plain;

use super::Lines;

/// What the start did, and what is still owed after it; nothing where no restore owes anything.
pub(super) fn after_restore(after: Option<&AfterRestore>) -> Lines {
    let mut lines = Lines::default();
    let Some(after) = after else {
        return lines;
    };
    if let Some(household) = &after.household {
        lines.extend(super::household_restored::restored(household));
    }
    if !after.reconciled.is_empty() {
        lines.spaced(format!(
            "connected again after the restore: {}",
            plain(&after.reconciled.join(", "))
        ));
    }
    if !after.unmade.is_empty() {
        lines.spaced("Not connected again after the restore:");
        for one in &after.unmade {
            lines.put(format!("  {}: {}", plain(&one.connection), plain(&one.why)));
        }
    }
    if !after.credentials.is_empty() {
        lines.spaced("The credentials the restore put back:");
        for one in &after.credentials {
            lines.put(format!("  {}", credential(one)));
        }
    }
    for why in &after.undone {
        lines.spaced(format!("After the restore: {}", plain(why)));
    }
    lines.extend(owed(&after.owed));
    lines
}

/// Whether `one` works, in words.
fn credential(one: &RestoredCredential) -> String {
    let state = match one.state {
        CredentialState::Valid => "works",
        CredentialState::Refused => "is refused",
        CredentialState::NotKnown => "is not known to work",
    };
    let said = format!("{} {state}", plain(&one.credential));
    one.why
        .as_ref()
        .map_or_else(|| said.clone(), |why| format!("{said}: {}", plain(why)))
}

/// What the last restore still owes, and what does it.
pub(super) fn owed(owed: &[OwedAfterRestore]) -> Lines {
    let mut lines = Lines::default();
    if owed.is_empty() {
        return lines;
    }
    lines.spaced("Still to be connected or checked since the last restore:");
    for one in owed {
        lines.put(format!("  {}", plain(&one.said())));
    }
    lines.put(
        "Starting it does it: lemonfiber up <form>. For what runs already, lemonfiber seed \
         connects it.",
    );
    lines
}

#[cfg(test)]
mod tests;
