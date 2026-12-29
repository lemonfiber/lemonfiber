//! One of a plugin's services as the generated project writes it, from the one typed
//! service model its install record keeps, and the secrets file its entry names.

use std::path::PathBuf;

use lemonfiber_manifest::container::{
    exposes, holds_pictures, inside, is_target, Mount, Reach, UserMode, Value,
};

use super::installed::{Installed, Placed, Reached};
use crate::project::entry::{self, literal, Tier, Unit};

/// The word in front of a plugin's id, which is the profile its services sit in.
const PROFILE: &str = "plugin-";

/// The Compose profile a plugin's services sit in where the bundle places them in none of
/// the stack's.
#[must_use]
pub fn profile(plugin: &str) -> String {
    format!("{PROFILE}{plugin}")
}

/// Whether `profile` is the one a plugin's services sit in.
pub(crate) fn is_a_plugins(profile: &str) -> bool {
    profile.starts_with(PROFILE)
}

/// The interface an operator surface or an adapter's contracts are published on.
pub(super) const LOOPBACK: &str = crate::project::entry::LOOPBACK;

/// One variable of a service's secrets file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variable {
    /// The variable's name.
    pub name: String,
    /// Where its value is read from.
    pub holding: Holding,
    /// The URL its value is written into, where it is not written whole.
    pub within: Option<String>,
}

/// Where a secret's value is read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holding {
    /// The secret store, under this name.
    Store(String),
    /// The environment file, under the setting the credential's holder keeps it in.
    Crossing(String),
    /// Nowhere: the credential may not cross to this service.
    Withheld,
}

/// Where a plugin's secrets are read from.
pub struct Reading<'a> {
    /// The operator's value for the named setting, where one is recorded.
    pub setting: &'a dyn Fn(&str) -> Option<String>,
    /// The named service's secrets file, where there is somewhere to keep one.
    pub secrets_file: &'a dyn Fn(&str) -> Option<PathBuf>,
    /// Where a credential the named service holds is read from for the named plugin,
    /// where the service is not the plugin's own.
    pub crossing: &'a dyn Fn(&str, &str) -> Option<Holding>,
}

impl Reading<'_> {
    /// No secrets file and nothing crossing.
    #[must_use]
    pub const fn bare() -> Reading<'static> {
        Reading {
            setting: &|_| None,
            secrets_file: &|_| None,
            crossing: &|_, _| None,
        }
    }
}

/// One of `installed`'s services as its entry needs it, in the profile its services sit in.
pub(crate) fn unit<'a>(
    installed: &Installed,
    placed: &'a Placed,
    reading: &Reading<'_>,
) -> Unit<'a> {
    let fields = &placed.fields;
    Unit {
        id: &placed.service,
        profile: super::profile_of(installed),
        held: None,
        image: format!("{}@{}", literal(&placed.image), literal(&placed.digest)),
        published: published(placed),
        contract: placed.contract_port(),
        exporter: fields.metrics.as_ref().map(|metrics| metrics.port),
        library: crate::project::entry::Library::declared(placed.takes_data, fields.data_ro),
        config_path: Some(&placed.config_path),
        config_ro: fields.config_ro,
        mounts: &fields.mount,
        pictures: fields.pictures.as_deref(),
        shares: placed
            .fronts
            .as_deref()
            .zip(fields.shares_config.as_deref()),
        rehearses: fields
            .rehearsal
            .as_ref()
            .map(|rehearsal| (rehearsal.service.as_str(), rehearsal.at.as_str())),
        tmpfs: &fields.tmpfs,
        env: &fields.env,
        user: user_of(placed),
        posture: fields.posture,
        mem_limit_mib: fields.mem_limit_mib,
        processes: crate::project::entry::PROCESSES,
        shape: placed.shape,
        secrets_file: secrets_file(placed, reading),
        command: fields.args.clone(),
        checked: fields.checked.clone(),
        waits: waits(installed, placed),
        dns_search: &[],
        hostname: fields.container_hostname.as_deref(),
        granted: &[],
        reaches_host: reaches_host(installed, placed),
        schedule: fields.schedule.as_ref(),
        carried: None,
    }
}

