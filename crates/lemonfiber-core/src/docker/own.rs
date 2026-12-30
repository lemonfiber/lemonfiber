//! A server the operator runs themselves, as the service standing for it says it.

use serde::Serialize;

/// A media server the operator runs themselves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct OwnServer {
    /// The name its owner gave it.
    pub name: String,
    /// The address the household opens it at.
    pub address: String,
    /// Whether it answers.
    pub answers: bool,
    /// Each media folder of the stack, and whether it sees it.
    pub folders: Vec<crate::model::ConnectionFolder>,
}
