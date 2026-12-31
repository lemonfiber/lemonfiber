//! How a call crosses: what is asked, what is answered, and a refusal.
//!
//! A refusal is a problem document whose `type` is one the contract declares, so the core
//! turns it into its own answer by that word alone and never by reading the prose an
//! adapter wrote beside it. Six types are the six ways a port already fails
//! ([`Failure`]), plus three that only a contract can: a call nobody declared, one whose body
//! did not read, and an operation added after the adapter was built.

use std::any::Any;

use lemonfiber_ports::service::{Closed, Failure};
use serde::{Deserialize, Serialize};

pub use lemonfiber_ports::http::{JSON, PROBLEM};

/// The header a request the core makes for an act of the operator's carries, with
/// [`OPERATORS`]. An adapter needs it for nothing, and answers as it would without it but for
/// presenting an account its upstream refused once more.
pub const ACT: &str = "lemonfiber-act";

/// What [`ACT`] holds.
pub const OPERATORS: &str = "operator";

/// Why an adapter refused a call, as the contract declares it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// The upstream did not answer.
    Unavailable,
    /// The upstream refused the credential the adapter holds for it.
    Unauthorised,
    /// The upstream answered that the account asked about, or the one the adapter signs in with,
    /// is locked or switched off. Answered by a filler of `identity.source` alone, and never
    /// where the upstream refused the password.
    Closed,
    /// The upstream answered in a way the adapter did not expect.
    Refused,
    /// The upstream speaks a release the adapter does not support, or cannot perform the
    /// operation at all; the operation is then not offered.
    Unsupported,
    /// The adapter speaks the major and does not know the operation, which was added after it
    /// was built; the operation is then not offered until its plugin is updated.
    NotKnown,
    /// The capability or major is not one this adapter speaks.
    UnknownOperation,
    /// What was asked did not read as the operation's request.
    NotAsked,
    /// What was asked read as the operation's request, and is one the operation never
    /// does, as a challenge solver refuses a page inside the household.
    Disallowed,
}

impl Kind {
    /// The status a refusal of this kind is answered with.
    #[must_use]
    pub const fn status(self) -> u16 {
        match self {
            Self::Unavailable => 503,
            Self::Unauthorised | Self::Closed => 502,
            Self::Refused | Self::Unsupported | Self::NotKnown => 500,
            Self::UnknownOperation => 404,
            Self::NotAsked | Self::Disallowed => 400,
        }
    }
}

/// A refusal, as a problem document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Refusal {
    /// Which refusal it is.
    #[serde(rename = "type")]
    pub kind: Kind,
    /// What the adapter said, for a person reading a log. Never decided on.
    pub detail: String,
    /// Whether the adapter answered it from memory, without asking its upstream: given with
    /// `unauthorised`, and with nothing else.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub remembered: bool,
    /// Whether every word of `detail`, and of what opens a closed account, is the adapter's own and none its upstream's: given by an
    /// operation a secret crosses in, whose words are left out without it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own_words: bool,
    /// What closed the account and what opens it: given with `closed`, and with nothing else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<Closed>,
}

/// What stands in place of what an upstream said of an operation a secret crosses in.
pub const UNREPEATED: &str =
    "why is left out, since what it answered may name the secret it was handed";

impl Refusal {
    /// A refusal of `kind`, with `detail` for a person.
    #[must_use]
    pub fn new(kind: Kind, detail: impl Into<String>) -> Self {
        Self {
            kind,
            detail: detail.into(),
            remembered: false,
            own_words: false,
            closed: None,
        }
    }

    /// The same refusal, every word of it the adapter's own.
    #[must_use]
    pub fn in_its_own_words(self) -> Self {
        Self {
            own_words: true,
            ..self
        }
    }

    /// The same refusal of `operation` without what it said, which an upstream may have said. One
    /// of an operation the adapter does not know came to no upstream, and says that instead.
    #[must_use]
    pub fn without_its_words(self, operation: &str) -> Self {
        let detail = match self.kind {
            Kind::NotKnown => Self::not_known(operation).detail,
            Kind::UnknownOperation => Self::unknown_operation(operation).detail,
            _ => UNREPEATED.to_owned(),
        };
        Self {
            detail,
            closed: self.closed.map(Closed::without_its_words),
            ..self
        }
    }

