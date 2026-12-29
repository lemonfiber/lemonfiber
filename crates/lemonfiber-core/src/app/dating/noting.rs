//! The release of each service lemonfiber started, written down before it starts.
//!
//! Written before, since a service may convert its data from the moment it runs: a start
//! whose release cannot be written down does not go ahead. Kept when its plugin is removed,
//! since its data stays; and put back beside the data an update that is turned back or
//! undone puts back.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::app::targets::beside_env;
use crate::app::{record, Ctx};
use crate::config::paths::DATA_VERSIONS;
use crate::error::Problem;
use crate::plugin::{Installed, Placed};

/// The release a service was started at on its data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Started {
    /// What its image calls the release.
    pub(crate) called: String,
    /// The digest its image is pinned by.
    pub(crate) digest: String,
    /// The plugin that brought it.
    pub(crate) plugin: String,
    /// The version of that plugin.
    pub(crate) version: String,
}

impl Started {
    /// The release `plugin` brings `placed` at.
    fn of(plugin: &Installed, placed: &Placed) -> Self {
        Self {
            called: placed.tag.clone(),
            digest: placed.digest.clone(),
            plugin: plugin.plugin.clone(),
            version: plugin.version.clone(),
        }
    }
}

/// Each service's release, by its id, as lemonfiber last started it on its data here.
pub(crate) type Noted = BTreeMap<String, Started>;

/// What is written down.
///
/// # Errors
///
/// Where it is there and cannot be read: never read as nothing written down.
pub(crate) fn noted(ctx: &Ctx) -> Result<Noted, Box<Problem>> {
    record::read(beside_env(ctx, DATA_VERSIONS).as_deref())
}

/// Write down the release of each of `services` that a plugin of `installed` brings, as they
/// are about to start. A rehearsal starts nothing and writes nothing.
///
/// # Errors
///
/// Where it cannot be written, so nothing is to be started.
pub(crate) fn starting(
    ctx: &Ctx,
    installed: &[Installed],
    services: &[String],
) -> Result<(), Box<Problem>> {
    let coming = installed.iter().flat_map(|plugin| {
        plugin
            .services
            .iter()
            .filter(|placed| services.contains(&placed.service))
            .map(|placed| (placed.service.clone(), Some(Started::of(plugin, placed))))
    });
    written(ctx, coming)
}

/// Put back what was written down of `service` as its data goes back: `earlier`, or nothing
/// where nothing was.
///
/// # Errors
///
/// Where it cannot be written.
pub(crate) fn returned(
    ctx: &Ctx,
    service: &str,
    earlier: Option<&Started>,
) -> Result<(), Box<Problem>> {
    written(ctx, std::iter::once((service.to_owned(), earlier.cloned())))
}

/// Write each of `changes` over what is written down, taking away what has no release.
///
/// # Errors
///
/// Where what is there cannot be read, or the change not be written.
fn written(
    ctx: &Ctx,
    changes: impl Iterator<Item = (String, Option<Started>)>,
) -> Result<(), Box<Problem>> {
    if ctx.dry_run {
        return Ok(());
    }
    let before = noted(ctx)?;
    let mut after = before.clone();
    for (service, started) in changes {
        match started {
            Some(started) => after.insert(service, started),
            None => after.remove(&service),
        };
    }
    let at = beside_env(ctx, DATA_VERSIONS);
    if after == before || at.is_none() {
        return Ok(());
    }
    record::keep(at.as_deref(), &after)
}
