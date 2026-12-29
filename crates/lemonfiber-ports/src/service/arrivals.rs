//! What a request service switched on so it learns that what was asked for has arrived.

/// What a request service follows of what arrives, as one call left it.
#[derive(
    Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Arrivals {
    /// Each curator and library this call switched on, by the name the operator knows it by.
    pub on: Vec<String>,
    /// Each curator and library that stays off, and why.
    pub left: Vec<LeftOff>,
    /// Anything else switched on to put the service right, each named again until it is heard.
    pub besides: Vec<String>,
}

/// A curator or library a request service does not follow, and why.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct LeftOff {
    /// The name the operator knows it by.
    pub name: String,
    /// Why it stays off.
    pub why: String,
}
