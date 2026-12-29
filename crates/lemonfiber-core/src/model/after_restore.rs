//! What a restore leaves to the first start after it, and what that start came to.

use serde::Serialize;

/// What a start did of what the last restore owes, and what is still owed after it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct AfterRestore {
    /// Whom this start kept out of the household's accounts the restore brought back, or why it
    /// could not, where that was still to be done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub household: Option<crate::model::HouseholdRestored>,
    /// Each connection between the services that was made again.
    pub reconciled: Vec<String>,
    /// Each connection that could not be made, with why.
    pub unmade: Vec<Unmade>,
    /// Each credential the backup held for what runs now, and whether it works.
    pub credentials: Vec<RestoredCredential>,
    /// Why the connections were not made or the credentials not checked at all, where they were
    /// not.
    pub undone: Vec<String>,
    /// What is still to be done, service by service.
    pub owed: Vec<OwedAfterRestore>,
}

impl AfterRestore {
    /// What a start that did `after` came to where it kept `household` out first.
    pub(crate) fn telling(
        after: Option<Self>,
        household: Option<crate::model::HouseholdRestored>,
    ) -> Option<Self> {
        let Some(household) = household else {
            return after;
        };
        Some(Self {
            household: Some(household),
            ..after.unwrap_or_default()
        })
    }
}

/// A connection between two services a start after a restore could not make.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Unmade {
    /// The connection, such as `SABnzbd into Sonarr`.
    pub connection: String,
    /// Why it was not made.
    pub why: String,
}

/// A credential a restore put back, once it was tried.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct RestoredCredential {
    /// The credential, by what it is for.
    pub credential: String,
    /// The service it belongs to, or nothing where it is for something outside the stack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    /// Whether it works.
    pub state: CredentialState,
    /// What was observed, or why it is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// Whether a credential a restore put back works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "RestoredCredentialState")]
pub enum CredentialState {
    /// What it is for took it.
    Valid,
    /// What it is for answered and refused it.
    Refused,
    /// Nothing answered, so nobody can say.
    NotKnown,
}

/// What a restore still owes one service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct OwedAfterRestore {
    /// The service, by its id, or nothing for the credentials of what is outside the stack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    /// What it is called in front of an operator.
    pub name: String,
    /// Whether its connections with the others are still to be made again.
    pub wiring: bool,
    /// Whether the credentials the backup held for it are still to be checked.
    pub credentials: bool,
}

impl OwedAfterRestore {
    /// What is still to be done for it, in words.
    #[must_use]
    pub fn said(&self) -> String {
        let what = match (self.wiring, self.credentials) {
            (true, true) => "its connections and its credentials",
            (true, false) => "its connections",
            _ => "its credentials",
        };
        format!("{}: {what}", self.name)
    }
}

/// The command that makes the connections of what runs.
pub(crate) const WIRES_AGAIN: &str = "lemonfiber seed";

#[cfg(test)]
mod tests;
