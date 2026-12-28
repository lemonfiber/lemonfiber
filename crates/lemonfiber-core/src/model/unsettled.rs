//! What an act that held left behind it: each step that follows it and did not come through.

use serde::{Deserialize, Serialize};

use crate::error::Remedy;

/// A step that follows an act and did not come through, while the act itself held.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Unsettled {
    /// The step, by what it holds in step with the act.
    pub step: String,
    /// Why it did not come through.
    pub why: String,
    /// What to do about it.
    pub remedy: Remedy,
}
