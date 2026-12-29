//! What a service asks of data that is already there when it starts.

use serde::{Deserialize, Serialize};

/// What a service asks of data that is already there.
///
/// A service that converts what an earlier version of it wrote, one way, says here which
/// version it takes data from. Older data is refused before anything opens it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ServiceData")]
pub struct Data {
    /// The oldest version whose data it takes, read as an image tag is.
    pub from: String,
    /// Where one that runs says its version, without signing in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<Asked>,
}

/// Where a service that runs says its version.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ServiceDataAsked")]
pub struct Asked {
    /// The path on the service's own port that answers it as JSON.
    pub path: String,
    /// The field at the top of that answer that holds it.
    pub field: String,
}
