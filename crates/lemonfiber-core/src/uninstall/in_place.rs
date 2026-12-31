//! The files lemonfiber leaves in the place of a service's own directories where it removes
//! those without having seen that no container of the stack is left.
//!
//! Docker gives a container that starts again an empty directory where one it mounts is gone,
//! and none where a file stands. Each file is told to be lemonfiber's own by what it holds,
//! and a record beside them says where they are.

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::Unseen;
use crate::app::{project, record, Ctx};
use crate::held::switching;
use crate::project::belonging::holders;
use crate::project::entry::{CONFIGURATION_TREE, MOUNT_TREE};

/// The record of where they are, in the stack's directory.
const RECORD: &str = "in-place.json";

/// The first line of each, which nothing but lemonfiber writes.
const MARK: &str = "lemonfiber put this file in the place of a directory it removed.";

/// Where the files are, as paths beneath the stack's directory.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Record {
    places: BTreeSet<PathBuf>,
}

/// What taking the files away came to.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Lifted {
    /// Each place whose file is gone, beneath the stack's directory.
    pub(crate) places: BTreeSet<PathBuf>,
    /// Each path something else is at, or whose file would not go.
    pub(crate) others: Vec<PathBuf>,
}

/// The command that removes every container of `project` and the networks they were on, and no
/// volume. It reads as itself in every shell, needs no file of the stack's, and ends well where
/// nothing of the project is left.
pub(crate) fn clean_up(project: &str) -> String {
    format!("docker compose --project-name {project} down --remove-orphans")
}

/// What is said where a container of `project` may be left that lemonfiber cannot see.
pub(crate) fn unseen(project: &str) -> Unseen {
    Unseen {
        said: "Docker does not answer, so lemonfiber can neither see nor stop a service that may \
               still run. One that starts again is without its files: do not rely on it to ask \
               for a password. As soon as Docker answers, remove the stack's containers."
            .to_owned(),
        clean_up: clean_up(project),
        in_place: Vec::new(),
    }
}

/// Each directory a service of the stack in `stack` mounts for files of its own and that is
/// there, and each place a file of lemonfiber's stands in for one, beneath that directory.
pub(crate) fn places(ctx: &Ctx, stack: &Path) -> BTreeSet<PathBuf> {
    let text = project::held(ctx).filter(|_| project::directory(ctx).as_deref() == Some(stack));
    let mounted = holders(&text.unwrap_or_default());
    let mut places = recorded(stack);
    places.extend(mounted.into_keys().map(|source| {
        let beneath = source.strip_prefix("./").unwrap_or(&source);
        PathBuf::from(beneath)
    }));
    places.extend(directories(stack, Path::new(CONFIGURATION_TREE)));
    if places.iter().all(|place| !place.starts_with(MOUNT_TREE)) {
        for service in directories(stack, Path::new(MOUNT_TREE)) {
            places.extend(directories(stack, &service));
        }
    }
    places.retain(|place| {
        let at = stack.join(place);
        is_beneath(place) && (at.is_dir() || is_ours(&at))
    });
    places
}

/// Each directory in `within`, itself beneath `stack`, but a switch's own.
fn directories(stack: &Path, within: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(stack.join(within))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter(|entry| !switching::Place::is_ours(&entry.file_name().to_string_lossy()))
        .map(|entry| within.join(entry.file_name()))
        .collect()
}

/// Whether `place` stays beneath the directory it is joined to.
fn is_beneath(place: &Path) -> bool {
    let mut parts = place.components().peekable();
    parts.peek().is_some() && parts.all(|part| matches!(part, Component::Normal(_)))
}

/// Whether the file at `at` is one lemonfiber left, by what it holds.
pub(crate) fn is_ours(at: &Path) -> bool {
    std::fs::symlink_metadata(at).is_ok_and(|meta| meta.is_file())
        && std::fs::read(at).is_ok_and(|held| held.starts_with(MARK.as_bytes()))
}

/// Where the record in `stack` says the files are.
fn recorded(stack: &Path) -> BTreeSet<PathBuf> {
    let held: Record = record::kept(Some(&stack.join(RECORD)));
    held.places
}

/// Whether `stack` holds nothing but the files lemonfiber left and the record of them.
pub(crate) fn alone(stack: &Path) -> bool {
    !recorded(stack).is_empty() && holds_ours(stack, &stack.join(RECORD))
}

/// Whether `at` is a file lemonfiber left, or a directory that holds one and nothing else.
pub(crate) fn holds_only(at: &Path) -> bool {
    is_ours(at)
        || std::fs::read_dir(at)
            .is_ok_and(|mut entries| entries.next().is_some() && holds_ours(at, Path::new(RECORD)))
}

