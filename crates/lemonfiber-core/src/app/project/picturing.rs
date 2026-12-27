//! The pictures a dashboard's page shows, given to it: every picture this build carries and
//! every one an installed plugin ships for its own services, in the directory its container
//! is handed read-only.
//!
//! A page reads the directory when its service starts, so a service running while a picture
//! was added, changed or removed is owed a start. That it is owed one is kept in a file
//! beside the directory, written before the first change and taken away once the service has
//! started over them, so a run that stops between the two leaves it owed.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use lemonfiber_manifest::container::PICTURES_OWED;

use super::super::Ctx;
use crate::error::{Diagnose, Problem};
use crate::plugin::Installed;
use crate::ports::filesystem::{Fault, Lying, Readable};
use crate::stack::Failure;

/// The pictures a dashboard is given, by name.
type Set = BTreeMap<String, Cow<'static, [u8]>>;

/// What giving one dashboard its pictures came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Given {
    /// The service whose page shows them.
    pub(crate) service: String,
    /// How many were added or changed, or would be on a rehearsal.
    pub(crate) written: usize,
    /// How many were taken away, or would be on a rehearsal.
    pub(crate) removed: usize,
    /// Whether the service is owed a start over them where it runs.
    pub(crate) owed: bool,
}

/// Every picture a dashboard here is given: each this build carries, and each a plugin
/// installed here ships for its own services, `installing` standing in for any record of its
/// plugin.
///
/// # Errors
///
/// Where the record of what is installed cannot be read.
pub(crate) fn set(ctx: &Ctx, installing: Option<&Installed>) -> Result<Set, Box<Problem>> {
    let register = super::super::plugins::read(ctx)?;
    Ok(register
        .installed()
        .iter()
        .filter(|one| installing.is_none_or(|would| would.plugin != one.plugin))
        .chain(installing)
        .flat_map(|one| super::super::plugins::kept::pictures(ctx, one))
        .map(|(name, bytes)| (name, Cow::Owned(bytes)))
        .chain(
            lemonfiber_bundled::PICTURES
                .iter()
                .map(|(name, bytes)| ((*name).to_owned(), Cow::Borrowed(*bytes))),
        )
        .collect())
}

/// Give each service of `showing` whose page shows pictures and that `reached` names every
/// picture of [`set`], each written whole, and take away every other file there; a rehearsal
/// says what it would do and does none of it.
///
/// # Errors
///
/// Where the record of what is installed cannot be read, or a picture cannot be written or
/// taken away.
pub(crate) fn given(
    ctx: &Ctx,
    showing: &[Installed],
    installing: Option<&Installed>,
    reached: &dyn Fn(&str) -> bool,
) -> Result<Vec<Given>, Box<Problem>> {
    let Some(stack) = super::directory(ctx) else {
        return Ok(Vec::new());
    };
    let pages: Vec<(&str, PathBuf)> = showing
        .iter()
        .flat_map(|one| &one.services)
        .filter(|placed| reached(&placed.service))
        .filter_map(|placed| {
            crate::plugin::pictures(&stack, placed).map(|at| (placed.service.as_str(), at))
        })
        .collect();
    if pages.is_empty() {
        return Ok(Vec::new());
    }
    let unmanaged = crate::seed::run::unmanaged_here(ctx);
    let set = set(ctx, installing)?;
    pages
        .into_iter()
        .filter(|(service, _)| !unmanaged.contains(*service))
        .map(|(service, at)| laid(ctx, &stack, (service, &at), &set))
        .collect()
}

/// Give each service of `showing` a start of `scope`, or of everything where `scope` is
/// empty, reaches the pictures its page shows, as [`given`] does, then bring every container
/// of the project onto its service's networks and take away each one the start creates again
/// as [`super::renewed`] does, those owed a start over their pictures among them.
///
/// # Errors
///
/// As [`given`] and [`super::renewed`].
pub(crate) async fn renewed(
    ctx: &Ctx,
    (showing, installing): (&[Installed], Option<&Installed>),
    scope: &[String],
    displaced: &[String],
    removing: impl FnOnce(Vec<String>) -> Vec<String>,
) -> Result<(), Box<Problem>> {
    let owed = before_start(ctx, (showing, installing), scope)?;
    super::renewed(ctx, scope, &[displaced, &owed].concat(), removing).await?;
    all_taken_up(ctx, &owed);
    Ok(())
}

/// Record that none of `services` is owed a start over its pictures, as [`taken_up`] does.
fn all_taken_up(ctx: &Ctx, services: &[String]) {
    for service in services {
        taken_up(ctx, service);
    }
}

/// Give each service of `showing` a start of `scope` reaches its pictures as [`renewed`]
/// does; each of them owed a start over them.
///
/// # Errors
///
/// As [`given`].
fn before_start(
    ctx: &Ctx,
    (showing, installing): (&[Installed], Option<&Installed>),
    scope: &[String],
) -> Result<Vec<String>, Box<Problem>> {
    let given = given(ctx, showing, installing, &|service| {
        scope.is_empty() || scope.iter().any(|one| one == service)
    })?;
    Ok(given
        .into_iter()
        .filter(|one| one.owed)
        .map(|one| one.service)
        .collect())
}

