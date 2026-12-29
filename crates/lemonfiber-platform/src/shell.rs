//! A word put into a command the operator is handed to copy, written so that every shell it
//! may be pasted into reads it as the one word it is.
//!
//! Which shell that is cannot always be told. A Windows binary is started alike from
//! `PowerShell` and from the command prompt, and a copy in a container is read by somebody at a
//! machine it cannot see. So a word is written for each shell the line may reach, and where no
//! one way of writing it is safe in all of them the line holds [`UNTYPED`] in its place.

use std::sync::OnceLock;

use crate::host::{HostOs, HOST_OS};

/// A shell somebody types a command at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    /// `sh`, and what reads quotes as it does: `bash`, `zsh`, `dash` and `fish`.
    Posix,
    /// Windows `PowerShell` and `PowerShell` 7.
    PowerShell,
    /// The Windows command prompt.
    Cmd,
}

/// The shells of a machine that runs macOS or Linux.
pub const POSIX: &[Shell] = &[Shell::Posix];

/// The shells of a Windows machine.
pub const WINDOWS: &[Shell] = &[Shell::PowerShell, Shell::Cmd];

/// Every shell, for a line read at a machine that is not known.
pub const ANY: &[Shell] = &[Shell::Posix, Shell::PowerShell, Shell::Cmd];

/// What stands in a command for a word no one way of writing is safe for, which whoever types
/// the command puts there.
pub const UNTYPED: &str = "\"<type this one yourself>\"";

/// What the command prompt reads inside single quotes, which mean nothing to it.
const READ_BY_CMD: [char; 8] = ['&', '|', '<', '>', '^', '%', '"', '\n'];

/// Whether this copy runs in a container, once the run has settled it.
static CONTAINED: OnceLock<bool> = OnceLock::new();

/// Take whether this copy runs in a container, for the rest of the run. A second call changes
/// nothing.
pub fn settle(contained: bool) {
    let _ = CONTAINED.set(contained);
}

/// The shells a line this run writes may be pasted into. A Linux binary is taken to be in a
/// container until the run has settled that it is not.
#[must_use]
pub fn reading() -> &'static [Shell] {
    at(HOST_OS, CONTAINED.get().copied())
}

/// The shells a line written on `host` may be pasted into, `contained` saying whether it is a
/// container, where that is known.
const fn at(host: HostOs, contained: Option<bool>) -> &'static [Shell] {
    match (host, contained) {
        (HostOs::Windows, _) => WINDOWS,
        (HostOs::Linux, None | Some(true)) => ANY,
        _ => POSIX,
    }
}

impl Shell {
    /// Whether this shell reads `letter` between double quotes as anything but itself.
    fn expands(self, letter: char) -> bool {
        match self {
            Self::Posix => matches!(letter, '"' | '$' | '`' | '\\' | '!'),
            Self::PowerShell => {
                matches!(letter, '"' | '$' | '`' | '\u{201c}'..='\u{201e}')
            }
            Self::Cmd => matches!(letter, '"' | '%' | '\n'),
        }
    }

    /// `word` between single quotes, where this shell has them.
    fn single(self, word: &str) -> Option<String> {
        match self {
            Self::Posix => Some(posix(word)),
            Self::PowerShell => Some(powershell(word)),
            Self::Cmd => None,
        }
    }
}

/// `word` between single quotes for a POSIX shell. A quote and a backslash stand outside them,
/// since `fish` reads a backslash between them.
fn posix(word: &str) -> String {
    let mut held = String::from('\'');
    for letter in word.chars() {
        match letter {
            '\'' => held.push_str(r"'\''"),
            '\\' => held.push_str(r"'\\'"),
            other => held.push(other),
        }
    }
    held.push('\'');
    held
}

/// `word` between single quotes for `PowerShell`, which reads each curly single quote as a
/// straight one.
fn powershell(word: &str) -> String {
    let quotes = ['\'', '\u{2018}', '\u{2019}', '\u{201a}', '\u{201b}'];
    let mut held = String::from('\'');
    for letter in word.chars() {
        if quotes.contains(&letter) {
            held.push(letter);
        }
        held.push(letter);
    }
    held.push('\'');
    held
}

/// The command `words` as one line somebody types at any of `shells`, each word as [`typed`]
/// writes it. `PowerShell` runs a program whose name is quoted only where it is told to.
#[must_use]
pub fn line<Word: AsRef<str>>(words: &[Word], shells: &[Shell]) -> String {
    let typed: Vec<String> = words
        .iter()
        .map(|word| typed(word.as_ref(), shells))
        .collect();
    let line = typed.join(" ");
    let windows = shells.contains(&Shell::PowerShell) && !shells.contains(&Shell::Posix);
    if windows && line.starts_with(['"', '\'']) {
        return format!("& {line}");
    }
    line
}

/// [`line`] for whoever reads what this run says.
#[must_use]
pub fn here<Word: AsRef<str>>(words: &[Word]) -> String {
    line(words, reading())
}

/// [`typed`] for whoever reads what this run says: how a value stands in a command written as a
/// sentence.
#[must_use]
pub fn word(word: &str) -> String {
    typed(word, reading())
}

/// Each of `words` as [`word`] writes it, one after another: what follows a command that takes
/// any number of them.
#[must_use]
pub fn words<Word: AsRef<str>>(words: &[Word]) -> String {
    let typed: Vec<String> = words.iter().map(|one| word(one.as_ref())).collect();
    typed.join(" ")
}

/// `word` as somebody types it at any of `shells`: as it is where each hands it back
/// unchanged, in double quotes where each reads nothing in it there, in single quotes where
/// those that have them write it alike and the others run nothing in it, and [`UNTYPED`] where
/// none of these holds or a letter of it is a key a terminal acts on.
#[must_use]
pub fn typed(word: &str, shells: &[Shell]) -> String {
    let kept = |letter: char| {
        letter.is_alphanumeric()
            || "-_./:@=+".contains(letter)
            || (letter == '\\' && !shells.contains(&Shell::Posix))
    };
    if word
        .chars()
        .any(|letter| letter.is_control() && letter != '\n')
    {
        return UNTYPED.to_owned();
    }
    if !word.is_empty() && !word.starts_with(['@', '=']) && word.chars().all(kept) {
        return word.to_owned();
    }
    if !word
        .chars()
        .any(|letter| shells.iter().any(|shell| shell.expands(letter)))
    {
        return format!("\"{word}\"");
    }
    single(word, shells).unwrap_or_else(|| UNTYPED.to_owned())
}

/// `word` between single quotes, where each of `shells` that has them writes it alike and the
/// command prompt, where it is one of them, runs nothing in it.
fn single(word: &str, shells: &[Shell]) -> Option<String> {
    if shells.contains(&Shell::Cmd) && word.contains(READ_BY_CMD) {
        return None;
    }
    let mut written = shells.iter().filter_map(|shell| shell.single(word));
    let first = written.next()?;
    written.all(|other| other == first).then_some(first)
}

#[cfg(test)]
mod tests;
