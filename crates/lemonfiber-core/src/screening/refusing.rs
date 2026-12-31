//! The refusals the screening surface answers with, each under its code with the
//! registry's meaning and remedy.

use crate::error::codes::play::{NOBODY_NAMED, NOBODY_WATCHES_NOW, NOT_AN_ITEM, SERVER_SILENT};
use crate::error::codes::seed::SERVICE_LEFT_TO_OPERATOR;
use crate::error::{Code, Diagnose as _, Problem, Remedy, State};
use crate::ports::service::Failure;

/// A refusal under `code`, with the registry's meaning and remedy.
pub(super) fn refused(code: Code, summary: &str) -> Box<Problem> {
    Box::new(Problem::declared(code, summary).in_state(State::Guided))
}

/// The refusal for an id that names nothing the server could hold.
pub(super) fn not_an_item() -> Box<Problem> {
    refused(NOT_AN_ITEM, "That is not a title the household could hold")
}

/// The refusal for nobody named.
pub(super) fn nobody() -> Box<Problem> {
    refused(NOBODY_NAMED, "Nobody was named")
}

/// The refusal of a member while another media server takes the place of the one before it.
#[must_use]
pub fn changing() -> Box<Problem> {
    refused(
        NOBODY_WATCHES_NOW,
        "Nobody can watch until the media server is changed",
    )
}

/// The refusal for a server that did not answer.
pub(super) fn unanswered() -> Box<Problem> {
    refused(SERVER_SILENT, "The media server did not answer")
}

/// The refusal for a server whose answer was `failure`, carrying what it said for the
/// operator. What is left to whoever it is of is said as that, since nothing was asked.
pub(super) fn failed(failure: &Failure) -> Box<Problem> {
    Box::new(match failure {
        Failure::LeftToOperator { .. } => failure.problem(),
        _ => (*unanswered()).with_detail(failure.to_string()),
    })
}

/// The refusal of a session on somebody's account, or of writing on it as them, for `why`.
pub(super) fn not_as_them(why: &str) -> Box<Problem> {
    let refused = Problem::new(
        SERVICE_LEFT_TO_OPERATOR,
        "Nobody but this person can use their account",
        "They had it on that media server before lemonfiber. Nothing was opened or changed there.",
        Remedy::new("Have them sign in themselves, with the password they have there"),
    );
    Box::new(refused.with_detail(why))
}
