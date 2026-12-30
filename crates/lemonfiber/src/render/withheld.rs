//! What a backup of the whole stack holds of lemonfiber's own that differs from what stands
//! today, and whether a restore leaves it out or brings it back.

use lemonfiber_core::app::restore::{Outcome, ReturnKind, Returned, Returning, Was};

use super::Lines;

/// Each of `returns`, which kind by which, compared with a backup made on `made`.
pub(super) fn returning(returns: &[Returning], made: &str) -> Lines {
    let mut lines = Lines::default();
    if returns.is_empty() {
        return lines;
    }
    lines.put(format!(
        "Between this backup of {made} and today, this differs:"
    ));
    for one in returns {
        lines.put(format!("  - {}", said(one)));
    }
    lines
}

/// What is said of `one` kind.
fn said(one: &Returning) -> String {
    let what = called(one.kind);
    let names = named(&one.names);
    let which = match (names.is_empty(), one.count) {
        (false, _) => format!(": {names}"),
        (true, Some(count)) if count > 0 => format!(" ({count})"),
        (true, _) => String::new(),
    };
    if let Some(why) = &one.why {
        return format!(
            "{what}{which}. Whether this was taken away or changed since cannot be told, so it \
             comes back as the backup has it: {why}."
        );
    }
    let becomes = match one.outcome {
        Outcome::StaysOut => stays_out(one.kind),
        Outcome::ComesBack => comes_back(one.kind),
    };
    format!("{what}{which}. {becomes}")
}

/// What things of `kind` are called.
const fn called(kind: ReturnKind) -> &'static str {
    match kind {
        ReturnKind::OperatorPassword => "Your password for lemonfiber",
        ReturnKind::Permissions => "What plugins may reach",
        ReturnKind::ApiKeys => "Keys for the web API",
        ReturnKind::Invitations => "Invitations",
        ReturnKind::PushEndpoints => "Phones that are woken",
        ReturnKind::Receivers => "Members who receive on a notification service",
        ReturnKind::Credentials => "Passwords and keys of services",
        ReturnKind::Exposure => "What is open to others",
        ReturnKind::Certificate => "The certificate phones are paired with",
    }
}

/// What a restore does with things of `kind` that were taken away since.
const fn stays_out(kind: ReturnKind) -> &'static str {
    match kind {
        ReturnKind::OperatorPassword => "The one of today stays, and the backup's does not return.",
        ReturnKind::Permissions => {
            "They do not have this today, so it stays away until you allow it again."
        }
        ReturnKind::ApiKeys => "These were revoked since and stay revoked.",
        ReturnKind::Invitations => "These were withdrawn since and stay withdrawn.",
        ReturnKind::PushEndpoints => "Their address of then does not return.",
        _ => "This was taken away since and stays away.",
    }
}

/// What a restore does with things of `kind` that come back.
const fn comes_back(kind: ReturnKind) -> &'static str {
    match kind {
        ReturnKind::Exposure => "This opens again as it was in the backup.",
        ReturnKind::Certificate => {
            "The backup's comes back, so every phone paired since pairs again. If you replaced it \
             because its key got out, that key counts again: replace it once more afterwards."
        }
        _ => "They come back as the backup has them.",
    }
}

/// `names` with what became of each.
fn named(names: &[Returned]) -> String {
    let said = names.iter().map(|one| match one.was {
        Was::Removed => format!("{} (removed since)", one.name),
        Was::Changed => format!("{} (changed since)", one.name),
        Was::Untold => one.name.clone(),
    });
    said.collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests;
