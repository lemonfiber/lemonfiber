//! The backup a restore makes first, and what has not been healthy since a restore.

use lemonfiber_core::model::{KeepsFirst, KeptFirst, SinceRestore, Unbacked};
use lemonfiber_words::bytes::humanize;
use lemonfiber_words::text::plain;

use super::Lines;

/// What a restore does first, said before it begins: the backup it makes, or why it cannot.
pub(super) fn foretold(first: Option<&KeepsFirst>, unbacked: Option<&Unbacked>) -> Lines {
    let mut lines = Lines::default();
    if let Some(unbacked) = unbacked {
        lines.spaced(format!(
            "What it replaces cannot be backed up first: {}. So it is refused, unless you agree to \
             lose this for good: {}. That agreement is --without-backup {}.",
            plain(&unbacked.why),
            plain(&unbacked.loses.join(", ")),
            unbacked.agreement
        ));
        return lines;
    }
    let Some(first) = first else {
        lines.spaced("Nothing is there that it replaces, so no backup is made first.");
        return lines;
    };
    lines.spaced(format!(
        "What it replaces is backed up first, about {}.",
        humanize(first.bytes)
    ));
    lines.put(match &first.protects {
        Some(earlier) => format!(
            "Until what was restored has been healthy, {} stays the one that is kept: it was made \
             before an earlier restore.",
            plain(earlier)
        ),
        None => "That backup is kept until what was restored has been healthy.".to_owned(),
    });
    lines
}

/// What leads back from a restore that is done: the backup made first, or that there is none, as
/// the operator agreed.
pub(super) fn leads_back(first: Option<&KeptFirst>, is_without: bool) -> Lines {
    let mut lines = Lines::default();
    if is_without {
        lines.put("What it replaced was not backed up, as agreed, so nothing leads back.");
    }
    if let Some(first) = first {
        lines.put(format!(
            "What it replaced is in {}. To put that back: {}",
            plain(&first.path),
            plain(&first.puts_back)
        ));
    }
    lines
}

/// What a look at the services came to for what the last restores put back.
pub(super) fn since(since: Option<&SinceRestore>) -> Lines {
    let mut lines = Lines::default();
    let Some(since) = since else {
        return lines;
    };
    for path in &since.ordinary_again {
        lines.spaced(format!(
            "What was restored has been healthy, so {} counts as an ordinary backup again.",
            plain(path)
        ));
    }
    for one in &since.awaiting {
        lines.spaced(format!("{}.", plain(&one.said())));
    }
    lines
}

#[cfg(test)]
mod tests;
