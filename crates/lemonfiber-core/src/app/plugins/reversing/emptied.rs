//! The directories an install that is put back made for its own services, taken away with
//! what its containers wrote into them, so the part is not read as having run here.
//!
//! Only a directory the journal records this very run making is ever taken, and only one
//! nothing but this install uses. A link is never followed: one on the way to the
//! directory, or one inside it leading out of it, leaves the directory as it is.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use crate::instant::Instant;
use crate::journal::Kind;
use crate::plugin::{configuration, mount_tree, Installed};

use super::super::super::putting_back::{Left, Noted, Reversal};
use super::super::super::Ctx;

/// What is said of a directory taken away.
const REMOVED: &str = "this install made it for its own service, so it was removed with \
                       what that service wrote into it";

/// Why a directory something else uses is left.
const USED: &str = "something other than this install uses it, so it is left with what \
                    it holds";

/// Why a directory is left where what uses it could not be read.
const UNTOLD: &str = "what else uses it could not be read, so it is left with what it holds";

/// Why a directory reached through a link, or holding one that leads out, is left.
const LINKED: &str = "a link stands on the way to it or leads out of it, and lemonfiber \
                      follows no link, so it is left with what it holds";

/// Why a directory whose contents could not be read is left.
const UNREAD: &str = "what it holds could not be read, so it is left with what it holds";

/// Why a directory is left where taking it away failed part way.
const UNREMOVED: &str = "it could not be removed in full, so what is still in it is left";

/// Why a directory people put things in is left.
const SPARED: &str = "people put what is in it there, so it is left with what it holds";

/// Why a directory is left where nothing says which ones people put things in.
const UNMARKED: &str = "which directories people put things in could not be read, so it is left \
                        with what it holds";

/// The directories taken away, and those left with why.
#[derive(Debug, Default)]
pub(super) struct Emptied {
    /// Each directory removed.
    removed: Vec<String>,
    /// Each directory left, with why.
    left: Vec<Left>,
}

impl Emptied {
    /// `back` with each directory removed named, each one left said with why, and the
    /// reversal's own word on any of them, that it still holds something, dropped.
    pub(super) fn into(self, back: &mut Reversal) {
        let handled: BTreeSet<&str> = self
            .removed
            .iter()
            .map(String::as_str)
            .chain(self.left.iter().map(|one| one.target.as_str()))
            .collect();
        back.left
            .retain(|one| !handled.contains(one.target.as_str()));
        back.noted.extend(self.removed.iter().map(|path| Noted {
            target: path.clone(),
            because: REMOVED.into(),
        }));
        back.left.extend(self.left);
    }
}

/// The sentence naming each directory `back` says it took away with what it held, or
/// nothing where it took none.
pub(crate) fn naming(back: &Reversal) -> String {
    let named: Vec<&str> = back
        .noted
        .iter()
        .filter(|one| one.because.why() == REMOVED)
        .map(|one| one.target.as_str())
        .collect();
    if named.is_empty() {
        return String::new();
    }
    format!(
        " The directories it made were removed with what its containers wrote into them: {}.",
        named.join(", ")
    )
}

/// Every directory of `would`'s services beneath `stack` that the run stamped `stamp`
/// recorded making and that still holds something, taken away where nothing else uses it.
pub(super) async fn emptied(ctx: &Ctx, would: &Installed, stack: &Path, stamp: Instant) -> Emptied {
    let held = held(made(ctx, stamp), would, stack);
    if held.is_empty() {
        return Emptied::default();
    }
    let using = Using::read(ctx, would).await;
    let spared = super::super::super::project::sparing::standing(ctx).ok();
    let stack = stack.to_path_buf();
    tokio::task::spawn_blocking(move || swept(held, (&using, spared.as_deref()), &stack))
        .await
        .unwrap_or_default()
}

/// Each of `made` still there that lies in a directory of one of `would`'s services, with
/// that service.
fn held(made: Vec<PathBuf>, would: &Installed, stack: &Path) -> Vec<(PathBuf, String)> {
    made.into_iter()
        .filter(|path| std::fs::symlink_metadata(path).is_ok())
        .filter_map(|path| owner(would, stack, &path).map(|service| (path, service.to_owned())))
        .collect()
}

/// Each of `held` that no other of them holds, taken away or left with why.
fn swept(
    held: Vec<(PathBuf, String)>,
    (using, spared): (&Using, Option<&[PathBuf]>),
    stack: &Path,
) -> Emptied {
    let mut emptied = Emptied::default();
    for (path, service) in topmost(held) {
        let said = path.display().to_string();
        let goes = unspared(&path, spared);
        match goes.and_then(|()| taken(using, stack, &path, &service)) {
            Ok(()) => emptied.removed.push(said),
            Err(because) => emptied.left.push(left(said, because)),
        }
    }
    emptied
}

/// Whether none of `spared` is `path`, lies in it or holds it, or why it is left.
fn unspared(path: &Path, spared: Option<&[PathBuf]>) -> Result<(), &'static str> {
    let spared = spared.ok_or(UNMARKED)?;
    let is_spared = |one: &PathBuf| one.starts_with(path) || path.starts_with(one);
    if spared.iter().any(is_spared) {
        return Err(SPARED);
    }
    Ok(())
}

