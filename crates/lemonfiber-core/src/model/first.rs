//! What the first start of a service the stack held back, or one owed a proof, came to.

use serde::Serialize;

/// A part a first start could not claim, stopped again unless `unstopped` names it still
/// running.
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

/// A part lemonfiber's record says it holds that a start could not check, left running:
/// its adapter could not be asked, did not answer, or did not say for certain who holds it
/// within the start's patience.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Unchecked {
    /// The service left running.
    pub service: String,
    /// The service speaking `owner.claim` in front of it, which was asked who holds it.
    pub adapter: String,
    /// Why who holds it could not be checked.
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
    /// Each part it opened to the household, now that lemonfiber holds it, or closed to it,
    /// as nobody owns it any more.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opened: Vec<crate::seed::Wiring>,
    /// Each running part the household reaches that belongs to whoever comes to it first and
    /// that lemonfiber does not hold for certain once the start is done.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unowned: Vec<crate::model::Unowned>,
    /// Each part it could not claim, stopped again unless `unstopped` names it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unclaimed: Vec<Unclaimed>,
    /// Each part lemonfiber's record says it holds whose holder it could not check, left
    /// running.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unchecked: Vec<Unchecked>,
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
    /// Each claim it asked and each part it opened or closed to the household.
    #[must_use]
    pub fn said(&self) -> Vec<crate::seed::Wiring> {
        self.claimed.iter().chain(&self.opened).cloned().collect()
    }

    /// Whether a part it could not claim is still running, its stop having failed.
    #[must_use]
    pub fn left_unclaimed(&self) -> bool {
        self.unclaimed
            .iter()
            .any(|part| self.unstopped.iter().any(|one| one.service == part.service))
    }
}
