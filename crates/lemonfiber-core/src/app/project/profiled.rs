//! The environment file Compose reads beside the project, holding only what plain Compose
//! needs to run there as lemonfiber does: the profiles to start, those of the stack's last
//! start, which hold the services of the first-party plugins too, and the own profile of
//! every other installed plugin joining a form that start ran, and the files to read, the
//! project, the labels beside it, and the operator's overlay after them where they wrote
//! one.
//!
//! lemonfiber names its own environment file, its files and its profiles on every
//! invocation, so Compose never reads this one for lemonfiber. It is what `docker compose
//! up` in the project directory reads, with no lemonfiber running, to start what
//! lemonfiber last started. It is written as the project is: where it is lemonfiber's,
//! and kept where somebody edited it.

use std::collections::BTreeSet;
use std::path::PathBuf;

use super::super::Ctx;
use crate::stack::Failure;

/// The file, beneath the project directory.
pub(crate) const FILE: &str = ".env";

/// The variable Compose reads the profiles to start from.
const KEY: &str = "COMPOSE_PROFILES";

/// The variable Compose reads the files to merge from, in order.
const FILES: &str = "COMPOSE_FILE";

/// Write the profiles of a start of `started` beside the project `text`.
///
/// # Errors
///
/// Where the file cannot be read or written.
pub(crate) fn started(ctx: &Ctx, started: &BTreeSet<String>, text: &str) -> Result<(), Failure> {
    written(ctx, started, text)
}

/// Write the stack's profiles of the last start beside the project `text`, with the own
/// profile of every installed plugin joining a form that start ran and that of each service
/// one under them runs inside.
///
/// # Errors
///
/// Where the file cannot be read or written.
pub(crate) fn kept(ctx: &Ctx, text: &str) -> Result<(), Failure> {
    let stack = last(ctx)
        .into_iter()
        .filter(|profile| !crate::plugin::is_a_plugins(profile))
        .chain(joining(ctx))
        .collect();
    written(ctx, &hosted(ctx, stack), text)
}

/// Write the profiles again beside the project on disk, for a plugin the record has just
/// come to hold. Left as they are where nothing is on disk or they cannot be written: the
/// next act that writes the project writes them.
pub(crate) fn joined(ctx: &Ctx) {
    if let Some(text) = super::held(ctx) {
        let _ = kept(ctx, &text);
    }
}

/// `profiles` with that of each service one under them runs inside; as they are where the
/// stack or the record of plugins cannot be read.
fn hosted(ctx: &Ctx, profiles: BTreeSet<String>) -> BTreeSet<String> {
    let (Ok(manifest), Ok(register)) = (
        ctx.stack.checked_manifest(ctx.today()),
        crate::app::plugins::read(ctx),
    ) else {
        return profiles;
    };
    let installed = register.installed();
    let topology = super::placed_on(ctx, &manifest, installed);
    crate::project::closed(&manifest, installed, &topology, profiles)
}

/// The profiles of the last start, none where nothing says there was one.
pub(crate) fn last(ctx: &Ctx) -> BTreeSet<String> {
    super::held_as(ctx, FILE)
        .map(|held| read(&held))
        .unwrap_or_default()
}

/// The own profile of every installed plugin joining a form the last start ran, none where
/// the stack was stopped since.
fn joining(ctx: &Ctx) -> Vec<String> {
    let returning = crate::autostart::run::load(ctx);
    let (Some(manifest), Ok(register)) = (
        (!returning.halted())
            .then(|| ctx.stack.checked_manifest(ctx.today()).ok())
            .flatten(),
        crate::app::plugins::read(ctx),
    ) else {
        return Vec::new();
    };
    crate::plugin::joining(register.installed())
        .into_iter()
        .filter(|plugin| plugin.runs_with(returning.last_run(), &manifest))
        .map(|plugin| plugin.profile)
        .collect()
}

/// Write each profile of `stack` that `text` declares or that is no plugin's.
fn written(ctx: &Ctx, stack: &BTreeSet<String>, text: &str) -> Result<(), Failure> {
    let declared = crate::project::document::profiles(text);
    let profiles: Vec<String> = stack
        .iter()
        .filter(|profile| !crate::plugin::is_a_plugins(profile) || declared.contains(*profile))
        .cloned()
        .collect();
    let directory = super::directory(ctx).ok_or(Failure::NowhereToWrite)?;
    super::converging::labelled(ctx, &directory, text).map_err(|reason| Failure::NotWritten {
        path: directory.join(crate::project::LABELS),
        reason,
    })?;
    let own = [crate::project::FILE, crate::project::LABELS].map(PathBuf::from);
    let overlays = ctx
        .settings
        .overlays
        .iter()
        .filter(|overlay| overlay.is_file())
        .cloned();
    let read = std::env::join_paths(own.iter().cloned().chain(overlays))
        .or_else(|_| std::env::join_paths(&own))
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let text = format!("{KEY}={}\n{FILES}={read}\n", profiles.join(","));
    super::materialised_as(ctx, FILE, &text, super::Pass::Write).map(|_| ())
}

/// The profiles the file `text` names.
fn read(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter_map(|line| line.strip_prefix(KEY)?.strip_prefix('='))
        .flat_map(|named| named.split(','))
        .map(str::trim)
        .filter(|profile| !profile.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests;
