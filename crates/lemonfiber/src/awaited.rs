//! What a command takes from standard input where no terminal is there to ask.

use std::io::Read;

/// What `input` holds to its end, `say` having been handed first that the command waits for
/// `what`, so a script that left it out shows why it stands still.
pub(crate) fn awaited(what: &str, say: &dyn Fn(&str), input: &mut dyn Read) -> String {
    say(&format!("waiting for {what} on standard input"));
    let mut given = String::new();
    let _ = input.read_to_string(&mut given);
    given
}

#[cfg(test)]
mod tests;
