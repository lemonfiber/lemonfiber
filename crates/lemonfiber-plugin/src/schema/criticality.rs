//! How much a plugin's service costs when it is absent.

use serde::Deserialize;

/// How much a plugin's service costs when it is absent.
///
/// `critical` means *its failure has consequences outside the machine*, which is the
/// egress guard's alone: a service declares it only with `shape = "egress-guard"`, and
/// one that declares it without is refused naming the shape and the four it may declare.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "PluginCriticality")]
pub enum Criticality {
    /// Its failure has consequences outside the machine.
    Critical,
    /// The form does not work without it.
    Core,
    /// The form works, badly.
    Important,
    /// Makes things better.
    Enhancing,
    /// Nice to have.
    Optional,
}

impl Criticality {
    /// The criticalities a service may declare without the egress guard's shape.
    pub const UNSHAPED: [Self; 4] = [Self::Core, Self::Important, Self::Enhancing, Self::Optional];

    /// The name a manifest gives it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Critical => "critical",
            Self::Core => "core",
            Self::Important => "important",
            Self::Enhancing => "enhancing",
            Self::Optional => "optional",
        }
    }
}
