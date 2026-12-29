//! A word put into a command the operator is handed to copy, quoted so the shell reads it
//! as the one word it is.

/// `word` quoted for a POSIX shell.
#[must_use]
pub fn posix(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// `word` quoted for `PowerShell`.
#[must_use]
pub fn powershell(word: &str) -> String {
    format!("'{}'", word.replace('\'', "''"))
}

/// What a word holds beside letters and digits that every shell reads as itself.
const BARE: &[u8] = b"-_.@";

/// The command that gives `name` a new way in, to be copied into a shell.
#[must_use]
pub fn reissue(name: &str) -> String {
    about("reissue", name)
}

/// The command that says what taking `name` out of the household comes to, to be copied into a
/// shell.
#[must_use]
pub fn remove(name: &str) -> String {
    about("remove", name)
}

/// `command` of lemonfiber's about `name`, quoted where a shell would read more than a name.
fn about(command: &str, name: &str) -> String {
    let bare = |byte: u8| byte.is_ascii_alphanumeric() || BARE.contains(&byte);
    let plain = !name.is_empty() && !name.starts_with('-') && name.bytes().all(bare);
    if plain {
        return format!("lemonfiber {command} {name}");
    }
    format!("lemonfiber {command} {}", posix(name))
}

/// [`reissue`] for a device of `name`'s that is lost, going ahead where `confirmed` and saying
/// what it comes to otherwise.
#[must_use]
pub fn reissue_lost(name: &str, confirmed: bool) -> String {
    let confirm = if confirmed { " --confirm" } else { "" };
    format!("{} --lost{confirm}", reissue(name))
}

#[cfg(test)]
mod tests;
