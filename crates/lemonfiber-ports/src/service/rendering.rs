//! The metrics renderer: a service drawing the dashboards the core generates, provisioned
//! from them read-only and reading the core's store through the query endpoint.

use async_trait::async_trait;

use super::{Failure, Handed};

/// One panel of a dashboard: what it is titled, and the query it draws.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    /// What it is titled.
    pub title: String,
    /// The query it draws, in `PromQL`.
    pub query: String,
}

/// One dashboard: its name, its title and its panels, in order.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Dashboard {
    /// What it is named by, unique among the dashboards.
    pub name: String,
    /// What it is titled.
    pub title: String,
    /// Its panels, in order.
    pub panels: Vec<Panel>,
}

/// Where the renderer reads the store: the query address, the key it presents there, and the
/// certificate it trusts there alone.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Datasource {
    /// The address of the query endpoint, which takes Prometheus' HTTP API paths beneath it.
    pub address: String,
    /// The key minted for the renderer, presented as its bearer token.
    pub key: String,
    /// SHA-256 over the DER encoding of the certificate the address presents, lower-case hex.
    pub pin: String,
}

impl std::fmt::Debug for Datasource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Datasource")
            .field("address", &self.address)
            .field("key", &"<withheld>")
            .field("pin", &self.pin)
            .finish()
    }
}

/// What the renderer is provisioned with: every generated dashboard, and its datasource.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Provisioning {
    /// Every generated dashboard, which is all it holds read-only.
    pub dashboards: Vec<Dashboard>,
    /// Where it reads the store.
    pub datasource: Datasource,
    /// Whether to say what provisioning would change and change nothing.
    pub dry_run: bool,
}

/// The metrics renderer, asked what it holds and provisioned from the generated dashboards.
#[async_trait]
pub trait Rendering: Send + Sync {
    /// Every dashboard it holds, generated or saved in it, with its panels' queries.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn dashboards(&self) -> Result<Vec<Dashboard>, Failure>;

    /// Hold `provisioning`'s dashboards read-only in place of those provisioned before, and
    /// read the store where its datasource says; on a dry run, only say what that would change.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or refuses.
    async fn provision(&self, provisioning: &Provisioning) -> Result<Handed, Failure>;
}
