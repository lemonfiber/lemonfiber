//! What one service of a plugin keeps, copied out to the version kept aside and put back.
//!
//! The one place a service's own directories are copied for it: its configuration
//! directory, but what it rebuilds and the credentials an adapter reads its upstream's
//! with, which are written again from the secret store; and its mount tree. The engine hands
//! them over and unpacks them again, so each file is copied whoever owns it and comes back
//! with its owner and mode. A tree that holds no file, or is not there, is copied into no
//! archive, and what is there in its place when the rest comes back goes.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use lemonfiber_contract::adapter::UPSTREAM_FILE;
use lemonfiber_platform::fs::{owner_only, private_directory};

use crate::app::Ctx;
use crate::backup::run::room::{roomy, unwritten};
use crate::backup::Scope;
use crate::copying::{Meter, Starting, What};
use crate::error::Problem;
use crate::held::entries::{Measured, Tree};
use crate::held::switching::Place;
use crate::held::{deleted, keep, measured, stage, switched, Directory, Opening, Service, Staged};
use crate::plugin::Placed;
use crate::ports::docker::{Owner, Unmoved};
use crate::project::entry::{CONFIGURATION_TREE, MOUNT_TREE};

/// The trees a service keeps files of its own in.
const TREES: [&str; 2] = [CONFIGURATION_TREE, MOUNT_TREE];

/// What writes a file of a copy again: what it holds, made what it is to hold.
pub(super) type Over<'a> = Box<dyn Fn(Vec<u8>) -> Result<Vec<u8>, String> + Send + Sync + 'a>;

/// One file of a copy written again before the copy is put in place.
pub(super) struct Rewriting<'a> {
    /// Where it lies in the service's configuration directory.
    pub(super) path: &'a Path,
    /// What becomes of what it holds.
    pub(super) over: Over<'a>,
}

/// What a copy of one service holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Copied {
    /// Each of its trees that held a file.
    pub(super) trees: Vec<String>,
    /// The bytes they take where they are put back.
    pub(super) bytes: u64,
}

/// The bytes a copy of what `placed` keeps beneath `stack` would hold, or nothing where they
/// cannot be read.
pub(super) async fn weighs(ctx: &Ctx, stack: &Path, placed: &Placed) -> Option<u64> {
    let service = service(ctx, stack, &placed.service, &left_out(placed)).standing();
    let found = measured(ctx.seams.trees.as_ref(), &service).await.ok()?;
    Some(found.taken.bytes())
}

/// Copy what `placed` keeps beneath `stack` into an archive at `into`: each of its trees that
/// held a file, with no archive made where none did.
///
/// # Errors
///
/// Where this run has nowhere to keep it, there is no room for it, or any of it could not
/// be read or written.
pub(super) async fn out(
    ctx: &Ctx,
    stack: &Path,
    placed: &Placed,
    into: &Path,
) -> Result<Copied, Box<Problem>> {
    let name = placed.service.as_str();
    let unmade = |why: String| Box::new(unwritten(format!("{name}: {why}")));
    let service = service(ctx, stack, name, &left_out(placed)).standing();
    let found = measured(ctx.seams.trees.as_ref(), &service).await;
    let found = found.map_err(|why| unmade(why.to_string()))?;
    let held = holding(&found, name);
    if held.is_empty() {
        return Ok(Copied::default());
    }
    let needed = found.taken.bytes();
    roomy(ctx, crate::within::directory_of(into), needed).await?;
    let parts = areas(name, &held);
    let meter = Starting::of(ctx).begin(What::Backup, scoped(name), needed, parts);
    let written = written(ctx, &service, found, into, meter as Arc<dyn Meter>).await;
    written.map_err(|why| unmade(why.to_string()))?;
    Ok(Copied {
        trees: held,
        bytes: needed,
    })
}

/// What a copy of `placed` leaves out of its configuration directory.
fn left_out(placed: &Placed) -> Vec<PathBuf> {
    let service = placed.service.as_str();
    let declared: Vec<(String, String)> = placed
        .fields
        .rebuilt
        .iter()
        .map(|path| (service.to_owned(), path.clone()))
        .collect();
    let mut left_out = crate::backup::rebuilt(service, &declared);
    left_out.push(PathBuf::from(UPSTREAM_FILE));
    left_out
}

/// Each tree of the service `name` that `found` holds a file of.
fn holding(found: &Measured, name: &str) -> Vec<String> {
    let holds = |tree: &str| {
        let kept_as = within(tree, name);
        let entries = &found.taken.entries;
        let mut files = entries.iter().filter(|entry| entry.size.is_some());
        files.any(|entry| entry.name.starts_with(&kept_as))
    };
    TREES
        .into_iter()
        .filter(|tree| holds(tree))
        .map(ToOwned::to_owned)
        .collect()
}

/// Copy `service` as it was `found` into a new archive at `into`, on the disk whole once this
/// answers.
///
/// # Errors
///
/// Where the engine does not hand it over, it is not what was found any more, or the archive
/// cannot be written.
async fn written(
    ctx: &Ctx,
    service: &Service,
    found: Measured,
    into: &Path,
    meter: Arc<dyn Meter>,
) -> Result<(), Unmoved> {
    let spool = into.with_extension("spool");
    private_directory(&spool, true).map_err(here)?;
    let mut options = std::fs::File::options();
    options.write(true).create_new(true);
    let file = owner_only(&mut options).open(into);
    let file = file.map_err(here)?;
    let archive = tar::Builder::new(GzEncoder::new(file, Compression::default()));
    let engine = ctx.seams.trees.as_ref();
    let copied = keep(
        engine,
        service,
        Arc::new(found),
        spool.clone(),
        archive,
        meter,
    )
    .await;
    let _ = std::fs::remove_dir_all(&spool);
    copied?
        .into_inner()
        .and_then(GzEncoder::finish)
        .and_then(|file| file.sync_all())
        .map_err(here)
}

