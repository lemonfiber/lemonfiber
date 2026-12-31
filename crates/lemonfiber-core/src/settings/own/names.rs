//! Settings that hold names: one list, comma-separated, each name once.

use super::{entries, CROSS_SEED_EXCLUDED, LISTED, SUBTITLE_PROVIDERS};

/// What stands around an entry that holds what parts two of them.
const QUOTE: char = '"';

/// The provider names `value` holds, in its order, where none is empty or named twice.
///
/// # Errors
///
/// Why `value` is not one, naming the setting.
pub(crate) fn subtitle_providers(value: &str) -> Result<Vec<String>, String> {
    named_once(
        value.split(LISTED).map(str::trim).collect(),
        |held, entry| held == entry,
    )
    .map_err(|wrong| {
        format!(
            "{SUBTITLE_PROVIDERS} is the subtitle providers needing an account that the household \
         uses, by name, comma-separated and each named once, and {} is not one",
            entries(&wrong)
        )
    })
}

/// The indexer names `value` holds, in its order, where none is empty or named twice in any
/// case. One that holds a comma stands in double quotes.
///
/// # Errors
///
/// Why `value` is not one, naming the setting.
pub(crate) fn cross_seed_excluded(value: &str) -> Result<Vec<String>, String> {
    named_once(listed(value), |held, entry| {
        held.to_lowercase() == entry.to_lowercase()
    })
    .map_err(|wrong| {
        format!(
            "{CROSS_SEED_EXCLUDED} is the indexers kept out of cross-seeding, by name, \
             comma-separated, one holding a comma in double quotes, and each named once, and {} \
             is not one",
            entries(&wrong)
        )
    })
}

/// Each entry of `value`, a comma between two double quotes part of the entry they stand
/// around.
fn listed(value: &str) -> Vec<&str> {
    let mut quoted = false;
    value
        .split(|one: char| {
            quoted ^= one == QUOTE;
            one == LISTED && !quoted
        })
        .map(|entry| {
            let entry = entry.trim();
            entry
                .strip_prefix(QUOTE)
                .and_then(|entry| entry.strip_suffix(QUOTE))
                .map_or(entry, str::trim)
        })
        .collect()
}

/// The names of `entries`, in their order, or each that is empty or that `same` finds among
/// those before it.
fn named_once(entries: Vec<&str>, same: fn(&str, &str) -> bool) -> Result<Vec<String>, Vec<&str>> {
    let mut names: Vec<String> = Vec::new();
    let mut wrong = Vec::new();
    for entry in entries {
        if entry.is_empty() || names.iter().any(|held| same(held, entry)) {
            wrong.push(entry);
        } else {
            names.push(entry.to_owned());
        }
    }
    if wrong.is_empty() {
        Ok(names)
    } else {
        Err(wrong)
    }
}
