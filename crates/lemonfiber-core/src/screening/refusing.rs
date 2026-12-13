//! The refusals the screening surface answers with, each under its code with the
//! registry's meaning and remedy.

use crate::error::codes::play::{NOBODY_NAMED, NOT_AN_ITEM, SERVER_SILENT};
use crate::error::{Code, Problem, Remedy, State};
use crate::ports::service::Failure;

/// A refusal under `code`, with the registry's meaning and remedy.
pub(super) fn refused(code: Code, summary: &str) -> Box<Problem> {
    let declared = code.declaration();
    Box::new(
        Problem::new(
            code,
            summary,
            declared.map_or("", |declared| declared.meaning()),
            Remedy::new(declared.map_or("", |declared| declared.remedy())),
        )
        .in_state(State::Guided),
    )
}

/// The refusal for an id that names nothing the server could hold.
pub(super) fn not_an_item() -> Box<Problem> {
    refused(NOT_AN_ITEM, "That is not a title the household could hold")
}

/// The refusal for nobody named.
pub(super) fn nobody() -> Box<Problem> {
    refused(NOBODY_NAMED, "Nobody was named")
}

/// The refusal for a server that did not answer.
pub(super) fn unanswered() -> Box<Problem> {
    refused(SERVER_SILENT, "The media server did not answer")
}

/// The refusal for a server whose answer was `failure`, carrying what it said for the
/// operator.
pub(super) fn failed(failure: &Failure) -> Box<Problem> {
    Box::new((*unanswered()).with_detail(failure.to_string()))
}
