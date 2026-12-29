//! A service whose data stands in the way of an act, and how to go on.

use serde::{Deserialize, Serialize};

/// A service that would start on data of a version it does not take, and what to do about
/// it: with that data, or without it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct InTheWay {
    /// The plugin that brings it.
    pub plugin: String,
    /// The service.
    pub service: String,
    /// What it is called in front of an operator.
    pub name: String,
    /// The version that wrote its data, where one is found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found: Option<String>,
    /// Why no one version is found, where none is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unknown: Option<String>,
    /// The oldest version whose data it takes.
    pub oldest: String,
    /// The whole path of the directory its data is in.
    pub directory: String,
    /// How to go on with its data; nothing where lemonfiber ran the service that wrote it,
    /// since this version cannot take that data over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keeping: Option<String>,
    /// What starting without its data loses.
    pub lost: String,
    /// What starting without its data leaves alone.
    pub kept: String,
    /// What to run, in turn, to start without its data.
    pub steps: Vec<Going>,
}

/// One step of going on without the data in the way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Going {
    /// What it does.
    pub said: String,
    /// The command that does it, word by word.
    pub command: Vec<String>,
    /// What it moves, for a machine whose shell moves a directory another way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moves: Option<Moving>,
}

/// A directory moved out of the way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Moving {
    /// Where it is.
    pub from: String,
    /// Where it goes, a name that is not there yet.
    pub to: String,
}