/// Each sibling of `installed` that `placed` joins and that a command tells up, which it
/// starts only once healthy.
fn waits(installed: &Installed, placed: &Placed) -> Vec<String> {
    placed
        .fields
        .joins
        .iter()
        .filter(|sibling| {
            installed
                .services
                .iter()
                .any(|one| one.service == **sibling && one.fields.checked.is_some())
        })
        .cloned()
        .collect()
}

/// The capability `placed` of `installed` reaches the core for, where it does: one over whose
/// contract it tells the core what happened, or drawing what the core's store holds.
pub(crate) fn reaches_the_core(installed: &Installed, placed: &Placed) -> Option<&'static str> {
    crate::notify::events::tells(&placed.speaks).or_else(|| {
        renders(installed, placed)
            .then_some(lemonfiber_contract::capabilities::metrics::render::CAPABILITY)
    })
}

/// Whether `placed`, a service of `installed`, is given the name containers reach this
/// machine by: it tells the core what happened, or draws its metrics.
pub(crate) fn reaches_host(installed: &Installed, placed: &Placed) -> bool {
    reaches_the_core(installed, placed).is_some()
}

/// Whether `placed` speaks `metrics.render`, or is the upstream a service of `installed`
/// speaking it fronts: the renderer that reads the store at the query endpoint.
fn renders(installed: &Installed, placed: &Placed) -> bool {
    let speaks_it = |one: &Placed| {
        lemonfiber_contract::speaks(
            &one.speaks,
            lemonfiber_contract::capabilities::metrics::render::CAPABILITY,
            lemonfiber_contract::capabilities::metrics::render::MAJOR,
        )
    };
    speaks_it(placed)
        || installed
            .services
            .iter()
            .any(|one| one.fronts.as_deref() == Some(placed.service.as_str()) && speaks_it(one))
}

/// Every port it publishes, each on its tier.
fn published(placed: &Placed) -> Vec<(Tier, u16, u16)> {
    let Some(reached) = placed.reached.as_ref().filter(|_| !placed.egressed()) else {
        return Vec::new();
    };
    let tier = match reached {
        Reached::Loopback { .. } | Reached::Proxied { .. } => Tier::Loopback,
        Reached::Household { .. } => Tier::Household,
    };
    let first = reached.port();
    let contract = placed.contract_port();
    std::iter::once((Reach::Port, first, inside(first, placed.listens)))
        .chain(placed.fields.publish.iter().map(|further| {
            (
                Reach::Publish,
                further.port,
                inside(further.port, further.listens),
            )
        }))
        .filter(|(how, _, at)| !exposes(*how, *at, contract, placed.listens))
        .map(|(_, host, at)| (tier, host, at))
        .collect()
}

/// Who the service runs as, the declared mode or the one its kind requires.
pub(crate) fn user_of(placed: &Placed) -> UserMode {
    UserMode::of(
        placed.fields.user_mode.as_ref(),
        !placed.speaks.is_empty(),
        placed.fields.posture,
    )
}

/// The service's secrets file, where it names a secret and there is somewhere to keep one.
pub(crate) fn secrets_file(placed: &Placed, reading: &Reading<'_>) -> Option<PathBuf> {
    crate::project::names_a_secret(&placed.fields.env)
        .then(|| (reading.secrets_file)(&placed.service))
        .flatten()
}

/// Every variable of the service's secrets file, each with where its value is read from.
pub(crate) fn variables(
    installed: &Installed,
    placed: &Placed,
    reading: &Reading<'_>,
) -> Vec<Variable> {
    placed
        .fields
        .env
        .iter()
        .filter_map(|(name, value)| match value {
            Value::Secret(secret) if needed(installed, placed, &secret.secret, reading) => {
                Some(Variable {
                    name: name.clone(),
                    holding: holding(installed, &secret.secret, reading),
                    within: secret.within.clone(),
                })
            }
            _ => None,
        })
        .collect()
}

