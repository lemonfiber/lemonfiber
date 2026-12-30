//! Why the operator's own server cannot be left, or the one lemonfiber runs does not take its
//! place again yet.

use super::{cut, LONGEST_SAID, UNCHANGED};
use crate::error::codes::connect;
use crate::error::{Problem, Remedy};

/// The refusal to leave the server called `name` while it does not answer, `made` being what
/// lemonfiber made there.
pub(crate) fn not_answering_to_leave(name: &str, made: &[String]) -> Problem {
    Problem::new(
        connect::NOT_ANSWERING_TO_LEAVE,
        format!("{name} does not answer, so nothing can be taken out of it now"),
        format!(
            "lemonfiber made these there: {}. {UNCHANGED}",
            made.join(", ")
        ),
        Remedy::new("Do this again once the server answers"),
    )
    .or_try(
        Remedy::new("Or forget the connection, and remove those there yourself")
            .with_detail("lemonfiber media-server disconnect --forget"),
    )
}

/// The refusal to leave while the request service, called `name`, knows the people of the
/// server that is left and cannot start over.
pub(crate) fn requests_would_stay(name: &str) -> Problem {
    Problem::new(
        connect::REQUESTS_IN_USE,
        format!("{name} knows the people of your own server, and cannot start over"),
        format!("Nobody could sign in to it once your server is left. {UNCHANGED}"),
        Remedy::new(
            "Remove it, or have another request service take its place, then do this again",
        )
        .with_detail("lemonfiber wiring"),
    )
}

/// What puts the server lemonfiber runs back where it could not be at once.
pub(crate) fn wired_again() -> Remedy {
    Remedy::new("Then wire the stack, which puts the media server lemonfiber runs back")
        .with_detail("lemonfiber seed")
}

/// The refusal while the server lemonfiber runs, called `name`, does not answer in the place of
/// the one that was left.
pub(crate) fn not_back(name: &str) -> Problem {
    Problem::new(
        connect::NOT_STANDING,
        format!("your own server is left, and {name}, which lemonfiber runs, does not answer yet"),
        "Nothing that belongs to it was handed on yet. What is left to do is done the next time \
         the stack is wired.",
        Remedy::new("Wait for it to finish starting, then wire the stack")
            .with_detail("lemonfiber seed"),
    )
}