/// Record that `service` is owed no start over its pictures, having none running that was
/// not started over them.
pub(crate) fn taken_up(ctx: &Ctx, service: &str) {
    if let Some(stack) = super::directory(ctx) {
        let _ = ctx.seams.confined.removed(&owed(&stack, service), &stack);
    }
}

/// Whether the engine runs a container of `service`, or cannot be asked.
pub(crate) async fn runs(ctx: &Ctx, service: &str) -> bool {
    ctx.seams
        .engine
        .list(&ctx.settings.project)
        .await
        .map_or(true, |containers| {
            containers
                .iter()
                .any(|one| one.service == service && super::converging::running(one))
        })
}

/// Take away every picture given to the services of `going`, which this machine stops
/// running, leaving the directories to what takes back what made them.
pub(crate) fn cleared(ctx: &Ctx, going: &Installed) {
    let Some(stack) = super::directory(ctx) else {
        return;
    };
    for placed in &going.services {
        let Some(at) = crate::plugin::pictures(&stack, placed) else {
            continue;
        };
        for path in others(ctx, &stack, &at, &Set::new()).unwrap_or_default() {
            let _ = ctx.seams.confined.removed(&path, &stack);
        }
        taken_up(ctx, &placed.service);
    }
}

/// Where it is kept that `service` is owed a start over its pictures.
fn owed(stack: &Path, service: &str) -> PathBuf {
    crate::plugin::mount_tree(stack, service).join(PICTURES_OWED)
}

/// Give `service` every picture of `set` in the directory `at`, and no other file.
///
/// # Errors
///
/// Where the directory cannot be made or read, or a file cannot be written or taken away.
fn laid(
    ctx: &Ctx,
    stack: &Path,
    (service, at): (&str, &Path),
    set: &Set,
) -> Result<Given, Box<Problem>> {
    let confined = ctx.seams.confined.as_ref();
    let mark = owed(stack, service);
    let others = others(ctx, stack, at, set).map_err(|fault| unwritten(at, fault))?;
    let wanting: Vec<(PathBuf, &[u8])> = set
        .iter()
        .map(|(name, bytes)| (at.join(name), bytes.as_ref()))
        .filter(|(path, bytes)| {
            !matches!(confined.bytes(path, stack), Ok(Some(held)) if held == *bytes)
        })
        .collect();
    let changed = !(wanting.is_empty() && others.is_empty());
    if changed && !ctx.dry_run {
        made(ctx, stack, at)?;
        confined
            .replaced(&mark, stack, &[], Readable::Shared)
            .map_err(|fault| unwritten(&mark, fault))?;
        for (path, bytes) in &wanting {
            confined
                .replaced(path, stack, bytes, Readable::Shared)
                .map_err(|fault| unwritten(path, fault))?;
        }
        for path in &others {
            confined
                .removed(path, stack)
                .map_err(|fault| unwritten(path, fault))?;
        }
    }
    Ok(Given {
        service: service.to_owned(),
        written: wanting.len(),
        removed: others.len(),
        owed: changed || confined.lies(&mark, stack) == Lying::Plain,
    })
}

/// Make the directory `at` where it is not there, journalled as every mount source is.
///
/// # Errors
///
/// Where the journal cannot be written, or the directory cannot be made.
fn made(ctx: &Ctx, stack: &Path, at: &Path) -> Result<(), Box<Problem>> {
    match super::super::targets::layout(ctx) {
        Some(paths) if ctx.seams.confined.lies(at, stack) == Lying::Absent => {
            super::sourcing::made(ctx, (&paths.journal(), stack), ctx.stamp(), at)
        }
        _ => Ok(()),
    }
}

/// Every file in the directory `at` that is no picture of `set`; none where it is not there.
///
/// # Errors
///
/// Where it is reached through a link, or cannot be read.
fn others(ctx: &Ctx, stack: &Path, at: &Path, set: &Set) -> Result<Vec<PathBuf>, Fault> {
    match ctx.seams.confined.lies(at, stack) {
        Lying::Absent => return Ok(Vec::new()),
        Lying::Escaped => return Err(Fault::new("it is reached through a link")),
        Lying::Plain => {}
    }
    let unread = |why: std::io::Error| Fault::new(why.to_string());
    let mut others = BTreeSet::new();
    for entry in std::fs::read_dir(at).map_err(unread)? {
        let entry = entry.map_err(unread)?;
        let directory = entry.file_type().map_err(unread)?.is_dir();
        if !directory && !set.contains_key(&*entry.file_name().to_string_lossy()) {
            others.insert(entry.path());
        }
    }
    Ok(others.into_iter().collect())
}

/// The refusal where `path` could not be written.
fn unwritten(path: &Path, fault: Fault) -> Box<Problem> {
    Box::new(
        Failure::NotWritten {
            path: path.to_path_buf(),
            reason: fault.message,
        }
        .problem(),
    )
}

#[cfg(test)]
mod tests;
