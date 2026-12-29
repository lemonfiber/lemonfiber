//! What an act left behind it: each step that did not follow what it did.

use serde::{Deserialize, Serialize};

use crate::error::Remedy;

/// A step that did not follow what an act did, which stands whether or not the act itself held.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Unsettled {
    /// The step, by what it holds in step with the act.
    pub step: String,
    /// Why it did not come through.
    pub why: String,
    /// What to do about it.
    pub remedy: Remedy,
}
