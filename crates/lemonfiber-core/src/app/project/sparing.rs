//! The directories people put things in: those a manifest marks, and those files a service kept
//! elsewhere were carried into. What takes a plugin or a version of it away leaves them, and
//! they are written down where they outlive both.

use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use super::super::Ctx;
use super::carrying::ASIDE;
use crate::error::{Diagnose as _, Problem};
use crate::model::Spared;
use crate::plugin::{Installed, mount_tree};
use crate::ports::filesystem::Lying;
use crate::project::entry::MOUNT_TREE;

/// Each directory `version` marks as one people put things in, beneath `stack`.
pub(crate) fn marked(version: &Installed, stack: &Path) -> Vec<PathBuf> {
    let services = version.services.iter();
    services
        .flat_map(|placed| {
            let own = mount_tree(stack, &placed.service);
            let mounts = placed.fields.mount.iter().filter(|mount| mount.spared);
            mounts.map(move |mount| own.join(&mount.from))
        })
        .collect()
}

/// Write down that people put things in each of `directories`, each beneath the mount tree.
///
/// # Errors
///
/// Where the record cannot be read or written.
pub(crate) fn noted(ctx: &Ctx, directories: &[PathBuf]) -> Result<(), Box<Problem>> {
    let tree = tree(ctx);
    let mut held = recorded(ctx)?;
    let before = held.len();
    for directory in directories {
        let Ok(name) = directory.strip_prefix(&tree) else {
            continue;
        };
        let name = name.display().to_string();
        if !held.contains(&name) {
            held.push(name);
        }
    }
    if held.len() == before {
        return Ok(());
    }
    crate::app::record::keep(kept_at(ctx).as_deref(), &held)
}

/// Each directory people put things in that holds something, and each that files were put aside
/// into since others took their place. One reached through a link is none of them.
///
/// # Errors
///
/// As [`places`] and [`put_aside`].
pub(crate) fn standing(ctx: &Ctx) -> Result<Vec<PathBuf>, Box<Problem>> {
    let stack = super::directory(ctx).unwrap_or_default();
    let mut found = kept(ctx)?;
    found.retain(|at| holds_something(ctx, at, &stack));
    Ok(found)
}

/// Each directory people put things in, whatever stands there, and each that files were put
/// aside into.
///
/// # Errors
///
/// As [`places`] and [`put_aside`].
pub(crate) fn kept(ctx: &Ctx) -> Result<Vec<PathBuf>, Box<Problem>> {
    let mut found = places(ctx)?;
    let aside = put_aside(ctx).map_err(|reason| {
        let path = tree(ctx);
        Box::new(crate::config::store::Failure::Unreadable { path, reason }.problem())
    })?;
    found.extend(aside.into_iter().map(|one| one.at));
    found.sort();
    found.dedup();
    Ok(found)
}

/// Each directory people put things in, whatever stands there: what is on record, and what an
/// installed plugin marks.
///
/// # Errors
///
/// Where either record cannot be read.
pub(crate) fn places(ctx: &Ctx) -> Result<Vec<PathBuf>, Box<Problem>> {
    let stack = super::directory(ctx).unwrap_or_default();
    let tree = tree(ctx);
    let register = crate::app::plugins::read(ctx)?;
    let mut found: Vec<PathBuf> = recorded(ctx)?
        .iter()
        .filter(|name| is_beneath(Path::new(name)))
        .map(|name| tree.join(name))
        .chain(
            register
                .installed()
                .iter()
                .flat_map(|version| marked(version, &stack)),
        )
        .collect();
    found.sort();
    found.dedup();
    Ok(found)
}

/// Whether an installed plugin marks a mount as one people put things in.
///
/// # Errors
///
/// Where which plugins are installed cannot be read.
pub(crate) fn is_marked(ctx: &Ctx) -> Result<bool, Box<Problem>> {
    let register = crate::app::plugins::read(ctx)?;
    let mut versions = register.installed().iter();
    Ok(versions.any(|version| !marked(version, Path::new("")).is_empty()))
}

/// Each directory an installed plugin marks as one people put things in that belongs to one of
/// `services` and holds nothing yet.
///
/// # Errors
///
/// As [`is_marked`].
pub(crate) fn empty(ctx: &Ctx, services: &[String]) -> Result<Vec<PathBuf>, Box<Problem>> {
    let stack = super::directory(ctx).unwrap_or_default();
    let register = crate::app::plugins::read(ctx)?;
    let versions = register.installed().iter();
    Ok(versions
        .flat_map(|version| marked(version, &stack))
        .filter(|at| {
            let mut own = services.iter().map(|one| mount_tree(&stack, one));
            own.any(|tree| at.starts_with(tree)) && !holds_something(ctx, at, &stack)
        })
        .collect())
}

