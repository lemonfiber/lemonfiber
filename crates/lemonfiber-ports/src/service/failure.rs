//! Why a service would not answer, and what that means for the operator.
//!
//! Six causes told apart because their remedies differ — a wrong key, an account that is locked
//! or switched off, a service that is not up, one that refused, one speaking a version this
//! build does not, and one refusing what was asked because what was asked is one it never does.

mod closed;

pub use closed::{Closed, ClosedBy};

/// What an operator types to be offered the repairs.
///
/// Named once. It appears in the remedy of every finding that offers a repair and in a
/// report that offered something and did nothing, and a renamed flag that only one of the
/// two learned about would send somebody to a command that does not exist.
pub const ASK_FOR_REPAIRS: &str = "lemonfiber doctor --fix";

use super::{Diagnose, Problem, Remedy};
use lemonfiber_error::codes::seed::{
    SERVICE_BEHIND, SERVICE_CLOSED, SERVICE_DISALLOWED, SERVICE_REFUSED, SERVICE_UNAUTHORISED,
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
    /// The service refused the credential earlier and was not asked again: the adapter in front
    /// of it answered from memory, since a service shuts out whoever presents a wrong one too
    /// often. It is a refused credential as [`Self::Unauthorised`] is, and never no answer.
    #[error("{service} refused the credential earlier and was not asked again")]
    Remembered {
        /// The service that refused it.
        service: String,
    },
    /// The service answered that the account signed in with is locked or switched off, which
    /// says nothing of the password.
    #[error("the account at {service} {}", .closed.by.said())]
    Closed {
        /// The service that answered.
        service: String,
        /// What closed the account, until when, and what opens it.
        closed: Closed,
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
        /// The plugin whose update may bring it, where what was asked was added after the
        /// installed one was built or after the minor it declares; none where the service is
        /// not known to do it in any release.
        behind: Option<String>,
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
}

/// What an operation answers that its adapter states it refuses whatever is asked. The
/// adapter kit answers such an operation itself, with why, and never asks for this.
const WITHHELD: &str = "the adapter states that it does not offer this";

/// What is said where a credential refused earlier was not presented again, after the
/// service's name.
pub const NOT_ASKED_AGAIN: &str =
    "refused the credential earlier and was not asked again, since a service shuts out whoever \
     presents a wrong one too often. Enter the one it takes";

impl Failure {
    /// Whether the service refused the credential, just now or earlier.
    #[must_use]
    pub const fn is_unauthorised(&self) -> bool {
        matches!(self, Self::Unauthorised { .. } | Self::Remembered { .. })
    }

    /// The body of an operation an adapter states it refuses whatever is asked.
    #[must_use]
    pub fn withheld() -> Self {
        Self::Unsupported {
            service: String::new(),
            detail: WITHHELD.to_owned(),
            behind: None,
        }
    }
}

/// What is said of the installed `plugin` where it was made before what is asked of it.
#[must_use]
pub fn not_yet(plugin: &str) -> String {
    format!("the installed {plugin} does not do this yet")
}

/// What brings the installed `plugin` to what is asked of it.
#[must_use]
pub fn updating(plugin: &str) -> Remedy {
    Remedy::new(format!("Update {plugin}, then try again"))
        .with_detail(format!("lemonfiber plugin update {plugin}"))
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
                Remedy::new("Have lemonfiber check the credentials it holds: it names the one that is refused, and what gives one that works")
                    .with_detail("lemonfiber doctor"),
            ),
            Self::Remembered { service } => Problem::new(
                SERVICE_UNAUTHORISED,
                format!("{service} refused the credential earlier and was not asked again"),
                "A service shuts out whoever presents a wrong credential too often, so one it refused is not presented to it again by itself. Whether it would take it now is not known.",
                Remedy::new("Have lemonfiber check the credentials it holds: it names the one that is refused, and what gives one that works")
                    .with_detail("lemonfiber doctor"),
            ),
            Self::Closed { service, closed } => Problem::new(
                SERVICE_CLOSED,
                format!("the account at {service} {}", closed.by.said()),
                closed.meaning(),
                closed.opening(service),
            ),
            Self::Refused { service, detail } => Problem::unknown(
                SERVICE_REFUSED,
                format!("{service} answered in a way lemonfiber did not expect"),
                "This is not a failure lemonfiber recognises, so it will not guess at what would fix it.",
            )
            .with_detail(detail.clone()),
            Self::Unsupported {
                detail,
                behind: Some(plugin),
                ..
            } => Problem::new(
                SERVICE_BEHIND,
                format!("{}, so nothing was changed", not_yet(plugin)),
                "The plugin was installed before it could do what was asked.",
                updating(plugin),
            )
            .with_detail(detail.clone()),
            Self::Unsupported {
                service,
                detail,
                behind: None,
            } => Problem::new(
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
        }
    }
}
