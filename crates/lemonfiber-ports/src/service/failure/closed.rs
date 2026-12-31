//! An account nobody gets in to for now, whichever password they have.

use serde::{Deserialize, Serialize};

use crate::service::Remedy;
use crate::Instant;

/// Why an account is closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ClosedBy {
    /// The service locked it after wrong passwords.
    Locked,
    /// Somebody switched it off.
    SwitchedOff,
    /// One of the two, and the service does not tell which.
    NotTold,
}

impl ClosedBy {
    /// What became of the account, as a sentence naming it goes on.
    #[must_use]
    pub const fn said(self) -> &'static str {
        match self {
            Self::Locked => "is locked after too many wrong passwords",
            Self::SwitchedOff => "was switched off",
            Self::NotTold => {
                "is locked after too many wrong passwords or was switched off, which it does not \
                 tell apart"
            }
        }
    }
}

/// An account that is closed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Closed {
    /// Why it is closed, where the service tells the two apart.
    pub by: ClosedBy,
    /// When it opens by itself, where the service gives an end; none where it does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<Instant>,
    /// What opens it, as an instruction to an operator: who does it, and where in that service.
    pub opens: String,
}

impl Closed {
    /// The same without what opens it, which the service may have said.
    #[must_use]
    pub fn without_its_words(self) -> Self {
        Self {
            opens: String::new(),
            ..self
        }
    }

    /// What it means for whoever asked.
    #[must_use]
    pub fn meaning(&self) -> String {
        let until = self.until.map_or_else(String::new, |until| {
            format!(" It opens by itself at {}.", until.said())
        });
        format!(
            "Nobody gets in to it now, whichever password they have, so this says nothing against \
             the password, and nothing was changed.{until}"
        )
    }

    /// What an operator does about it at `service`.
    #[must_use]
    pub fn opening(&self, service: &str) -> Remedy {
        if self.opens.is_empty() {
            Remedy::new(format!("Open the account again in {service} itself"))
        } else {
            Remedy::new(self.opens.clone())
        }
    }
}

#[cfg(test)]
mod tests;
