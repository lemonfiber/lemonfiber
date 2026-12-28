//! The keys the core made for a plugin's services to ask it something with.

use serde::Serialize;

use lemonfiber_contract::capabilities::{library::curate, metrics::render};

/// A key the core made for one service of a plugin, for as long as it opens anything: named by
/// whom it was made for and by what it opens, never by its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "CredentialCoreKey")]
pub struct CoreKey {
    /// The plugin that brings the service; absent where nothing installed here does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    /// The service it was made for.
    pub service: String,
    /// What it opens.
    pub opens: Opens,
    /// What makes the service another once this one is dropped.
    pub renewed: Renewed,
    /// The command that drops it, with every other such key of the plugin, or by the service's
    /// name where nothing installed here brings it.
    pub revoke: String,
}

/// What makes a service another key once the one it holds is dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "CredentialCoreKeyRenewed")]
pub enum Renewed {
    /// The next seed.
    Seed,
    /// The operator letting it reach the core through its fence.
    LettingThrough,
    /// Nothing: the operator declared it unmanaged, or nothing installed here brings it.
    Nothing,
}

/// Every key the core made that the files of keys hold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CoreKeys {
    /// Each of them.
    pub held: Vec<CoreKey>,
    /// Why some could not be read, where a file of keys could not.
    pub unread: Option<String>,
}

/// What a key the core made opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, schemars::JsonSchema)]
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

    /// What gives its service another, as a clause says it.
    #[must_use]
    pub fn renewal(&self) -> String {
        match (self.renewed, self.letting_through()) {
            (Renewed::Seed, _) => format!("{} seed gives it one", crate::PRODUCT),
            (Renewed::LettingThrough, Some(command)) => {
                format!("it gets one once you let it through its fence: {command}")
            }
            (Renewed::Nothing | Renewed::LettingThrough, None) => {
                "nothing installed here brings it, so it gets none".to_owned()
            }
            (Renewed::Nothing, Some(_)) => {
                "you declared it unmanaged, so lemonfiber makes it none".to_owned()
            }
        }
    }

    /// The command that lets its plugin reach the core again; none where nothing installed here
    /// brings its service.
    #[must_use]
    pub fn letting_through(&self) -> Option<String> {
        self.plugin
            .as_deref()
            .map(|plugin| crate::plugin::grant_command(plugin, crate::plugin::CORE))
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
