//! The keys the core made for a plugin's services to ask it something with.

use serde::Serialize;

use lemonfiber_contract::capabilities::{library::curate, metrics::render};

/// A key the core made for one service of a plugin, for as long as it opens anything: named by
/// whom it was made for and by what it opens, never by its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "CredentialCoreKey")]
pub struct CoreKey {
    /// The plugin that brings the service.
    pub plugin: String,
    /// The service it was made for.
    pub service: String,
    /// What it opens.
    pub opens: Opens,
    /// Whether lemonfiber manages the service, so the next seed makes it a new key once this
    /// one is dropped and it may reach the core.
    pub managed: bool,
    /// The command that drops every such key of the plugin.
    pub revoke: String,
}

/// What a key the core made opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "CredentialCoreKeyOpens")]
pub enum Opens {
    /// Telling the core what happened.
    Events,
    /// Reading the numbers the core keeps.
    Metrics,
}

impl CoreKey {
    /// What the service does with it, as a sentence says it after *to*.
    #[must_use]
    pub fn purpose(&self) -> &'static str {
        crate::plugin::purpose(match self.opens {
            Opens::Events => curate::CAPABILITY,
            Opens::Metrics => render::CAPABILITY,
        })
    }

    /// What declares its service unmanaged, so no seed makes it another key.
    #[must_use]
    pub fn unmanaging(&self) -> String {
        let setting = crate::config::UNMANAGED_KEY;
        format!(
            "add {}=<why> to {setting}, which lemonfiber config show {setting} reads back",
            self.service
        )
    }
}
