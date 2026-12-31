//! Where the stack keeps its media, as the operator's own server knows it, and a file in it to
//! ask that server about.
//!
//! The path that server knows a folder under is text for that server alone: nothing here
//! resolves, joins or opens it on this machine. Nothing is made in a folder to be asked about.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use lemonfiber_manifest::container::draws_nothing;
use lemonfiber_words::text::shown::hidden;

/// The most characters of a path given.
pub(crate) const LONGEST: usize = 1024;

/// The most entries looked at for a file.
const LOOKED_AT: usize = 10_000;

/// Whether `given` is one whole path as a computer writes it, holding nothing that is not seen.
pub(crate) fn is_whole(given: &str) -> bool {
    (given.starts_with('/') || given.starts_with(r"\\") || on_a_drive(given))
        && given.chars().count() <= LONGEST
        && given.chars().all(is_seen)
        && !given
            .split(['/', '\\'])
            .any(|step| step == "." || step == "..")
}

/// Whether `given` starts at a drive, as Windows writes one.
fn on_a_drive(given: &str) -> bool {
    matches!(
        given.as_bytes(),
        [letter, b':', b'/' | b'\\', ..] if letter.is_ascii_alphabetic()
    )
}

/// Whether `letter` is drawn as itself.
fn is_seen(letter: char) -> bool {
    hidden(letter).is_none() && !draws_nothing(letter)
}

/// `step` in `folder`, written as the computer that names `folder` so writes a path.
pub(crate) fn within(folder: &str, step: &str) -> String {
    let separator = if folder.contains('\\') && !folder.starts_with('/') {
        '\\'
    } else {
        '/'
    };
    format!("{}{separator}{step}", folder.trim_end_matches(separator))
}

/// What a folder holds to ask about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Held {
    /// This file, its steps joined with `/`.
    File(String),
    /// No file.
    Nothing,
    /// It could not be read through.
    Unread,
}

/// A file in `folder`, or in a folder in it, the nearest first. A link is not followed, and a
/// name starting with a dot is no media.
pub(crate) fn held(folder: &Path) -> Held {
    if std::fs::symlink_metadata(folder)
        .is_err_and(|why| why.kind() == std::io::ErrorKind::NotFound)
    {
        return Held::Nothing;
    }
    let mut waiting: VecDeque<(PathBuf, String)> =
        VecDeque::from([(folder.to_owned(), String::new())]);
    let (mut looked, mut unread) = (0, false);
    while let Some((at, before)) = waiting.pop_front() {
        let Ok(entries) = std::fs::read_dir(&at) else {
            unread = true;
            continue;
        };
        for entry in entries {
            looked += 1;
            if looked > LOOKED_AT {
                return Held::Unread;
            }
            let Some((name, kind)) = entry.ok().and_then(|entry| {
                let name = entry.file_name().to_str()?.to_owned();
                Some((name, entry.file_type().ok()?))
            }) else {
                unread = true;
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let step = format!("{before}{name}");
            if kind.is_dir() {
                waiting.push_back((at.join(&name), format!("{step}/")));
            } else if kind.is_file() && step.chars().all(is_seen) {
                return Held::File(step);
            } else if kind.is_file() {
                unread = true;
            }
        }
    }
    if unread {
        Held::Unread
    } else {
        Held::Nothing
    }
}

#[cfg(test)]
mod tests;
