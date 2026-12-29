//! The version of each service lemonfiber started, written down before it starts.
//!
//! Written before, since a service may convert its data from the moment it runs; kept when
//! its plugin is removed, since its data stays; and put back beside the data an update that
//! is turned back or undone puts back.

use std::collections::BTreeMap;

use crate::app::{record, Ctx};
use crate::config::paths::DATA_VERSIONS;
use crate::plugin::Installed;

/// Each service's version, by its id, as lemonfiber last started it on its data here.
pub(crate) type Noted = BTreeMap<String, String>;

/// What is written down.
#[must_use]
pub(crate) fn noted(ctx: &Ctx) -> Noted {
    record::beside(ctx, DATA_VERSIONS)
}

/// Write down the version of each of `services` that a plugin of `installed` brings, as they
/// are about to start. A rehearsal starts nothing and writes nothing.
pub(crate) fn starting(ctx: &Ctx, installed: &[Installed], services: &[String]) {
    let coming = installed
        .iter()
        .flat_map(|plugin| &plugin.services)
        .filter(|placed| services.contains(&placed.service))
        .map(|placed| (placed.service.clone(), Some(placed.tag.clone())));
    written(ctx, coming);
}

/// Put back what was written down of `service` as its data goes back: `earlier`, or nothing
/// where nothing was.
pub(crate) fn returned(ctx: &Ctx, service: &str, earlier: Option<&Option<String>>) {
    let version = earlier.cloned().flatten();
    written(ctx, std::iter::once((service.to_owned(), version)));
}

/// Write each of `changes` over what is written down, taking away what has no version.
fn written(ctx: &Ctx, changes: impl Iterator<Item = (String, Option<String>)>) {
    if ctx.dry_run {
        return;
    }
    let before = noted(ctx);
    let mut after = before.clone();
    for (service, version) in changes {
        match version {
            Some(version) => after.insert(service, version),
            None => after.remove(&service),
        };
    }
    if after != before {
        record::keep_beside(ctx, DATA_VERSIONS, &after);
    }
}
