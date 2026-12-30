//! The reason an operator gives for a choice, and which one can be recorded beside it.

use crate::error::codes::wire::UNREASONABLE;
use crate::error::{Problem, Remedy};

/// The reason given for a choice, where one was given and it can be recorded.
///
/// # Errors
///
/// Returns the [`Problem`] for a reason that cannot be recorded.
pub(super) fn reasoned(filling: &crate::app::Filling) -> Result<Option<&str>, Box<Problem>> {
    let reason = filling.reason.as_deref().filter(|said| !said.is_empty());
    reason.map(reasonable).transpose()?;
    Ok(reason)
}

/// A reason that can be recorded beside a choice: one line of printable text, and no
/// longer than a reason may be.
///
/// A control character is refused with the line breaks, because the reason is printed
/// back to a terminal, and one that carried an escape sequence would be rewriting the
/// screen it is shown on.
fn reasonable(said: &str) -> Result<(), Box<Problem>> {
    let long = said.chars().count() > crate::wiring::REASON_MOST;
    if long || said.chars().any(char::is_control) {
        return Err(Box::new(unreasonable(long)));
    }
    Ok(())
}

/// A reason that cannot be recorded beside a choice.
fn unreasonable(long: bool) -> Problem {
    let why = if long {
        format!(
            "A reason is read on one line beside the choice it explains, and may be at most \
             {} characters.",
            crate::wiring::REASON_MOST
        )
    } else {
        "A reason is read on one line beside the choice it explains, so it may hold no \
         line break or other control character."
            .to_owned()
    };
    Problem::new(
        UNREASONABLE,
        "That reason cannot be recorded with the choice",
        format!("{why} Nothing was changed."),
        Remedy::new("Say why in one shorter line, or make the choice with no reason"),
    )
}
