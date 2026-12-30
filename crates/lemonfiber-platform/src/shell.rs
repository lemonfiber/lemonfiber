//! A word put into a command the operator is handed to copy, quoted so the shell reads it
//! as the one word it is.

use crate::host::HostOs;

/// `word` quoted for a POSIX shell.
#[must_use]
pub fn posix(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// `word` quoted for `PowerShell`, which reads each curly single quote as a straight one.
#[must_use]
pub fn powershell(word: &str) -> String {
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

/// `word` as somebody types it at the shell of `host`: as it is where that shell hands it
/// back unchanged, and [`quoted`] where it would not.
#[must_use]
pub fn typed(word: &str, host: HostOs) -> String {
    let kept = |letter: char| {
        letter.is_alphanumeric()
            || "-_./:@=+".contains(letter)
            || (host == HostOs::Windows && letter == '\\')
    };
    if !word.is_empty() && !word.starts_with(['@', '=']) && word.chars().all(kept) {
        return word.to_owned();
    }
    quoted(word, host)
}

/// `word` quoted for the shell of `host`, `PowerShell` on Windows and a POSIX one elsewhere:
/// in double quotes, or in single ones where it holds a letter that shell reads inside
/// double quotes as anything but itself.
#[must_use]
pub fn quoted(word: &str, host: HostOs) -> String {
    let windows = host == HostOs::Windows;
    let read = |letter: char| match letter {
        '"' | '$' | '`' => true,
        '\\' | '!' => !windows,
        '\u{201c}'..='\u{201e}' => windows,
        _ => false,
    };
    if !word.chars().any(read) {
        return format!("\"{word}\"");
    }
    if windows {
        powershell(word)
    } else {
        posix(word)
    }
}

#[cfg(test)]
mod tests;