/// Whether the plugin's secret `id`, written into `placed`'s secrets file, is needed: what
/// it declares it needs is met by the settings the operator recorded, or `placed`'s
/// defaults where none is recorded.
pub(crate) fn needed(
    installed: &Installed,
    placed: &Placed,
    id: &str,
    reading: &Reading<'_>,
) -> bool {
    installed
        .declared
        .secrets
        .iter()
        .find(|secret| secret.id == id)
        .is_none_or(|secret| entry::met(&placed.fields.env, &secret.needs, reading.setting))
}

/// Where the plugin's secret `id` is read from: the secret store where it is the plugin's
/// own, and its holder where it is a credential that crosses, withheld where nothing may
/// hand it over.
pub(crate) fn holding(installed: &Installed, id: &str, reading: &Reading<'_>) -> Holding {
    match installed
        .declared
        .secrets
        .iter()
        .find(|secret| secret.id == id)
    {
        Some(secret) if !own_secret(&installed.plugin, services_of(installed), &secret.of) => {
            (reading.crossing)(&installed.plugin, &secret.of).unwrap_or(Holding::Withheld)
        }
        _ => Holding::Store(crate::settings::named(&installed.plugin, id)),
    }
}

/// Whether a secret whose `of` is `of` is the plugin `plugin`'s own: of the plugin or one
/// of its `services`, rather than a credential that crosses to it.
pub(crate) fn own_secret<'a>(
    plugin: &str,
    mut services: impl Iterator<Item = &'a str>,
    of: &str,
) -> bool {
    plugin == of || services.any(|service| service == of)
}

/// The ids of an installed plugin's services.
pub(crate) fn services_of(installed: &Installed) -> impl Iterator<Item = &str> {
    installed
        .services
        .iter()
        .map(|placed| placed.service.as_str())
}

/// Each further mount the model allows: a source inside its own mount tree and inside no
/// other of its sources, landing where a mount may land.
pub(super) fn mounts(placed: &Placed) -> impl Iterator<Item = &Mount> {
    entry::mounts(&placed.fields.mount, placed.takes_data)
}

/// Each scratch path in memory the model allows.
pub(super) fn tmpfs(placed: &Placed) -> impl Iterator<Item = &String> {
    entry::tmpfs(&placed.fields.tmpfs, placed.takes_data)
}

/// Whether every path the record keeps for the service is one the model allows, and no
/// two of them land at one target.
pub(super) fn sound(placed: &Placed) -> bool {
    is_target(&placed.config_path, true)
        && mounts(placed).count() == placed.fields.mount.len()
        && placed
            .fields
            .tmpfs
            .iter()
            .all(|path| is_target(path, placed.takes_data))
        && placed.fields.pictures.as_deref().is_none_or(|to| {
            is_target(to, placed.takes_data)
                && !placed
                    .fields
                    .mount
                    .iter()
                    .any(|mount| holds_pictures(&mount.from))
        })
        && landing_apart(placed)
}

/// Whether the configuration directory, the fronted configuration, each mount, the pictures
/// and each scratch path land at targets of their own.
fn landing_apart(placed: &Placed) -> bool {
    let fields = &placed.fields;
    let mut landed = std::collections::BTreeSet::new();
    std::iter::once(placed.config_path.as_str())
        .chain(fields.shares_config.as_deref())
        .chain(fields.mount.iter().map(|mount| mount.to.as_str()))
        .chain(fields.pictures.as_deref())
        .chain(fields.tmpfs.iter().map(String::as_str))
        .all(|target| landed.insert(target))
}

#[cfg(test)]
mod tests;
