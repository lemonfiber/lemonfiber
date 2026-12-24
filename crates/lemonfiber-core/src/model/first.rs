//! What the first start of a service the stack held back, or one owed a proof, came to.

use serde::Serialize;

/// A part a first start could not claim, stopped again with each service started with it
/// unless `unstopped` names it still running.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Unclaimed {
    /// The service nobody it trusts holds.
    pub service: String,
    /// The service speaking `owner.claim` in front of it, which was asked to claim it; none
    /// where what is installed or what is held back could not be read to find it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adapter: Option<String>,
    /// Why it is not lemonfiber's: open still, a claim that failed, an adapter that did not
    /// answer, or what would say so could not be read.
    pub why: String,
}

/// What a start that first started services held back, or owed a proof, came to: each
/// claim it asked, each part it could not claim, and each proof it asked. Empty where it
/// first started none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct FirstStart {
    /// Each claim it asked, as a seed reports one: a part somebody else holds reads as
    /// refused and was left running. On a rehearsal, each claim it would ask.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claimed: Vec<crate::seed::Wiring>,
    /// Each part it could not claim, stopped again with each service started with it unless
    /// `unstopped` names it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unclaimed: Vec<Unclaimed>,
    /// Each proof owed a service it started, with what asking it came to; on a rehearsal,
    /// each it would ask, with nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub proved: Vec<crate::plugin::Proving>,
    /// Every service it started that was stopped again because a proof owed it did not
    /// hold.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stopped: Vec<String>,
    /// Every service it started that a claim or a proof did not hold for and that could
    /// not be stopped again, each with why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unstopped: Vec<crate::model::Unstopped>,
    /// Why the proofs owed the services it started could not be asked, or what they came
    /// to could not be kept, where it could not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unasked: Option<String>,
}

impl FirstStart {
    /// Whether it first started nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}
