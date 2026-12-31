//! A word put into a command the operator is handed to copy, written so that every shell it
//! may be pasted into reads it as the one word it is.
//!
//! Which shell that is cannot always be told. A Windows binary is started alike from
//! `PowerShell` and from the command prompt, and a copy in a container is read by somebody at a
//! machine it cannot see. So a word is written for each shell the line may reach, and where no
//! one way of writing it is safe in all of them there is no line: the words that are safe are
//! said, and the one that is not is shown beside them as text to type by hand.
//!
//! What withholds a credential reads a line after it was quoted, and what it takes out may take
//! the closing quote with it. So a word is asked about before it is quoted and once it is: where
//! part of it would be withheld there is no line either, and a line there is stays as it is
//! through every later withholding. Nor is there one for a word with a letter nobody sees, which
//! a terminal is never shown.

use std::sync::OnceLock;

use lemonfiber_platform::host::{HostOs, HOST_OS};

use crate::unseen::obeyed;
use crate::withheld::{withheld_text, REDACTED};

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

/// What is said of a word that stands in no line.
const BY_HAND: &str = "by hand, as one word,";

/// Why a word stands in no line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Untyped {
    /// It holds what a shell reads, however it is written.
    Read,
    /// It holds a letter that is never drawn, or stands for one that is no text.
    Unseen,
    /// Part of it is withheld from what an operator is shown.
    Withheld,
}

impl Untyped {
    /// What marks such a word as text, where it stands on the next line.
    const fn next_line(self) -> &'static str {
        match self {
            Self::Read => "the text on the next line, which is no part of a command",
            Self::Unseen => {
                "the text on the next line, which is no part of a command and holds letters that \
                 are not drawn, each written there by its number"
            }
            Self::Withheld => {
                "the text on the next line, which is no part of a command and is not shown \
                 whole, since part of it reads as a secret"
            }
        }
    }

    /// What stands in a sentence for such a word.
    const fn left_out(self) -> &'static str {
        match self {
            Self::Read => "(by hand, as one word, since it holds what a shell reads)",
            Self::Unseen => "(by hand, as one word, since it holds letters that are not drawn)",
            Self::Withheld => "(by hand, as one word, since part of it reads as a secret)",
        }
    }
}

/// A command as it is offered to whoever types it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// The whole of it as one line, where every word of it is safe in one.
    pub line: Option<String>,
    /// Each word that is not, as text: each letter that is not drawn by its number, and what
    /// reads as a secret withheld. None where there is a line.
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
            Self::Cmd => matches!(letter, '"' | '%'),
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

/// The command `words` as somebody types it at any of `shells`.
#[must_use]
pub fn offer<Word: AsRef<str>>(words: &[Word], shells: &[Shell]) -> Offered {
    let words: Vec<&str> = words.iter().map(AsRef::as_ref).collect();
    let typed: Vec<Result<String, Untyped>> =
        words.iter().map(|word| typed(word, shells)).collect();
    let by_hand: Vec<String> = words
        .iter()
        .zip(&typed)
        .filter(|(_, typed)| typed.is_err())
        .map(|(word, _)| shown(word))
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
fn spelled(words: &[&str], typed: &[Result<String, Untyped>]) -> String {
    let mut said = String::new();
    let mut after_text = false;
    for (word, typed) in words.iter().zip(typed) {
        said.push_str(match (said.is_empty(), after_text, typed) {
            (true, ..) => "",
            (false, true, _) => "\nthen ",
            (false, false, Ok(_)) => " ",
            (false, false, Err(_)) => ", then ",
        });
        match typed {
            Ok(typed) => said.push_str(typed),
            Err(why) => {
                for part in [BY_HAND, " ", why.next_line(), "\n    ", &shown(word)] {
                    said.push_str(part);
                }
            }
        }
        after_text = typed.is_err();
    }
    said
}

/// `word` as text on one line: what reads as a secret in it withheld, and each letter that is
/// not drawn written by its number.
fn shown(word: &str) -> String {
    let mut shown = String::new();
    for letter in withheld_text(word).chars() {
        if obeyed(letter) {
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
    typed(word, reading()).unwrap_or_else(|why| why.left_out().to_owned())
}

/// Each of `words` as [`word`] writes it, one after another: what follows a command that takes
/// any number of them.
#[must_use]
pub fn words<Word: AsRef<str>>(words: &[Word]) -> String {
    let typed: Vec<String> = words.iter().map(|one| word(one.as_ref())).collect();
    typed.join(" ")
}

/// The words that take away `at` with all it holds at a machine that runs `host`. On Windows
/// the path is said to be one: what stands between brackets in it is otherwise a pattern, and
/// takes away others.
#[must_use]
pub fn removing(host: HostOs, at: &str) -> Vec<&str> {
    match host {
        HostOs::Windows => vec!["Remove-Item", "-LiteralPath", at, "-Recurse", "-Force"],
        HostOs::Linux | HostOs::MacOs | HostOs::Other => vec!["rm", "-rf", at],
    }
}

/// `word` as somebody types it at any of `shells`, the one way every word of a command goes; or
/// why it stands in none.
///
/// What is typed is a word no later withholding changes, wherever it stands in a line: it is
/// asked about as it is and as it is typed, with a word after it. One that holds the mark of a
/// withholding would have the line around it read as withheld before.
fn typed(word: &str, shells: &[Shell]) -> Result<String, Untyped> {
    if word
        .chars()
        .any(|letter| obeyed(letter) || letter == UNREAD)
    {
        return Err(Untyped::Unseen);
    }
    if withheld_text(word) != word || word.contains(REDACTED) {
        return Err(Untyped::Withheld);
    }
    let typed = quoted(word, shells).ok_or(Untyped::Read)?;
    let beside = format!("- {typed} -");
    if withheld_text(&beside) == beside {
        Ok(typed)
    } else {
        Err(Untyped::Withheld)
    }
}

/// `word` as it is where each of `shells` hands it back unchanged, in double quotes where each
/// reads nothing in it there, in single quotes for a POSIX shell alone, and nothing where none
/// of these holds: a backslash at its end would stand before the closing quote, which a program
/// on Windows then reads as part of the word, and `PowerShell` hands a program no empty word.
fn quoted(word: &str, shells: &[Shell]) -> Option<String> {
    let posix_alone = shells.iter().all(|shell| *shell == Shell::Posix);
    let kept = |letter: char| {
        letter.is_alphanumeric()
            || "-_./:@=+".contains(letter)
            || (letter == '\\' && !shells.contains(&Shell::Posix))
    };
    let split = word.starts_with('-') && word.contains(['.', ':']);
    if !word.is_empty()
        && !word.starts_with(['@', '='])
        && (posix_alone || !split)
        && word.chars().all(kept)
    {
        return Some(word.to_owned());
    }
    if !posix_alone && (word.is_empty() || word.ends_with('\\')) {
        return None;
    }
    let read = |letter| shells.iter().any(|shell| shell.expands(letter));
    if !word.chars().any(read) {
        return Some(format!("\"{word}\""));
    }
    posix_alone.then(|| posix(word))
}

#[cfg(test)]
mod tests;
