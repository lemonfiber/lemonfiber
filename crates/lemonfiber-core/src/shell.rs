//! A word put into a command the operator is handed to copy, quoted so the shell reads it
//! as the one word it is.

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

#[cfg(test)]
mod tests;