/// Put what `name` kept, whose trees `held` are copied into the archive at `from`, back
/// beneath `stack` in place of what is there, each of `rewriting` written again first, with
/// any other tree of it taken away.
///
/// # Errors
///
/// Why it could not be.
pub(super) async fn back(
    ctx: &Ctx,
    stack: &Path,
    (name, held): (&str, &[String]),
    (from, rewriting): (&Path, &[Rewriting<'_>]),
) -> Result<(), String> {
    let service = service(ctx, stack, name, &[]);
    let (copied, others): (Vec<Directory>, Vec<Directory>) =
        service.directories.into_iter().partition(|one| {
            held.iter()
                .any(|tree| one.tree.kept_as == Path::new(&within(tree, name)))
        });
    let owner = service.owner;
    if !copied.is_empty() {
        let copied = Service {
            owner: owner.clone(),
            directories: copied,
        };
        let parts = areas(name, held);
        let meter = Starting::of(ctx).begin(What::Restore, scoped(name), 0, parts);
        put_in_place(ctx, &copied, from, rewriting, meter as Arc<dyn Meter>).await?;
    }
    let others = others
        .into_iter()
        .map(|one| one.place.at().to_path_buf())
        .collect();
    let standing = deleted(ctx.seams.trees.as_ref(), &owner, others).await;
    match standing.first() {
        Some(at) => Err(format!("{} could not be taken away", at.display())),
        None => Ok(()),
    }
}

/// Stage what the archive at `from` holds of `service`, write each of `rewriting` in it, and
/// switch it for what is there, which goes.
///
/// # Errors
///
/// Why it could not be, with what is there left as it is.
async fn put_in_place(
    ctx: &Ctx,
    service: &Service,
    from: &Path,
    rewriting: &[Rewriting<'_>],
    meter: Arc<dyn Meter>,
) -> Result<(), String> {
    let engine = ctx.seams.trees.as_ref();
    let time = ctx.stamp().seconds();
    let archive = from.to_path_buf();
    let opening: Opening = Arc::new(move || {
        let file = std::fs::File::open(&archive)?;
        Ok(Box::new(GzDecoder::new(file)) as Box<dyn Read>)
    });
    let staged = stage(engine, service, &opening, time, meter).await;
    let staged = staged.map_err(said)?;
    for one in rewriting {
        rewritten(ctx, &staged, &service.owner.service, one).await?;
    }
    let mut let_go = staged.discarded.clone();
    let done = switched(&[staged]).map_err(said)?;
    let_go.extend(done.settle(time).map_err(said)?);
    deleted(engine, &service.owner, let_go).await;
    Ok(())
}

/// Write `one` in the copy `staged` of the service `name`, where the copy holds it.
///
/// # Errors
///
/// Naming the file, and why it could not be.
async fn rewritten(
    ctx: &Ctx,
    staged: &Staged,
    name: &str,
    one: &Rewriting<'_>,
) -> Result<(), String> {
    let file = Path::new(&within(CONFIGURATION_TREE, name)).join(one.path);
    let entries = &staged.kept.entries;
    let mut held = entries.iter().filter(|entry| entry.size.is_some());
    if !held.any(|entry| entry.name == file) {
        return Ok(());
    }
    let engine = ctx.seams.trees.as_ref();
    let refused = |why: String| format!("{} could not be written: {why}", one.path.display());
    let current = staged.read(engine, &file).await;
    let current = current.map_err(said).map_err(refused)?;
    let bytes = (one.over)(current).map_err(refused)?;
    let written = staged.write(engine, &file, bytes).await;
    written.map_err(said).map_err(refused)
}

/// The service `name` with each of its trees beneath `stack`, `left_out` left out of a copy of
/// its configuration directory.
fn service(ctx: &Ctx, stack: &Path, name: &str, left_out: &[PathBuf]) -> Service {
    let directory = |tree: &str| Directory {
        place: Place::of(&stack.join(tree).join(name)),
        tree: Tree {
            kept_as: PathBuf::from(within(tree, name)),
            left_out: if tree == CONFIGURATION_TREE {
                left_out.to_vec()
            } else {
                Vec::new()
            },
        },
    };
    Service {
        owner: Owner {
            project: ctx.settings.project.clone(),
            service: name.to_owned(),
        },
        directories: TREES.into_iter().map(directory).collect(),
    }
}

/// Each tree of `held`, as the reading of a copy of the service `name` calls it.
fn areas(name: &str, held: &[String]) -> Vec<(String, String)> {
    held.iter()
        .map(|tree| (within(tree, name), format!("{name} configuration")))
        .collect()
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

/// `why`, as it says itself.
fn said(why: impl std::fmt::Display) -> String {
    why.to_string()
}

/// What this machine said of `error`.
fn here(error: impl std::fmt::Display) -> Unmoved {
    Unmoved::Here {
        reason: error.to_string(),
    }
}
