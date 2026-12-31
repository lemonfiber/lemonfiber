//! The one request that tells whether the value entered for a secret is accepted.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::within::PLACE;

/// How a secret the operator enters is tried before it is kept.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(untagged)]
#[schemars(rename = "SecretTried")]
pub enum Tried {
    /// By a request of its own.
    Asked(Request),
    /// By the request another secret of the same service declares.
    With(Together),
}

/// The secret whose request this one is part of.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "SecretTriedWith")]
pub struct Together {
    /// The id of that secret, of the same service.
    pub with: String,
}

/// A request whose status tells whether what it presents is accepted: a `POST` where it
/// sends `json`, and a `GET` otherwise.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "SecretTriedRequest")]
pub struct Request {
    /// The one address asked, over `https`, at a DNS name.
    pub url: String,
    /// Each header it sends, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, Presented>,
    /// The object it sends as `application/json`, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub json: Option<BTreeMap<String, Presented>>,
    /// The statuses that say the value is accepted.
    pub taken: Vec<u16>,
    /// The statuses that say it is refused.
    pub refused: Vec<u16>,
}

/// One value a request presents.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(untagged)]
#[schemars(rename = "SecretTriedValue")]
pub enum Presented {
    /// Written exactly as declared.
    Text(String),
    /// A declared secret.
    Secret(PresentedSecret),
}

/// A declared secret, as a request presents it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "SecretTriedSecret")]
pub struct PresentedSecret {
    /// The declared secret's id.
    pub secret: String,
    /// The text the secret stands in, at the one `{secret}`, where it is not sent alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within: Option<String>,
}

impl PresentedSecret {
    /// `value` as the request sends it: alone, or exactly as it is at the `{secret}` of
    /// [`Self::within`].
    #[must_use]
    pub fn written(&self, value: &str) -> String {
        self.within.as_deref().map_or_else(
            || value.to_owned(),
            |within| within.replacen(PLACE, value, 1),
        )
    }
}

impl Request {
    /// Every value it presents, in its headers and then in what it sends.
    pub fn presented(&self) -> impl Iterator<Item = &Presented> {
        self.headers
            .values()
            .chain(self.json.iter().flat_map(BTreeMap::values))
    }

    /// The id of each secret it presents, each once, in order.
    #[must_use]
    pub fn secrets(&self) -> BTreeSet<&str> {
        self.presented()
            .filter_map(|one| match one {
                Presented::Secret(of) => Some(of.secret.as_str()),
                Presented::Text(_) => None,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
