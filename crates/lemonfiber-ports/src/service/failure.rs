//! Why a service would not answer, and what that means for the operator.
//!
//! Six causes told apart because their remedies differ — a wrong key, a service that is
//! not up, one that refused, one speaking a version this build does not, one refusing
//! what was asked because what was asked is one it never does, and one lemonfiber does not
//! ask because the service is the operator's own.

/// What an operator types to be offered the repairs.
///
/// Named once. It appears in a finding's remedy, in a report that offered something and did
/// nothing, and in the problem raised when a service's credential no longer works — and a
/// renamed flag that only two of the three learned about would send somebody to a command
/// that does not exist.
///
/// Here rather than beside the repairing model, because this is the lowest place that needs
/// it: a port telling an operator what to type must not have to reach up into the layer that
/// acts on what they type.
pub const ASK_FOR_REPAIRS: &str = "lemonfiber doctor --fix";

use super::{Diagnose, Problem, Remedy, State};
use lemonfiber_error::codes::seed::{
    SERVICE_DISALLOWED, SERVICE_LEFT_TO_OPERATOR, SERVICE_REFUSED, SERVICE_UNAUTHORISED,
    SERVICE_UNAVAILABLE, SERVICE_UNSUPPORTED,
};
use thiserror::Error;

/// A service refused, or could not be reached.
#[derive(Debug, Error)]
pub enum Failure {
    /// The service is not answering yet.
    #[error("{service} is not answering")]
    Unavailable {
        /// The service that was asked.
        service: String,
    },
    /// The service answered, and refused the credential.
    #[error("{service} rejected the credential")]
    Unauthorised {
        /// The service that refused.
        service: String,
    },
    /// The service answered with something unexpected.
    #[error("{service} answered unexpectedly: {detail}")]
    Refused {
        /// The service that answered.
        service: String,
        /// The service's own words.
        detail: String,
    },
    /// The service answered that it does not offer what was asked: it speaks a release
    /// lemonfiber does not, or cannot perform the operation at all. What was asked is
    /// treated as not offered, and nothing is written to it.
    #[error("{service} does not offer this: {detail}")]
    Unsupported {
        /// The service that answered.
        service: String,
        /// Which version is missing, in lemonfiber's words.
        detail: String,
    },
    /// The service refused what was asked because the operation never does what was
    /// asked, as a challenge solver refuses a page inside the household. Nothing failed on
    /// its side, and asking again is refused the same way.
    #[error("{service} refused what was asked: {detail}")]
    Disallowed {
        /// The service that refused.
        service: String,
        /// Why, in the service's words.
        detail: String,
    },
    /// lemonfiber did not ask: the service is one it does not run, and what was to be
    /// asked is left to whoever runs it. Nothing was sent.
    #[error("{service} is left to you: {detail}")]
    LeftToOperator {
        /// The service that was not asked.
        service: String,
        /// What is left to the operator, in lemonfiber's words.
        detail: String,
    },
}

impl Diagnose for Failure {
    fn problem(&self) -> Problem {
        match self {
            Self::Unavailable { service } => Problem::new(
                SERVICE_UNAVAILABLE,
                format!("{service} was not ready, so it was skipped"),
                "Wiring is resumable. Nothing was changed for this service, and running seed again picks it up once it is answering.",
                Remedy::new("Wait for it to finish starting, then run seed again")
                    .with_detail("lemonfiber seed"),
            ),
            Self::Unauthorised { service } => Problem::new(
                SERVICE_UNAUTHORISED,
                format!("{service} rejected the credential"),
                "The credential lemonfiber holds no longer matches the one the service expects, usually because it was changed in the service's own interface.",
                Remedy::new("Re-read the service's credential").with_detail(ASK_FOR_REPAIRS),
            )
            .in_state(State::Remediable),
            Self::Refused { service, detail } => Problem::unknown(
                SERVICE_REFUSED,
                format!("{service} answered in a way lemonfiber did not expect"),
                "This is not a failure lemonfiber recognises, so it will not guess at what would fix it.",
            )
            .with_detail(detail.clone()),
            Self::Unsupported { service, detail } => Problem::new(
                SERVICE_UNSUPPORTED,
                format!("{service} does not offer this"),
                "The service answered that it does not offer what was asked: it speaks a release lemonfiber does not, or cannot do this at all. Nothing was changed for it.",
                Remedy::new("Where the service's release is the cause, match it to the version lemonfiber supports or update lemonfiber, then run seed again")
                    .with_detail("lemonfiber seed"),
            )
            .with_detail(detail.clone()),
            Self::Disallowed { service, detail } => Problem::new(
                SERVICE_DISALLOWED,
                format!("{service} refused what was asked"),
                "The service answered that what was asked is something it never does, so asking again would be refused the same way. Nothing failed on its side.",
                Remedy::new("Ask it for something it does"),
            )
            .with_detail(detail.clone()),
            Self::LeftToOperator { service, detail } => Problem::new(
                SERVICE_LEFT_TO_OPERATOR,
                format!("{service} is left to you"),
                "lemonfiber does not run this server, so it leaves this to you. Nothing was sent to it.",
                Remedy::new("Change it in the server itself, if you want it changed"),
            )
            .with_detail(detail.clone()),
        }
    }
}
