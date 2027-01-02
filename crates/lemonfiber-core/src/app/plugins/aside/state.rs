//! What one service of a plugin keeps, copied out to the version kept aside and put back.
//!
//! The one place a service's own directories are copied for it: its configuration
//! directory, but what it rebuilds and the credentials an adapter reads its upstream's
//! with, which are written again from the secret store; and its mount tree. A tree that
//! holds no file, or is not there, is copied into no archive, and what is there in its place
//! when the rest comes back goes. A directory people put things in is copied into none either,
//! and what is in it when the rest comes back stays ([`around`]).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_contract::adapter::UPSTREAM_FILE;

use crate::app::Ctx;
use crate::app::project::ASIDE;
use crate::backup::{Item, Plan, Scope};
use crate::copying::{Meter, Starting, What};
use crate::error::Problem;
use crate::instant::Instant;
use crate::plugin::{Placed, configuration, mount_tree};
use crate::ports::filesystem::Lying;
use crate::project::entry::{CONFIGURATION_TREE, MOUNT_TREE};

use super::Said;

mod around;
pub(super) use around::{beside, put_aside};

/// What the directory the mount tree of a service is unpacked in ends with, after the
/// service's name.
const UNPACKING: &str = ".unpacking";

/// What one service held when it was copied.
pub(super) struct Held {
    /// Each of its trees that held a file.
    pub(super) trees: Vec<String>,
    /// How many bytes they held.
    pub(super) bytes: u64,
}

/// Copy what `placed` keeps beneath `stack` into an archive at `into`, taken at `stamp`: each
/// of its trees that held a file, with no archive made where none did.
///
/// # Errors
///
/// Where this run has nowhere to keep it, there is no room for it, which directories people put
/// things in cannot be read, or any of it could not be read or written.
pub(super) async fn out(
    ctx: &Ctx,
    stack: &Path,
    (placed, said): (&Placed, &Said),
    (into, stamp): (&Path, Instant),
) -> Result<Held, Box<Problem>> {
    let service = placed.service.as_str();
    let plan = Plan {
        scope: scoped(service),
        items: items(ctx, stack, (placed, said))?,
        sensitive: true,
        parts: Vec::new(),
    };
    let (held, bytes) = crate::backup::run::set_aside(ctx, plan, into, stamp).await?;
    let trees = [CONFIGURATION_TREE, MOUNT_TREE]
        .into_iter()
        .filter(|tree| held.contains(&within(tree, service)))
        .map(ToOwned::to_owned)
        .collect();
    Ok(Held { trees, bytes })
}

/// What of `placed` beneath `stack` is copied, going by what its versions `said`.
///
/// # Errors
///
/// Where which directories people put things in cannot be read.
pub(super) fn items(
    ctx: &Ctx,
    stack: &Path,
    (placed, said): (&Placed, &Said),
) -> Result<Vec<Item>, Box<Problem>> {
    let service = placed.service.as_str();
    let declared: Vec<(String, String)> = placed
        .fields
        .rebuilt
        .iter()
        .map(|path| (service.to_owned(), path.clone()))
        .collect();
    let mut left_out = crate::backup::rebuilt(Some(service), &declared);
    left_out.push(PathBuf::from(UPSTREAM_FILE));
    Ok(vec![
        Item {
            source: configuration(stack, service),
            archive_path: within(CONFIGURATION_TREE, service),
            label: format!("{service} configuration"),
            left_out,
        },
        Item {
            source: mount_tree(stack, service),
            archive_path: within(MOUNT_TREE, service),
            label: format!("{service} further files"),
            left_out: spared(ctx, stack, (service, said))?,
        },
    ])
}

/// What becomes of what lies in a directory no version says anything of, where older data comes
/// back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Unsaid {
    /// It stays, and none of the older comes back there.
    Stays,
    /// The older goes in its place, and it is put beneath this directory first.
    Aside(PathBuf),
}

/// Directories to be moved out of the way.
struct Moving {
    /// Each, by its path in the mount tree of its service.
    directories: Vec<PathBuf>,
    /// The directory they are put beneath.
    into: PathBuf,
}

/// Where what lies in the directories of `service` no version says anything of is put when the
/// update stamped `stamp` is put back.
pub(super) fn aside_for(stack: &Path, service: &str, stamp: Instant) -> PathBuf {
    let tree = mount_tree(stack, service);
    tree.with_file_name(format!("{service}{ASIDE}{}", stamp.seconds()))
}

/// Put what `service` kept, whose trees `held` are copied into the archive at `from`, back
/// beneath `stack` in place of what is there, with any other tree of it taken away; each
/// directory people put things in stays with what it holds, and what lies in one its versions
/// `said` nothing of becomes what `unsaid` says.
///
/// # Errors
///
/// Why it could not be.
pub(super) async fn back(
    ctx: &Ctx,
    stack: &Path,
    (service, held): (&str, &[String]),
    from: &Path,
    (said, unsaid): (&Said, &Unsaid),
) -> Result<(), String> {
    let mut spared = spared(ctx, stack, (service, said)).map_err(|why| why.meaning)?;
    let mut nobodys = within_tree(stack, service, &said.unsaid);
    nobodys.retain(|one| !spared.contains(one));
    let own = mount_tree(stack, service);
    let mut moving = None;
    match unsaid {
        Unsaid::Stays => spared.extend(nobodys),
        Unsaid::Aside(into) => {
            let is_plain =
                |one: &PathBuf| ctx.seams.confined.lies(&own.join(one), stack) != Lying::Escaped;
            let (plain, linked): (Vec<_>, Vec<_>) = nobodys.into_iter().partition(is_plain);
            spared.extend(linked);
            moving = (!plain.is_empty()).then(|| Moving {
                directories: plain,
                into: into.clone(),
            });
        }
    }
    if !spared.is_empty() || moving.is_some() {
        return back_around(ctx, stack, (service, held), (from, spared, moving)).await;
    }
    let targets: Vec<(String, PathBuf)> = held
        .iter()
        .map(|tree| (within(tree, service), stack.join(tree)))
        .collect();
    unpacked(ctx, service, targets, from).await?;
    let others = [CONFIGURATION_TREE, MOUNT_TREE]
        .into_iter()
        .filter(|tree| !held.iter().any(|one| one == tree));
    for tree in others {
        let at = stack.join(tree).join(service);
        super::gone(&at).map_err(|why| format!("{}: {why}", at.display()))?;
    }
    Ok(())
}

