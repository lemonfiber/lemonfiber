//! The names lemonfiber itself knows, which are no secrets whatever they sound like: a setting
//! of a plugin called `authelia` is named after it, and what it holds is not what it is called.

use std::collections::BTreeSet;
use std::sync::{PoisonError, RwLock};

/// Every name learnt in this run.
static KNOWN: RwLock<BTreeSet<String>> = RwLock::new(BTreeSet::new());

/// What a line may set a known name to and still be shown whole: the times a schedule names,
/// which are the same for everybody.
const TIMES: [&str; 4] = ["@hourly", "@daily", "@weekly", "@monthly"];

/// Take each of `names`, which a manifest or the register of installed plugins gives something,
/// for a name from here on.
pub fn know(names: impl IntoIterator<Item = String>) {
    KNOWN
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .extend(names);
}

/// Whether `token` is a known name and nothing more, or one set to a time a schedule names. What
/// stands around it in a sentence is no part of it.
pub(crate) fn is_known(token: &str) -> bool {
    let bare = token.trim_matches(|letter: char| !letter.is_alphanumeric());
    let name = match bare.split_once('=') {
        Some((name, set)) if TIMES.contains(&set) => name,
        _ => bare,
    };
    KNOWN
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .contains(name)
}

#[cfg(test)]
mod tests;
