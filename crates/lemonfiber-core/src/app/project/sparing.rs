//! The directories people put things in: those a manifest marks, and those files a service kept
//! elsewhere were carried into. What takes a plugin or a version of it away leaves them, and
//! they are written down where they outlive both.

use std::path::{Component, Path, PathBuf};

use super::super::Ctx;
use crate::error::Problem;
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

/// Each directory people put things in that holds something: what is on record, and what an
/// installed plugin marks. One reached through a link is none of them.
///
/// # Errors
///
/// Where either record cannot be read.
pub(crate) fn standing(ctx: &Ctx) -> Result<Vec<PathBuf>, Box<Problem>> {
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
        .filter(|at| holds_something(ctx, at, &stack))
        .collect();
    found.sort();
    found.dedup();
    Ok(found)
}

/// Whether an installed plugin marks a mount as one people put things in.
pub(crate) fn is_marked(ctx: &Ctx) -> bool {
    let register = crate::app::plugins::read(ctx).unwrap_or_default();
    let mut versions = register.installed().iter();
    versions.any(|version| !marked(version, Path::new("")).is_empty())
}

/// Each directory an installed plugin marks as one people put things in that belongs to one of
/// `services` and holds nothing yet.
pub(crate) fn empty(ctx: &Ctx, services: &[String]) -> Vec<PathBuf> {
    let stack = super::directory(ctx).unwrap_or_default();
    let register = crate::app::plugins::read(ctx).unwrap_or_default();
    let versions = register.installed().iter();
    versions
        .flat_map(|version| marked(version, &stack))
        .filter(|at| {
            let mut own = services.iter().map(|one| mount_tree(&stack, one));
            own.any(|tree| at.starts_with(tree)) && !holds_something(ctx, at, &stack)
        })
        .collect()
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
        let whose = at.strip_prefix(&tree).ok();
        let service = whose.and_then(|within| within.components().next());
        let (mut files, mut bytes) = (0_usize, 0_u64);
        if let Ok(walking) = ctx.seams.occupancy.beneath(&at).await {
            crate::space::run::walked(walking, |one| {
                files += 1;
                bytes = bytes.saturating_add(one.bytes);
            })
            .await;
        }
        told.push(Spared {
            service: service
                .map(|name| name.as_os_str().to_string_lossy().into_owned())
                .unwrap_or_default(),
            at: at.display().to_string(),
            files,
            bytes,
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

/// Whether `at` is a directory, reached through no link from `stack`, with something in it.
fn holds_something(ctx: &Ctx, at: &Path, stack: &Path) -> bool {
    ctx.seams.confined.lies(at, stack) == Lying::Plain
        && std::fs::read_dir(at).map_or(at.is_dir(), |mut held| held.next().is_some())
}

#[cfg(test)]
mod tests;