/// [`back`], where `spared` are the directories in the service's mount tree people put things in:
/// that tree is unpacked beside the one there and put in its place around them, once each of
/// `moving` is out of the way.
///
/// # Errors
///
/// Why it could not be.
async fn back_around(
    ctx: &Ctx,
    stack: &Path,
    (service, held): (&str, &[String]),
    (from, spared, moving): (&Path, Vec<PathBuf>, Option<Moving>),
) -> Result<(), String> {
    let at = mount_tree(stack, service);
    let beside = at.with_file_name(format!(".{service}{UNPACKING}"));
    let cleared = || super::gone(&beside).map_err(|why| format!("{}: {why}", beside.display()));
    cleared()?;
    let targets: Vec<(String, PathBuf)> = held
        .iter()
        .map(|tree| {
            let own = tree == MOUNT_TREE;
            let into = if own {
                beside.clone()
            } else {
                stack.join(tree)
            };
            (within(tree, service), into)
        })
        .collect();
    let put = unpacked(ctx, service, targets, from).await;
    if put.is_err() {
        let _ = cleared();
        return put;
    }
    if !held.iter().any(|tree| tree == CONFIGURATION_TREE) {
        let own = configuration(stack, service);
        super::gone(&own).map_err(|why| format!("{}: {why}", own.display()))?;
    }
    let (coming, to) = (beside.join(service), at.clone());
    let record = ctx.clone();
    let noting = move |at: &Path| {
        let noted = crate::app::project::sparing::noted(&record, &[at.to_path_buf()]);
        noted.map_err(|why| std::io::Error::other(why.summary))
    };
    tokio::task::spawn_blocking(move || {
        let mut spared = spared;
        if let Some(moving) = moving {
            around::set_aside((&to, &coming), &moving.into, &moving.directories, &noting)?;
            let named = moving.directories.iter();
            spared.extend(named.map(|one| around::beside(&moving.into, one)));
        }
        around::put(&coming, &to, &spared)
    })
    .await
    .unwrap_or_else(|why| Err(std::io::Error::other(why)))
    .map_err(|why| format!("{}: {why}", at.display()))?;
    cleared()
}

/// Take away what an act that was cut off had unpacked beneath `stack` and not put in its place.
pub(super) fn swept(stack: &Path) {
    let within = stack.join(MOUNT_TREE);
    let entries = std::fs::read_dir(within).into_iter().flatten().flatten();
    let unpacked = |one: &std::fs::DirEntry| {
        let name = one.file_name().to_string_lossy().into_owned();
        name.starts_with('.') && name.ends_with(UNPACKING)
    };
    for one in entries.filter(unpacked) {
        let _ = std::fs::remove_dir_all(one.path());
    }
}

/// Each directory in the mount tree of `service` beneath `stack` that people put things in, or
/// that files were put aside into, by its path in that tree, and each `said` holds apart: none
/// of those its versions `said` hold the service's own state.
///
/// # Errors
///
/// Where which ones there are cannot be read.
fn spared(
    ctx: &Ctx,
    stack: &Path,
    (service, said): (&str, &Said),
) -> Result<Vec<PathBuf>, Box<Problem>> {
    let mut every = crate::app::project::sparing::kept(ctx)?;
    every.retain(|one| !said.state.contains_key(one));
    every.extend(said.apart.iter().cloned());
    Ok(within_tree(stack, service, &every))
}

/// Each of `every` that lies in the mount tree of `service` beneath `stack`, by its path in it.
fn within_tree(stack: &Path, service: &str, every: &[PathBuf]) -> Vec<PathBuf> {
    let own = mount_tree(stack, service);
    every
        .iter()
        .filter_map(|one| one.strip_prefix(&own).ok())
        .map(Path::to_path_buf)
        .collect()
}

/// Unpack `targets`, what `service` keeps, out of the archive at `from`, where there are any.
///
/// # Errors
///
/// Why they could not be.
async fn unpacked(
    ctx: &Ctx,
    service: &str,
    targets: Vec<(String, PathBuf)>,
    from: &Path,
) -> Result<(), String> {
    if targets.is_empty() {
        return Ok(());
    }
    let archives = ctx
        .archives
        .as_ref()
        .ok_or("this run has nowhere it keeps archives")?;
    let parts = targets
        .iter()
        .map(|(area, _)| (area.clone(), format!("{service} configuration")))
        .collect();
    let meter = Starting::of(ctx).begin(What::Restore, scoped(service), 0, parts);
    archives
        .vault
        .extract(from, &targets, meter as Arc<dyn Meter>)
        .await
        .map_err(|fault| fault.message)
}

/// What a copy of `service` alone is of.
fn scoped(service: &str) -> Scope {
    Scope::Service {
        name: service.to_owned(),
    }
}

/// Where what `service` keeps beneath `tree` lies inside its archive.
fn within(tree: &str, service: &str) -> String {
    format!("{tree}/{service}")
}
