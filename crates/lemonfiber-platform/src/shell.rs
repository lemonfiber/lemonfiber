//! A word put into a command the operator is handed to copy, written so that every shell it
//! may be pasted into reads it as the one word it is.
//!
//! Which shell that is cannot always be told. A Windows binary is started alike from
//! `PowerShell` and from the command prompt, and a copy in a container is read by somebody at a
//! machine it cannot see. So a word is written for each shell the line may reach, and where no
//! one way of writing it is safe in all of them there is no line: the words that are safe are
//! said, and the one that is not is shown beside them as text to type by hand.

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

/// What is said of a word no one way of writing is safe for.
const BY_HAND: &str = "by hand, as one word,";

/// What marks such a word as text, where it stands on the next line.
const NEXT_LINE: &str = "the text on the next line, which is no part of a command";

/// What stands in a sentence for such a word.
const LEFT_OUT: &str = "(by hand, as one word, since it holds what a shell reads)";

/// A command as it is offered to whoever types it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// The whole of it as one line, where every word of it is safe in one.
    pub line: Option<String>,
    /// Each word that is not, as text; none where there is a line.
    pub by_hand: Vec<String>,
    said: String,
}

impl Offered {
    /// The line, or the words that are safe with what to type by hand between them, each such
    /// word on a line of its own.
    #[must_use]
    pub fn said(self) -> String {
        self.said
    }
}

/// Each of `commands`, as [`Offered::said`] has it, within a sentence that goes on after them:
/// on one line, or each on its own where a word of one is left to type by hand.
#[must_use]
pub fn in_order(commands: &[String]) -> String {
    if commands.iter().any(|command| is_by_hand(command)) {
        format!("\n{}\n", commands.join("\n"))
    } else {
        format!("{}. ", commands.join("; "))
    }
}

/// Whether `text` leaves a word out for whoever reads it to type by hand, so that it is no
/// line to copy.
#[must_use]
pub fn is_by_hand(text: &str) -> bool {
    text.contains(BY_HAND)
}

/// Whether `text` is by hand as [`is_by_hand`] says, or names between `<` and `>` a value for
/// whoever reads it to fill in, which a shell would read a file's name in.
#[must_use]
pub fn is_unfinished(text: &str) -> bool {
    let named = |word: &str| word.starts_with('<') || word.contains("=<");
    is_by_hand(text) || text.split_whitespace().any(named)
}

/// What stands in a path for each part of it that is no text, so that a path shown with one is
/// not the path there is.
const UNREAD: char = char::REPLACEMENT_CHARACTER;

/// What the command prompt reads inside single quotes, which mean nothing to it: what it runs
/// or redirects by, and what it, or a program it starts, ends a word at.
const READ_BY_CMD: [char; 13] = [
    '&', '|', '<', '>', '^', '%', '"', '\n', ' ', '\t', ',', ';', '=',
];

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

/// The command `words` as somebody types it at any of `shells`.
#[must_use]
pub fn offer<Word: AsRef<str>>(words: &[Word], shells: &[Shell]) -> Offered {
    let words: Vec<&str> = words.iter().map(AsRef::as_ref).collect();
    let typed: Vec<Option<String>> = words.iter().map(|word| typed(word, shells)).collect();
    let by_hand: Vec<String> = words
        .iter()
        .zip(&typed)
        .filter(|(_, typed)| typed.is_none())
        .map(|(word, _)| (*word).to_owned())
        .collect();
    let line = by_hand.is_empty().then(|| {
        let whole: Vec<&str> = typed.iter().flatten().map(String::as_str).collect();
        joined(&whole, shells)
    });
    let said = line.clone().unwrap_or_else(|| spelled(&words, &typed));
    Offered {
        line,
        by_hand,
        said,
    }
}

/// Each of `words` as `typed` has it, or, where it has none, as text on a line of its own.
fn spelled(words: &[&str], typed: &[Option<String>]) -> String {
    let mut said = String::new();
    let mut after_text = false;
    for (word, typed) in words.iter().zip(typed) {
        if let Some(typed) = typed {
            said.push_str(match (said.is_empty(), after_text) {
                (true, _) => "",
                (false, true) => "\nthen ",
                (false, false) => " ",
            });
            said.push_str(typed);
        } else {
            said.push_str(match (said.is_empty(), after_text) {
                (true, _) => "",
                (false, true) => "\nthen ",
                (false, false) => ", then ",
            });
            said.push_str(BY_HAND);
            said.push(' ');
            said.push_str(NEXT_LINE);
            said.push_str("\n    ");
            said.push_str(&visible(word));
        }
        after_text = typed.is_none();
    }
    said
}

/// `word` with each key a terminal acts on written out, so that it stands on one line.
fn visible(word: &str) -> String {
    let mut shown = String::new();
    for letter in word.chars() {
        if letter.is_control() {
            shown.extend(letter.escape_default());
        } else {
            shown.push(letter);
        }
    }
    shown
}

/// The words of a line, one after another. `PowerShell` runs a program whose name is quoted
/// only where it is told to.
fn joined(typed: &[&str], shells: &[Shell]) -> String {
    let line = typed.join(" ");
    let windows = shells.contains(&Shell::PowerShell) && !shells.contains(&Shell::Posix);
    if windows && line.starts_with(['"', '\'']) {
        return format!("& {line}");
    }
    line
}

/// [`offer`] for whoever reads what this run says.
#[must_use]
pub fn offered<Word: AsRef<str>>(words: &[Word]) -> Offered {
    offer(words, reading())
}

/// What [`offered`] says of `words`.
#[must_use]
pub fn here<Word: AsRef<str>>(words: &[Word]) -> String {
    offered(words).said()
}

/// How a name held to letters no shell reads stands in a command written as a sentence. One
/// that holds others all the same is left out of it, and said to be.
#[must_use]
pub fn word(word: &str) -> String {
    typed(word, reading()).unwrap_or_else(|| LEFT_OUT.to_owned())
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
/// those that have them write it alike and the others keep it one word and run nothing in it,
/// and nothing where none of these holds, a letter of it is a key a terminal acts on or stands
/// for one that could not be read, or a backslash at its end would stand before the closing
/// quote, which a program on Windows then reads as part of the word.
fn typed(word: &str, shells: &[Shell]) -> Option<String> {
    let kept = |letter: char| {
        letter.is_alphanumeric()
            || "-_./:@=+".contains(letter)
            || (letter == '\\' && !shells.contains(&Shell::Posix))
    };
    if word
        .chars()
        .any(|letter| (letter.is_control() && letter != '\n') || letter == UNREAD)
    {
        return None;
    }
    if !word.is_empty() && !word.starts_with(['@', '=']) && word.chars().all(kept) {
        return Some(word.to_owned());
    }
    if word.ends_with('\\') && shells.iter().any(|shell| *shell != Shell::Posix) {
        return None;
    }
    if !word
        .chars()
        .any(|letter| shells.iter().any(|shell| shell.expands(letter)))
    {
        return Some(format!("\"{word}\""));
    }
    single(word, shells)
}

/// `word` between single quotes, where each of `shells` that has them writes it alike and the
/// command prompt, where it is one of them, keeps it one word and runs nothing in it.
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
