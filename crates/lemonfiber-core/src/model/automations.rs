//! The automations a stack runs beside its services, each with the one answer it gives
//! to whether it works.

use schemars::JsonSchema;
use serde::Serialize;

use super::Proof;

/// Each automation this stack runs, and none it does not.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, JsonSchema)]
pub struct AutomationsReport {
    /// Each automation, by its kind, its name and its proof.
    pub automations: Vec<Automation>,
}

/// One automation this stack runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Automation {
    /// What it does.
    pub kind: AutomationKind,
    /// What runs it, by the service id it runs under.
    pub name: String,
    /// Whether it works.
    pub proof: Proof,
}

/// What an automation does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum AutomationKind {
    /// Seeding what is already held to other trackers.
    CrossSeed,
    /// Grabbing a release from an announce line as it is announced.
    Announce,
    /// Holding each curator's quality profiles to the preset chosen.
    QualitySync,
    /// Clearing the library of what nobody watches.
    Cleanup,
    /// Counting what is played.
    PlaybackStats,
    /// Carrying the stack's metrics to a target.
    Metrics,
}
