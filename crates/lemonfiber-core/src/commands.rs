//! The commands about one person that the operator is handed to copy into a shell.

use crate::platform::HOST_OS;

/// The command that gives `name` a new way in.
pub(crate) fn reissue(name: &str) -> String {
    about("reissue", name, "")
}

/// [`reissue`] for a device of `name`'s that is lost, going ahead where `confirmed` and saying
/// what it comes to otherwise.
pub(crate) fn reissue_lost(name: &str, confirmed: bool) -> String {
    about(
        "reissue",
        name,
        if confirmed {
            " --lost --confirm"
        } else {
            " --lost"
        },
    )
}

/// The command that says what taking `name` out of the household comes to.
pub(crate) fn remove(name: &str) -> String {
    about("remove", name, "")
}

/// [`remove`] going ahead with what `offer` said it comes to.
pub(crate) fn remove_on(name: &str, offer: &str) -> String {
    about("remove", name, &format!(" --offer {offer}"))
}

/// `command` of lemonfiber's about `name` with `options`, which go first where the name would
/// be read as one of them.
fn about(command: &str, name: &str, options: &str) -> String {
    let word = crate::shell::typed(name, HOST_OS);
    if name.starts_with('-') {
        return format!("lemonfiber {command}{options} -- {word}");
    }
    format!("lemonfiber {command} {word}{options}")
}

#[cfg(test)]
mod tests;
