//! Which tier a plugin's port is published on.

use serde::Deserialize;

/// Which tier a plugin's port is published on.
///
/// A tier, not an address. lemonfiber renders it to an address exactly as it does for
/// a bundled service, so the two-tier policy stays a property of the system rather
/// than a request the plugin makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "PluginBind")]
pub enum Bind {
    /// Reachable only from the host.
    Loopback,
    /// Reachable from the local network.
    Lan,
    /// Published on the host's loopback alone, and reached by the household by name through
    /// the stack's proxy.
    Proxied,
}

impl Bind {
    /// Whether the household reaches a service on this tier by name, through the proxy.
    #[must_use]
    pub const fn routed(self) -> bool {
        matches!(self, Self::Lan | Self::Proxied)
    }
}
