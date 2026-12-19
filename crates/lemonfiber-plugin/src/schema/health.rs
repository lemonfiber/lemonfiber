//! How lemonfiber tells a plugin's service has started.

use serde::Deserialize;

/// How to tell a plugin's service has started.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "PluginHealth")]
pub struct Health {
    /// Which kind of probe to use.
    pub kind: HealthKind,
    /// HTTP path, for `http` probes.
    #[serde(default)]
    pub path: Option<String>,
    /// The program inside the image, then each argument, for `command` probes.
    #[serde(default)]
    pub command: Option<Vec<String>>,
    /// How long to wait before calling it unhealthy.
    #[serde(default)]
    pub timeout_s: Option<u32>,
}

/// The kinds of health probe a plugin's service can declare.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "PluginHealthKind")]
pub enum HealthKind {
    /// Fetch a path on the service's port.
    Http,
    /// Open a connection to the service's port.
    Tcp,
    /// Trust the container's own reported state.
    Container,
    /// Run a program inside the container, as the container's own health check.
    Command,
}

impl Health {
    /// How it is held, as every service's health is.
    #[must_use]
    pub fn checking(&self) -> lemonfiber_manifest::container::Checking<'_> {
        lemonfiber_manifest::container::Checking {
            commanded: self.kind == HealthKind::Command,
            path: self.path.as_deref(),
            command: self.command.as_deref(),
            timeout_s: self.timeout_s,
        }
    }
}
