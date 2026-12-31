//! What an act that held left behind it: each step that follows it and did not come through.

use serde::Serialize;

use crate::error::{Reason, Remedy};

/// A step that follows an act and did not come through, while the act itself held.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Unsettled {
    /// The step, by what it holds in step with the act.
    pub step: String,
    /// Why it did not come through.
    pub why: Reason,
    /// What to do about it.
    pub remedy: Remedy,
    /// Whether what somebody changed by hand was left as they made it, which fails nothing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kept: bool,
}

/// Whether any of `steps` is a failure: one that did not come through and was not left as
/// somebody made it.
#[must_use]
pub fn failing(steps: &[Unsettled]) -> bool {
    steps.iter().any(|one| !one.kept)
}
