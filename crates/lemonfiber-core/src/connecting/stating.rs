//! What a server says of itself to somebody who has not signed in: its id, its release and
//! its name, where the service's manifest says each is.
//!
//! Nothing else of what it answered leaves this module, and these three only as they may be
//! shown: no longer than they are bounded to, and with nothing in them that would lay text
//! out or move a cursor.

use lemonfiber_manifest::container::ToldAt;
use lemonfiber_words::text::shown::{bounded, hidden, shown};
use serde_json::Value;

/// The most characters an id may hold. A longer one is refused rather than cut, since two
/// servers whose ids begin the same would then be taken for one.
const LONGEST_ID: usize = 128;

/// The most characters of a release that are read.
const LONGEST_RELEASE: usize = 32;

/// The most characters of a name that are read.
const LONGEST_NAME: usize = 64;

/// What a server says of itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stated {
    /// The id it tells itself apart by.
    pub(crate) id: String,
    /// The release it runs.
    pub(crate) version: String,
    /// The name its owner gave it.
    pub(crate) name: String,
}

/// What of the three an answer did not hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unstated {
    /// It is not JSON.
    NotJson,
    /// It holds no id, or none that could tell two servers apart.
    NoId,
    /// It holds no release.
    NoRelease,
    /// It holds no name.
    NoName,
}

/// What the answer `body` says of the server, each part where `told` says it is.
///
/// # Errors
///
/// The first part it does not hold.
pub(crate) fn stated(body: &[u8], told: &ToldAt) -> Result<Stated, Unstated> {
    let answer: Value = serde_json::from_slice(body).map_err(|_| Unstated::NotJson)?;
    let held = |at: &str| {
        answer
            .pointer(at)
            .and_then(Value::as_str)
            .filter(|text| !text.trim().is_empty())
    };
    let id = held(&told.id)
        .filter(|id| id.chars().count() <= LONGEST_ID)
        .filter(|id| !id.chars().any(|letter| hidden(letter).is_some()))
        .ok_or(Unstated::NoId)?;
    let version = held(&told.version).ok_or(Unstated::NoRelease)?;
    let name = held(&told.name).ok_or(Unstated::NoName)?;
    Ok(Stated {
        id: id.to_owned(),
        version: cut(version, LONGEST_RELEASE),
        name: cut(name, LONGEST_NAME),
    })
}

/// `text` as it may be shown, up to `longest` characters.
pub(crate) fn cut(text: &str, longest: usize) -> String {
    bounded(&shown(text), longest).text
}

#[cfg(test)]
mod tests;
