//! The names lemonfiber itself knows, which are no secrets whatever they sound like: a setting
//! of a plugin called `authelia` is named after it, and what it holds is not what it is called.

use std::collections::BTreeMap;
use std::sync::{PoisonError, RwLock};

/// Every name learnt in this run, and whether what is set under it is a secret.
static KNOWN: RwLock<BTreeMap<String, bool>> = RwLock::new(BTreeMap::new());

/// What a line may set a known name to and still be shown whole: the times a schedule names,
/// which are the same for everybody.
const TIMES: [&str; 4] = ["@hourly", "@daily", "@weekly", "@monthly"];

/// What stands between a name and what it is set to.
pub(crate) const SEPARATORS: [char; 2] = [':', '='];

/// Take each of `names`, which a manifest or the register of installed plugins gives something,
/// for a name from here on, each with whether it was declared a secret.
pub fn know(names: impl IntoIterator<Item = (String, bool)>) {
    let mut known = KNOWN.write().unwrap_or_else(PoisonError::into_inner);
    for (name, secret) in names {
        *known.entry(name).or_default() |= secret;
    }
}

/// Whether the known name `name` was declared a secret; nothing where nobody knows it.
fn held(name: &str) -> Option<bool> {
    let known = KNOWN.read().unwrap_or_else(PoisonError::into_inner);
    known.get(name).copied()
}

/// `text` without what stands around it in a sentence.
fn bare(text: &str) -> &str {
    text.trim_matches(|letter: char| !letter.is_alphanumeric())
}

/// Whether `name`, with whatever stands around it, was declared a secret.
pub(crate) fn declared_secret(name: &str) -> bool {
    held(bare(name)).unwrap_or_default()
}

/// The known name that `token` ends in a separator after, so that the next word is what it is set
/// to: `name:`, however it is quoted or bracketed.
pub(crate) fn announced(token: &str) -> Option<&str> {
    let told =
        token.trim_end_matches(|one: char| !one.is_alphanumeric() && !SEPARATORS.contains(&one));
    let name = bare(told.strip_suffix(SEPARATORS)?);
    held(name).map(|_| name)
}

/// `token` where it is a known name set to something: the name with whatever stands before it, the
/// separator, and what it is set to.
pub(crate) fn parted(token: &str) -> Option<(&str, char, &str)> {
    let separators = token.char_indices().rev();
    separators
        .filter(|(_, one)| SEPARATORS.contains(one))
        .find_map(|(at, separator)| {
            let (name, rest) = token.split_at(at);
            let set = rest.strip_prefix(separator)?;
            held(bare(name)).map(|_| (name, separator, set))
        })
}

/// Whether `token` is a known name and nothing more, or one set to a time a schedule names. What
/// stands around it in a sentence is no part of it, but a separator after it is.
pub(crate) fn is_known(token: &str) -> bool {
    let bare = bare(token);
    let name = match bare.split_once('=') {
        Some((name, set)) if TIMES.contains(&set) => name,
        _ => bare,
    };
    announced(token).is_none() && held(name).is_some()
}

#[cfg(test)]
mod tests;
