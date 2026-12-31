//! The container fields an install record keeps for a service.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    Certificate, Metrics, Mount, Network, Own, Posture, Publish, Rehearsal, UserMode, Value,
};

/// The container fields an install record keeps for a service, beyond those every
/// record already holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ServiceFields")]
pub struct Fields {
    /// Its further published ports.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub publish: Vec<Publish>,
    /// Whether its data mount is read-only.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub data_ro: bool,
    /// Whether its configuration directory is read-only.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub config_ro: bool,
    /// Its further mounts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mount: Vec<Mount>,
    /// Where the whole configuration directory of the service it fronts lands in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shares_config: Option<String>,
    /// The sibling it configures as its upstream's rehearsal instance, and where that
    /// sibling's configuration directory lands in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rehearsal: Option<Rehearsal>,
    /// The other services of its plugin it shares the plugin's one network with.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joins: Vec<String>,
    /// The other service of its plugin it runs only beside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<String>,
    /// The other services of its plugin whose mount trees keep the accounts that decide who
    /// holds it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accounts_in: Vec<String>,
    /// The host outside the stack that holds the accounts it answers for, where its plugin's
    /// own data does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accounts_at: Option<String>,
    /// Where inside its container the pictures its page shows are mounted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pictures: Option<String>,
    /// The paths beneath its configuration directory it rebuilds when they are missing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rebuilt: Vec<String>,
    /// Its scratch paths in memory.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tmpfs: Vec<String>,
    /// Its environment.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, Value>,
    /// Who it runs as, where declared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_mode: Option<UserMode>,
    /// How tightly it is held.
    #[serde(default, skip_serializing_if = "Posture::is_standard")]
    pub posture: Posture,
    /// Its memory ceiling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mem_limit_mib: Option<u32>,
    /// The network it runs inside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<Network>,
    /// The hosts outside the machine it reaches through the egress lemonfiber writes beside
    /// it, where it declares them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub egress: Option<super::egressed::Egress>,
    /// The certificate lemonfiber makes for it, where it declares one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub certificate: Option<Certificate>,
    /// The name its container knows itself by, where it declares one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container_hostname: Option<String>,
    /// The arguments its image's own entrypoint is handed, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    /// The command the engine runs inside it to say it is up, where its health is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<super::Checked>,
    /// When it runs, where it runs to completion on a schedule rather than for good.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schedule: Option<crate::schedule::Schedule>,
    /// The exporter it is scraped through, where it declares one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metrics: Option<Metrics>,
    /// What it takes of the operator's own in its place, where it declares it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<Own>,
}

impl Fields {
    /// Whether it declares nothing beyond what every record holds.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}