    /// Whether it is one the contract declares: `remembered` stands with `unauthorised` alone, and
    /// what closed an account with `closed` alone.
    #[must_use]
    pub fn is_declared(&self) -> bool {
        (!self.remembered || self.kind == Kind::Unauthorised)
            && (self.closed.is_none() || self.kind == Kind::Closed)
    }

    /// The refusal for an operation of a capability or major the adapter does not speak.
    #[must_use]
    pub fn unknown_operation(operation: &str) -> Self {
        Self::new(
            Kind::UnknownOperation,
            format!("{operation} is not an operation this adapter serves"),
        )
    }

    /// The refusal for an operation of a major the adapter speaks that it does not know:
    /// one added to the major after the adapter was built.
    #[must_use]
    pub fn not_known(operation: &str) -> Self {
        Self::new(
            Kind::NotKnown,
            format!("{operation} is not an operation this adapter knows"),
        )
    }

    /// The failure the core reads this refusal as, for the service `service`.
    #[must_use]
    pub fn failure(&self, service: &str) -> Failure {
        let service = service.to_owned();
        let detail = self.detail.clone();
        match self.kind {
            Kind::Unavailable => Failure::Unavailable { service },
            Kind::Unauthorised if self.remembered => Failure::Remembered { service },
            Kind::Unauthorised => Failure::Unauthorised { service },
            Kind::Unsupported => Failure::Unsupported {
                service,
                detail,
                behind: None,
            },
            Kind::NotKnown => Failure::Unsupported {
                behind: Some(service.clone()),
                service,
                detail,
            },
            Kind::Disallowed => Failure::Disallowed { service, detail },
            Kind::Closed => match self.closed.clone() {
                Some(closed) => Failure::Closed { service, closed },
                None => Failure::Refused { service, detail },
            },
            Kind::Refused | Kind::UnknownOperation | Kind::NotAsked => {
                Failure::Refused { service, detail }
            }
        }
    }
}

impl From<&Failure> for Refusal {
    fn from(failure: &Failure) -> Self {
        match failure {
            Failure::Unavailable { service } => {
                Self::new(Kind::Unavailable, format!("{service} is not answering"))
            }
            Failure::Unauthorised { service } => Self::new(
                Kind::Unauthorised,
                format!("{service} rejected the credential"),
            ),
            Failure::Remembered { .. } => Self {
                remembered: true,
                ..Self::new(Kind::Unauthorised, failure.to_string())
            },
            Failure::Closed { closed, .. } => Self {
                closed: Some(closed.clone()),
                ..Self::new(Kind::Closed, failure.to_string())
            },
            Failure::Refused { detail, .. } => Self::new(Kind::Refused, detail.clone()),
            Failure::Unsupported { detail, .. } => Self::new(Kind::Unsupported, detail.clone()),
            Failure::Disallowed { detail, .. } => Self::new(Kind::Disallowed, detail.clone()),
        }
    }
}

/// What a call asked, read from its body.
///
/// # Errors
///
/// [`Kind::NotAsked`] where the body does not read as `A`.
pub fn asked<A: serde::de::DeserializeOwned>(body: &[u8]) -> Result<A, Refusal> {
    serde_json::from_slice(body).map_err(|why| Refusal::new(Kind::NotAsked, why.to_string()))
}

/// The status an adapter answers an operation with that applied what it was asked and is
/// in force only once the upstream restarts.
pub const RESET: u16 = 205;

/// What an adapter answers a call it served with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// This JSON, at `200`.
    Json(Vec<u8>),
    /// Applied, and in force once the upstream restarts: [`RESET`], with nothing to say.
    Reset,
}

/// What a port answered, as what an adapter sends back.
///
/// # Errors
///
/// The refusal a failure crosses as.
pub fn answered<R: Serialize + 'static>(answer: Result<R, Failure>) -> Result<Answer, Refusal> {
    let answer = answer.map_err(|failure| Refusal::from(&failure))?;
    if lemonfiber_ports::service::on_restart(&answer as &dyn Any) {
        return Ok(Answer::Reset);
    }
    serde_json::to_vec(&answer)
        .map(Answer::Json)
        .map_err(|why| Refusal::new(Kind::Refused, why.to_string()))
}

#[cfg(test)]
mod tests;
