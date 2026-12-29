//! The release of each service lemonfiber started, written down before it starts.
//!
//! Written before, since a service may convert its data from the moment it runs: a start
//! whose release cannot be written down does not go ahead. Kept when its plugin is removed,
//! since its data stays; and put back beside the data an update that is turned back or
//! undone puts back.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::app::targets::beside_env;
use crate::app::{record, Ctx};
use crate::backup::Release;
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

    /// The release a backup notes as `release`, where a plugin brought it.
    pub(super) fn noted(release: &Release) -> Option<Self> {
        Some(Self {
            called: release.called.clone(),
            digest: release.digest.clone()?,
            plugin: release.plugin.clone()?,
            version: release.version.clone()?,
        })
    }

    /// This release of `service`, as a backup notes it.
    pub(crate) fn release(&self, service: &str) -> Release {
        Release {
            service: service.to_owned(),
            called: self.called.clone(),
            digest: Some(self.digest.clone()),
            plugin: Some(self.plugin.clone()),
            version: Some(self.version.clone()),
        }
    }
}

/// What was written down of one service before a restore wrote over it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Replaced {
    /// Where it is written down.
    path: PathBuf,
    /// The service.
    service: String,
    /// The release that was written down, where one was.
    started: Option<Started>,
}

impl Replaced {
    /// Write down again what was.
    ///
    /// # Errors
    ///
    /// Where it cannot be read or written.
    pub(crate) fn undone(&self) -> Result<(), Box<Problem>> {
        let was = (self.service.clone(), self.started.clone());
        put(&self.path, std::iter::once(was))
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

/// Write `coming` down as the release of `service`, or that nothing says one, and answer what
/// was written over, where that is another.
///
/// # Errors
///
/// Where what is there cannot be read, or the change not be written.
pub(super) fn replaced(
    ctx: &Ctx,
    service: &str,
    coming: Option<Started>,
) -> Result<Option<Replaced>, Box<Problem>> {
    let Some(path) = beside_env(ctx, DATA_VERSIONS) else {
        return Ok(None);
    };
    let started = noted(ctx)?.remove(service);
    if started == coming {
        return Ok(None);
    }
    put(&path, std::iter::once((service.to_owned(), coming)))?;
    Ok(Some(Replaced {
        path,
        service: service.to_owned(),
        started,
    }))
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
    match beside_env(ctx, DATA_VERSIONS).filter(|_| !ctx.dry_run) {
        Some(at) => put(&at, changes),
        None => Ok(()),
    }
}

/// Write each of `changes` over what `at` holds, taking away what has no release.
///
/// # Errors
///
/// Where what is there cannot be read, or the change not be written.
fn put(
    at: &Path,
    changes: impl Iterator<Item = (String, Option<Started>)>,
) -> Result<(), Box<Problem>> {
    let before: Noted = record::read(Some(at))?;
    let mut after = before.clone();
    for (service, started) in changes {
        match started {
            Some(started) => after.insert(service, started),
            None => after.remove(&service),
        };
    }
    if after == before {
        return Ok(());
    }
    record::keep(Some(at), &after)
}