/// Every path the journal records the run stamped `stamp` making.
fn made(ctx: &Ctx, stamp: Instant) -> Vec<PathBuf> {
    crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .map(|journal| {
            journal
                .changes()
                .iter()
                .filter(|change| change.at == stamp)
                .filter_map(|change| match &change.kind {
                    Kind::Made { path } => Some(PathBuf::from(path)),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The service of `would` whose configuration directory or mount tree `path` is or lies
/// in, where it is one.
fn owner<'a>(would: &'a Installed, stack: &Path, path: &Path) -> Option<&'a str> {
    would
        .services
        .iter()
        .map(|placed| placed.service.as_str())
        .find(|service| {
            [configuration(stack, service), mount_tree(stack, service)]
                .iter()
                .any(|root| path.starts_with(root))
        })
}

/// Each of `held` that no other of them holds.
fn topmost<T>(held: Vec<(PathBuf, T)>) -> Vec<(PathBuf, T)> {
    let paths: Vec<PathBuf> = held.iter().map(|(path, _)| path.clone()).collect();
    held.into_iter()
        .filter(|(path, _)| {
            !paths
                .iter()
                .any(|other| other != path && path.starts_with(other))
        })
        .collect()
}

/// What besides the install being put back could use a directory, as read once.
struct Using {
    /// Each service that is or shares the configuration of a service, of every other
    /// installed plugin and of the stack's own services but those the install replaces;
    /// none where any of it could not be read.
    services: Option<BTreeSet<String>>,
    /// The service of every container the engine still holds; none where it could not
    /// be asked.
    containers: Option<BTreeSet<String>>,
}

impl Using {
    /// What uses a directory beside `would`, read through `ctx`.
    async fn read(ctx: &Ctx, would: &Installed) -> Self {
        let replaced: BTreeSet<&str> = would
            .services
            .iter()
            .filter_map(|placed| placed.replaces.as_deref())
            .collect();
        let plugins = super::super::read(ctx).ok().map(|register| {
            register
                .installed()
                .iter()
                .filter(|one| one.plugin != would.plugin)
                .flat_map(|one| &one.services)
                .flat_map(|placed| {
                    let shared = placed
                        .fields
                        .shares_config
                        .as_ref()
                        .and(placed.fronts.clone());
                    std::iter::once(placed.service.clone()).chain(shared)
                })
                .collect::<Vec<_>>()
        });
        let stack = super::super::writing::stack_manifest(ctx)
            .ok()
            .map(|manifest| {
                manifest
                    .services
                    .into_iter()
                    .map(|service| service.id)
                    .filter(|id| !replaced.contains(id.as_str()))
                    .collect::<Vec<_>>()
            });
        let containers = ctx
            .seams
            .engine
            .list(&ctx.settings.project)
            .await
            .ok()
            .map(|held| held.into_iter().map(|one| one.service).collect());
        Self {
            services: plugins
                .zip(stack)
                .map(|(plugins, stack)| plugins.into_iter().chain(stack).collect()),
            containers,
        }
    }
}

/// `path`, made for `service`, taken away with what it holds, or why it is left.
fn taken(using: &Using, stack: &Path, path: &Path, service: &str) -> Result<(), &'static str> {
    judged(using, stack, path, service)?;
    removed(path).map_err(|()| UNREMOVED)
}

/// Whether `path`, made for `service`, may be taken away, or why it is left.
fn judged(using: &Using, stack: &Path, path: &Path, service: &str) -> Result<(), &'static str> {
    let (Some(services), Some(containers)) = (&using.services, &using.containers) else {
        return Err(UNTOLD);
    };
    if services.contains(service) || containers.contains(service) {
        return Err(USED);
    }
    stepped(stack, path)?;
    match leads_out(path, path) {
        Ok(false) => Ok(()),
        Ok(true) => Err(LINKED),
        Err(()) => Err(UNREAD),
    }
}

/// Whether `stack` and every step from it down to `path` is a directory and no link, or
/// why not.
fn stepped(stack: &Path, path: &Path) -> Result<(), &'static str> {
    let below = path.strip_prefix(stack).map_err(|_| LINKED)?;
    let mut at = stack.to_path_buf();
    for step in std::iter::once(None).chain(below.components().map(Some)) {
        match step {
            Some(Component::Normal(name)) => at.push(name),
            Some(_) => return Err(LINKED),
            None => {}
        }
        let meta = std::fs::symlink_metadata(&at).map_err(|_| UNREAD)?;
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(LINKED);
        }
    }
    Ok(())
}

/// Whether a link anywhere inside `at` points outside `root`, read without following one.
fn leads_out(root: &Path, at: &Path) -> Result<bool, ()> {
    for entry in std::fs::read_dir(at).map_err(|_| ())? {
        let entry = entry.map_err(|_| ())?;
        let kind = entry.file_type().map_err(|_| ())?;
        let path = entry.path();
        if kind.is_symlink() {
            let target = std::fs::read_link(&path).map_err(|_| ())?;
            if !lexically_within(root, &at.join(target)) {
                return Ok(true);
            }
        } else if kind.is_dir() && leads_out(root, &path)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether `path`, its `.` and `..` worked out by name alone, lies within `root`.
fn lexically_within(root: &Path, path: &Path) -> bool {
    let mut worked = PathBuf::new();
    for step in path.components() {
        match step {
            Component::ParentDir => {
                if !worked.pop() {
                    return false;
                }
            }
            Component::CurDir => {}
            other => worked.push(other),
        }
    }
    worked.starts_with(root)
}

/// `at` taken away with everything in it, a link inside taken away as the link alone.
fn removed(at: &Path) -> Result<(), ()> {
    for entry in std::fs::read_dir(at).map_err(|_| ())? {
        let entry = entry.map_err(|_| ())?;
        let path = entry.path();
        if entry.file_type().map_err(|_| ())?.is_dir() {
            removed(&path)?;
        } else {
            std::fs::remove_file(&path).map_err(|_| ())?;
        }
    }
    std::fs::remove_dir(at).map_err(|_| ())
}

/// A directory left, at `target`, with `because`.
fn left(target: String, because: &str) -> Left {
    Left {
        target,
        because: because.to_owned(),
    }
}

#[cfg(test)]
mod tests;
