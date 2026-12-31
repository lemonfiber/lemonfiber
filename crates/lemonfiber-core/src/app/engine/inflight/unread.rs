//! A download client that did not say what it is downloading, and why it did not.

use crate::dashboard::Protocol;
use crate::ports::service::Failure;

/// Why a download client did not say what it is downloading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "UnreadBecause")]
pub enum Because {
    /// It was asked and did not answer.
    Silent,
    /// It answered, and what it answered does not say what it is downloading.
    Refused,
    /// Nothing here can ask it.
    Unasked,
}

impl Because {
    /// Each of them, in the order a sentence says them.
    const EVERY: [Self; 3] = [Self::Silent, Self::Refused, Self::Unasked];

    /// Why a client whose answer was `failure` did not say.
    pub(super) const fn of(failure: &Failure) -> Self {
        match failure {
            Failure::Unavailable { .. } => Self::Silent,
            Failure::Unauthorised { .. }
            | Failure::Remembered { .. }
            | Failure::Closed { .. }
            | Failure::Refused { .. }
            | Failure::Unsupported { .. }
            | Failure::Disallowed { .. } => Self::Refused,
        }
    }

    /// What a client did, as a sentence naming it goes on.
    const fn said(self) -> &'static str {
        match self {
            Self::Silent => "did not answer",
            Self::Refused => "answered without saying what it is downloading",
            Self::Unasked => "could not be asked",
        }
    }
}

/// A download client a stop would stop that did not say what it is downloading.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct Unread {
    /// The client, by the service it runs as.
    pub service: String,
    /// The kind of client it is.
    pub protocol: Protocol,
    /// Why it did not say.
    pub because: Because,
}

impl Unread {
    /// Each of `unread` with why it did not say, clients of one reason named together;
    /// nothing where it names none.
    #[must_use]
    pub fn why(unread: &[Self]) -> Option<String> {
        let said: Vec<String> = Because::EVERY
            .into_iter()
            .filter_map(|because| {
                let names: Vec<&str> = unread
                    .iter()
                    .filter(|one| one.because == because)
                    .map(|one| one.service.as_str())
                    .collect();
                (!names.is_empty()).then(|| format!("{} {}", names.join(", "), because.said()))
            })
            .collect();
        (!said.is_empty()).then(|| said.join("; "))
    }

    /// [`Self::why`], in a sentence that says it cannot be told whether anything is
    /// downloading there; nothing where `unread` names none.
    #[must_use]
    pub fn said(unread: &[Self]) -> Option<String> {
        Self::why(unread).map(|why| {
            format!("{why}, so it cannot be told whether anything is downloading there.")
        })
    }
}

#[cfg(test)]
mod tests;