/// Each of [`standing`], with whose it is, how many files it holds and how large it is.
///
/// # Errors
///
/// As [`standing`].
pub(crate) async fn told(ctx: &Ctx) -> Result<Vec<Spared>, Box<Problem>> {
    let tree = tree(ctx);
    let mut told = Vec::new();
    for at in standing(ctx)? {
        let (mut files, mut bytes) = (0_usize, 0_u64);
        let walking = ctx.seams.occupancy.beneath(&at).await;
        let unread = walking.is_err();
        if let Ok(walking) = walking {
            crate::space::run::walked(walking, |one| {
                files += 1;
                bytes = bytes.saturating_add(one.bytes);
            })
            .await;
        }
        told.push(Spared {
            service: whose(&at, &tree),
            aside: is_aside(&at),
            at: at.display().to_string(),
            files,
            bytes,
            unread,
        });
    }
    Ok(told)
}

/// Where the record is kept: beside the stack, in the directory an uninstall leaves as long as
/// something in it stays.
pub(crate) fn kept_at(ctx: &Ctx) -> Option<PathBuf> {
    Some(crate::app::targets::layout(ctx)?.spared())
}

/// The mount tree.
fn tree(ctx: &Ctx) -> PathBuf {
    super::directory(ctx).unwrap_or_default().join(MOUNT_TREE)
}

/// Each directory on record, by its path in the mount tree.
fn recorded(ctx: &Ctx) -> Result<Vec<String>, Box<Problem>> {
    crate::app::record::read(kept_at(ctx).as_deref())
}

/// Whether `name` names something in a service's own tree and nothing outside it.
fn is_beneath(name: &Path) -> bool {
    let mut steps = name.components();
    steps.all(|step| matches!(step, Component::Normal(_))) && name.components().count() > 1
}

/// Whether `at` is a directory, reached through no link from `stack`, with something in it, or
/// one of which that cannot be told.
fn holds_something(ctx: &Ctx, at: &Path, stack: &Path) -> bool {
    if ctx.seams.confined.lies(at, stack) == Lying::Plain {
        return std::fs::read_dir(at).map_or(at.is_dir(), |mut held| held.next().is_some());
    }
    is_unseen(at, stack)
}

/// Whether what stands at `at` cannot be told: no step from `stack` to it is a link, and none is
/// known not to be there.
fn is_unseen(at: &Path, stack: &Path) -> bool {
    let Ok(within) = at.strip_prefix(stack) else {
        return false;
    };
    let mut here = stack.to_path_buf();
    for step in within {
        here.push(step);
        match here.symlink_metadata() {
            Ok(found) if found.is_symlink() => return false,
            Ok(_) => {}
            Err(why) => return why.kind() != ErrorKind::NotFound,
        }
    }
    true
}

/// Each directory files were put aside into since others took their place: one beside the tree of
/// a service, one beside a directory people put things in, and one written down by its own name.
///
/// # Errors
///
/// Why whether there is any cannot be told.
pub(crate) fn put_aside(ctx: &Ctx) -> Result<Vec<Aside>, String> {
    let tree = tree(ctx);
    let mut found = aside_in(&tree, None)?;
    for at in places(ctx).map_err(|why| why.summary)? {
        if is_aside(&at) && at.symlink_metadata().is_ok() {
            found.push(at);
        } else if let Some((above, name)) = at.parent().zip(at.file_name()) {
            found.extend(aside_in(above, Some(&name.to_string_lossy()))?);
        }
    }
    found.sort();
    found.dedup();
    Ok(found
        .into_iter()
        .map(|at| Aside {
            service: whose(&at, &tree),
            at,
        })
        .collect())
}

/// The service whose files those at `at`, beneath `tree`, are.
fn whose(at: &Path, tree: &Path) -> String {
    let within = at.strip_prefix(tree).unwrap_or(at);
    let first = within.iter().next().unwrap_or_default().to_string_lossy();
    let service = moment_of(&first).map(|(service, _)| service);
    service.unwrap_or(&first).to_owned()
}

/// `name` as what was put aside was called and when that was, where it says so.
fn moment_of(name: &str) -> Option<(&str, &str)> {
    let (before, moment) = name.rsplit_once(ASIDE)?;
    let is_moment = !moment.is_empty() && moment.bytes().all(|one| one.is_ascii_digit());
    (is_moment && !before.is_empty()).then_some((before, moment))
}

/// Whether `at` is called as what was put aside is.
pub(crate) fn is_aside(at: &Path) -> bool {
    let name = at.file_name().unwrap_or_default().to_string_lossy();
    moment_of(&name).is_some()
}

/// Files of a service that were put aside.
pub(crate) struct Aside {
    /// The service.
    pub(crate) service: String,
    /// Where they are.
    pub(crate) at: PathBuf,
}

/// Each name in `directory` that says when what was called `name`, or anything where that is
/// nothing, was put aside.
///
/// # Errors
///
/// Where it is there and cannot be read.
fn aside_in(directory: &Path, name: Option<&str>) -> Result<Vec<PathBuf>, String> {
    let unread = |why: std::io::Error| format!("{} could not be read: {why}", directory.display());
    let entries = match std::fs::read_dir(directory) {
        Err(why) if why.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries.map_err(unread)?,
    };
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry.map_err(unread)?;
        let called = entry.file_name().to_string_lossy().into_owned();
        let is_aside = moment_of(&called).is_some_and(|(was, _)| name.is_none_or(|one| one == was));
        if is_aside {
            found.push(entry.path());
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests;