/// Whether everything beneath `at` is `record` or a file lemonfiber left.
fn holds_ours(at: &Path, record: &Path) -> bool {
    std::fs::read_dir(at).is_ok_and(|mut entries| {
        entries.all(|entry| {
            entry.is_ok_and(|entry| {
                let path = entry.path();
                let is_directory = entry.file_type().is_ok_and(|kind| kind.is_dir());
                path == record || is_ours(&path) || (is_directory && holds_ours(&path, record))
            })
        })
    })
}

/// Leave a file in each of `places` beneath `stack`, naming the command that removes the
/// containers of `project`: what each came to, by its path.
pub(crate) fn left(
    stack: &Path,
    places: &BTreeSet<PathBuf>,
    project: &str,
) -> Vec<(PathBuf, Result<(), String>)> {
    if places.is_empty() {
        return Vec::new();
    }
    let at = stack.join(RECORD);
    let kept = Record {
        places: places.clone(),
    };
    if let Err(why) = record::keep(Some(&at), &kept) {
        return vec![(at, Err(why.summary))];
    }
    let text = said(&clean_up(project));
    places
        .iter()
        .map(|place| {
            let at = stack.join(place);
            let written = written(&at, &text).map_err(|why| why.to_string());
            (at, written)
        })
        .collect()
}

/// What each file holds.
fn said(clean_up: &str) -> String {
    format!(
        "{MARK}\n\n\
         It was removed without lemonfiber having seen that no container of the stack is left. \
         One\nthat starts again would be given an empty directory here; this file keeps Docker \
         from doing\nthat.\n\n\
         Once Docker answers, remove the stack's containers:\n\n  {clean_up}\n\n\
         The next lemonfiber command that changes something then takes this file away. Without\n\
         lemonfiber, delete it yourself after that.\n"
    )
}

/// Write `text` as a new file at `at`, with each directory above it.
///
/// # Errors
///
/// What the platform said where it could not be, something being there already included.
fn written(at: &Path, text: &str) -> std::io::Result<()> {
    if is_ours(at) {
        return Ok(());
    }
    lemonfiber_platform::fs::private_directory(crate::within::directory_of(at), true)?;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    lemonfiber_platform::fs::owner_only(&mut options)
        .open(at)?
        .write_all(text.as_bytes())
}

/// Take away every file lemonfiber left beneath `stack`, and each directory that then holds
/// nothing. Anything else in one of their places stays.
pub(crate) fn lifted(stack: &Path) -> Lifted {
    let mut lifted = Lifted::default();
    let mut stays = BTreeSet::new();
    for place in recorded(stack).into_iter().filter(|one| is_beneath(one)) {
        let at = stack.join(&place);
        if is_ours(&at) {
            if std::fs::remove_file(&at).is_ok() {
                emptied(stack, &place);
                lifted.places.insert(place);
            } else {
                lifted.others.push(at);
                stays.insert(place);
            }
        } else if std::fs::symlink_metadata(&at).is_ok() {
            lifted.others.push(at);
        }
    }
    let record = stack.join(RECORD);
    if stays.is_empty() {
        let _ = std::fs::remove_file(record);
        let _ = std::fs::remove_dir(stack);
    } else {
        let _ = record::keep(Some(&record), &Record { places: stays });
    }
    lifted
}

/// Take away each directory above `place` beneath `stack` that holds nothing.
fn emptied(stack: &Path, place: &Path) {
    for above in place.ancestors().skip(1) {
        if above.as_os_str().is_empty() || std::fs::remove_dir(stack.join(above)).is_err() {
            return;
        }
    }
}

/// The directory lemonfiber keeps the stack in, where one of its files is recorded there.
fn standing(ctx: &Ctx) -> Option<PathBuf> {
    let stack = crate::app::targets::layout(ctx)?.stack();
    stack.join(RECORD).exists().then_some(stack)
}

/// Take the files away where Docker answers and holds no container of the stack, and say what
/// is in one of their places instead.
pub(crate) async fn settled(ctx: &Ctx) {
    if standing(ctx).is_none() {
        return;
    }
    let held = ctx.seams.engine.list(&ctx.settings.project).await;
    if held.is_ok_and(|containers| containers.is_empty()) {
        cleared(ctx).await;
    }
}

/// Take the files away, whatever Docker holds, and say what is in one of their places instead:
/// for what puts the directories back itself.
pub(crate) async fn cleared(ctx: &Ctx) {
    let Some(stack) = standing(ctx) else {
        return;
    };
    let others = lifted(&stack).others;
    if !others.is_empty() {
        ctx.narrator.say(&named(&others)).await;
    }
}

/// That `others` stay where lemonfiber had left a file.
pub(crate) fn named(others: &[PathBuf]) -> String {
    let named: Vec<String> = others.iter().map(|at| at.display().to_string()).collect();
    format!(
        "lemonfiber had left a file in the place of a service's own files here, and what is there \
         now is not that file or would not go. It stays: {}",
        named.join(", ")
    )
}

#[cfg(test)]
mod tests;
